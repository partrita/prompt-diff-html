//! Small formatting helpers shared by the text, Markdown and HTML renderers.

use crate::diffing::{DiffLine, Op, Span};
use crate::pyfmt::signed;
use crate::pytext::py_rstrip;

/// Format a `--fail-on-growth-pct` limit without trailing zeros (`10`, `12.5`).
pub fn limit_pct(value: f64) -> String {
    format!("{}%", crate::pyfmt::fmt_g(value))
}

/// Render combined inline spans with `[-deleted-]` and `{+inserted+}` markers.
pub fn inline_markers(inline: &[Span]) -> String {
    let mut parts = String::new();
    for span in inline {
        match span.op {
            Op::Delete => {
                parts.push_str("[-");
                parts.push_str(&span.text);
                parts.push_str("-]");
            }
            Op::Insert => {
                parts.push_str("{+");
                parts.push_str(&span.text);
                parts.push_str("+}");
            }
            Op::Equal => parts.push_str(&span.text),
        }
    }
    parts
}

/// `(old_no, new_no)` right-aligned to width 5 (`    -` when absent).
pub fn line_numbers(line: &DiffLine) -> (String, String) {
    let old_no = match line.old_no {
        Some(n) => format!("{:>5}", n),
        None => "    -".to_string(),
    };
    let new_no = match line.new_no {
        Some(n) => format!("{:>5}", n),
        None => "    -".to_string(),
    };
    (old_no, new_no)
}

/// One plain-text diff row: `old_no new_no | marker text`.
pub fn text_diff_row(line: &DiffLine) -> String {
    let (old_no, new_no) = line_numbers(line);
    let (marker, text): (&str, String) = if line.kind == "equal" {
        (" ", line.old_text.clone().unwrap_or_default())
    } else if line.kind == "removed" {
        ("-", line.old_text.clone().unwrap_or_default())
    } else if line.kind == "added" {
        ("+", line.new_text.clone().unwrap_or_default())
    } else {
        ("~", inline_markers(&line.inline))
    };
    let row = format!("{} {} | {} {}", old_no, new_no, marker, text);
    if text.is_empty() {
        return py_rstrip(&row).to_string();
    }
    row
}

/// Re-export so renderers can import a single helper module like v0.1.0.
pub fn signed_value(value: i64) -> String {
    signed(value)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::diffing::inline_diff;

    #[test]
    fn inline_markers_render() {
        let spans = inline_diff("be brief now", "be thorough now");
        assert_eq!(inline_markers(&spans), "be [-brief-]{+thorough+} now");
        assert_eq!(inline_markers(&[]), "");
    }

    #[test]
    fn limit_formatting() {
        assert_eq!(limit_pct(10.0), "10%");
        assert_eq!(limit_pct(12.5), "12.5%");
    }

    #[test]
    fn rows_are_right_trimmed_when_empty() {
        let line = DiffLine {
            kind: "equal",
            old_no: Some(1),
            new_no: Some(1),
            old_text: Some(String::new()),
            new_text: Some(String::new()),
            inline: Vec::new(),
        };
        assert_eq!(text_diff_row(&line), "    1     1 |");
    }
}
