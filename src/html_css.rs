//! Self-contained inline stylesheet for the HTML report (verbatim from v0.1.0).

pub const CSS: &str = r#":root {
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
}"#;
