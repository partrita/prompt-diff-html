"""Line-level and word/character-level diffing (stdlib ``difflib`` only)."""

from __future__ import annotations

import re
from dataclasses import dataclass
from difflib import SequenceMatcher

from .tokens import tokenize

KIND_EQUAL = "equal"
KIND_ADDED = "added"
KIND_REMOVED = "removed"
KIND_MODIFIED = "modified"

OP_EQUAL = "equal"
OP_INSERT = "insert"
OP_DELETE = "delete"

#: Two lines in a replace block are paired as a *modification* when their similarity ratio is >= this.
PAIR_THRESHOLD = 0.4
#: A replaced single ASCII word is refined into character-level highlights when its ratio is >= this.
WORD_REFINE_THRESHOLD = 0.6

_WORD_RE = re.compile(r"[A-Za-z0-9_]+")


@dataclass(frozen=True)
class Span:
    """One inline diff unit. ``op`` is ``equal``, ``delete`` (old only) or ``insert`` (new only)."""

    op: str
    text: str

    def to_dict(self) -> dict:
        return {"op": self.op, "text": self.text}


@dataclass(frozen=True)
class DiffLine:
    """One row of the line diff.

    ``inline`` is only populated for ``modified`` lines: a single ordered list of
    equal/delete/insert spans covering both the old and the new text.
    """

    kind: str
    old_no: int | None
    new_no: int | None
    old_text: str | None
    new_text: str | None
    inline: tuple[Span, ...] = ()

    def old_spans(self) -> tuple[Span, ...]:
        return _side_spans(self.inline, keep_deletes=True)

    def new_spans(self) -> tuple[Span, ...]:
        return _side_spans(self.inline, keep_deletes=False)


def _merge(spans: list[Span]) -> tuple[Span, ...]:
    merged: list[Span] = []
    for span in spans:
        if not span.text:
            continue
        if merged and merged[-1].op == span.op:
            merged[-1] = Span(span.op, merged[-1].text + span.text)
        else:
            merged.append(span)
    return tuple(merged)


def _side_spans(inline: tuple[Span, ...], *, keep_deletes: bool) -> tuple[Span, ...]:
    wanted = OP_DELETE if keep_deletes else OP_INSERT
    out: list[Span] = []
    for span in inline:
        if span.op in (OP_EQUAL, wanted):
            out.append(span)
    return _merge(out)


def _refine_word_replace(old_tokens: list[str], new_tokens: list[str]) -> list[Span] | None:
    if len(old_tokens) != 1 or len(new_tokens) != 1:
        return None
    old, new = old_tokens[0], new_tokens[0]
    if not (_WORD_RE.fullmatch(old) and _WORD_RE.fullmatch(new)):
        return None
    matcher = SequenceMatcher(None, old, new, autojunk=False)
    if matcher.ratio() < WORD_REFINE_THRESHOLD:
        return None
    spans: list[Span] = []
    for tag, i1, i2, j1, j2 in matcher.get_opcodes():
        if tag == "equal":
            spans.append(Span(OP_EQUAL, old[i1:i2]))
        elif tag == "delete":
            spans.append(Span(OP_DELETE, old[i1:i2]))
        elif tag == "insert":
            spans.append(Span(OP_INSERT, new[j1:j2]))
        else:
            spans.append(Span(OP_DELETE, old[i1:i2]))
            spans.append(Span(OP_INSERT, new[j1:j2]))
    return spans


def inline_diff(old: str, new: str) -> tuple[Span, ...]:
    """Word/character-level diff of two lines as ordered equal/delete/insert spans.

    Tokens are whitespace runs, ASCII words, single CJK/Hangul characters and
    ASCII punctuation runs. A replaced single ASCII word is refined to characters
    when the two words are similar enough (``WORD_REFINE_THRESHOLD``).
    """
    a = tokenize(old)
    b = tokenize(new)
    matcher = SequenceMatcher(None, a, b, autojunk=False)
    ops: list[Span] = []
    for tag, i1, i2, j1, j2 in matcher.get_opcodes():
        if tag == "equal":
            ops.append(Span(OP_EQUAL, "".join(a[i1:i2])))
        elif tag == "delete":
            ops.append(Span(OP_DELETE, "".join(a[i1:i2])))
        elif tag == "insert":
            ops.append(Span(OP_INSERT, "".join(b[j1:j2])))
        else:
            old_tokens = a[i1:i2]
            new_tokens = b[j1:j2]
            refined = _refine_word_replace(old_tokens, new_tokens)
            if refined is not None:
                ops.extend(refined)
            else:
                ops.append(Span(OP_DELETE, "".join(old_tokens)))
                ops.append(Span(OP_INSERT, "".join(new_tokens)))
    return _merge(ops)


def line_similarity(old: str, new: str) -> float:
    """Similarity ratio of two lines in ``[0, 1]``; blank lines only match identical blank lines."""
    if old == new:
        return 1.0
    if not old.strip() or not new.strip():
        return 0.0
    return SequenceMatcher(None, old, new, autojunk=False).ratio()


def _align_block(old_block: list[str], new_block: list[str]) -> list[tuple[int, int]]:
    """Order-preserving pairing of lines in a replace block, maximising total similarity."""
    n, m = len(old_block), len(new_block)
    sim = [[0.0] * m for _ in range(n)]
    for i in range(n):
        for j in range(m):
            ratio = line_similarity(old_block[i], new_block[j])
            if ratio >= PAIR_THRESHOLD:
                sim[i][j] = ratio

    dp = [[0.0] * (m + 1) for _ in range(n + 1)]
    for i in range(1, n + 1):
        row, prev = dp[i], dp[i - 1]
        for j in range(1, m + 1):
            best = prev[j] if prev[j] >= row[j - 1] else row[j - 1]
            if sim[i - 1][j - 1] > 0.0:
                cand = prev[j - 1] + sim[i - 1][j - 1]
                if cand > best:
                    best = cand
            row[j] = best

    pairs: list[tuple[int, int]] = []
    i, j = n, m
    while i > 0 and j > 0:
        if sim[i - 1][j - 1] > 0.0 and abs(dp[i][j] - (dp[i - 1][j - 1] + sim[i - 1][j - 1])) < 1e-12:
            pairs.append((i - 1, j - 1))
            i -= 1
            j -= 1
        elif abs(dp[i][j] - dp[i - 1][j]) < 1e-12:
            i -= 1
        else:
            j -= 1
    pairs.reverse()
    return pairs


def _replace_block(
    old_block: list[str], new_block: list[str], old_offset: int, new_offset: int
) -> list[DiffLine]:
    pairs = _align_block(old_block, new_block)
    out: list[DiffLine] = []
    old_i = new_i = 0
    for pair_i, pair_j in [*pairs, (len(old_block), len(new_block))]:
        for k in range(old_i, pair_i):
            out.append(DiffLine(KIND_REMOVED, old_offset + k + 1, None, old_block[k], None))
        for k in range(new_i, pair_j):
            out.append(DiffLine(KIND_ADDED, None, new_offset + k + 1, None, new_block[k]))
        if pair_i < len(old_block):
            old_text, new_text = old_block[pair_i], new_block[pair_j]
            out.append(
                DiffLine(
                    KIND_MODIFIED,
                    old_offset + pair_i + 1,
                    new_offset + pair_j + 1,
                    old_text,
                    new_text,
                    inline_diff(old_text, new_text),
                )
            )
        old_i, new_i = pair_i + 1, pair_j + 1
    return out


def diff_lines(old_lines: list[str], new_lines: list[str]) -> list[DiffLine]:
    """Diff two lists of lines into equal / added / removed / modified rows (in document order)."""
    matcher = SequenceMatcher(None, old_lines, new_lines, autojunk=False)
    out: list[DiffLine] = []
    for tag, i1, i2, j1, j2 in matcher.get_opcodes():
        if tag == "equal":
            for offset in range(i2 - i1):
                out.append(
                    DiffLine(
                        KIND_EQUAL,
                        i1 + offset + 1,
                        j1 + offset + 1,
                        old_lines[i1 + offset],
                        new_lines[j1 + offset],
                    )
                )
        elif tag == "delete":
            for i in range(i1, i2):
                out.append(DiffLine(KIND_REMOVED, i + 1, None, old_lines[i], None))
        elif tag == "insert":
            for j in range(j1, j2):
                out.append(DiffLine(KIND_ADDED, None, j + 1, None, new_lines[j]))
        else:
            out.extend(_replace_block(old_lines[i1:i2], new_lines[j1:j2], i1, j1))
    return out


def count_kinds(lines: list[DiffLine]) -> dict[str, int]:
    """Count rows per kind, always including all four keys."""
    counts = {KIND_EQUAL: 0, KIND_ADDED: 0, KIND_REMOVED: 0, KIND_MODIFIED: 0}
    for line in lines:
        counts[line.kind] += 1
    return counts
