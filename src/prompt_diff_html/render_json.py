"""JSON renderer."""

from __future__ import annotations

import json

from . import __version__
from .diffing import KIND_MODIFIED, DiffLine
from .report import TOOL_NAME, DiffReport, DocInfo, SectionDiff
from .tokens import token_estimate_info


def _doc_dict(info: DocInfo) -> dict:
    return {
        "path": info.path,
        "lines": info.lines,
        "chars": info.chars,
        "words": info.words,
        "tokens": info.tokens,
    }


def _section_dict(section: SectionDiff) -> dict:
    return {
        "heading": section.heading,
        "level": section.level,
        "status": section.status,
        "old_tokens": section.old_tokens,
        "new_tokens": section.new_tokens,
        "token_delta": section.token_delta,
        "lines_added": section.lines_added,
        "lines_removed": section.lines_removed,
        "lines_modified": section.lines_modified,
        "lines_unchanged": section.lines_unchanged,
    }


def _line_dict(line: DiffLine) -> dict:
    data: dict = {
        "kind": line.kind,
        "old_no": line.old_no,
        "new_no": line.new_no,
        "old_text": line.old_text,
        "new_text": line.new_text,
    }
    if line.kind == KIND_MODIFIED:
        data["old_spans"] = [span.to_dict() for span in line.old_spans()]
        data["new_spans"] = [span.to_dict() for span in line.new_spans()]
    return data


def report_to_dict(report: DiffReport) -> dict:
    counts = report.section_counts()
    return {
        "tool": TOOL_NAME,
        "version": __version__,
        "old": _doc_dict(report.old),
        "new": _doc_dict(report.new),
        "summary": {
            "lines_added": report.added,
            "lines_removed": report.removed,
            "lines_modified": report.modified,
            "lines_unchanged": report.unchanged,
            "tokens_old": report.old.tokens,
            "tokens_new": report.new.tokens,
            "tokens_delta": report.tokens_delta,
            "tokens_growth_pct": round(report.growth_pct, 2),
            "fail_on_growth_pct": report.fail_on_growth_pct,
            "growth_exceeded": report.growth_exceeded,
            "sections_added": counts["added"],
            "sections_removed": counts["removed"],
            "sections_modified": counts["modified"],
            "sections_unchanged": counts["unchanged"],
        },
        "sections": [_section_dict(section) for section in report.sections],
        "lines": [_line_dict(line) for line in report.lines],
        "token_estimate": token_estimate_info(),
    }


def render_json(report: DiffReport) -> str:
    return json.dumps(report_to_dict(report), ensure_ascii=False, indent=2) + "\n"


__all__ = ["render_json", "report_to_dict"]
