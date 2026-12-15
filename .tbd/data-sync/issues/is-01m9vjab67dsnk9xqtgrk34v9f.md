---
type: is
id: is-01m9vjab67dsnk9xqtgrk34v9f
title: "PR #62 A6: Root-only cwd on earlier Claude line poisons SourceFacts.cwd"
kind: bug
status: closed
priority: 2
version: 3
delegate: antigravity-5301c355@macbookpro
labels: []
dependencies: []
parent_id: is-01m9vj8sc4fdz16sft263ahd2t
hold: null
hold_until: null
review: null
created_at: 2026-12-15T00:40:54.725Z
updated_at: 2026-12-15T01:28:16.743Z
started_at: 2026-12-15T00:43:19.396Z
closed_at: 2026-12-15T01:28:16.743Z
close_reason: "Fixed in commit 2e6971930edfff81589ff8610c27b91973962a0b on PR #62; CI run 49435105072 passed (16/16 checks); disposition reply posted at https://github.com/jlevy/urollup/pull/62#issuecomment-7719951385."
resolution: null
duplicate_of: null
---
Severity: Low. PR #62 Review A (https://github.com/jlevy/urollup/pull/62#pullrequestreview-6342171544). Location: crates/urollup-core/src/adapters/claude_project.rs:1151-1176. Populate facts.cwd and facts.project together only when project_name(cwd) is Some.
