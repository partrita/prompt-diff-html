"""Self-contained HTML renderer: no external CSS/JS/fonts, inline <style>, escaped content."""

from __future__ import annotations

import html

from . import __version__
from .diffing import KIND_ADDED, KIND_EQUAL, KIND_REMOVED, OP_DELETE, OP_INSERT, DiffLine, Span
from .render_common import pct, signed
from .report import TOOL_NAME, DiffReport
from .tokens import TOKEN_DISCLAIMER, TOKEN_METHOD

_CSS = """
:root {
  color-scheme: light dark;
  --bg: #ffffff;
  --fg: #1f2328;
  --muted: #57606a;
  --border: #d0d7de;
  --panel: #f6f8fa;
  --add-bg: #dafbe1;
  --add-fg: #116329;
  --del-bg: #ffebe9;
  --del-fg: #82071e;
  --mod-bg: #fff8c5;
  --mod-fg: #6a4c00;
  --ln-bg: #f6f8fa;
  --ln-fg: #8c959f;
  --accent: #0969da;
  --mono: ui-monospace, SFMono-Regular, "SF Mono", Menlo, Consolas, "Liberation Mono", monospace;
  --sans: -apple-system, BlinkMacSystemFont, "Segoe UI", Roboto, "Noto Sans KR", "Apple SD Gothic Neo", sans-serif;
}
@media (prefers-color-scheme: dark) {
  :root {
    --bg: #0d1117;
    --fg: #e6edf3;
    --muted: #8b949e;
    --border: #30363d;
    --panel: #161b22;
    --add-bg: #12261e;
    --add-fg: #7ee787;
    --del-bg: #3c1618;
    --del-fg: #ffa198;
    --mod-bg: #2d2300;
    --mod-fg: #e3b341;
    --ln-bg: #161b22;
    --ln-fg: #6e7681;
    --accent: #58a6ff;
  }
}
* { box-sizing: border-box; }
body { margin: 0; padding: 24px 16px 48px; background: var(--bg); color: var(--fg); font-family: var(--sans); line-height: 1.5; }
main { max-width: 1400px; margin: 0 auto; }
h1 { font-size: 1.35rem; margin: 0 0 6px; word-break: break-word; }
h2 { font-size: 1.05rem; margin: 28px 0 10px; }
code { font-family: var(--mono); font-size: 0.86em; }
.paths { color: var(--muted); font-size: 0.82rem; margin: 0; word-break: break-word; }
.cards { display: grid; grid-template-columns: repeat(auto-fit, minmax(165px, 1fr)); gap: 10px; margin: 18px 0 4px; }
.card { background: var(--panel); border: 1px solid var(--border); border-radius: 8px; padding: 10px 12px; min-width: 0; }
.card .label { font-size: 0.7rem; text-transform: uppercase; letter-spacing: 0.05em; color: var(--muted); }
.card .value { font-size: 1.15rem; font-weight: 650; font-variant-numeric: tabular-nums; margin-top: 2px; word-break: break-word; }
.card .sub { font-size: 0.76rem; color: var(--muted); margin-top: 2px; }
.good { color: var(--add-fg); }
.warn { color: var(--mod-fg); }
.table-wrap { overflow-x: auto; border: 1px solid var(--border); border-radius: 8px; }
table { border-collapse: collapse; width: 100%; font-size: 0.86rem; }
th, td { text-align: left; padding: 6px 10px; border-bottom: 1px solid var(--border); vertical-align: top; }
tr:last-child td { border-bottom: 0; }
th { color: var(--muted); font-weight: 600; font-size: 0.72rem; text-transform: uppercase; letter-spacing: 0.04em; white-space: nowrap; }
td.num, th.num { text-align: right; font-variant-numeric: tabular-nums; white-space: nowrap; }
.pill { display: inline-block; padding: 1px 8px; border-radius: 999px; font-size: 0.72rem; font-weight: 600; }
.pill-added { background: var(--add-bg); color: var(--add-fg); }
.pill-removed { background: var(--del-bg); color: var(--del-fg); }
.pill-modified { background: var(--mod-bg); color: var(--mod-fg); }
.pill-unchanged { background: var(--panel); color: var(--muted); border: 1px solid var(--border); }
.legend { display: flex; flex-wrap: wrap; gap: 14px; font-size: 0.78rem; color: var(--muted); margin: 8px 0; }
.legend ins, .legend del { padding: 0 5px; border-radius: 3px; }
.legend ins { background: var(--add-bg); color: var(--add-fg); text-decoration: none; }
.legend del { background: var(--del-bg); color: var(--del-fg); text-decoration: line-through; }
.diff { border: 1px solid var(--border); border-radius: 8px; overflow: hidden; font-family: var(--mono); font-size: 0.8rem; line-height: 1.55; }
.row { display: grid; grid-template-columns: minmax(0, 1fr) minmax(0, 1fr); border-top: 1px solid var(--border); }
.row:first-child { border-top: 0; }
.side { display: flex; min-width: 0; align-items: stretch; }
.side.old { border-right: 1px solid var(--border); }
.ln { flex: 0 0 3.2rem; padding: 1px 8px; text-align: right; color: var(--ln-fg); background: var(--ln-bg); user-select: none; font-variant-numeric: tabular-nums; }
.code { flex: 1 1 auto; min-width: 0; padding: 1px 10px; white-space: pre-wrap; word-break: break-word; tab-size: 4; min-height: 1.55em; }
.side.empty { background: var(--panel); }
.row.added .side.new .code, .row.added .side.new .ln { background: var(--add-bg); }
.row.removed .side.old .code, .row.removed .side.old .ln { background: var(--del-bg); }
.row.equal .code { color: var(--muted); }
.code del { background: var(--del-bg); color: var(--del-fg); text-decoration: line-through; text-decoration-thickness: 1px; border-radius: 2px; }
.code ins { background: var(--add-bg); color: var(--add-fg); text-decoration: none; border-radius: 2px; }
footer { margin-top: 28px; font-size: 0.76rem; color: var(--muted); border-top: 1px solid var(--border); padding-top: 12px; }
@media (max-width: 860px) {
  body { padding: 16px 10px 36px; }
  .row { grid-template-columns: minmax(0, 1fr); }
  .side.old { border-right: 0; border-bottom: 1px dashed var(--border); }
  .side.empty { display: none; }
  .ln::before { content: attr(data-side) " "; opacity: 0.75; }
}
""".strip()


def _esc(text: str) -> str:
    return html.escape(text, quote=True)


def _render_spans(spans: tuple[Span, ...]) -> str:
    parts: list[str] = []
    for span in spans:
        if span.op == OP_DELETE:
            parts.append(f"<del>{_esc(span.text)}</del>")
        elif span.op == OP_INSERT:
            parts.append(f"<ins>{_esc(span.text)}</ins>")
        else:
            parts.append(_esc(span.text))
    return "".join(parts)


def _side(name: str, number: int | None, inner: str) -> str:
    label = "old" if name == "old" else "new"
    return (
        f'<div class="side {name}"><span class="ln" data-side="{label}">{number}</span>'
        f'<span class="code">{inner}</span></div>'
    )


def _render_row(line: DiffLine) -> str:
    if line.kind == KIND_EQUAL:
        old_side = _side("old", line.old_no, _esc(line.old_text or ""))
        new_side = _side("new", line.new_no, _esc(line.new_text or ""))
    elif line.kind == KIND_REMOVED:
        old_side = _side("old", line.old_no, _esc(line.old_text or ""))
        new_side = '<div class="side new empty"></div>'
    elif line.kind == KIND_ADDED:
        old_side = '<div class="side old empty"></div>'
        new_side = _side("new", line.new_no, _esc(line.new_text or ""))
    else:
        old_side = _side("old", line.old_no, _render_spans(line.old_spans()))
        new_side = _side("new", line.new_no, _render_spans(line.new_spans()))
    return f'<div class="row {line.kind}">{old_side}{new_side}</div>'


def _delta_class(value: int) -> str:
    if value > 0:
        return "warn"
    if value < 0:
        return "good"
    return ""


def _card(label: str, value: str, sub: str, value_class: str = "") -> str:
    cls = f' class="{value_class}"' if value_class else ""
    return (
        f'<div class="card"><div class="label">{_esc(label)}</div>'
        f'<div class="value"{cls}>{value}</div><div class="sub">{sub}</div></div>'
    )


def _section_rows(report: DiffReport) -> str:
    rows: list[str] = []
    for section in report.sections:
        depth = max(section.level - 1, 0)
        pad = f"padding-left: {0.4 + depth * 1.1:.1f}rem;"
        delta_cls = f"num {_delta_class(section.token_delta)}".strip()
        rows.append(
            "<tr>"
            f'<td><span class="pill pill-{section.status}">{_esc(section.status)}</span></td>'
            f'<td class="num">{section.level}</td>'
            f'<td style="{pad}">{_esc(section.heading)}</td>'
            f'<td class="num">{section.old_tokens:,}</td>'
            f'<td class="num">{section.new_tokens:,}</td>'
            f'<td class="{delta_cls}">{signed(section.token_delta)}</td>'
            f'<td class="num">{section.lines_added}</td>'
            f'<td class="num">{section.lines_removed}</td>'
            f'<td class="num">{section.lines_modified}</td>'
            "</tr>"
        )
    if not rows:
        return '<tr><td colspan="9">No sections.</td></tr>'
    return "\n".join(rows)


def render_html(report: DiffReport) -> str:
    old, new = report.old, report.new
    section_counts = report.section_counts()
    delta_class = _delta_class(report.tokens_delta)

    cards = [
        _card(
            "Lines",
            f"<span class=\"good\">+{report.added}</span> / <span class=\"warn\">~{report.modified}</span> / "
            f"<span class=\"good\">-{report.removed}</span>",
            f"{report.unchanged} unchanged",
        ),
        _card(
            "Tokens*",
            f"{old.tokens:,} → {new.tokens:,}",
            f"{signed(report.tokens_delta)} ({pct(report.growth_pct)}) · {TOKEN_METHOD}",
            delta_class,
        ),
        _card(
            "Sections",
            f"{section_counts['added'] + section_counts['removed'] + section_counts['modified']} changed",
            f"{section_counts['added']} added · {section_counts['removed']} removed · "
            f"{section_counts['modified']} modified · {section_counts['unchanged']} unchanged",
        ),
    ]
    if report.fail_on_growth_pct is not None:
        limit = f"{report.fail_on_growth_pct:g}%"
        if report.growth_exceeded:
            cards.append(
                _card(
                    "Token growth gate",
                    "EXCEEDED",
                    f"growth {pct(report.growth_pct)} &gt; limit {_esc(limit)}",
                    "warn",
                )
            )
        else:
            cards.append(
                _card(
                    "Token growth gate",
                    "OK",
                    f"growth {pct(report.growth_pct)} within limit {_esc(limit)}",
                    "good",
                )
            )
    else:
        cards.append(_card("Token growth gate", "not set", "use --fail-on-growth-pct N"))

    rows_html = "\n".join(_render_row(line) for line in report.lines)
    title = f"Prompt diff: {old.path} → {new.path}"

    return "\n".join(
        [
            "<!doctype html>",
            '<html lang="en">',
            "<head>",
            '<meta charset="utf-8">',
            '<meta name="viewport" content="width=device-width, initial-scale=1">',
            f'<meta name="generator" content="{TOOL_NAME} {__version__}">',
            f"<title>{_esc(title)}</title>",
            "<style>",
            _CSS,
            "</style>",
            "</head>",
            "<body>",
            "<main>",
            "<header>",
            "<h1>Prompt diff</h1>",
            f'<p class="paths"><code>{_esc(old.path)}</code> → <code>{_esc(new.path)}</code> · '
            f"old {old.lines:,} lines / {old.tokens:,} tokens* · new {new.lines:,} lines / {new.tokens:,} tokens*</p>",
            "</header>",
            '<section class="cards" aria-label="Summary">',
            "\n".join(cards),
            "</section>",
            "<h2>Section summary</h2>",
            '<div class="table-wrap">',
            "<table>",
            "<thead><tr>"
            '<th>Status</th><th class="num">Level</th><th>Heading</th>'
            '<th class="num">Old tokens</th><th class="num">New tokens</th><th class="num">Δ tokens</th>'
            '<th class="num">+</th><th class="num">-</th><th class="num">~</th>'
            "</tr></thead>",
            f"<tbody>\n{_section_rows(report)}\n</tbody>",
            "</table>",
            "</div>",
            "<h2>Line-by-line diff</h2>",
            '<div class="legend">'
            '<span><ins>added</ins> / <del>removed</del> inline</span>'
            "<span>green row = added · red row = removed · <code>~</code> = modified line</span>"
            "<span>left = old · right = new</span>"
            "</div>",
            '<div class="diff" role="table" aria-label="Line diff">',
            rows_html,
            "</div>",
            f"<footer>{_esc(TOKEN_DISCLAIMER)} Method: {_esc(TOKEN_METHOD)}.</footer>",
            "</main>",
            "</body>",
            "</html>",
            "",
        ]
    )


__all__ = ["render_html"]
