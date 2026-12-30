//! Python `str` semantics needed for byte-identical output: Unicode whitespace,
//! `splitlines()`, `split()`, `strip()` and full `casefold()`.

use crate::casefold_table::CASEFOLD;

/// Python `str.isspace()` / regex `\s` for `str` patterns (CPython 3.12).
/// Rust's `char::is_whitespace` covers the Unicode `White_Space` property;
/// CPython additionally treats the information separators U+001C..U+001F as space.
pub fn is_py_space(ch: char) -> bool {
    ch.is_whitespace() || matches!(ch, '\u{1c}'..='\u{1f}')
}

fn is_line_break(ch: char) -> bool {
    matches!(
        ch,
        '\n' | '\r'
            | '\u{0b}'
            | '\u{0c}'
            | '\u{1c}'
            | '\u{1d}'
            | '\u{1e}'
            | '\u{85}'
            | '\u{2028}'
            | '\u{2029}'
    )
}

/// Python `str.splitlines()` (keeps no line endings; `\r\n` is one break).
pub fn py_splitlines(text: &str) -> Vec<&str> {
    let mut lines = Vec::new();
    let mut start = 0usize;
    let mut iter = text.char_indices().peekable();
    while let Some((idx, ch)) = iter.next() {
        if !is_line_break(ch) {
            continue;
        }
        lines.push(&text[start..idx]);
        let mut end = idx + ch.len_utf8();
        if ch == '\r' {
            if let Some(&(next_idx, '\n')) = iter.peek() {
                iter.next();
                end = next_idx + 1;
            }
        }
        start = end;
    }
    if start < text.len() {
        lines.push(&text[start..]);
    }
    lines
}

/// Python `str.split()` with no arguments: runs of Unicode whitespace, no empties.
pub fn py_split_ws(text: &str) -> Vec<&str> {
    let mut parts = Vec::new();
    let mut start: Option<usize> = None;
    for (idx, ch) in text.char_indices() {
        if is_py_space(ch) {
            if let Some(s) = start.take() {
                parts.push(&text[s..idx]);
            }
        } else if start.is_none() {
            start = Some(idx);
        }
    }
    if let Some(s) = start {
        parts.push(&text[s..]);
    }
    parts
}

/// Python `str.strip()` (Unicode whitespace on both ends).
pub fn py_strip(text: &str) -> &str {
    text.trim_matches(is_py_space)
}

/// Python `str.lstrip()`.
pub fn py_lstrip(text: &str) -> &str {
    text.trim_start_matches(is_py_space)
}

/// Python `str.rstrip()`.
pub fn py_rstrip(text: &str) -> &str {
    text.trim_end_matches(is_py_space)
}

/// Python `str.ljust(width)` (width counted in code points).
pub fn ljust_chars(text: &str, width: usize) -> String {
    let len = text.chars().count();
    if len >= width {
        text.to_string()
    } else {
        format!("{}{}", text, " ".repeat(width - len))
    }
}

/// Python `str.rjust(width)` (width counted in code points).
pub fn rjust_chars(text: &str, width: usize) -> String {
    let len = text.chars().count();
    if len >= width {
        text.to_string()
    } else {
        format!("{}{}", " ".repeat(width - len), text)
    }
}

/// Python `str.casefold()` — full Unicode case folding from CPython's table.
pub fn casefold(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for ch in text.chars() {
        let cp = ch as u32;
        if cp < 0x80 {
            // ASCII fast path: only A-Z change.
            if ch.is_ascii_uppercase() {
                out.push(ch.to_ascii_lowercase());
            } else {
                out.push(ch);
            }
            continue;
        }
        match CASEFOLD.binary_search_by_key(&cp, |&(code, _)| code) {
            Ok(idx) => out.push_str(CASEFOLD[idx].1),
            Err(_) => out.push(ch),
        }
    }
    out
}

/// Python `" ".join(text.split())`.
pub fn collapse_ws(text: &str) -> String {
    py_split_ws(text).join(" ")
}

/// Python `html.escape(text, quote=True)`.
pub fn html_escape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for ch in text.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#x27;"),
            _ => out.push(ch),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn splitlines_handles_all_python_breaks() {
        assert_eq!(py_splitlines(""), Vec::<&str>::new());
        assert_eq!(py_splitlines("a\nb"), vec!["a", "b"]);
        assert_eq!(py_splitlines("a\n"), vec!["a"]);
        assert_eq!(py_splitlines("\n"), vec![""]);
        assert_eq!(py_splitlines("a\r\nb\rc"), vec!["a", "b", "c"]);
        assert_eq!(py_splitlines("a\u{2028}b\u{85}c"), vec!["a", "b", "c"]);
    }

    #[test]
    fn split_and_strip_follow_python_whitespace() {
        assert_eq!(py_split_ws("  a\tb\n c  "), vec!["a", "b", "c"]);
        assert_eq!(py_split_ws(""), Vec::<&str>::new());
        assert_eq!(py_split_ws("a\u{00a0}b"), vec!["a", "b"]);
        assert_eq!(py_strip(" \t x \u{3000}"), "x");
        assert_eq!(py_rstrip("abc  "), "abc");
        assert_eq!(py_rstrip("abc"), "abc");
    }

    #[test]
    fn casefold_matches_python() {
        assert_eq!(casefold("Notes"), "notes");
        assert_eq!(casefold("STRASSE"), "strasse");
        assert_eq!(casefold("Straße"), "strasse");
        assert_eq!(casefold("한글 Title"), "한글 title");
        assert_eq!(casefold("ﬁ"), "fi");
    }

    #[test]
    fn html_escape_quotes_everything() {
        assert_eq!(
            html_escape("a < b & c > d \"q\" 's'"),
            "a &lt; b &amp; c &gt; d &quot;q&quot; &#x27;s&#x27;"
        );
    }
}
