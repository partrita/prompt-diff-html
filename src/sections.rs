//! Split Markdown documents into heading-based sections for section-level token deltas.

use crate::pytext::{casefold, collapse_ws, py_splitlines, py_strip};

pub const PREAMBLE_TITLE: &str = "(preamble)";

/// Normalise line endings to LF so stats and diffs are platform-independent.
pub fn normalize_text(text: &str) -> String {
    text.replace("\r\n", "\n").replace('\r', "\n")
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Section {
    pub level: usize,
    pub title: String,
    pub key: String,
    pub heading_line: String,
    pub body: String,
    pub line_count: usize,
}

impl Section {
    pub fn display(&self) -> String {
        if self.level == 0 {
            PREAMBLE_TITLE.to_string()
        } else {
            format!("{} {}", "#".repeat(self.level), self.title)
        }
    }
}

pub fn heading_key(title: &str) -> String {
    casefold(&collapse_ws(title))
}

/// Match `FENCE_RE = ^ {0,3}(`{3,}|~{3,})` at the start of `line`; returns the run.
fn match_fence(line: &str) -> Option<&str> {
    let bytes = line.as_bytes();
    let mut i = 0usize;
    while i < bytes.len() && i < 3 && bytes[i] == b' ' {
        i += 1;
    }
    let rest = &line[i..];
    let ch = rest.as_bytes().first().copied();
    if ch != Some(b'`') && ch != Some(b'~') {
        return None;
    }
    let c = ch.unwrap();
    let mut j = 0usize;
    while j < rest.len() && rest.as_bytes()[j] == c {
        j += 1;
    }
    if j < 3 {
        return None;
    }
    Some(&rest[..j])
}

/// Match `HEADING_RE = ^ {0,3}(#{1,6})[ \t]+(.*?)(?:[ \t]+#+)?[ \t]*$`.
/// Returns `(level, title)` where the title is already `.strip()`-ed like v0.1.0.
fn match_heading(line: &str) -> Option<(usize, String)> {
    let bytes = line.as_bytes();
    let mut i = 0usize;
    while i < bytes.len() && i < 3 && bytes[i] == b' ' {
        i += 1;
    }
    let hash_start = i;
    while i < bytes.len() && bytes[i] == b'#' {
        i += 1;
    }
    let level = i - hash_start;
    if level == 0 || level > 6 {
        return None;
    }
    // `[ \t]+`
    let ws_start = i;
    while i < bytes.len() && (bytes[i] == b' ' || bytes[i] == b'\t') {
        i += 1;
    }
    if i == ws_start {
        return None;
    }
    let rest = &line[i..];
    // Earliest split of `rest` into `(.*?)` + `(?:[ \t]+#+)?` + `[ \t]*$`.
    let trimmed = rest.trim_end_matches([' ', '\t']);
    let trimmed_bytes = trimmed.as_bytes();
    let mut hash_run_start = trimmed_bytes.len();
    while hash_run_start > 0 && trimmed_bytes[hash_run_start - 1] == b'#' {
        hash_run_start -= 1;
    }
    let title = if hash_run_start < trimmed_bytes.len() && hash_run_start > 0 {
        // There is a trailing `#+` run; split at the earliest index whose suffix is
        // `[ \t]+#+`: the start of the whitespace run right before the hashes.
        let mut q = hash_run_start;
        while q > 0 && (trimmed_bytes[q - 1] == b' ' || trimmed_bytes[q - 1] == b'\t') {
            q -= 1;
        }
        if q < hash_run_start {
            &trimmed[..q]
        } else {
            trimmed
        }
    } else {
        trimmed
    };
    Some((level, py_strip(title).to_string()))
}

/// Split `text` at ATX headings, ignoring lines inside fenced code blocks.
pub fn split_sections(text: &str) -> Vec<Section> {
    let normalized = normalize_text(text);
    let lines = py_splitlines(&normalized);
    if lines.is_empty() {
        return Vec::new();
    }

    let mut marks: Vec<(usize, usize, String)> = Vec::new();
    let mut fence_char: Option<u8> = None;
    let mut fence_len = 0usize;
    for (idx, line) in lines.iter().enumerate() {
        if let Some(run) = match_fence(line) {
            let c = run.as_bytes()[0];
            if fence_char.is_none() {
                fence_char = Some(c);
                fence_len = run.len();
            } else if Some(c) == fence_char && run.len() >= fence_len && py_strip(line) == run {
                fence_char = None;
                fence_len = 0;
            }
            continue;
        }
        if fence_char.is_some() {
            continue;
        }
        if let Some((level, title)) = match_heading(line) {
            marks.push((idx, level, title));
        }
    }

    let mut starts: Vec<(isize, usize, String, String)> =
        vec![(-1, 0, PREAMBLE_TITLE.to_string(), String::new())];
    for (idx, level, title) in &marks {
        starts.push((
            *idx as isize,
            *level,
            title.clone(),
            lines[*idx].to_string(),
        ));
    }

    let mut counts: Vec<(String, usize)> = Vec::new();
    let mut sections: Vec<Section> = Vec::new();
    for pos in 0..starts.len() {
        let (start, level, title, heading_line) = starts[pos].clone();
        let end = if pos + 1 < starts.len() {
            starts[pos + 1].0 as usize
        } else {
            lines.len()
        };
        let mut body_lines: Vec<&str> = if start >= 0 {
            lines[start as usize..end].to_vec()
        } else {
            lines[..end].to_vec()
        };
        while let Some(last) = body_lines.last() {
            if py_strip(last).is_empty() {
                body_lines.pop();
            } else {
                break;
            }
        }
        if body_lines.is_empty() {
            continue;
        }
        let body = body_lines.join("\n");
        let base = if level == 0 {
            PREAMBLE_TITLE.to_string()
        } else {
            heading_key(&title)
        };
        let count = match counts.iter_mut().find(|(k, _)| *k == base) {
            Some(slot) => {
                slot.1 += 1;
                slot.1
            }
            None => {
                counts.push((base.clone(), 1));
                1
            }
        };
        let key = if count == 1 {
            base
        } else {
            format!("{}#{}", base, count)
        };
        sections.push(Section {
            level,
            title,
            key,
            heading_line,
            body,
            line_count: body_lines.len(),
        });
    }
    sections
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_document_has_no_sections() {
        assert!(split_sections("").is_empty());
        assert!(split_sections("\n\n   \n").is_empty());
    }

    #[test]
    fn preamble_and_headings() {
        let text = "intro line\n\n# Title\nbody\n## Sub\ndeep\n";
        let sections = split_sections(text);
        let view: Vec<(usize, &str, &str)> = sections
            .iter()
            .map(|s| (s.level, s.title.as_str(), s.key.as_str()))
            .collect();
        assert_eq!(
            view,
            vec![
                (0, PREAMBLE_TITLE, PREAMBLE_TITLE),
                (1, "Title", "title"),
                (2, "Sub", "sub"),
            ]
        );
        assert_eq!(sections[0].body, "intro line");
        assert_eq!(sections[1].body, "# Title\nbody");
        assert_eq!(sections[2].body, "## Sub\ndeep");
        assert_eq!(sections[1].line_count, 2);
        assert_eq!(sections[1].display(), "# Title");
        assert_eq!(sections[0].display(), PREAMBLE_TITLE);
    }

    #[test]
    fn headings_inside_fences_are_ignored() {
        let text = "# Real\n```python\n# not a heading\n## also not\na = 1\n```\n## After\nbody\n";
        let sections = split_sections(text);
        let titles: Vec<&str> = sections.iter().map(|s| s.title.as_str()).collect();
        assert_eq!(titles, vec!["Real", "After"]);
        assert!(sections[0].body.contains("# not a heading"));
        assert!(sections[0].body.ends_with("```"));
    }

    #[test]
    fn tilde_and_four_backtick_fences() {
        let text = "# A\n~~~\n# nope\n~~~\n````md\n```\n# nope2\n```\n````\n## B\nok\n";
        let sections = split_sections(text);
        let titles: Vec<&str> = sections.iter().map(|s| s.title.as_str()).collect();
        assert_eq!(titles, vec!["A", "B"]);
    }

    #[test]
    fn heading_needs_space_and_at_most_six_hashes() {
        let text = "#hashtag\n####### seven\n## ok\n";
        let sections = split_sections(text);
        let view: Vec<(usize, &str)> = sections
            .iter()
            .map(|s| (s.level, s.title.as_str()))
            .collect();
        assert_eq!(view, vec![(0, PREAMBLE_TITLE), (2, "ok")]);
    }

    #[test]
    fn closing_hashes_are_stripped() {
        let sections = split_sections("## Title ##\nbody\n");
        assert_eq!(sections[0].title, "Title");
    }

    #[test]
    fn duplicate_headings_get_numbered_keys() {
        let text = "# Notes\none\n## notes\ntwo\n## Notes\nthree\n";
        let sections = split_sections(text);
        let view: Vec<(&str, &str)> = sections
            .iter()
            .map(|s| (s.title.as_str(), s.key.as_str()))
            .collect();
        assert_eq!(
            view,
            vec![
                ("Notes", "notes"),
                ("notes", "notes#2"),
                ("Notes", "notes#3")
            ]
        );
    }

    #[test]
    fn crlf_is_normalized_and_trailing_blanks_excluded() {
        let sections = split_sections("# Title\r\nbody\r\n");
        assert_eq!(sections[0].body, "# Title\nbody");
        assert!(!sections[0].body.contains('\r'));
        let sections = split_sections("# A\nbody\n\n\n## B\nb\n");
        assert_eq!(sections[0].body, "# A\nbody");
        assert_eq!(sections[0].line_count, 2);
        assert_eq!(sections[1].body, "## B\nb");
    }
}
