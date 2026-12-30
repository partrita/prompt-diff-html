//! Plain-text renderer.

use crate::pyfmt::{comma, pct, signed};
use crate::render_common::text_diff_row;
use crate::report::{DiffReport, DocInfo, TOOL_NAME};
use crate::tokens::{TOKEN_DISCLAIMER, TOKEN_METHOD};
use crate::VERSION;

fn stats_suffix(info: &DocInfo) -> String {
    format!(
        "{} lines · {} chars · {} words · {} tokens*",
        info.lines,
        comma(info.chars as i64),
        comma(info.words as i64),
        comma(info.tokens)
    )
}

fn section_table(report: &DiffReport) -> Vec<String> {
    let mut rows: Vec<(String, String, String, String, String, String)> = Vec::new();
    for section in &report.sections {
        let depth = section.level.saturating_sub(1);
        let indent = if section.level > 0 {
            "  ".repeat(depth)
        } else {
            String::new()
        };
        let heading = format!("{}{}", indent, section.heading);
        rows.push((
            section.status.to_string(),
            section.level.to_string(),
            comma(section.old_tokens),
            comma(section.new_tokens),
            signed(section.token_delta),
            heading,
        ));
    }
    let headers = ("status", "lvl", "old", "new", "delta", "heading");
    let col = |i: usize| -> usize {
        rows.iter()
            .map(|r| match i {
                0 => r.0.chars().count(),
                2 => r.2.chars().count(),
                3 => r.3.chars().count(),
                _ => r.4.chars().count(),
            })
            .max()
            .unwrap_or(0)
    };
    let widths = [
        headers.0.chars().count().max(col(0)),
        3,
        headers.2.chars().count().max(col(2)),
        headers.3.chars().count().max(col(3)),
        headers.4.chars().count().max(col(4)),
    ];
    let mut out = vec![
        format!(
            "  {:<w0$}  {:>3}  {:>w2$}  {:>w3$}  {:>w4$}  {}",
            headers.0,
            headers.1,
            headers.2,
            headers.3,
            headers.4,
            headers.5,
            w0 = widths[0],
            w2 = widths[2],
            w3 = widths[3],
            w4 = widths[4]
        ),
        format!(
            "  {}  {}  {}  {}  {}  {}",
            "-".repeat(widths[0]),
            "-".repeat(3),
            "-".repeat(widths[2]),
            "-".repeat(widths[3]),
            "-".repeat(widths[4]),
            "-".repeat(7)
        ),
    ];
    for (status, level, old_tok, new_tok, delta, heading) in &rows {
        out.push(format!(
            "  {:<w0$}  {:>3}  {:>w2$}  {:>w3$}  {:>w4$}  {}",
            status,
            level,
            old_tok,
            new_tok,
            delta,
            heading,
            w0 = widths[0],
            w2 = widths[2],
            w3 = widths[3],
            w4 = widths[4]
        ));
    }
    if rows.is_empty() {
        out.push("  (no sections)".to_string());
    }
    out
}

pub fn render_text(report: &DiffReport) -> String {
    let old = &report.old;
    let new = &report.new;
    let (sec_added, sec_removed, sec_modified, sec_unchanged) = report.section_counts();
    let mut out: Vec<String> = Vec::new();
    out.push(format!("{} {} — diff report", TOOL_NAME, VERSION));
    out.push(format!("old : {}  ({})", old.path, stats_suffix(old)));
    out.push(format!("new : {}  ({})", new.path, stats_suffix(new)));
    out.push(String::new());
    out.push("Summary".to_string());
    out.push(format!(
        "  lines   : +{} added · -{} removed · ~{} modified · {} unchanged",
        report.added, report.removed, report.modified, report.unchanged
    ));
    out.push(format!(
        "  tokens* : {} -> {} ({}, {})",
        comma(old.tokens),
        comma(new.tokens),
        signed(report.tokens_delta),
        pct(report.growth_pct)
    ));
    if let Some(limit_value) = report.fail_on_growth_pct {
        let limit = format!("{}%", crate::pyfmt::fmt_g(limit_value));
        if report.growth_exceeded {
            out.push(format!(
                "  gate    : growth {} exceeds --fail-on-growth-pct {} -> EXCEEDED (exit 1)",
                pct(report.growth_pct),
                limit
            ));
        } else {
            out.push(format!(
                "  gate    : growth {} within --fail-on-growth-pct {} -> ok",
                pct(report.growth_pct),
                limit
            ));
        }
    }
    out.push(format!(
        "  sections: {} added · {} removed · {} modified · {} unchanged",
        sec_added, sec_removed, sec_modified, sec_unchanged
    ));
    out.push(String::new());
    out.push("Sections".to_string());
    out.extend(section_table(report));
    out.push(String::new());
    out.push(
        "Diff  (old/new line numbers | marker: ' ' unchanged, '-' removed, '+' added, '~' modified)"
            .to_string(),
    );
    out.extend(report.lines.iter().map(text_diff_row));
    out.push(String::new());
    out.push(format!("* {} Method: {}.", TOKEN_DISCLAIMER, TOKEN_METHOD));
    out.join("\n") + "\n"
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::report::build_report;

    const OLD: &str = "# Sys\nbe brief\nkeep\n\n## Tools\nuse `a` and `b`\n";
    const NEW: &str =
        "# Sys\nbe thorough\nkeep\n\n## Tools\nuse `a` and `b` and `c`\n\n## Out\n- answer first\n";

    #[test]
    fn render_text_contains_summary_sections_and_diff() {
        let report = build_report("old.md", OLD, "new.md", NEW, None);
        let out = render_text(&report);
        assert!(out.starts_with(&format!("prompt-diff-html {} — diff report\n", VERSION)));
        assert!(out.contains("old : old.md"));
        assert!(out.contains("new : new.md"));
        assert!(out.contains("~ be [-brief-]{+thorough+}"));
        assert!(out.contains("heuristic"));
        assert!(!out.contains("gate"));
        assert!(out.ends_with('\n'));
    }

    #[test]
    fn render_text_shows_growth_gate_when_set() {
        let exceeded = render_text(&build_report("old.md", OLD, "new.md", NEW, Some(1.0)));
        assert!(exceeded.contains("exceeds --fail-on-growth-pct 1% -> EXCEEDED (exit 1)"));
        let within = render_text(&build_report("old.md", OLD, "new.md", NEW, Some(1000.0)));
        assert!(within.contains("within --fail-on-growth-pct 1000% -> ok"));
    }
}
