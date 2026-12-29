# Changelog

All notable changes to this project are documented here. The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/) and this project adheres to [Semantic Versioning](https://semver.org/).

## [0.1.0] - 2026-12-30

### Added

- `prompt-diff-html diff OLD_FILE NEW_FILE [--format html|markdown|json|text] [--output FILE] [--fail-on-growth-pct N]`
  — side-by-side diff report for system prompts and Markdown documents with line-level change classification
  (`equal` / `added` / `removed` / `modified`), inline word/character highlights, heading-based section
  token deltas and heuristic token growth.
- `prompt-diff-html tokens FILE [FILE ...] [--format text|json] [--output FILE]` — token estimate (`heuristic-v1`)
  per file plus a total row.
- `prompt-diff-html version`, `--version`, `python -m prompt_diff_html`.
- Self-contained HTML report: inline `<style>` with CSS custom properties, automatic dark/light via
  `prefers-color-scheme`, responsive two-column diff grid that stacks below 860 px, summary cards, section
  table, `<del>`/`<ins>` inline highlights; no JavaScript, no external CSS/fonts/CDN, every document byte,
  path and heading `html.escape`-d (quote=True).
- Markdown report (`# Prompt diff report`, summary table, section table, fenced diff block with a dynamically
  extended backtick fence, escaped table pipes), JSON report (`tool`, `version`, `old`/`new` doc stats,
  `summary`, `sections[]`, `lines[]` with `old_spans`/`new_spans`, `token_estimate`) and plain-text report with
  aligned section table and `old_no new_no | marker text` rows.
- Section-aware comparison: ATX headings (`#` … `######`) split documents, headings inside ```` ``` ```` / `~~~`
  fenced code blocks are ignored, text before the first heading is the `(preamble)` section, duplicate headings
  get `#2`/`#3` keys, trailing blank separator lines are excluded, sections are matched case-insensitively by
  heading text and reported as `unchanged` / `modified` / `added` / `removed` (removed listed last).
- Line pairing inside replace blocks: order-preserving DP over `SequenceMatcher.ratio` with threshold `0.4`;
  unpaired lines become removed/added rows.
- Inline highlighting at word level with single Hangul/CJK characters as units (0.75 token each) and
  character-level refinement for similar single ASCII words (ratio ≥ `0.6`).
- Heuristic token estimator `heuristic-v1` for mixed Korean/English text (ASCII words `ceil(len/4)`, CJK/Hangul
  chars `0.75`, ASCII punctuation runs `ceil(len/2)`, newline `1`, other symbols `1`, spaces `0`; rounded half
  up per document), labelled heuristic in every format and documented in `token_estimate`.
- Growth gate `--fail-on-growth-pct N`: exit `1` when estimated token growth is strictly greater than `N`
  percent; the report is still written before exiting; non-finite values exit `2`.
- Exit codes: `0` ok, `1` growth gate exceeded, `2` error (missing/unreadable file, directory as input, invalid
  UTF-8, unwritable `--output`, invalid option/format, missing arguments).
- Demo assets under `examples/`: `system_v1.md`, `system_v2.md`, `run_demo.sh` and the deterministic committed
  outputs `diff.html`, `diff.md`, `diff.json`, `diff.txt` (growth gate and error paths exercised in the script).
- Test suite (`pytest`, 81 tests) covering token rules, section splitting (fences, duplicates, preamble,
  CRLF), line/inline diffing and pairing DP, report building and growth gate edges, every renderer, HTML
  XSS escaping and self-containment, CLI exit codes and error paths, and byte-for-byte reproduction of the
  committed demo outputs.
- CI workflow template in `ci/ci.yml` (Python 3.10–3.13, ruff, pytest, demo diff, CLI smoke test, build).

[0.1.0]: https://github.com/partrita/prompt-diff-html/releases/tag/v0.1.0
