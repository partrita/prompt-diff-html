# Changelog

All notable changes to this project are documented here. The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/) and this project adheres to [Semantic Versioning](https://semver.org/).

## [0.2.0] - 2026-12-30

### Changed

- **Rewritten in pure Rust** — the CLI is now a single statically linked binary (x86_64 Linux musl,
  682,648 B / 0.68 MB, stripped, static-pie) with **zero external crates** and no Python runtime, no libc and
  no C compiler needed. The v0.1.0 Python implementation (zero dependencies) remains in git history at tag
  `v0.1.0`.
- CLI parity preserved 1:1: every command and flag (`diff`, `tokens`, `version`, `--format`, `--output`,
  `--fail-on-growth-pct`, `--version`, `--help`), the HTML / Markdown / JSON / text reports, help/usage/error
  messages, exit codes (`0`/`1`/`2`), stderr notes (`wrote FILE`, growth-gate message, `cannot read`/`cannot
  decode … as UTF-8` with CPython's decoder wording) are byte-identical to v0.1.0 output (only the embedded
  version string changed to `0.2.0`) — verified by a 331-case Python-vs-Rust parity harness (331/331 identical
  stdout, stderr, exit codes and generated files, covering 18 crafted document pairs in all four formats, 60
  seeded fuzz document pairs, gate limits including `nan`/`inf`, `tokens` runs and argparse error paths).
  Deliberate difference: long options must be spelled out in full (argparse's unambiguous prefix abbreviation
  is not accepted).
- `difflib.SequenceMatcher(autojunk=False)` ported faithfully in-crate (`src/difflib.rs`): same
  `find_longest_match` tie-breaking (earliest i, then earliest j), same matching-block queue/sort/collapse
  and exact float ratios — line pairing DP (`_align_block`), inline word/character diffing and word
  refinement (ratio ≥ 0.6) reproduce v0.1.0's rows and spans byte-for-byte.
- Python string semantics ported from CPython 3.12: `str.splitlines()`, `str.split()`, `str.strip()` and
  regex whitespace classes (Unicode, including U+001C..U+001F), full `str.casefold()` via an embedded
  Unicode table for section keys, `html.escape(quote=True)`, `repr(float)` / `round(x, 2)` / `:+.1f` / `:g` /
  `:,` formatting and `json.dumps(ensure_ascii=False, indent=2)` output (`src/json.rs`, `src/pyfmt.rs`,
  `src/pytext.rs`, `src/casefold_table.rs`).
- The heading/fence matchers (`HEADING_RE`, `FENCE_RE`) and the token regex (`TOKEN_RE`) are hand-coded state
  machines with the same alternation order, rounding (half-up per document via exact quarter-token integers)
  and CJK ranges as v0.1.0.
- Obsolete Python packaging (`pyproject.toml`, `src/prompt_diff_html/`, pytest suite, wheel/sdist) removed;
  crate layout is `Cargo.toml`, `src/lib.rs` + `src/main.rs`, `tests/cli.rs`, `tests/examples.rs`.
- `examples/run_demo.sh` runs the Rust binary (`PROMPT_DIFF_HTML_BIN`, `target/.../release/prompt-diff-html`
  or `prompt-diff-html` on `PATH`); all committed `examples/` reports were regenerated for `0.2.0` (only the
  version string changed).
- `ci/ci.yml` rewritten for Rust CI: `cargo fmt --check`, `cargo clippy --all-targets -D warnings`,
  `cargo test --locked`, release build, demo-reproducibility diff, CLI exit-code smoke tests, and a static
  `x86_64-unknown-linux-musl` build job that uploads the binary as an artifact.

### Added

- **Benchmarks (Python v0.1.0 → Rust v0.2.0, warm median of 3 runs, byte-identical output):** synthetic
  deterministic corpus (seed 20261230): `big_v1.md` → `big_v2.md` (5,445 lines, 342 KB each) and
  `huge_v1.md` → `huge_v2.md` (25,605 lines, 1.6 MB each), plus 200 markdown files (4.2 MB) for `tokens`.
  - `diff big_v1 big_v2 --format text` (513 KB out): **0.367 s → 0.047 s (7.8×)**
  - `diff big_v1 big_v2 --format json` (1.6 MB out): **0.388 s → 0.053 s (7.4×)**
  - `diff big_v1 big_v2 --format html` (2.1 MB out): **0.386 s → 0.055 s (7.0×)**
  - `diff big_v1 big_v2 --format markdown`: **0.372 s → 0.049 s (7.6×)**
  - `diff huge_v1 huge_v2 --format json` (7.4 MB out): **3.864 s → 0.355 s (10.9×)**
  - `diff big_v1 big_v2 --fail-on-growth-pct 2 --format text` (exit 1): **0.378 s → 0.049 s (7.8×)**
  - `tokens` 200 files text / JSON: **0.208 s → 0.037 s (5.5×)** / **0.199 s → 0.034 s (5.9×)**
  - `diff` small pair (startup overhead): **0.116 s → 0.029 s (4.0×)**
- 87 Rust tests (56 unit: token rules, section splitting, `SequenceMatcher` port, line/inline diffing, pairing
  DP, report building, formatting helpers, renderers, JSON serializer; 25 CLI end-to-end; 6 bundled
  demo/examples) replacing the v0.1.0 pytest suite (81 tests).
- Prebuilt static binary asset attached to the GitHub Release:
  `prompt-diff-html-x86_64-unknown-linux-musl`.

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
