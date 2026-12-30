//! Faithful port of CPython 3.12 `difflib.SequenceMatcher` with `autojunk=False`
//! and no junk predicate — the exact algorithm, tie-breaking and matching-block
//! collapsing used by v0.1.0's `difflib` calls.

use std::collections::HashMap;
use std::hash::Hash;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OpTag {
    Equal,
    Replace,
    Delete,
    Insert,
}

pub struct SequenceMatcher<'a, T: Eq + Hash> {
    a: &'a [T],
    b: &'a [T],
    b2j: HashMap<&'a T, Vec<u32>>,
}

impl<'a, T: Eq + Hash> SequenceMatcher<'a, T> {
    /// `SequenceMatcher(None, a, b, autojunk=False)`.
    pub fn new(a: &'a [T], b: &'a [T]) -> Self {
        let mut b2j: HashMap<&'a T, Vec<u32>> = HashMap::new();
        for (i, elt) in b.iter().enumerate() {
            b2j.entry(elt).or_default().push(i as u32);
        }
        SequenceMatcher { a, b, b2j }
    }

    /// `find_longest_match(alo, ahi, blo, bhi)` without junk (the junk extension
    /// passes in CPython are no-ops when no element is junk).
    pub fn find_longest_match(
        &self,
        alo: usize,
        ahi: usize,
        blo: usize,
        bhi: usize,
    ) -> (usize, usize, usize) {
        let mut besti = alo;
        let mut bestj = blo;
        let mut bestsize = 0usize;
        let m = bhi.saturating_sub(blo);
        // prev[t] holds the match length ending at b index (blo + t - 1); only
        // non-zero entries are cleared between rows.
        let mut prev: Vec<usize> = vec![0; m + 1];
        let mut cur: Vec<usize> = vec![0; m + 1];
        let mut prev_touched: Vec<usize> = Vec::new();
        for i in alo..ahi {
            let mut cur_touched: Vec<usize> = Vec::new();
            if let Some(js) = self.b2j.get(&self.a[i]) {
                let start = js.partition_point(|&j| (j as usize) < blo);
                for &j in &js[start..] {
                    let j = j as usize;
                    if j >= bhi {
                        break;
                    }
                    let t = j - blo + 1;
                    let k = prev[t - 1] + 1;
                    cur[t] = k;
                    cur_touched.push(t);
                    if k > bestsize {
                        besti = i + 1 - k;
                        bestj = j + 1 - k;
                        bestsize = k;
                    }
                }
            }
            for t in prev_touched {
                prev[t] = 0;
            }
            std::mem::swap(&mut prev, &mut cur);
            prev_touched = cur_touched;
        }
        (besti, bestj, bestsize)
    }

    /// `get_matching_blocks()` including the trailing `(len(a), len(b), 0)` sentinel.
    pub fn get_matching_blocks(&self) -> Vec<(usize, usize, usize)> {
        let la = self.a.len();
        let lb = self.b.len();
        let mut queue: Vec<(usize, usize, usize, usize)> = vec![(0, la, 0, lb)];
        let mut matching_blocks: Vec<(usize, usize, usize)> = Vec::new();
        while let Some((alo, ahi, blo, bhi)) = queue.pop() {
            let (i, j, k) = self.find_longest_match(alo, ahi, blo, bhi);
            if k > 0 {
                matching_blocks.push((i, j, k));
                if alo < i && blo < j {
                    queue.push((alo, i, blo, j));
                }
                if i + k < ahi && j + k < bhi {
                    queue.push((i + k, ahi, j + k, bhi));
                }
            }
        }
        matching_blocks.sort();
        let mut i1 = 0usize;
        let mut j1 = 0usize;
        let mut k1 = 0usize;
        let mut non_adjacent: Vec<(usize, usize, usize)> = Vec::new();
        for (i2, j2, k2) in matching_blocks {
            if i1 + k1 == i2 && j1 + k1 == j2 {
                k1 += k2;
            } else {
                if k1 > 0 {
                    non_adjacent.push((i1, j1, k1));
                }
                i1 = i2;
                j1 = j2;
                k1 = k2;
            }
        }
        if k1 > 0 {
            non_adjacent.push((i1, j1, k1));
        }
        non_adjacent.push((la, lb, 0));
        non_adjacent
    }

    /// `get_opcodes()` as `(tag, i1, i2, j1, j2)`.
    pub fn get_opcodes(&self) -> Vec<(OpTag, usize, usize, usize, usize)> {
        let mut answer = Vec::new();
        let mut i = 0usize;
        let mut j = 0usize;
        for (ai, bj, size) in self.get_matching_blocks() {
            let tag = if i < ai && j < bj {
                Some(OpTag::Replace)
            } else if i < ai {
                Some(OpTag::Delete)
            } else if j < bj {
                Some(OpTag::Insert)
            } else {
                None
            };
            if let Some(tag) = tag {
                answer.push((tag, i, ai, j, bj));
            }
            i = ai + size;
            j = bj + size;
            if size > 0 {
                answer.push((OpTag::Equal, ai, i, bj, j));
            }
        }
        answer
    }

    /// `ratio()`: `2.0 * matches / (len(a) + len(b))`, or 1.0 for two empty sequences.
    pub fn ratio(&self) -> f64 {
        let matches: usize = self.get_matching_blocks().iter().map(|&(_, _, k)| k).sum();
        let total = self.a.len() + self.b.len();
        if total > 0 {
            (2.0 * matches as f64) / total as f64
        } else {
            1.0
        }
    }
}

/// `SequenceMatcher(None, a, b, autojunk=False).get_opcodes()`.
pub fn opcodes<T: Eq + Hash>(a: &[T], b: &[T]) -> Vec<(OpTag, usize, usize, usize, usize)> {
    SequenceMatcher::new(a, b).get_opcodes()
}

/// `SequenceMatcher(None, a, b, autojunk=False).ratio()`.
pub fn ratio<T: Eq + Hash>(a: &[T], b: &[T]) -> f64 {
    SequenceMatcher::new(a, b).ratio()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ops(a: &str, b: &str) -> Vec<(OpTag, usize, usize, usize, usize)> {
        let av: Vec<char> = a.chars().collect();
        let bv: Vec<char> = b.chars().collect();
        opcodes(&av, &bv)
    }

    #[test]
    fn docstring_examples() {
        assert_eq!(
            ops("qabxcd", "abycdf"),
            vec![
                (OpTag::Delete, 0, 1, 0, 0),
                (OpTag::Equal, 1, 3, 0, 2),
                (OpTag::Replace, 3, 4, 2, 3),
                (OpTag::Equal, 4, 6, 3, 5),
                (OpTag::Insert, 6, 6, 5, 6),
            ]
        );
        let av: Vec<char> = "abxcd".chars().collect();
        let bv: Vec<char> = "abcd".chars().collect();
        let m = SequenceMatcher::new(&av, &bv);
        assert_eq!(
            m.get_matching_blocks(),
            vec![(0, 0, 2), (3, 2, 2), (5, 4, 0)]
        );
    }

    #[test]
    fn ratio_values() {
        let a: Vec<char> = "abcd".chars().collect();
        let b: Vec<char> = "bcde".chars().collect();
        assert_eq!(ratio(&a, &b), 0.75);
        let e: Vec<char> = vec![];
        assert_eq!(ratio(&e, &e), 1.0);
        let x: Vec<char> = "hello world".chars().collect();
        let y: Vec<char> = "hello brave world".chars().collect();
        let r = ratio(&x, &y);
        assert!((r - 22.0 / 28.0).abs() < 1e-15);
    }

    #[test]
    fn tie_breaking_prefers_earliest_i_then_j() {
        // "ab" occurs at b[0] and b[3]; the earliest a then earliest b wins.
        let a: Vec<char> = "xxabyy".chars().collect();
        let b: Vec<char> = "abzzab".chars().collect();
        let m = SequenceMatcher::new(&a, &b);
        assert_eq!(m.find_longest_match(0, a.len(), 0, b.len()), (2, 0, 2));
    }
}
