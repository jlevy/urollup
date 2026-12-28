import assert from "node:assert/strict";
import { lstatSync, mkdirSync, mkdtempSync, readFileSync, rmSync, statSync, symlinkSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import test from "node:test";
import { fileURLToPath } from "node:url";

import { PROBE_DIR, applyEdits, checkPrerequisites, gateProofsTargetDir, judge, nameMatcher, parseArgs, validateManifest } from "./prove-gates.mjs";

const ROOT = dirname(dirname(fileURLToPath(import.meta.url)));

const MAKEFILE = `check: toolchain fmt-check \\
\tclippy test

fmt-check:
\tcargo fmt --all --check
`;

const probe = (overrides = {}) => ({
  id: "rustfmt",
  gate: "fmt-check",
  violation: "misformatted Rust",
  expect: "^Diff in",
  edits: [{ path: "src/lib.rs", append: "files/x.probe" }],
  ...overrides,
});

test("check prerequisites are read across continuation lines", () => {
  assert.deepEqual(checkPrerequisites(MAKEFILE), ["toolchain", "fmt-check", "clippy", "test"]);
  assert.throws(() => checkPrerequisites("build:\n\tcargo build\n"), /no check target/);
  assert.throws(() => checkPrerequisites("check:\n"), /no prerequisites/);
});

test("every gate needs a probe or a recorded reason", () => {
  const gates = ["fmt-check", "npm-audit"];
  assert.deepEqual(
    validateManifest({ probes: [probe()], unprobed: { "npm-audit": "needs a vulnerable package" } }, gates).length,
    1,
  );
  assert.throws(() => validateManifest({ probes: [probe()] }, gates), /gate npm-audit has no probe/);
  assert.throws(
    () => validateManifest({ probes: [probe()], unprobed: { "npm-audit": "x", "fmt-check": "y" } }, gates),
    /has a probe but is also listed as unprobed/,
  );
  assert.throws(
    () => validateManifest({ probes: [probe()], unprobed: { "npm-audit": "x", "lint": "y" } }, gates),
    /unprobed lists lint/,
  );
});

test("malformed probes are rejected before anything runs", () => {
  const gates = ["fmt-check"];
  assert.throws(() => validateManifest({ probes: [] }, gates), /no probes/);
  assert.throws(() => validateManifest({ probes: [probe(), probe()] }, gates), /duplicate probe id/);
  assert.throws(() => validateManifest({ probes: [probe({ gate: "lint" })] }, gates), /not a prerequisite/);
  assert.throws(() => validateManifest({ probes: [probe({ expect: "" })] }, gates), /non-empty expect/);
  assert.throws(() => validateManifest({ probes: [probe({ edits: [] })] }, gates), /has no edits/);
  assert.throws(
    () => validateManifest({ probes: [probe({ edits: [{ path: "a", append: "x", create: "y" }] })] }, gates),
    /exactly one of/,
  );
  assert.throws(
    () => validateManifest({ probes: [probe({ edits: [{ path: "../outside", append: "x" }] })] }, gates),
    /outside the repository copy/,
  );
  for (const pattern of ["", "e2e/*.md", "a\\b", true]) {
    assert.throws(
      () => validateManifest({ probes: [probe({ edits: [{ path: "tests", deleteMatching: pattern }] })] }, gates),
      /non-empty file name pattern/,
    );
  }
});

test("name patterns match whole file names", () => {
  const sessions = nameMatcher("*.tryscript.md");
  assert.equal(sessions("cli-surface.tryscript.md"), true);
  assert.equal(sessions("README.md"), false);
  assert.equal(sessions("a.tryscript.md.bak"), false);
  assert.equal(sessions("atryscriptxmd"), false, "a dot in the pattern is literal");
  assert.equal(nameMatcher("v?.json")("v1.json"), true);
  assert.equal(nameMatcher("v?.json")("v10.json"), false);
});

test("the committed manifest covers every gate in the Makefile", () => {
  const manifest = JSON.parse(readFileSync(join(ROOT, PROBE_DIR, "probes.json"), "utf8"));
  const gates = checkPrerequisites(readFileSync(join(ROOT, "Makefile"), "utf8"));
  const probes = validateManifest(manifest, gates);
  for (const item of probes) {
    for (const edit of item.edits) {
      for (const kind of ["append", "create", "replace"]) {
        if (kind in edit) {
          assert.ok(statSync(join(ROOT, PROBE_DIR, edit[kind])).isFile(), `${item.id}: ${edit[kind]}`);
        }
      }
    }
  }
});

test("a gate that passes, or fails for another reason, does not prove the probe", () => {
  const item = probe();
  assert.equal(judge(item, { status: 1, stdout: "Diff in /x/src/lib.rs:3:\n", stderr: "" }).ok, true);
  assert.match(judge(item, { status: 0, stdout: "", stderr: "" }).reason, /passed despite the violation/);
  // A missing tool is a failure, but not the one the probe is about.
  assert.match(
    judge(item, { status: 127, stdout: "", stderr: "make: cargo: No such file or directory\n" }).reason,
    /without the expected diagnostic/,
  );
  assert.match(judge(item, { error: new Error("spawn make ENOENT") }).reason, /could not run the gate/);
});

test("edits apply exactly and refuse stale probes", () => {
  const scratch = mkdtempSync(join(tmpdir(), "urollup-prove-gates-test-"));
  try {
    const copy = join(scratch, "copy");
    const probes = join(scratch, "probes");
    mkdirSync(join(copy, "src"), { recursive: true });
    mkdirSync(probes);
    writeFileSync(join(copy, "src", "lib.rs"), "//! lib\n");
    writeFileSync(join(copy, "Cargo.toml"), "[lints]\nworkspace = true\n");
    writeFileSync(join(copy, "gone.md"), "x\n");
    writeFileSync(join(probes, "tail.probe"), "fn probe() {}\n");
    writeFileSync(join(probes, "tool.probe"), "#!/bin/sh\necho old\n");

    applyEdits(copy, probes, {
      id: "combined",
      edits: [
        { path: "src/lib.rs", append: "tail.probe" },
        { path: "bin/tool", create: "tool.probe", executable: true },
        { path: "Cargo.toml", substitute: { from: "[lints]\nworkspace = true\n", to: "" } },
        { path: "gone.md", delete: true },
      ],
    });
    assert.equal(readFileSync(join(copy, "src", "lib.rs"), "utf8"), "//! lib\nfn probe() {}\n");
    assert.equal(statSync(join(copy, "bin", "tool")).mode & 0o111, 0o111);
    assert.equal(readFileSync(join(copy, "Cargo.toml"), "utf8"), "");
    assert.throws(() => statSync(join(copy, "gone.md")), /ENOENT/);

    assert.throws(
      () => applyEdits(copy, probes, { id: "stale", edits: [{ path: "Cargo.toml", substitute: { from: "[lints]", to: "" } }] }),
      /expected exactly one "\[lints\]" in Cargo.toml, found 0/,
    );
    assert.throws(
      () => applyEdits(copy, probes, { id: "exists", edits: [{ path: "src/lib.rs", create: "tail.probe" }] }),
      /already exists/,
    );
    assert.throws(
      () => applyEdits(copy, probes, { id: "missing", edits: [{ path: "nope.rs", append: "tail.probe" }] }),
      /does not exist/,
    );
  } finally {
    rmSync(scratch, { recursive: true, force: true });
  }
});

test("deleting by name reaches every depth and refuses stale patterns", () => {
  const scratch = mkdtempSync(join(tmpdir(), "urollup-prove-gates-test-"));
  try {
    const copy = join(scratch, "copy");
    mkdirSync(join(copy, "golden", "e2e", "claude"), { recursive: true });
    mkdirSync(join(copy, "golden", "samples"), { recursive: true });
    for (const file of ["golden/cli.tryscript.md", "golden/new.tryscript.md", "golden/e2e/claude/case.tryscript.md", "golden/README.md", "golden/samples/expected.json"]) {
      writeFileSync(join(copy, file), "x\n");
    }

    applyEdits(copy, scratch, { id: "corpus", edits: [{ path: "golden", deleteMatching: "*.tryscript.md" }] });
    for (const gone of ["golden/cli.tryscript.md", "golden/new.tryscript.md", "golden/e2e/claude/case.tryscript.md"]) {
      assert.throws(() => statSync(join(copy, gone)), /ENOENT/, gone);
    }
    for (const kept of ["golden/README.md", "golden/samples/expected.json"]) {
      assert.ok(statSync(join(copy, kept)).isFile(), kept);
    }

    assert.throws(
      () => applyEdits(copy, scratch, { id: "stale", edits: [{ path: "golden", deleteMatching: "*.tryscript.md" }] }),
      /no file below golden matches "\*\.tryscript\.md"/,
    );
    assert.throws(
      () => applyEdits(copy, scratch, { id: "file", edits: [{ path: "golden/README.md", deleteMatching: "*.md" }] }),
      /not a directory/,
    );
  } finally {
    rmSync(scratch, { recursive: true, force: true });
  }
});

test("edits never follow a symbolic link out of the copy", () => {
  // The copy links each installed Node package to the real checkout, so an edit that
  // followed a link would change or delete files outside the scratch copy.
  const scratch = mkdtempSync(join(tmpdir(), "urollup-prove-gates-test-"));
  try {
    const real = join(scratch, "real", "pkg");
    const copy = join(scratch, "copy");
    mkdirSync(join(real, "lib"), { recursive: true });
    mkdirSync(join(copy, "node_modules"), { recursive: true });
    mkdirSync(join(copy, "tree"));
    const realFiles = [join(real, "b.js"), join(real, "lib", "a.js")];
    for (const file of [...realFiles, join(copy, "tree", "own.js")]) {
      writeFileSync(file, "x\n");
    }
    writeFileSync(join(scratch, "tail.probe"), "y\n");
    symlinkSync(real, join(copy, "node_modules", "pkg"));
    symlinkSync(real, join(copy, "tree", "linked.js"));

    for (const edit of [
      { path: "node_modules/pkg", deleteMatching: "*.js" },
      { path: "node_modules/pkg/lib", deleteMatching: "*.js" },
      { path: "node_modules/pkg/b.js", delete: true },
      { path: "node_modules/pkg/lib/a.js", append: "tail.probe" },
      { path: "node_modules/pkg/new.js", create: "tail.probe" },
    ]) {
      assert.throws(() => applyEdits(copy, scratch, { id: "linked", edits: [edit] }), /symbolic link/, edit.path);
    }

    // A link inside the tree is neither descended into nor deleted.
    applyEdits(copy, scratch, { id: "tree", edits: [{ path: "tree", deleteMatching: "*.js" }] });
    assert.throws(() => statSync(join(copy, "tree", "own.js")), /ENOENT/);
    assert.ok(lstatSync(join(copy, "tree", "linked.js")).isSymbolicLink(), "a matching link is kept");
    assert.throws(
      () => applyEdits(copy, scratch, { id: "only-linked", edits: [{ path: "tree", deleteMatching: "*.js" }] }),
      /no file below tree matches/,
    );

    for (const file of realFiles) {
      assert.equal(readFileSync(file, "utf8"), "x\n", file);
    }
    assert.throws(() => statSync(join(real, "new.js")), /ENOENT/);
  } finally {
    rmSync(scratch, { recursive: true, force: true });
  }
});

test("arguments select probes explicitly", () => {
  assert.deepEqual(parseArgs([]), { only: [], list: false, keep: false });
  assert.deepEqual(parseArgs(["--only", "a", "--only", "b", "--keep"]), { only: ["a", "b"], list: false, keep: true });
  assert.throws(() => parseArgs(["--only"]), /usage/);
  assert.throws(() => parseArgs(["--all"]), /usage/);
});

test("gate-proofs target directory honors CARGO_TARGET_DIR", () => {
  const root = join(tmpdir(), "urollup-repo");
  assert.equal(gateProofsTargetDir(root, {}), join(root, "target", "gate-proofs"));
  assert.equal(gateProofsTargetDir(root, { CARGO_TARGET_DIR: "" }), join(root, "target", "gate-proofs"));
  assert.equal(
    gateProofsTargetDir(root, { CARGO_TARGET_DIR: "custom-target" }),
    join(root, "custom-target", "gate-proofs"),
  );
  const absolute = join(tmpdir(), "shared-cargo-target");
  assert.equal(
    gateProofsTargetDir(root, { CARGO_TARGET_DIR: absolute }),
    join(absolute, "gate-proofs"),
  );
});
