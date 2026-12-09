//! Dependency-free, strict YAML 1.1 and 1.2 serializer for structured report documents.
//!
//! Adapted from `fdu` (`crates/fdu-core/src/emit/emit_scalar.rs` and `emit_yaml.rs`) at
//! commit `bd7de58de`; see `PROVENANCE.md`. Keeping YAML emission in-tree avoids adding
//! unmaintained third-party YAML crates while guaranteeing exact schema parity with
//! `--format json` and strict quoting of YAML 1.1/1.2 ambiguous scalars (dates, numbers,
//! booleans, null literals, decimal money strings, and control characters).

use std::fmt::{self, Write as _};

use serde_json::Value;

/// Serialize a JSON value representation of a report document to strict YAML 1.1 and 1.2.
pub(crate) fn value_to_yaml(value: &Value) -> String {
    let mut sink = YamlSink::new();
    emit_value(value, &mut sink);
    sink.finish()
}

fn emit_value(value: &Value, sink: &mut YamlSink) {
    match value {
        Value::Null => sink.scalar(Scalar::Null),
        Value::Bool(flag) => sink.scalar(Scalar::Bool(*flag)),
        Value::Number(num) => sink.scalar(Scalar::Number(num)),
        Value::String(text) => sink.scalar(Scalar::Str(text)),
        Value::Array(items) => {
            sink.begin_seq();
            for item in items {
                emit_value(item, sink);
            }
            sink.end_seq();
        }
        Value::Object(entries) => {
            sink.begin_map();
            for (key, entry) in entries {
                sink.key(key);
                emit_value(entry, sink);
            }
            sink.end_map();
        }
    }
}

#[derive(Clone, Copy)]
enum Kind {
    Map,
    Seq,
}

struct Frame {
    kind: Kind,
    first: bool,
    pending_key: bool,
}

#[derive(Clone, Copy)]
enum Scalar<'a> {
    Str(&'a str),
    Number(&'a serde_json::Number),
    Bool(bool),
    Null,
}

struct YamlSink {
    out: String,
    stack: Vec<Frame>,
    started: bool,
}

impl YamlSink {
    fn new() -> Self {
        Self { out: String::new(), stack: Vec::new(), started: false }
    }

    fn push(&mut self, ch: char) {
        self.out.push(ch);
        self.started = true;
    }

    fn push_str(&mut self, text: &str) {
        self.out.push_str(text);
        self.started |= !text.is_empty();
    }

    fn indent(&mut self, depth: usize) {
        for _ in 0..depth {
            self.push_str("  ");
        }
    }

    fn newline_at(&mut self, depth: usize) {
        if self.started {
            self.push('\n');
        }
        self.indent(depth);
    }

    fn before_scalar(&mut self) {
        let Some(index) = self.stack.len().checked_sub(1) else { return };
        match self.stack[index].kind {
            Kind::Map => {
                debug_assert!(self.stack[index].pending_key, "a YAML map value must follow a key");
                self.push(' ');
                self.stack[index].pending_key = false;
            }
            Kind::Seq => {
                self.newline_at(index);
                self.push_str("- ");
                self.stack[index].first = false;
            }
        }
    }

    fn before_collection(&mut self) {
        let Some(index) = self.stack.len().checked_sub(1) else { return };
        match self.stack[index].kind {
            Kind::Map => {
                debug_assert!(self.stack[index].pending_key, "a YAML map value must follow a key");
                self.stack[index].pending_key = false;
            }
            Kind::Seq => {
                self.newline_at(index);
                self.push('-');
                self.stack[index].first = false;
            }
        }
    }

    fn begin_map(&mut self) {
        self.before_collection();
        self.stack.push(Frame { kind: Kind::Map, first: true, pending_key: false });
    }

    fn end_map(&mut self) {
        let Some(frame) = self.stack.pop() else {
            debug_assert!(false, "balanced YAML map events");
            return;
        };
        debug_assert!(matches!(frame.kind, Kind::Map));
        if frame.first {
            if self.stack.is_empty() {
                self.push_str("{}");
            } else {
                self.push_str(" {}");
            }
        }
    }

    fn begin_seq(&mut self) {
        self.before_collection();
        self.stack.push(Frame { kind: Kind::Seq, first: true, pending_key: false });
    }

    fn end_seq(&mut self) {
        let Some(frame) = self.stack.pop() else {
            debug_assert!(false, "balanced YAML sequence events");
            return;
        };
        debug_assert!(matches!(frame.kind, Kind::Seq));
        if frame.first {
            if self.stack.is_empty() {
                self.push_str("[]");
            } else {
                self.push_str(" []");
            }
        }
    }

    fn key(&mut self, key: &str) {
        let Some(index) = self.stack.len().checked_sub(1) else {
            debug_assert!(false, "key inside YAML map");
            return;
        };
        debug_assert!(matches!(self.stack[index].kind, Kind::Map));
        self.newline_at(index);
        write_yaml_scalar(&mut self.out, key);
        self.push(':');
        self.stack[index].first = false;
        self.stack[index].pending_key = true;
    }

    fn scalar(&mut self, scalar: Scalar<'_>) {
        self.before_scalar();
        match scalar {
            Scalar::Str(value) => {
                write_yaml_scalar(&mut self.out, value);
                self.started = true;
            }
            Scalar::Number(num) => {
                let _ = write!(self.out, "{num}");
                self.started = true;
            }
            Scalar::Bool(value) => self.push_str(if value { "true" } else { "false" }),
            Scalar::Null => self.push_str("null"),
        }
    }

    fn finish(mut self) -> String {
        debug_assert!(self.stack.is_empty(), "all YAML collections must close");
        self.push('\n');
        self.out
    }
}

/// Whether YAML 1.1 and 1.2 both resolve `value` as the same string.
pub(crate) fn is_plain_safe(value: &str) -> bool {
    let dot_safe = !value.starts_with('.')
        || value.starts_with("./")
        || value.starts_with("../")
        || value.as_bytes().get(1).is_some_and(u8::is_ascii_alphabetic);
    !value.is_empty()
        && value
            .chars()
            .all(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '.' | '_' | '/' | '-' | '+'))
        && !value.starts_with(|ch: char| ch.is_ascii_digit() || matches!(ch, '-' | '+'))
        && dot_safe
        && !is_yaml11_exponent_float(value)
        && !matches!(
            value.to_ascii_lowercase().as_str(),
            "true"
                | "false"
                | "null"
                | "yes"
                | "no"
                | "on"
                | "off"
                | "y"
                | "n"
                | "~"
                | ".inf"
                | ".nan"
        )
}

/// Whether YAML 1.1 reads `value` as an exponent float (`e3`, `E+3`, `.e3`).
fn is_yaml11_exponent_float(value: &str) -> bool {
    let Some(marker) = value.rfind(['e', 'E']) else {
        return false;
    };
    let exponent = &value[marker + 1..];
    let exponent = exponent.strip_prefix(['+', '-']).unwrap_or(exponent);
    if exponent.is_empty() || !exponent.bytes().all(|byte| byte.is_ascii_digit()) {
        return false;
    }
    let mantissa = &value[..marker];
    let mantissa = mantissa.strip_prefix(['+', '-']).unwrap_or(mantissa);
    let (whole, fraction) = mantissa.split_once('.').unwrap_or((mantissa, ""));
    let digits_or_underscores =
        |text: &str| text.bytes().all(|byte| byte.is_ascii_digit() || byte == b'_');
    (whole.is_empty() || whole.starts_with(|ch: char| ch.is_ascii_digit()))
        && digits_or_underscores(whole)
        && digits_or_underscores(fraction)
}

/// Append one double-quoted YAML/JSON string, escaping all YAML-forbidden control chars.
fn write_json_string(out: &mut impl fmt::Write, text: &str) {
    let _ = out.write_char('"');
    for ch in text.chars() {
        match ch {
            '"' => {
                let _ = out.write_str("\\\"");
            }
            '\\' => {
                let _ = out.write_str("\\\\");
            }
            '\u{8}' => {
                let _ = out.write_str("\\b");
            }
            '\u{c}' => {
                let _ = out.write_str("\\f");
            }
            '\n' => {
                let _ = out.write_str("\\n");
            }
            '\r' => {
                let _ = out.write_str("\\r");
            }
            '\t' => {
                let _ = out.write_str("\\t");
            }
            ch if (ch as u32) < 0x20
                || ('\u{7f}'..='\u{9f}').contains(&ch)
                || matches!(ch, '\u{2028}' | '\u{2029}' | '\u{feff}' | '\u{fffe}' | '\u{ffff}') =>
            {
                let _ = write!(out, "\\u{:04x}", ch as u32);
            }
            ch => {
                let _ = out.write_char(ch);
            }
        }
    }
    let _ = out.write_char('"');
}

/// Append one scalar that round-trips as a string in strict YAML 1.1 and 1.2.
fn write_yaml_scalar(out: &mut impl fmt::Write, text: &str) {
    if is_plain_safe(text) {
        let _ = out.write_str(text);
    } else {
        write_json_string(out, text);
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn strict_plain_policy_quotes_yaml_implicit_types_and_dates() {
        for value in [
            "",
            "0",
            "1234.56",
            "+1",
            "-1",
            "0x10",
            "1_000",
            "0b101",
            "0o17",
            ".inf",
            ".NaN",
            "true",
            "Y",
            "n",
            "yes",
            "OFF",
            "null",
            "~",
            "has space",
            "2026-05-01",
            "e3",
            "E+3",
            ".e3",
            "<synthetic>",
            "a: b",
        ] {
            assert!(!is_plain_safe(value), "{value:?} must be quoted");
        }
        for value in [
            "claude",
            "codex",
            "antigravity",
            "claude-opus-5-5",
            "gpt-6.2-sol",
            "UTC",
            "urollup-2026.12",
        ] {
            assert!(is_plain_safe(value), "{value:?} may stay plain");
        }
    }

    #[test]
    fn json_escapes_every_yaml_forbidden_character() {
        let mut out = String::new();
        write_json_string(&mut out, "a\u{0}\u{7f}\u{85}\u{2028}\u{2029}\u{feff}\u{fffe}\u{ffff}z");
        assert_eq!(out, "\"a\\u0000\\u007f\\u0085\\u2028\\u2029\\ufeff\\ufffe\\uffffz\"");

        let mut controls = String::new();
        write_json_string(&mut controls, "line1\nline2\r\t\"quote\"\\slash\u{8}\u{c}");
        assert_eq!(controls, "\"line1\\nline2\\r\\t\\\"quote\\\"\\\\slash\\b\\f\"");
    }

    #[test]
    fn serializes_nested_documents_with_empty_collections_and_quoted_money() {
        let doc = json!({
            "schema_version": 2,
            "query": {
                "command": "report",
                "timezone": "UTC",
                "agents": []
            },
            "pricing": {
                "reviewed": "2026-05-01",
                "known_amounts": {
                    "USD": "1234.56"
                },
                "unpriced_reasons": {}
            },
            "items": [
                {"model": "<synthetic>", "tokens": 0, "ok": true, "note": null}
            ]
        });
        let yaml = value_to_yaml(&doc);
        assert_eq!(
            yaml,
            concat!(
                "items:\n",
                "  -\n",
                "    model: \"<synthetic>\"\n",
                "    note: null\n",
                "    ok: true\n",
                "    tokens: 0\n",
                "pricing:\n",
                "  known_amounts:\n",
                "    USD: \"1234.56\"\n",
                "  reviewed: \"2026-05-01\"\n",
                "  unpriced_reasons: {}\n",
                "query:\n",
                "  agents: []\n",
                "  command: report\n",
                "  timezone: UTC\n",
                "schema_version: 2\n",
            )
        );
    }

    #[test]
    fn serializes_top_level_and_nested_empty_collections_and_non_plain_keys() {
        assert_eq!(value_to_yaml(&json!({})), "{}\n");
        assert_eq!(value_to_yaml(&json!([])), "[]\n");
        assert_eq!(value_to_yaml(&json!([{}])), "- {}\n");
        assert_eq!(value_to_yaml(&json!([[1, 2], []])), "-\n  - 1\n  - 2\n- []\n");
        let keys = json!({
            "true": "yes",
            "123": "line1\nline2",
            "a: b": "plain"
        });
        assert_eq!(
            value_to_yaml(&keys),
            "\"123\": \"line1\\nline2\"\n\"a: b\": plain\n\"true\": \"yes\"\n"
        );
    }
}
