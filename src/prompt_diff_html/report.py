"""Build the diff report model used by every renderer."""

from __future__ import annotations

from dataclasses import dataclass

from .diffing import KIND_ADDED, KIND_EQUAL, KIND_MODIFIED, KIND_REMOVED, DiffLine, count_kinds, diff_lines
from .sections import normalize_text, split_sections
from .tokens import TOKEN_DISCLAIMER, TOKEN_METHOD, estimate_tokens

TOOL_NAME = "prompt-diff-html"

STATUS_ADDED = "added"
STATUS_REMOVED = "removed"
STATUS_MODIFIED = "modified"
STATUS_UNCHANGED = "unchanged"


@dataclass(frozen=True)
class DocInfo:
    path: str
    lines: int
    chars: int
    words: int
    tokens: int


@dataclass(frozen=True)
class SectionDiff:
    heading: str
    level: int
    status: str
    old_tokens: int
    new_tokens: int
    token_delta: int
    lines_added: int
    lines_removed: int
    lines_modified: int
    lines_unchanged: int


@dataclass(frozen=True)
class DiffReport:
    old: DocInfo
    new: DocInfo
    lines: tuple[DiffLine, ...]
    sections: tuple[SectionDiff, ...]
    added: int
    removed: int
    modified: int
    unchanged: int
    tokens_delta: int
    growth_pct: float
    fail_on_growth_pct: float | None
    growth_exceeded: bool

    def section_counts(self) -> dict[str, int]:
        counts = {STATUS_ADDED: 0, STATUS_REMOVED: 0, STATUS_MODIFIED: 0, STATUS_UNCHANGED: 0}
        for section in self.sections:
            counts[section.status] += 1
        return counts


def doc_info(path: str, text: str) -> DocInfo:
    return DocInfo(
        path=path,
        lines=len(text.splitlines()),
        chars=len(text),
        words=len(text.split()),
        tokens=estimate_tokens(text),
    )


def _section_diff(old_body: str, new_body: str, *, status: str, heading: str, level: int) -> SectionDiff:
    counts = count_kinds(diff_lines(old_body.splitlines(), new_body.splitlines()))
    old_tokens = estimate_tokens(old_body)
    new_tokens = estimate_tokens(new_body)
    return SectionDiff(
        heading=heading,
        level=level,
        status=status,
        old_tokens=old_tokens,
        new_tokens=new_tokens,
        token_delta=new_tokens - old_tokens,
        lines_added=counts[KIND_ADDED],
        lines_removed=counts[KIND_REMOVED],
        lines_modified=counts[KIND_MODIFIED],
        lines_unchanged=counts[KIND_EQUAL],
    )


def diff_sections(old_text: str, new_text: str) -> tuple[SectionDiff, ...]:
    """Compare heading-delimited sections by key: new order first (matched + added), then removed."""
    old_sections = split_sections(old_text)
    new_sections = split_sections(new_text)
    old_by_key = {section.key: section for section in old_sections}
    new_keys = {section.key for section in new_sections}

    out: list[SectionDiff] = []
    for section in new_sections:
        previous = old_by_key.get(section.key)
        if previous is None:
            out.append(_section_diff("", section.body, status=STATUS_ADDED, heading=section.title, level=section.level))
        else:
            status = STATUS_UNCHANGED if previous.body == section.body else STATUS_MODIFIED
            out.append(
                _section_diff(previous.body, section.body, status=status, heading=section.title, level=section.level)
            )
    for section in old_sections:
        if section.key not in new_keys:
            out.append(_section_diff(section.body, "", status=STATUS_REMOVED, heading=section.title, level=section.level))
    return tuple(out)


def token_growth_pct(old_tokens: int, new_tokens: int) -> float:
    """Percentage token growth from *old_tokens* to *new_tokens*.

    Zero old tokens counts as ``0.0`` when the new document is also empty and
    ``100.0`` when anything was added (documented edge case).
    """
    if old_tokens == 0:
        return 0.0 if new_tokens == 0 else 100.0
    return (new_tokens - old_tokens) / old_tokens * 100.0


def build_report(
    old_path: str,
    old_text: str,
    new_path: str,
    new_text: str,
    fail_on_growth_pct: float | None = None,
) -> DiffReport:
    old_norm = normalize_text(old_text)
    new_norm = normalize_text(new_text)
    old_info = doc_info(old_path, old_norm)
    new_info = doc_info(new_path, new_norm)
    lines = diff_lines(old_norm.splitlines(), new_norm.splitlines())
    counts = count_kinds(lines)
    growth = token_growth_pct(old_info.tokens, new_info.tokens)
    exceeded = fail_on_growth_pct is not None and growth > fail_on_growth_pct
    return DiffReport(
        old=old_info,
        new=new_info,
        lines=tuple(lines),
        sections=diff_sections(old_norm, new_norm),
        added=counts[KIND_ADDED],
        removed=counts[KIND_REMOVED],
        modified=counts[KIND_MODIFIED],
        unchanged=counts[KIND_EQUAL],
        tokens_delta=new_info.tokens - old_info.tokens,
        growth_pct=growth,
        fail_on_growth_pct=fail_on_growth_pct,
        growth_exceeded=exceeded,
    )


__all__ = [
    "TOKEN_DISCLAIMER",
    "TOKEN_METHOD",
    "TOOL_NAME",
    "DiffReport",
    "DocInfo",
    "SectionDiff",
    "build_report",
    "diff_sections",
    "doc_info",
    "token_growth_pct",
]
