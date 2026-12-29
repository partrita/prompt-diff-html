"""Small formatting helpers shared by the text, Markdown and HTML renderers."""

from __future__ import annotations

from .diffing import OP_DELETE, OP_EQUAL, OP_INSERT, Span


def signed(value: int) -> str:
    """``+3``, ``-1`` or ``0`` with thousands separators."""
    if value > 0:
        return f"+{value:,}"
    if value < 0:
        return f"-{abs(value):,}"
    return "0"


def pct(value: float) -> str:
    """Signed one-decimal percentage: ``+21.7%``, ``-5.0%``, ``0.0%``."""
    if abs(value) < 0.05:
        return "0.0%"
    return f"{value:+.1f}%"


def limit_pct(value: float) -> str:
    """Format a ``--fail-on-growth-pct`` limit without trailing zeros (``10``, ``12.5``)."""
    return f"{value:g}%"


def inline_markers(inline: tuple[Span, ...]) -> str:
    """Render combined inline spans with ``[-deleted-]`` and ``{+inserted+}`` markers."""
    parts: list[str] = []
    for span in inline:
        if span.op == OP_DELETE:
            parts.append(f"[-{span.text}-]")
        elif span.op == OP_INSERT:
            parts.append(f"{{+{span.text}+}}")
        elif span.op == OP_EQUAL:
            parts.append(span.text)
    return "".join(parts)


def line_numbers(line) -> tuple[str, str]:
    old_no = f"{line.old_no:>5}" if line.old_no is not None else "    -"
    new_no = f"{line.new_no:>5}" if line.new_no is not None else "    -"
    return old_no, new_no


def text_diff_row(line) -> str:
    """One plain-text diff row: ``old_no new_no | marker text``."""
    old_no, new_no = line_numbers(line)
    if line.kind == "equal":
        marker, text = " ", line.old_text or ""
    elif line.kind == "removed":
        marker, text = "-", line.old_text or ""
    elif line.kind == "added":
        marker, text = "+", line.new_text or ""
    else:
        marker, text = "~", inline_markers(line.inline)
    row = f"{old_no} {new_no} | {marker} {text}"
    if not text:
        row = row.rstrip()
    return row
