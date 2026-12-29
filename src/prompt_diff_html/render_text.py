"""Plain-text renderer."""

from __future__ import annotations

from . import __version__
from .render_common import pct, signed, text_diff_row
from .report import TOOL_NAME, DiffReport
from .tokens import TOKEN_DISCLAIMER, TOKEN_METHOD


def _stats_suffix(info) -> str:
    return (
        f"{info.lines} lines · {info.chars:,} chars · {info.words:,} words · "
        f"{info.tokens:,} tokens*"
    )


def _section_table(report: DiffReport) -> list[str]:
    rows: list[tuple[str, str, str, str, str, str]] = []
    for section in report.sections:
        depth = max(section.level - 1, 0)
        heading = ("  " * depth if section.level else "") + section.heading
        rows.append(
            (
                section.status,
                str(section.level),
                f"{section.old_tokens:,}",
                f"{section.new_tokens:,}",
                signed(section.token_delta),
                heading,
            )
        )
    headers = ("status", "lvl", "old", "new", "delta", "heading")
    widths = [
        max(len(headers[0]), max((len(row[0]) for row in rows), default=0)),
        3,
        max(len(headers[2]), max((len(row[2]) for row in rows), default=0)),
        max(len(headers[3]), max((len(row[3]) for row in rows), default=0)),
        max(len(headers[4]), max((len(row[4]) for row in rows), default=0)),
    ]
    out = [
        f"  {headers[0]:<{widths[0]}}  {headers[1]:>3}  {headers[2]:>{widths[2]}}  "
        f"{headers[3]:>{widths[3]}}  {headers[4]:>{widths[4]}}  {headers[5]}",
        f"  {'-' * widths[0]}  {'-' * 3}  {'-' * widths[2]}  {'-' * widths[3]}  {'-' * widths[4]}  {'-' * 7}",
    ]
    for status, level, old_tok, new_tok, delta, heading in rows:
        out.append(
            f"  {status:<{widths[0]}}  {level:>3}  {old_tok:>{widths[2]}}  "
            f"{new_tok:>{widths[3]}}  {delta:>{widths[4]}}  {heading}"
        )
    if not rows:
        out.append("  (no sections)")
    return out


def render_text(report: DiffReport) -> str:
    old, new = report.old, report.new
    section_counts = report.section_counts()
    out: list[str] = []
    out.append(f"{TOOL_NAME} {__version__} — diff report")
    out.append(f"old : {old.path}  ({_stats_suffix(old)})")
    out.append(f"new : {new.path}  ({_stats_suffix(new)})")
    out.append("")
    out.append("Summary")
    out.append(
        f"  lines   : +{report.added} added · -{report.removed} removed · "
        f"~{report.modified} modified · {report.unchanged} unchanged"
    )
    out.append(
        f"  tokens* : {old.tokens:,} -> {new.tokens:,} "
        f"({signed(report.tokens_delta)}, {pct(report.growth_pct)})"
    )
    if report.fail_on_growth_pct is not None:
        limit = f"{report.fail_on_growth_pct:g}%"
        if report.growth_exceeded:
            out.append(
                f"  gate    : growth {pct(report.growth_pct)} exceeds --fail-on-growth-pct {limit} "
                f"-> EXCEEDED (exit 1)"
            )
        else:
            out.append(
                f"  gate    : growth {pct(report.growth_pct)} within --fail-on-growth-pct {limit} -> ok"
            )
    out.append(
        f"  sections: {section_counts['added']} added · {section_counts['removed']} removed · "
        f"{section_counts['modified']} modified · {section_counts['unchanged']} unchanged"
    )
    out.append("")
    out.append("Sections")
    out.extend(_section_table(report))
    out.append("")
    out.append("Diff  (old/new line numbers | marker: ' ' unchanged, '-' removed, '+' added, '~' modified)")
    out.extend(text_diff_row(line) for line in report.lines)
    out.append("")
    out.append(f"* {TOKEN_DISCLAIMER} Method: {TOKEN_METHOD}.")
    return "\n".join(out) + "\n"


__all__ = ["render_text"]
