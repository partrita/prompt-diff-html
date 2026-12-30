//! JSON renderer (`json.dumps(..., ensure_ascii=False, indent=2)`).

use crate::diffing::{DiffLine, KIND_MODIFIED};
use crate::json::{dump_pretty, JsonValue};
use crate::pyfmt::round_ndigits;
use crate::report::{DiffReport, DocInfo, SectionDiff, TOOL_NAME};
use crate::tokens::token_estimate_info;
use crate::VERSION;

fn doc_json(info: &DocInfo) -> JsonValue {
    JsonValue::obj(vec![
        ("path", JsonValue::str(&info.path)),
        ("lines", JsonValue::Int(info.lines as i64)),
        ("chars", JsonValue::Int(info.chars as i64)),
        ("words", JsonValue::Int(info.words as i64)),
        ("tokens", JsonValue::Int(info.tokens)),
    ])
}

fn section_json(section: &SectionDiff) -> JsonValue {
    JsonValue::obj(vec![
        ("heading", JsonValue::str(&section.heading)),
        ("level", JsonValue::Int(section.level as i64)),
        ("status", JsonValue::str(section.status)),
        ("old_tokens", JsonValue::Int(section.old_tokens)),
        ("new_tokens", JsonValue::Int(section.new_tokens)),
        ("token_delta", JsonValue::Int(section.token_delta)),
        ("lines_added", JsonValue::Int(section.lines_added as i64)),
        (
            "lines_removed",
            JsonValue::Int(section.lines_removed as i64),
        ),
        (
            "lines_modified",
            JsonValue::Int(section.lines_modified as i64),
        ),
        (
            "lines_unchanged",
            JsonValue::Int(section.lines_unchanged as i64),
        ),
    ])
}

fn spans_json(spans: &[crate::diffing::Span]) -> JsonValue {
    JsonValue::Array(
        spans
            .iter()
            .map(|s| {
                JsonValue::obj(vec![
                    ("op", JsonValue::str(s.op.as_str())),
                    ("text", JsonValue::str(&s.text)),
                ])
            })
            .collect(),
    )
}

fn opt_int(value: Option<usize>) -> JsonValue {
    match value {
        Some(n) => JsonValue::Int(n as i64),
        None => JsonValue::Null,
    }
}

fn opt_str(value: &Option<String>) -> JsonValue {
    match value {
        Some(s) => JsonValue::str(s),
        None => JsonValue::Null,
    }
}

fn line_json(line: &DiffLine) -> JsonValue {
    let mut entries = vec![
        ("kind", JsonValue::str(line.kind)),
        ("old_no", opt_int(line.old_no)),
        ("new_no", opt_int(line.new_no)),
        ("old_text", opt_str(&line.old_text)),
        ("new_text", opt_str(&line.new_text)),
    ];
    if line.kind == KIND_MODIFIED {
        entries.push(("old_spans", spans_json(&line.old_spans())));
        entries.push(("new_spans", spans_json(&line.new_spans())));
    }
    JsonValue::obj(entries)
}

pub fn report_to_json(report: &DiffReport) -> JsonValue {
    let (sec_added, sec_removed, sec_modified, sec_unchanged) = report.section_counts();
    JsonValue::obj(vec![
        ("tool", JsonValue::str(TOOL_NAME)),
        ("version", JsonValue::str(VERSION)),
        ("old", doc_json(&report.old)),
        ("new", doc_json(&report.new)),
        (
            "summary",
            JsonValue::obj(vec![
                ("lines_added", JsonValue::Int(report.added as i64)),
                ("lines_removed", JsonValue::Int(report.removed as i64)),
                ("lines_modified", JsonValue::Int(report.modified as i64)),
                ("lines_unchanged", JsonValue::Int(report.unchanged as i64)),
                ("tokens_old", JsonValue::Int(report.old.tokens)),
                ("tokens_new", JsonValue::Int(report.new.tokens)),
                ("tokens_delta", JsonValue::Int(report.tokens_delta)),
                (
                    "tokens_growth_pct",
                    JsonValue::Float(round_ndigits(report.growth_pct, 2)),
                ),
                (
                    "fail_on_growth_pct",
                    match report.fail_on_growth_pct {
                        Some(v) => JsonValue::Float(v),
                        None => JsonValue::Null,
                    },
                ),
                ("growth_exceeded", JsonValue::Bool(report.growth_exceeded)),
                ("sections_added", JsonValue::Int(sec_added as i64)),
                ("sections_removed", JsonValue::Int(sec_removed as i64)),
                ("sections_modified", JsonValue::Int(sec_modified as i64)),
                ("sections_unchanged", JsonValue::Int(sec_unchanged as i64)),
            ]),
        ),
        (
            "sections",
            JsonValue::Array(report.sections.iter().map(section_json).collect()),
        ),
        (
            "lines",
            JsonValue::Array(report.lines.iter().map(line_json).collect()),
        ),
        ("token_estimate", token_estimate_info()),
    ])
}

pub fn render_json(report: &DiffReport) -> String {
    dump_pretty(&report_to_json(report)) + "\n"
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::report::build_report;

    const OLD: &str = "# Sys\nbe brief\nkeep\n\n## Tools\nuse `a` and `b`\n";
    const NEW: &str =
        "# Sys\nbe thorough\nkeep\n\n## Tools\nuse `a` and `b` and `c`\n\n## Out\n- answer first\n";

    #[test]
    fn json_report_contains_expected_fields() {
        let report = build_report("old.md", OLD, "new.md", NEW, Some(5.0));
        let text = render_json(&report);
        assert!(text.starts_with("{\n  \"tool\": \"prompt-diff-html\",\n"));
        assert!(text.contains("\"fail_on_growth_pct\": 5.0,"));
        assert!(text.contains("\"growth_exceeded\": true,"));
        assert!(text.contains("\"old_spans\": ["));
        assert!(text.ends_with("\n"));
    }
}
