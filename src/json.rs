//! Minimal JSON value tree and Python-compatible serializer
//! (`json.dumps(..., ensure_ascii=False, indent=2)`): insertion order kept,
//! floats in Python `repr` style, non-ASCII preserved.

use crate::pyfmt::py_float_repr;

#[derive(Debug, Clone, PartialEq)]
pub enum JsonValue {
    Null,
    Bool(bool),
    Int(i64),
    Float(f64),
    Str(String),
    Array(Vec<JsonValue>),
    Object(Vec<(String, JsonValue)>),
}

impl JsonValue {
    pub fn str(text: &str) -> JsonValue {
        JsonValue::Str(text.to_string())
    }

    /// Build an object from `(key, value)` pairs in insertion order.
    pub fn obj(entries: Vec<(&str, JsonValue)>) -> JsonValue {
        JsonValue::Object(
            entries
                .into_iter()
                .map(|(k, v)| (k.to_string(), v))
                .collect(),
        )
    }
}

/// Escape a string exactly like Python `json.dumps(..., ensure_ascii=False)`.
pub fn json_escape(text: &str) -> String {
    let mut out = String::with_capacity(text.len() + 2);
    for ch in text.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\u{08}' => out.push_str("\\b"),
            '\u{0c}' => out.push_str("\\f"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out
}

fn write_scalar(value: &JsonValue, out: &mut String) {
    match value {
        JsonValue::Null => out.push_str("null"),
        JsonValue::Bool(b) => out.push_str(if *b { "true" } else { "false" }),
        JsonValue::Int(v) => out.push_str(&v.to_string()),
        JsonValue::Float(v) => out.push_str(&py_float_repr(*v)),
        JsonValue::Str(s) => {
            out.push('"');
            out.push_str(&json_escape(s));
            out.push('"');
        }
        JsonValue::Array(_) | JsonValue::Object(_) => {}
    }
}

fn push_spaces(out: &mut String, n: usize) {
    for _ in 0..n {
        out.push(' ');
    }
}

fn dump_pretty_into(value: &JsonValue, indent: usize, out: &mut String) {
    match value {
        JsonValue::Array(items) => {
            if items.is_empty() {
                out.push_str("[]");
                return;
            }
            out.push_str("[\n");
            let inner = indent + 2;
            for (i, item) in items.iter().enumerate() {
                push_spaces(out, inner);
                dump_pretty_into(item, inner, out);
                if i + 1 < items.len() {
                    out.push(',');
                }
                out.push('\n');
            }
            push_spaces(out, indent);
            out.push(']');
        }
        JsonValue::Object(entries) => {
            if entries.is_empty() {
                out.push_str("{}");
                return;
            }
            out.push_str("{\n");
            let inner = indent + 2;
            for (i, (key, val)) in entries.iter().enumerate() {
                push_spaces(out, inner);
                out.push('"');
                out.push_str(&json_escape(key));
                out.push_str("\": ");
                dump_pretty_into(val, inner, out);
                if i + 1 < entries.len() {
                    out.push(',');
                }
                out.push('\n');
            }
            push_spaces(out, indent);
            out.push('}');
        }
        scalar => write_scalar(scalar, out),
    }
}

/// `json.dumps(value, ensure_ascii=False, indent=2)` (no trailing newline).
pub fn dump_pretty(value: &JsonValue) -> String {
    let mut out = String::new();
    dump_pretty_into(value, 0, &mut out);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pretty_matches_python_separators_and_empty_containers() {
        let v = JsonValue::obj(vec![
            ("a", JsonValue::Array(vec![])),
            ("b", JsonValue::Object(vec![])),
            (
                "c",
                JsonValue::Array(vec![JsonValue::Int(1), JsonValue::Float(0.0)]),
            ),
        ]);
        assert_eq!(
            dump_pretty(&v),
            "{\n  \"a\": [],\n  \"b\": {},\n  \"c\": [\n    1,\n    0.0\n  ]\n}"
        );
    }

    #[test]
    fn escapes_like_python() {
        assert_eq!(
            json_escape("a\"b\\c\n\t\u{0001}é"),
            "a\\\"b\\\\c\\n\\t\\u0001é"
        );
    }
}
