//! Self-contained HTML renderer: no external CSS/JS/fonts, inline `<style>`, escaped content.

use crate::diffing::{DiffLine, Op, Span, KIND_ADDED, KIND_EQUAL, KIND_REMOVED};
use crate::html_css::CSS;
use crate::pyfmt::{comma, fmt_g, pct, signed};
use crate::pytext::html_escape;
use crate::report::{DiffReport, TOOL_NAME};
use crate::tokens::{TOKEN_DISCLAIMER, TOKEN_METHOD};
use crate::VERSION;

fn esc(text: &str) -> String {
    html_escape(text)
}

fn render_spans(spans: &[Span]) -> String {
    let mut parts = String::new();
    for span in spans {
        match span.op {
            Op::Delete => {
                parts.push_str("<del>");
                parts.push_str(&esc(&span.text));
                parts.push_str("</del>");
            }
            Op::Insert => {
                parts.push_str("<ins>");
                parts.push_str(&esc(&span.text));
                parts.push_str("</ins>");
            }
            _ => parts.push_str(&esc(&span.text)),
        }
    }
    parts
}

fn side(name: &str, number: Option<usize>, inner: &str) -> String {
    let label = if name == "old" { "old" } else { "new" };
    let num = match number {
        Some(n) => n.to_string(),
        None => "None".to_string(),
    };
    format!(
        "<div class=\"side {}\"><span class=\"ln\" data-side=\"{}\">{}</span><span class=\"code\">{}</span></div>",
        name, label, num, inner
    )
}

fn render_row(line: &DiffLine) -> String {
    let (old_side, new_side) = if line.kind == KIND_EQUAL {
        (
            side(
                "old",
                line.old_no,
                &esc(line.old_text.as_deref().unwrap_or("")),
            ),
            side(
                "new",
                line.new_no,
                &esc(line.new_text.as_deref().unwrap_or("")),
            ),
        )
    } else if line.kind == KIND_REMOVED {
        (
            side(
                "old",
                line.old_no,
                &esc(line.old_text.as_deref().unwrap_or("")),
            ),
            "<div class=\"side new empty\"></div>".to_string(),
        )
    } else if line.kind == KIND_ADDED {
        (
            "<div class=\"side old empty\"></div>".to_string(),
            side(
                "new",
                line.new_no,
                &esc(line.new_text.as_deref().unwrap_or("")),
            ),
        )
    } else {
        let old_inner = render_spans(&line.old_spans());
        let new_inner = render_spans(&line.new_spans());
        (
            side("old", line.old_no, &old_inner),
            side("new", line.new_no, &new_inner),
        )
    };
    format!(
        "<div class=\"row {}\">{}{}</div>",
        line.kind, old_side, new_side
    )
}

fn delta_class(value: i64) -> &'static str {
    if value > 0 {
        "warn"
    } else if value < 0 {
        "good"
    } else {
        ""
    }
}

fn card(label: &str, value_html: &str, sub_html: &str, value_class: &str) -> String {
    let cls = if value_class.is_empty() {
        String::new()
    } else {
        format!(" class=\"{}\"", value_class)
    };
    format!(
        "<div class=\"card\"><div class=\"label\">{}</div><div class=\"value\"{}>{}</div><div class=\"sub\">{}</div></div>",
        esc(label),
        cls,
        value_html,
        sub_html
    )
}

fn section_rows(report: &DiffReport) -> String {
    let mut rows: Vec<String> = Vec::new();
    for section in &report.sections {
        let depth = section.level.saturating_sub(1);
        let pad = format!("padding-left: {:.1}rem;", 0.4 + depth as f64 * 1.1);
        let delta_cls = format!("num {}", delta_class(section.token_delta))
            .trim()
            .to_string();
        rows.push(format!(
            "<tr><td><span class=\"pill pill-{}\">{}</span></td><td class=\"num\">{}</td><td style=\"{}\">{}</td><td class=\"num\">{}</td><td class=\"num\">{}</td><td class=\"{}\">{}</td><td class=\"num\">{}</td><td class=\"num\">{}</td><td class=\"num\">{}</td></tr>",
            section.status,
            esc(section.status),
            section.level,
            pad,
            esc(&section.heading),
            comma(section.old_tokens),
            comma(section.new_tokens),
            delta_cls,
            signed(section.token_delta),
            section.lines_added,
            section.lines_removed,
            section.lines_modified
        ));
    }
    if rows.is_empty() {
        return "<tr><td colspan=\"9\">No sections.</td></tr>".to_string();
    }
    rows.join("\n")
}

pub fn render_html(report: &DiffReport) -> String {
    let old = &report.old;
    let new = &report.new;
    let (sec_added, sec_removed, sec_modified, sec_unchanged) = report.section_counts();
    let d_class = delta_class(report.tokens_delta);

    let mut cards: Vec<String> = Vec::new();
    cards.push(card(
        "Lines",
        &format!(
            "<span class=\"good\">+{}</span> / <span class=\"warn\">~{}</span> / <span class=\"good\">-{}</span>",
            report.added, report.modified, report.removed
        ),
        &format!("{} unchanged", report.unchanged),
        "",
    ));
    cards.push(card(
        "Tokens*",
        &format!("{} → {}", comma(old.tokens), comma(new.tokens)),
        &format!(
            "{} ({}) · {}",
            signed(report.tokens_delta),
            pct(report.growth_pct),
            TOKEN_METHOD
        ),
        d_class,
    ));
    cards.push(card(
        "Sections",
        &format!("{} changed", sec_added + sec_removed + sec_modified),
        &format!(
            "{} added · {} removed · {} modified · {} unchanged",
            sec_added, sec_removed, sec_modified, sec_unchanged
        ),
        "",
    ));
    match report.fail_on_growth_pct {
        Some(limit_value) => {
            let limit = format!("{}%", fmt_g(limit_value));
            if report.growth_exceeded {
                cards.push(card(
                    "Token growth gate",
                    "EXCEEDED",
                    &format!(
                        "growth {} &gt; limit {}",
                        pct(report.growth_pct),
                        esc(&limit)
                    ),
                    "warn",
                ));
            } else {
                cards.push(card(
                    "Token growth gate",
                    "OK",
                    &format!(
                        "growth {} within limit {}",
                        pct(report.growth_pct),
                        esc(&limit)
                    ),
                    "good",
                ));
            }
        }
        None => cards.push(card(
            "Token growth gate",
            "not set",
            "use --fail-on-growth-pct N",
            "",
        )),
    }

    let rows_html = report
        .lines
        .iter()
        .map(render_row)
        .collect::<Vec<String>>()
        .join("\n");
    let title = format!("Prompt diff: {} → {}", old.path, new.path);

    let lines: Vec<String> = vec![
        "<!doctype html>".to_string(),
        "<html lang=\"en\">".to_string(),
        "<head>".to_string(),
        "<meta charset=\"utf-8\">".to_string(),
        "<meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">".to_string(),
        format!(
            "<meta name=\"generator\" content=\"{} {}\">",
            TOOL_NAME, VERSION
        ),
        format!("<title>{}</title>", esc(&title)),
        "<style>".to_string(),
        CSS.to_string(),
        "</style>".to_string(),
        "</head>".to_string(),
        "<body>".to_string(),
        "<main>".to_string(),
        "<header>".to_string(),
        "<h1>Prompt diff</h1>".to_string(),
        format!(
            "<p class=\"paths\"><code>{}</code> → <code>{}</code> · old {} lines / {} tokens* · new {} lines / {} tokens*</p>",
            esc(&old.path),
            esc(&new.path),
            comma(old.lines as i64),
            comma(old.tokens),
            comma(new.lines as i64),
            comma(new.tokens)
        ),
        "</header>".to_string(),
        "<section class=\"cards\" aria-label=\"Summary\">".to_string(),
        cards.join("\n"),
        "</section>".to_string(),
        "<h2>Section summary</h2>".to_string(),
        "<div class=\"table-wrap\">".to_string(),
        "<table>".to_string(),
        "<thead><tr><th>Status</th><th class=\"num\">Level</th><th>Heading</th><th class=\"num\">Old tokens</th><th class=\"num\">New tokens</th><th class=\"num\">Δ tokens</th><th class=\"num\">+</th><th class=\"num\">-</th><th class=\"num\">~</th></tr></thead>".to_string(),
        format!("<tbody>\n{}\n</tbody>", section_rows(report)),
        "</table>".to_string(),
        "</div>".to_string(),
        "<h2>Line-by-line diff</h2>".to_string(),
        "<div class=\"legend\"><span><ins>added</ins> / <del>removed</del> inline</span><span>green row = added · red row = removed · <code>~</code> = modified line</span><span>left = old · right = new</span></div>".to_string(),
        "<div class=\"diff\" role=\"table\" aria-label=\"Line diff\">".to_string(),
        rows_html,
        "</div>".to_string(),
        format!(
            "<footer>{} Method: {}.</footer>",
            esc(TOKEN_DISCLAIMER),
            esc(TOKEN_METHOD)
        ),
        "</main>".to_string(),
        "</body>".to_string(),
        "</html>".to_string(),
        String::new(),
    ];
    lines.join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::report::build_report;

    const OLD: &str = "# Sys\nbe brief\nkeep\n\n## Tools\nuse `a` and `b`\n";
    const NEW: &str =
        "# Sys\nbe thorough\nkeep\n\n## Tools\nuse `a` and `b` and `c`\n\n## Out\n- answer first\n";

    #[test]
    fn html_is_self_contained_and_escapes_everything() {
        let evil = "# <script>alert(1)</script>\n\"><img src=x onerror=alert(1)> & \"quotes'\"\n";
        let benign = "# ok\nplain & <b>bold</b>\n";
        let html = render_html(&build_report(
            "<b>old.md</b>",
            evil,
            "x\" onmouseover=\"y.md",
            benign,
            None,
        ));
        assert!(html.starts_with("<!doctype html>"));
        assert!(!html.contains("<script"));
        assert!(html.contains("&lt;script&gt;alert(1)&lt;/script&gt;"));
        assert!(html.contains("&lt;img src=x onerror=alert(1)&gt;"));
        assert!(html.contains("&lt;b&gt;old.md&lt;/b&gt;"));
        assert!(!html.contains("onmouseover=\"y"));
        assert!(html.contains("not set"));
    }

    #[test]
    fn html_rows_and_inline_highlights() {
        let html = render_html(&build_report("old.md", OLD, "new.md", NEW, None));
        assert!(html.contains("<div class=\"row equal\">"));
        assert!(html.contains("<div class=\"row modified\">"));
        assert!(html.contains("<div class=\"row added\">"));
        assert!(html.contains("<del>brief</del>"));
        assert!(html.contains("<ins>thorough</ins>"));
        assert!(html.contains("<span class=\"pill pill-modified\">modified</span>"));
        assert!(html.contains("class=\"side old empty\""));
        assert!(!html.contains("EXCEEDED"));
    }
}
