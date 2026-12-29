"""Command-line interface for prompt-diff-html."""

from __future__ import annotations

import argparse
import json
import math
import sys
from pathlib import Path

from . import __version__
from .render_html import render_html
from .render_json import render_json
from .render_markdown import render_markdown
from .render_text import render_text
from .report import TOOL_NAME, build_report
from .sections import normalize_text
from .tokens import TOKEN_DISCLAIMER, TOKEN_METHOD, text_stats, token_estimate_info

EXIT_OK = 0
EXIT_GROWTH_EXCEEDED = 1
EXIT_ERROR = 2

FORMATS = ("html", "markdown", "json", "text")


class CliError(Exception):
    """An input/output error reported on stderr with exit code 2."""


def _read_text(path: str) -> str:
    try:
        return Path(path).read_text(encoding="utf-8")
    except OSError as exc:
        raise CliError(f"cannot read {path}: {exc.strerror or exc}") from exc
    except UnicodeDecodeError as exc:
        raise CliError(f"cannot decode {path} as UTF-8: {exc}") from exc


def _emit(text: str, output: str | None) -> None:
    if output:
        try:
            Path(output).write_text(text, encoding="utf-8")
        except OSError as exc:
            raise CliError(f"cannot write {output}: {exc.strerror or exc}") from exc
        print(f"wrote {output}", file=sys.stderr)
    else:
        sys.stdout.write(text)


def _render_tokens_text(stats: list[dict], total: dict) -> str:
    path_width = max([len("FILE"), 4] + [len(item["path"]) for item in stats])
    out = [
        f"{TOOL_NAME} {__version__} — token estimate ({TOKEN_METHOD})",
        f"{'FILE':<{path_width}}  {'LINES':>7}  {'CHARS':>8}  {'WORDS':>8}  {'TOKENS*':>9}",
        f"{'-' * path_width}  {'-' * 7}  {'-' * 8}  {'-' * 8}  {'-' * 9}",
    ]
    for item in stats:
        out.append(
            f"{item['path']:<{path_width}}  {item['lines']:>7,}  {item['chars']:>8,}  "
            f"{item['words']:>8,}  {item['tokens']:>9,}"
        )
    out.append(
        f"{'TOTAL':<{path_width}}  {total['lines']:>7,}  {total['chars']:>8,}  "
        f"{total['words']:>8,}  {total['tokens']:>9,}"
    )
    out.append(f"* {TOKEN_DISCLAIMER}")
    return "\n".join(out) + "\n"


def _render_tokens_json(stats: list[dict], total: dict) -> str:
    payload = {
        "tool": TOOL_NAME,
        "version": __version__,
        "files": stats,
        "total": total,
        "token_estimate": token_estimate_info(),
    }
    return json.dumps(payload, ensure_ascii=False, indent=2) + "\n"


def _cmd_tokens(args: argparse.Namespace) -> int:
    stats: list[dict] = []
    for path in args.files:
        text = normalize_text(_read_text(path))
        stats.append(text_stats(path, text))
    total = {
        key: sum(item[key] for item in stats) for key in ("lines", "chars", "words", "tokens")
    }
    rendered = _render_tokens_json(stats, total) if args.format == "json" else _render_tokens_text(stats, total)
    _emit(rendered, args.output)
    return EXIT_OK


def _cmd_diff(args: argparse.Namespace) -> int:
    limit = args.fail_on_growth_pct
    if limit is not None and not math.isfinite(limit):
        print(f"{TOOL_NAME}: error: --fail-on-growth-pct must be a finite number", file=sys.stderr)
        return EXIT_ERROR
    old_text = _read_text(args.old)
    new_text = _read_text(args.new)
    report = build_report(args.old, old_text, args.new, new_text, fail_on_growth_pct=limit)
    renderers = {
        "html": render_html,
        "markdown": render_markdown,
        "json": render_json,
        "text": render_text,
    }
    _emit(renderers[args.format](report), args.output)
    if report.growth_exceeded:
        print(
            f"{TOOL_NAME}: token growth {report.growth_pct:+.2f}% exceeds "
            f"--fail-on-growth-pct {limit:g}%",
            file=sys.stderr,
        )
        return EXIT_GROWTH_EXCEEDED
    return EXIT_OK


def build_parser() -> argparse.ArgumentParser:
    parser = argparse.ArgumentParser(
        prog=TOOL_NAME,
        description=(
            "Side-by-side diff reports for system prompts and Markdown documents: "
            "section and line changes, inline highlights and heuristic token deltas."
        ),
    )
    parser.add_argument("--version", action="version", version=f"%(prog)s {__version__}")
    subparsers = parser.add_subparsers(dest="command", required=True)

    diff_parser = subparsers.add_parser(
        "diff", help="compare two prompt/Markdown files and render a diff report"
    )
    diff_parser.add_argument("old", metavar="OLD_FILE", help="older version (baseline)")
    diff_parser.add_argument("new", metavar="NEW_FILE", help="newer version (candidate)")
    diff_parser.add_argument(
        "--format",
        choices=FORMATS,
        default="text",
        help="output format (default: text)",
    )
    diff_parser.add_argument("--output", metavar="FILE", help="write the report to FILE instead of stdout")
    diff_parser.add_argument(
        "--fail-on-growth-pct",
        type=float,
        metavar="N",
        default=None,
        help="exit 1 when estimated token growth exceeds N percent",
    )
    diff_parser.set_defaults(func=_cmd_diff)

    tokens_parser = subparsers.add_parser("tokens", help="estimate token counts for one or more files")
    tokens_parser.add_argument("files", nargs="+", metavar="FILE", help="text/markdown files to measure")
    tokens_parser.add_argument(
        "--format", choices=("text", "json"), default="text", help="output format (default: text)"
    )
    tokens_parser.add_argument("--output", metavar="FILE", help="write the report to FILE instead of stdout")
    tokens_parser.set_defaults(func=_cmd_tokens)

    version_parser = subparsers.add_parser("version", help="print the version and exit")
    version_parser.set_defaults(func=_cmd_version)
    return parser


def _cmd_version(_args: argparse.Namespace) -> int:
    print(f"{TOOL_NAME} {__version__}")
    return EXIT_OK


def main(argv: list[str] | None = None) -> int:
    parser = build_parser()
    args = parser.parse_args(argv)
    try:
        return int(args.func(args))
    except CliError as exc:
        print(f"{TOOL_NAME}: error: {exc}", file=sys.stderr)
        return EXIT_ERROR
