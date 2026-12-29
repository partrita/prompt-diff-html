"""Heuristic token estimation for mixed Korean/English prompt text.

The estimate is intentionally transparent and dependency-free. It is **not** a
tokenizer: fixed per-word and per-character rules are applied, and every
report labels the result as ``heuristic-v1``.
"""

from __future__ import annotations

import math
import re

TOKEN_METHOD = "heuristic-v1"
TOKEN_DISCLAIMER = (
    "Token counts are a heuristic estimate for mixed Korean/English text "
    "(heuristic-v1), not the output of a real tokenizer."
)
TOKEN_RULES = {
    "ascii_word": "ceil(len / 4) per run of ASCII letters, digits or underscore",
    "cjk_hangul_char": "0.75 per character (rounded half up per document)",
    "ascii_punctuation_run": "ceil(len / 2) per run of ASCII punctuation or symbols",
    "newline": "1 per newline character",
    "other_char": "1 per character (emoji and other non-ASCII symbols)",
    "whitespace": "0 for spaces and tabs",
}

_CJK_RANGES = (
    "\u1100-\u11ff"  # Hangul Jamo
    "\u3001-\u303f"  # CJK symbols and punctuation (not U+3000 ideographic space)
    "\u3040-\u30ff"  # Hiragana and Katakana
    "\u3130-\u318f"  # Hangul Compatibility Jamo
    "\u3400-\u4dbf"  # CJK Extension A
    "\u4e00-\u9fff"  # CJK Unified Ideographs
    "\uac00-\ud7a3"  # Hangul Syllables
    "\uff66-\uffdc"  # Halfwidth Katakana
)

#: One token regex shared by the estimator and by inline word/character diffing.
TOKEN_RE = re.compile(
    r"(?P<newline>\n)"
    r"|(?P<ws>[^\S\n]+)"
    r"|(?P<word>[A-Za-z0-9_]+)"
    rf"|(?P<cjk>[{_CJK_RANGES}])"
    rf"|(?P<punct>[!-/:-@\[-`{{-~]+)"
    rf"|(?P<other>.)",
    re.DOTALL,
)


def tokenize(text: str) -> list[str]:
    """Split *text* into diff units: whitespace runs, ASCII words, CJK chars, punctuation runs."""
    return [match.group(0) for match in TOKEN_RE.finditer(text)]


def estimate_tokens(text: str) -> int:
    """Return the heuristic-v1 token estimate for *text* (see :data:`TOKEN_RULES`)."""
    total = 0.0
    for match in TOKEN_RE.finditer(text):
        kind = match.lastgroup
        token = match.group(0)
        if kind == "word":
            total += max(1, math.ceil(len(token) / 4))
        elif kind == "cjk":
            total += 0.75
        elif kind == "punct":
            total += math.ceil(len(token) / 2)
        elif kind in ("newline", "other"):
            total += 1.0
    return int(math.floor(total + 0.5))


def token_estimate_info() -> dict:
    """A JSON-serialisable description of the estimator, attached to every report."""
    return {
        "method": TOKEN_METHOD,
        "rules": dict(TOKEN_RULES),
        "disclaimer": TOKEN_DISCLAIMER,
    }


def text_stats(path: str, text: str) -> dict:
    """Line, character, word and token counts for one document."""
    return {
        "path": path,
        "lines": len(text.splitlines()),
        "chars": len(text),
        "words": len(text.split()),
        "tokens": estimate_tokens(text),
    }
