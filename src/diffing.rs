//! Line-level and word/character-level diffing (port of v0.1.0 `diffing.py`).

use crate::difflib::{self, OpTag};
use crate::pytext::py_strip;
use crate::tokens::tokenize;

pub const KIND_EQUAL: &str = "equal";
pub const KIND_ADDED: &str = "added";
pub const KIND_REMOVED: &str = "removed";
pub const KIND_MODIFIED: &str = "modified";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Op {
    Equal,
    Delete,
    Insert,
}

impl Op {
    pub fn as_str(self) -> &'static str {
        match self {
            Op::Equal => "equal",
            Op::Delete => "delete",
            Op::Insert => "insert",
        }
    }
}

/// Two lines in a replace block are paired as a *modification* when their similarity ratio is >= this.
pub const PAIR_THRESHOLD: f64 = 0.4;
/// A replaced single ASCII word is refined into character-level highlights when its ratio is >= this.
pub const WORD_REFINE_THRESHOLD: f64 = 0.6;

fn is_word_all(text: &str) -> bool {
    !text.is_empty() && text.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Span {
    pub op: Op,
    pub text: String,
}

impl Span {
    fn new(op: Op, text: &str) -> Span {
        Span {
            op,
            text: text.to_string(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DiffLine {
    pub kind: &'static str,
    pub old_no: Option<usize>,
    pub new_no: Option<usize>,
    pub old_text: Option<String>,
    pub new_text: Option<String>,
    /// Only populated for `modified` lines: ordered equal/delete/insert spans
    /// covering both the old and the new text.
    pub inline: Vec<Span>,
}

impl DiffLine {
    pub fn old_spans(&self) -> Vec<Span> {
        side_spans(&self.inline, true)
    }

    pub fn new_spans(&self) -> Vec<Span> {
        side_spans(&self.inline, false)
    }
}

fn merge(spans: Vec<Span>) -> Vec<Span> {
    let mut merged: Vec<Span> = Vec::new();
    for span in spans {
        if span.text.is_empty() {
            continue;
        }
        if let Some(last) = merged.last_mut() {
            if last.op == span.op {
                last.text.push_str(&span.text);
                continue;
            }
        }
        merged.push(span);
    }
    merged
}

fn side_spans(inline: &[Span], keep_deletes: bool) -> Vec<Span> {
    let wanted = if keep_deletes { Op::Delete } else { Op::Insert };
    let mut out: Vec<Span> = Vec::new();
    for span in inline {
        if span.op == Op::Equal || span.op == wanted {
            out.push(span.clone());
        }
    }
    merge(out)
}

fn refine_word_replace(old_tokens: &[&str], new_tokens: &[&str]) -> Option<Vec<Span>> {
    if old_tokens.len() != 1 || new_tokens.len() != 1 {
        return None;
    }
    let old = old_tokens[0];
    let new = new_tokens[0];
    if !(is_word_all(old) && is_word_all(new)) {
        return None;
    }
    let old_chars: Vec<char> = old.chars().collect();
    let new_chars: Vec<char> = new.chars().collect();
    if difflib::ratio(&old_chars, &new_chars) < WORD_REFINE_THRESHOLD {
        return None;
    }
    let mut spans: Vec<Span> = Vec::new();
    for (tag, i1, i2, j1, j2) in difflib::opcodes(&old_chars, &new_chars) {
        let old_slice: String = old_chars[i1..i2].iter().collect();
        let new_slice: String = new_chars[j1..j2].iter().collect();
        match tag {
            OpTag::Equal => spans.push(Span::new(Op::Equal, &old_slice)),
            OpTag::Delete => spans.push(Span::new(Op::Delete, &old_slice)),
            OpTag::Insert => spans.push(Span::new(Op::Insert, &new_slice)),
            OpTag::Replace => {
                spans.push(Span::new(Op::Delete, &old_slice));
                spans.push(Span::new(Op::Insert, &new_slice));
            }
        }
    }
    Some(spans)
}

/// Word/character-level diff of two lines as ordered equal/delete/insert spans.
pub fn inline_diff(old: &str, new: &str) -> Vec<Span> {
    let a = tokenize(old);
    let b = tokenize(new);
    let mut ops: Vec<Span> = Vec::new();
    for (tag, i1, i2, j1, j2) in difflib::opcodes(&a, &b) {
        match tag {
            OpTag::Equal => ops.push(Span::new(Op::Equal, &a[i1..i2].concat())),
            OpTag::Delete => ops.push(Span::new(Op::Delete, &a[i1..i2].concat())),
            OpTag::Insert => ops.push(Span::new(Op::Insert, &b[j1..j2].concat())),
            OpTag::Replace => {
                let old_tokens = &a[i1..i2];
                let new_tokens = &b[j1..j2];
                match refine_word_replace(old_tokens, new_tokens) {
                    Some(refined) => ops.extend(refined),
                    None => {
                        ops.push(Span::new(Op::Delete, &old_tokens.concat()));
                        ops.push(Span::new(Op::Insert, &new_tokens.concat()));
                    }
                }
            }
        }
    }
    merge(ops)
}

/// Similarity ratio of two lines in `[0, 1]`; blank lines only match identical blank lines.
pub fn line_similarity(old: &str, new: &str) -> f64 {
    if old == new {
        return 1.0;
    }
    if py_strip(old).is_empty() || py_strip(new).is_empty() {
        return 0.0;
    }
    let a: Vec<char> = old.chars().collect();
    let b: Vec<char> = new.chars().collect();
    difflib::ratio(&a, &b)
}

/// Order-preserving pairing of lines in a replace block, maximising total similarity.
pub fn align_block(old_block: &[&str], new_block: &[&str]) -> Vec<(usize, usize)> {
    let n = old_block.len();
    let m = new_block.len();
    let mut sim = vec![vec![0.0f64; m]; n];
    for i in 0..n {
        for j in 0..m {
            let ratio = line_similarity(old_block[i], new_block[j]);
            if ratio >= PAIR_THRESHOLD {
                sim[i][j] = ratio;
            }
        }
    }

    let mut dp = vec![vec![0.0f64; m + 1]; n + 1];
    for i in 1..=n {
        for j in 1..=m {
            let mut best = if dp[i - 1][j] >= dp[i][j - 1] {
                dp[i - 1][j]
            } else {
                dp[i][j - 1]
            };
            if sim[i - 1][j - 1] > 0.0 {
                let cand = dp[i - 1][j - 1] + sim[i - 1][j - 1];
                if cand > best {
                    best = cand;
                }
            }
            dp[i][j] = best;
        }
    }

    let mut pairs: Vec<(usize, usize)> = Vec::new();
    let mut i = n;
    let mut j = m;
    while i > 0 && j > 0 {
        if sim[i - 1][j - 1] > 0.0
            && (dp[i][j] - (dp[i - 1][j - 1] + sim[i - 1][j - 1])).abs() < 1e-12
        {
            pairs.push((i - 1, j - 1));
            i -= 1;
            j -= 1;
        } else if (dp[i][j] - dp[i - 1][j]).abs() < 1e-12 {
            i -= 1;
        } else {
            j -= 1;
        }
    }
    pairs.reverse();
    pairs
}

fn replace_block(
    old_block: &[&str],
    new_block: &[&str],
    old_offset: usize,
    new_offset: usize,
) -> Vec<DiffLine> {
    let pairs = align_block(old_block, new_block);
    let mut out: Vec<DiffLine> = Vec::new();
    let mut old_i = 0usize;
    let mut new_i = 0usize;
    let mut all_pairs = pairs;
    all_pairs.push((old_block.len(), new_block.len()));
    for (pair_i, pair_j) in all_pairs {
        for (k, text) in old_block.iter().enumerate().take(pair_i).skip(old_i) {
            out.push(DiffLine {
                kind: KIND_REMOVED,
                old_no: Some(old_offset + k + 1),
                new_no: None,
                old_text: Some((*text).to_string()),
                new_text: None,
                inline: Vec::new(),
            });
        }
        for (k, text) in new_block.iter().enumerate().take(pair_j).skip(new_i) {
            out.push(DiffLine {
                kind: KIND_ADDED,
                old_no: None,
                new_no: Some(new_offset + k + 1),
                old_text: None,
                new_text: Some((*text).to_string()),
                inline: Vec::new(),
            });
        }
        if pair_i < old_block.len() {
            let old_text = old_block[pair_i];
            let new_text = new_block[pair_j];
            out.push(DiffLine {
                kind: KIND_MODIFIED,
                old_no: Some(old_offset + pair_i + 1),
                new_no: Some(new_offset + pair_j + 1),
                old_text: Some(old_text.to_string()),
                new_text: Some(new_text.to_string()),
                inline: inline_diff(old_text, new_text),
            });
        }
        old_i = pair_i + 1;
        new_i = pair_j + 1;
    }
    out
}

/// Diff two lists of lines into equal / added / removed / modified rows (in document order).
pub fn diff_lines(old_lines: &[&str], new_lines: &[&str]) -> Vec<DiffLine> {
    let mut out: Vec<DiffLine> = Vec::new();
    for (tag, i1, i2, j1, j2) in difflib::opcodes(old_lines, new_lines) {
        match tag {
            OpTag::Equal => {
                for offset in 0..(i2 - i1) {
                    out.push(DiffLine {
                        kind: KIND_EQUAL,
                        old_no: Some(i1 + offset + 1),
                        new_no: Some(j1 + offset + 1),
                        old_text: Some(old_lines[i1 + offset].to_string()),
                        new_text: Some(new_lines[j1 + offset].to_string()),
                        inline: Vec::new(),
                    });
                }
            }
            OpTag::Delete => {
                for (i, text) in old_lines.iter().enumerate().take(i2).skip(i1) {
                    out.push(DiffLine {
                        kind: KIND_REMOVED,
                        old_no: Some(i + 1),
                        new_no: None,
                        old_text: Some((*text).to_string()),
                        new_text: None,
                        inline: Vec::new(),
                    });
                }
            }
            OpTag::Insert => {
                for (j, text) in new_lines.iter().enumerate().take(j2).skip(j1) {
                    out.push(DiffLine {
                        kind: KIND_ADDED,
                        old_no: None,
                        new_no: Some(j + 1),
                        old_text: None,
                        new_text: Some((*text).to_string()),
                        inline: Vec::new(),
                    });
                }
            }
            OpTag::Replace => {
                out.extend(replace_block(
                    &old_lines[i1..i2],
                    &new_lines[j1..j2],
                    i1,
                    j1,
                ));
            }
        }
    }
    out
}

/// Count rows per kind, always including all four keys.
pub fn count_kinds(lines: &[DiffLine]) -> (usize, usize, usize, usize) {
    let mut equal = 0;
    let mut added = 0;
    let mut removed = 0;
    let mut modified = 0;
    for line in lines {
        match line.kind {
            KIND_EQUAL => equal += 1,
            KIND_ADDED => added += 1,
            KIND_REMOVED => removed += 1,
            _ => modified += 1,
        }
    }
    (equal, added, removed, modified)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn kinds(lines: &[DiffLine]) -> Vec<&'static str> {
        lines.iter().map(|l| l.kind).collect()
    }

    fn pairs(spans: &[Span]) -> Vec<(&'static str, &str)> {
        spans
            .iter()
            .map(|s| (s.op.as_str(), s.text.as_str()))
            .collect()
    }

    #[test]
    fn identical_documents_are_all_equal() {
        let lines = ["a", "b", "c"];
        let result = diff_lines(&lines, &lines);
        assert_eq!(kinds(&result), vec![KIND_EQUAL; 3]);
        assert_eq!(count_kinds(&result), (3, 0, 0, 0));
        assert_eq!(result[0].old_no, Some(1));
        assert_eq!(result[0].new_no, Some(1));
    }

    #[test]
    fn pure_insert_and_delete() {
        let added = diff_lines(&["a", "c"], &["a", "b", "c"]);
        assert_eq!(kinds(&added), vec![KIND_EQUAL, KIND_ADDED, KIND_EQUAL]);
        assert_eq!(added[1].old_no, None);
        assert_eq!(added[1].new_no, Some(2));
        assert_eq!(added[1].old_text, None);
        assert_eq!(added[1].new_text.as_deref(), Some("b"));

        let removed = diff_lines(&["a", "b", "c"], &["a", "c"]);
        assert_eq!(kinds(&removed), vec![KIND_EQUAL, KIND_REMOVED, KIND_EQUAL]);
        assert_eq!(removed[1].old_no, Some(2));
        assert_eq!(removed[1].new_no, None);
        assert_eq!(removed[1].old_text.as_deref(), Some("b"));
        assert_eq!(removed[1].new_text, None);
    }

    #[test]
    fn modified_line_pairs_similar_lines() {
        let result = diff_lines(
            &["hello world", "keep me"],
            &["hello brave world", "keep me"],
        );
        assert_eq!(kinds(&result), vec![KIND_MODIFIED, KIND_EQUAL]);
        let m = &result[0];
        assert_eq!((m.old_no, m.new_no), (Some(1), Some(1)));
        assert_eq!(m.old_text.as_deref(), Some("hello world"));
        assert_eq!(m.new_text.as_deref(), Some("hello brave world"));
        assert_eq!(
            pairs(&m.inline),
            vec![
                ("equal", "hello "),
                ("insert", "brave "),
                ("equal", "world")
            ]
        );
        assert_eq!(pairs(&m.old_spans()), vec![("equal", "hello world")]);
        assert_eq!(
            pairs(&m.new_spans()),
            vec![
                ("equal", "hello "),
                ("insert", "brave "),
                ("equal", "world")
            ]
        );
    }

    #[test]
    fn dissimilar_lines_are_removed_and_added() {
        let result = diff_lines(&["zzzz"], &["qqqq"]);
        assert_eq!(kinds(&result), vec![KIND_REMOVED, KIND_ADDED]);
    }

    #[test]
    fn korean_inline_diff_is_character_level() {
        let result = diff_lines(
            &["한국어로 질문하면 친절하게 답하세요."],
            &["한국어로 질문하면 정중하게 답하세요."],
        );
        assert_eq!(kinds(&result), vec![KIND_MODIFIED]);
        let inline = pairs(&result[0].inline);
        assert!(inline.contains(&("delete", "친절")));
        assert!(inline.contains(&("insert", "정중")));
    }

    #[test]
    fn similar_ascii_word_is_refined_to_characters() {
        let result = diff_lines(
            &["use the configuration file"],
            &["use the configurations file"],
        );
        assert_eq!(
            pairs(&result[0].inline),
            vec![
                ("equal", "use the configuration"),
                ("insert", "s"),
                ("equal", " file"),
            ]
        );
    }

    #[test]
    fn dissimilar_ascii_word_replacement_is_whole_word() {
        let result = diff_lines(&["be brief now"], &["be thorough now"]);
        assert_eq!(
            pairs(&result[0].inline),
            vec![
                ("equal", "be "),
                ("delete", "brief"),
                ("insert", "thorough"),
                ("equal", " now"),
            ]
        );
    }

    #[test]
    fn whitespace_only_change() {
        assert_eq!(
            pairs(&inline_diff("a  b", "a b")),
            vec![
                ("equal", "a"),
                ("delete", "  "),
                ("insert", " "),
                ("equal", "b"),
            ]
        );
    }

    #[test]
    fn replace_block_pairs_in_order_and_keeps_unpaired_lines() {
        let old = [
            "alpha beta gamma",
            "totally unrelated zebra",
            "omega omega omega",
        ];
        let new = ["alpha beta gamma!", "omega omega omega?"];
        let result = diff_lines(&old, &new);
        assert_eq!(
            kinds(&result),
            vec![KIND_MODIFIED, KIND_REMOVED, KIND_MODIFIED]
        );
        assert_eq!(result[1].old_no, Some(2));
        assert_eq!(
            result[1].old_text.as_deref(),
            Some("totally unrelated zebra")
        );
        assert_eq!((result[2].old_no, result[2].new_no), (Some(3), Some(2)));
        assert_eq!(count_kinds(&result), (0, 0, 1, 2));
    }

    #[test]
    fn align_block_preserves_order_and_never_crosses() {
        let old = ["aaa bbb ccc", "xxx yyy zzz"];
        let pairs = align_block(&old, &["xxx yyy zzz.", "aaa bbb ccc."]);
        assert_eq!(pairs.len(), 1);
        assert!(pairs[0] == (0, 1) || pairs[0] == (1, 0));
        let same_order = align_block(&old, &["aaa bbb ccc.", "xxx yyy zzz."]);
        assert_eq!(same_order, vec![(0, 0), (1, 1)]);
    }

    #[test]
    fn blank_lines_in_similarity() {
        assert_eq!(line_similarity("", ""), 1.0);
        assert_eq!(line_similarity("", "text"), 0.0);
        assert_eq!(line_similarity("   ", "text"), 0.0);
        assert_eq!(line_similarity("abc", "abc"), 1.0);
        let r = line_similarity("hello world", "hello brave world");
        assert!(r > 0.0 && r < 1.0);
    }

    #[test]
    fn empty_line_lists() {
        assert_eq!(
            kinds(&diff_lines(&[], &["a", "b"])),
            vec![KIND_ADDED, KIND_ADDED]
        );
        assert_eq!(kinds(&diff_lines(&["a"], &[])), vec![KIND_REMOVED]);
        assert!(diff_lines(&[], &[]).is_empty());
    }
}
