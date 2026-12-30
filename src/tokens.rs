//! Heuristic token estimation for mixed Korean/English prompt text (`heuristic-v1`)
//! and the shared tokenizer used by inline word/character diffing.

use crate::json::JsonValue;
use crate::pytext::{is_py_space, py_split_ws, py_splitlines};

pub const TOKEN_METHOD: &str = "heuristic-v1";
pub const TOKEN_DISCLAIMER: &str =
    "Token counts are a heuristic estimate for mixed Korean/English text \
(heuristic-v1), not the output of a real tokenizer.";

pub const TOKEN_RULES: &[(&str, &str)] = &[
    (
        "ascii_word",
        "ceil(len / 4) per run of ASCII letters, digits or underscore",
    ),
    (
        "cjk_hangul_char",
        "0.75 per character (rounded half up per document)",
    ),
    (
        "ascii_punctuation_run",
        "ceil(len / 2) per run of ASCII punctuation or symbols",
    ),
    ("newline", "1 per newline character"),
    (
        "other_char",
        "1 per character (emoji and other non-ASCII symbols)",
    ),
    ("whitespace", "0 for spaces and tabs"),
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TokenKind {
    Newline,
    Ws,
    Word,
    Cjk,
    Punct,
    Other,
}

fn is_cjk(ch: char) -> bool {
    matches!(
        ch as u32,
        0x1100..=0x11FF   // Hangul Jamo
            | 0x3001..=0x303F // CJK symbols and punctuation (not U+3000 ideographic space)
            | 0x3040..=0x30FF // Hiragana and Katakana
            | 0x3130..=0x318F // Hangul Compatibility Jamo
            | 0x3400..=0x4DBF // CJK Extension A
            | 0x4E00..=0x9FFF // CJK Unified Ideographs
            | 0xAC00..=0xD7A3 // Hangul Syllables
            | 0xFF66..=0xFFDC // Halfwidth Katakana
    )
}

fn is_ascii_word(ch: char) -> bool {
    ch.is_ascii_alphanumeric() || ch == '_'
}

fn is_ascii_punct(ch: char) -> bool {
    matches!(ch as u32,
        0x21..=0x2F | 0x3A..=0x40 | 0x5B..=0x60 | 0x7B..=0x7E)
}

/// Split `text` into `(kind, slice)` diff units following `TOKEN_RE` alternation order:
/// newline, whitespace run, ASCII word run, single CJK/Hangul char, ASCII punctuation
/// run, any other single char.
pub fn token_spans(text: &str) -> Vec<(TokenKind, &str)> {
    let mut out = Vec::new();
    let bytes = text.as_bytes();
    let mut i = 0usize;
    let n = bytes.len();
    while i < n {
        let ch = text[i..].chars().next().unwrap();
        let start = i;
        let kind = if ch == '\n' {
            i += 1;
            TokenKind::Newline
        } else if is_py_space(ch) {
            i += ch.len_utf8();
            while i < n {
                let c = text[i..].chars().next().unwrap();
                if c != '\n' && is_py_space(c) {
                    i += c.len_utf8();
                } else {
                    break;
                }
            }
            TokenKind::Ws
        } else if is_ascii_word(ch) {
            i += 1;
            while i < n && is_ascii_word(text.as_bytes()[i] as char) {
                i += 1;
            }
            TokenKind::Word
        } else if is_cjk(ch) {
            i += ch.len_utf8();
            TokenKind::Cjk
        } else if is_ascii_punct(ch) {
            i += 1;
            while i < n && is_ascii_punct(text.as_bytes()[i] as char) {
                i += 1;
            }
            TokenKind::Punct
        } else {
            i += ch.len_utf8();
            TokenKind::Other
        };
        out.push((kind, &text[start..i]));
    }
    out
}

/// Split `text` into diff units: whitespace runs, ASCII words, CJK chars, punctuation runs.
pub fn tokenize(text: &str) -> Vec<&str> {
    token_spans(text).into_iter().map(|(_, s)| s).collect()
}

/// Heuristic-v1 token estimate (rounded half up per document).
/// Every rule contributes a multiple of 0.25, so the sum is accumulated in
/// exact quarter-token integers and `floor(total + 0.5)` is `(quarters + 2) / 4`.
pub fn estimate_tokens(text: &str) -> i64 {
    let mut quarters: i64 = 0;
    for (kind, tok) in token_spans(text) {
        let len = tok.chars().count() as i64;
        quarters += match kind {
            TokenKind::Word => {
                let c = ((len + 3) / 4).max(1);
                c * 4
            }
            TokenKind::Cjk => 3,
            TokenKind::Punct => ((len + 1) / 2) * 4,
            TokenKind::Newline | TokenKind::Other => 4,
            TokenKind::Ws => 0,
        };
    }
    (quarters + 2) / 4
}

/// A JSON-serialisable description of the estimator, attached to every report.
pub fn token_estimate_info() -> JsonValue {
    let rules = TOKEN_RULES
        .iter()
        .map(|(k, v)| (k.to_string(), JsonValue::str(v)))
        .collect();
    JsonValue::obj(vec![
        ("method", JsonValue::str(TOKEN_METHOD)),
        ("rules", JsonValue::Object(rules)),
        ("disclaimer", JsonValue::str(TOKEN_DISCLAIMER)),
    ])
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DocStats {
    pub path: String,
    pub lines: usize,
    pub chars: usize,
    pub words: usize,
    pub tokens: i64,
}

/// Line, character, word and token counts for one document.
pub fn text_stats(path: &str, text: &str) -> DocStats {
    DocStats {
        path: path.to_string(),
        lines: py_splitlines(text).len(),
        chars: text.chars().count(),
        words: py_split_ws(text).len(),
        tokens: estimate_tokens(text),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn token_rules_match_v01_examples() {
        assert_eq!(estimate_tokens(""), 0);
        assert_eq!(estimate_tokens("hi"), 1);
        assert_eq!(estimate_tokens("hello"), 2);
        assert_eq!(estimate_tokens("abcdefgh"), 2);
        assert_eq!(estimate_tokens("hello world"), 4);
        assert_eq!(estimate_tokens("안녕하세요"), 4);
        assert_eq!(estimate_tokens("안녕"), 2);
        assert_eq!(estimate_tokens("가"), 1);
        assert_eq!(estimate_tokens("안녕하세요 hello"), 6);
        assert_eq!(estimate_tokens("\n"), 1);
        assert_eq!(estimate_tokens("a\nb"), 3);
        assert_eq!(estimate_tokens("    "), 0);
        assert_eq!(estimate_tokens("->"), 1);
        assert_eq!(estimate_tokens("..."), 2);
        assert_eq!(estimate_tokens("!!!!"), 2);
        assert_eq!(estimate_tokens("😀"), 1);
        assert_eq!(estimate_tokens("😀😀"), 2);
    }

    #[test]
    fn tokenize_splits_korean_into_single_characters() {
        assert_eq!(
            tokenize("가나 ab `code`"),
            vec!["가", "나", " ", "ab", " ", "`", "code", "`"]
        );
    }

    #[test]
    fn text_stats_counts_lines_chars_words_tokens() {
        let stats = text_stats("a.md", "hello world\n안녕 하세요\n");
        assert_eq!(stats.lines, 2);
        assert_eq!(stats.chars, 19);
        assert_eq!(stats.words, 4);
        assert_eq!(stats.tokens, estimate_tokens("hello world\n안녕 하세요\n"));
    }

    #[test]
    fn token_estimate_info_is_labelled_heuristic() {
        let info = token_estimate_info();
        match &info {
            JsonValue::Object(entries) => {
                assert_eq!(entries[0].0, "method");
                assert_eq!(entries[0].1, JsonValue::str("heuristic-v1"));
                assert_eq!(entries[1].0, "rules");
                assert_eq!(entries[2].0, "disclaimer");
            }
            _ => panic!("expected object"),
        }
    }
}
