"""Split Markdown documents into heading-based sections for section-level token deltas."""

from __future__ import annotations

import re
from dataclasses import dataclass

HEADING_RE = re.compile(r"^ {0,3}(#{1,6})[ \t]+(.*?)(?:[ \t]+#+)?[ \t]*$")
FENCE_RE = re.compile(r"^ {0,3}(`{3,}|~{3,})")

PREAMBLE_TITLE = "(preamble)"


def normalize_text(text: str) -> str:
    """Normalise line endings to LF so stats and diffs are platform-independent."""
    return text.replace("\r\n", "\n").replace("\r", "\n")


@dataclass(frozen=True)
class Section:
    """One heading-delimited chunk of a Markdown document (or the preamble)."""

    level: int
    title: str
    key: str
    heading_line: str
    body: str
    line_count: int

    @property
    def display(self) -> str:
        if self.level == 0:
            return PREAMBLE_TITLE
        return "#" * self.level + " " + self.title


def _heading_key(title: str) -> str:
    return " ".join(title.split()).casefold()


def split_sections(text: str) -> list[Section]:
    """Split *text* at ATX headings (``#`` .. ``######``), ignoring lines inside fenced code blocks.

    Sections are keyed by their case-insensitive heading text; repeated headings get
    ``#2``, ``#3`` … suffixes. Text before the first heading becomes the ``(preamble)``
    section (omitted when the document starts with a heading). An empty document yields
    an empty list.
    """
    lines = normalize_text(text).splitlines()
    if not lines:
        return []

    marks: list[tuple[int, int, str]] = []
    fence_char = ""
    fence_len = 0
    for idx, line in enumerate(lines):
        fence = FENCE_RE.match(line)
        if fence:
            run = fence.group(1)
            if not fence_char:
                fence_char, fence_len = run[0], len(run)
            elif run[0] == fence_char and len(run) >= fence_len and line.strip() == run:
                fence_char = ""
                fence_len = 0
            continue
        if fence_char:
            continue
        heading = HEADING_RE.match(line)
        if heading:
            marks.append((idx, len(heading.group(1)), heading.group(2).strip()))

    starts: list[tuple[int, int, str, str]] = [(-1, 0, PREAMBLE_TITLE, "")] + [
        (idx, level, title, lines[idx]) for idx, level, title in marks
    ]

    counts: dict[str, int] = {}
    sections: list[Section] = []
    for pos, (start, level, title, heading_line) in enumerate(starts):
        end = starts[pos + 1][0] if pos + 1 < len(starts) else len(lines)
        body_lines = list(lines[start:end]) if start >= 0 else list(lines[:end])
        while body_lines and not body_lines[-1].strip():
            body_lines.pop()  # trailing blank separator lines belong to no section
        if not body_lines:
            continue
        body = "\n".join(body_lines)
        base = PREAMBLE_TITLE if level == 0 else _heading_key(title)
        counts[base] = counts.get(base, 0) + 1
        key = base if counts[base] == 1 else f"{base}#{counts[base]}"
        sections.append(
            Section(
                level=level,
                title=title,
                key=key,
                heading_line=heading_line,
                body=body,
                line_count=len(body_lines),
            )
        )
    return sections
