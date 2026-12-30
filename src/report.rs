//! Build the diff report model used by every renderer.

use crate::diffing::{
    count_kinds, diff_lines, DiffLine, KIND_ADDED, KIND_EQUAL, KIND_MODIFIED, KIND_REMOVED,
};
use crate::pytext::{py_split_ws, py_splitlines};
use crate::sections::{normalize_text, split_sections, Section};
use crate::tokens::estimate_tokens;

pub const TOOL_NAME: &str = "prompt-diff-html";

pub const STATUS_ADDED: &str = "added";
pub const STATUS_REMOVED: &str = "removed";
pub const STATUS_MODIFIED: &str = "modified";
pub const STATUS_UNCHANGED: &str = "unchanged";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DocInfo {
    pub path: String,
    pub lines: usize,
    pub chars: usize,
    pub words: usize,
    pub tokens: i64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SectionDiff {
    pub heading: String,
    pub level: usize,
    pub status: &'static str,
    pub old_tokens: i64,
    pub new_tokens: i64,
    pub token_delta: i64,
    pub lines_added: usize,
    pub lines_removed: usize,
    pub lines_modified: usize,
    pub lines_unchanged: usize,
}

#[derive(Debug, Clone)]
pub struct DiffReport {
    pub old: DocInfo,
    pub new: DocInfo,
    pub lines: Vec<DiffLine>,
    pub sections: Vec<SectionDiff>,
    pub added: usize,
    pub removed: usize,
    pub modified: usize,
    pub unchanged: usize,
    pub tokens_delta: i64,
    pub growth_pct: f64,
    pub fail_on_growth_pct: Option<f64>,
    pub growth_exceeded: bool,
}

impl DiffReport {
    pub fn section_counts(&self) -> (usize, usize, usize, usize) {
        let mut added = 0;
        let mut removed = 0;
        let mut modified = 0;
        let mut unchanged = 0;
        for s in &self.sections {
            match s.status {
                STATUS_ADDED => added += 1,
                STATUS_REMOVED => removed += 1,
                STATUS_MODIFIED => modified += 1,
                _ => unchanged += 1,
            }
        }
        (added, removed, modified, unchanged)
    }
}

pub fn doc_info(path: &str, text: &str) -> DocInfo {
    DocInfo {
        path: path.to_string(),
        lines: py_splitlines(text).len(),
        chars: text.chars().count(),
        words: py_split_ws(text).len(),
        tokens: estimate_tokens(text),
    }
}

fn section_diff_inner(
    old_body: &str,
    new_body: &str,
    status: &'static str,
    heading: &str,
    level: usize,
) -> SectionDiff {
    let old_lines = py_splitlines(old_body);
    let new_lines = py_splitlines(new_body);
    let (eq, added, removed, modified) = count_kinds(&diff_lines(&old_lines, &new_lines));
    let old_tokens = estimate_tokens(old_body);
    let new_tokens = estimate_tokens(new_body);
    SectionDiff {
        heading: heading.to_string(),
        level,
        status,
        old_tokens,
        new_tokens,
        token_delta: new_tokens - old_tokens,
        lines_added: added,
        lines_removed: removed,
        lines_modified: modified,
        lines_unchanged: eq,
    }
}

/// Compare heading-delimited sections by key: new order first (matched + added), then removed.
pub fn diff_sections(old_text: &str, new_text: &str) -> Vec<SectionDiff> {
    let old_sections = split_sections(old_text);
    let new_sections = split_sections(new_text);

    let mut out: Vec<SectionDiff> = Vec::new();
    for section in &new_sections {
        let previous: Option<&Section> = old_sections.iter().find(|s| s.key == section.key);
        match previous {
            None => out.push(section_diff_inner(
                "",
                &section.body,
                STATUS_ADDED,
                &section.title,
                section.level,
            )),
            Some(prev) => {
                let status = if prev.body == section.body {
                    STATUS_UNCHANGED
                } else {
                    STATUS_MODIFIED
                };
                out.push(section_diff_inner(
                    &prev.body,
                    &section.body,
                    status,
                    &section.title,
                    section.level,
                ));
            }
        }
    }
    for section in &old_sections {
        if !new_sections.iter().any(|s| s.key == section.key) {
            out.push(section_diff_inner(
                &section.body,
                "",
                STATUS_REMOVED,
                &section.title,
                section.level,
            ));
        }
    }
    out
}

/// Percentage token growth from `old_tokens` to `new_tokens`.
/// Zero old tokens counts as `0.0` for an empty new document and `100.0` otherwise.
pub fn token_growth_pct(old_tokens: i64, new_tokens: i64) -> f64 {
    if old_tokens == 0 {
        if new_tokens == 0 {
            0.0
        } else {
            100.0
        }
    } else {
        ((new_tokens - old_tokens) as f64 / old_tokens as f64) * 100.0
    }
}

pub fn build_report(
    old_path: &str,
    old_text: &str,
    new_path: &str,
    new_text: &str,
    fail_on_growth_pct: Option<f64>,
) -> DiffReport {
    let old_norm = normalize_text(old_text);
    let new_norm = normalize_text(new_text);
    let old_info = doc_info(old_path, &old_norm);
    let new_info = doc_info(new_path, &new_norm);
    let old_lines = py_splitlines(&old_norm);
    let new_lines = py_splitlines(&new_norm);
    let lines = diff_lines(&old_lines, &new_lines);
    let (eq, added, removed, modified) = count_kinds(&lines);
    let growth = token_growth_pct(old_info.tokens, new_info.tokens);
    let exceeded = matches!(fail_on_growth_pct, Some(limit) if growth > limit);
    DiffReport {
        added,
        removed,
        modified,
        unchanged: eq,
        tokens_delta: new_info.tokens - old_info.tokens,
        old: old_info,
        new: new_info,
        lines,
        sections: diff_sections(&old_norm, &new_norm),
        growth_pct: growth,
        fail_on_growth_pct,
        growth_exceeded: exceeded,
    }
}

// Re-exported constants are part of the public model (mirrors v0.1.0 `__all__`).
pub const _KINDS: [&str; 4] = [KIND_EQUAL, KIND_ADDED, KIND_REMOVED, KIND_MODIFIED];

#[cfg(test)]
mod tests {
    use super::*;

    const OLD: &str = "# Title\nintro\n\n## Role\n- stay brief\n\n## Tools\nuse lookup_order\n";
    const NEW: &str = "# Title\nintro\n\n## Role\n- stay thorough\n- be kind\n\n## Tools\nuse lookup_order\n\n## Output\n- lead with the answer\n";

    #[test]
    fn build_report_counts_and_tokens() {
        let report = build_report("old.md", OLD, "new.md", NEW, None);
        assert_eq!(report.old.path, "old.md");
        assert_eq!(report.old.lines, 8);
        assert_eq!(report.new.lines, 12);
        assert_eq!(report.added, 4);
        assert_eq!(report.modified, 1);
        assert_eq!(report.removed, 0);
        assert_eq!(report.unchanged, 7);
        assert_eq!(
            report.added + report.removed + report.modified + report.unchanged,
            report.lines.len()
        );
        assert_eq!(report.tokens_delta, report.new.tokens - report.old.tokens);
        assert!(report.tokens_delta > 0);
        assert!(!report.growth_exceeded);
    }

    #[test]
    fn crlf_and_lf_documents_have_identical_reports() {
        let lf = build_report("a", OLD, "b", NEW, None);
        let crlf = build_report(
            "a",
            &OLD.replace('\n', "\r\n"),
            "b",
            &NEW.replace('\n', "\r\n"),
            None,
        );
        let a = (
            lf.old,
            lf.new,
            lf.lines,
            lf.sections,
            lf.added,
            lf.tokens_delta,
        );
        let b = (
            crlf.old,
            crlf.new,
            crlf.lines,
            crlf.sections,
            crlf.added,
            crlf.tokens_delta,
        );
        assert_eq!(a, b);
    }

    #[test]
    fn sections_are_classified_and_ordered() {
        let sections = diff_sections(OLD, NEW);
        let statuses: Vec<&str> = sections.iter().map(|s| s.status).collect();
        assert_eq!(
            statuses,
            vec![
                STATUS_UNCHANGED,
                STATUS_MODIFIED,
                STATUS_UNCHANGED,
                STATUS_ADDED
            ]
        );
        let headings: Vec<&str> = sections.iter().map(|s| s.heading.as_str()).collect();
        assert_eq!(headings, vec!["Title", "Role", "Tools", "Output"]);
        assert_eq!(sections[1].lines_added, 1);
        assert_eq!(sections[1].lines_modified, 1);
        assert_eq!(sections[3].old_tokens, 0);
        assert_eq!(sections[3].lines_added, 2);
    }

    #[test]
    fn removed_section_is_reported_after_new_sections() {
        let sections = diff_sections(&(OLD.to_string() + "\n## Legacy\nold stuff\n"), NEW);
        let headings: Vec<&str> = sections.iter().map(|s| s.heading.as_str()).collect();
        assert_eq!(headings, vec!["Title", "Role", "Tools", "Output", "Legacy"]);
        let legacy = sections.last().unwrap();
        assert_eq!(legacy.status, STATUS_REMOVED);
        assert_eq!(legacy.new_tokens, 0);
        assert_eq!(legacy.token_delta, -legacy.old_tokens);
        assert_eq!(legacy.lines_removed, 2);
    }

    #[test]
    fn heading_rename_is_removed_plus_added() {
        let sections = diff_sections("## Old Name\nbody\n", "## New Name\nbody\n");
        let statuses: Vec<&str> = sections.iter().map(|s| s.status).collect();
        assert_eq!(statuses, vec![STATUS_ADDED, STATUS_REMOVED]);
    }

    #[test]
    fn growth_gate_is_strictly_greater_than_limit() {
        let base = build_report(
            "a",
            "hello world foo bar",
            "b",
            "hello world foo bar baz qux",
            None,
        );
        let growth = base.growth_pct;
        assert!(growth > 0.0);
        assert!(
            !build_report(
                "a",
                "hello world foo bar",
                "b",
                "hello world foo bar baz qux",
                Some(growth)
            )
            .growth_exceeded
        );
        assert!(
            build_report(
                "a",
                "hello world foo bar",
                "b",
                "hello world foo bar baz qux",
                Some(growth - 0.001)
            )
            .growth_exceeded
        );
    }

    #[test]
    fn negative_growth_never_exceeds_limit() {
        let report = build_report(
            "a",
            "one two three four five six",
            "b",
            "one two",
            Some(0.0),
        );
        assert!(report.tokens_delta < 0);
        assert!(report.growth_pct < 0.0);
        assert!(!report.growth_exceeded);
    }

    #[test]
    fn token_growth_pct_edge_cases() {
        assert_eq!(token_growth_pct(0, 0), 0.0);
        assert_eq!(token_growth_pct(0, 10), 100.0);
        assert_eq!(token_growth_pct(100, 150), 50.0);
        assert_eq!(token_growth_pct(100, 50), -50.0);
        assert_eq!(token_growth_pct(100, 100), 0.0);
    }

    #[test]
    fn empty_old_document() {
        let report = build_report("empty", "", "new", "# Hello\nworld\n", Some(50.0));
        assert_eq!(report.old.lines, 0);
        assert_eq!(report.old.tokens, 0);
        assert_eq!(report.growth_pct, 100.0);
        assert!(report.growth_exceeded);
        assert_eq!(report.added, 2);
        assert_eq!(report.sections.len(), 1);
        assert_eq!(report.sections[0].status, STATUS_ADDED);
    }
}
