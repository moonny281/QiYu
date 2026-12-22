//! English lexicon (frequency-ordered SCOWL subset, see `data/en_words.txt`) with
//! prefix completion and Damerau–Levenshtein ≤ 1 spelling correction.

use std::collections::HashSet;
use std::sync::OnceLock;

static RAW: &str = include_str!("../data/en_words.txt");

fn lexicon() -> &'static Vec<&'static str> {
    static LEX: OnceLock<Vec<&'static str>> = OnceLock::new();
    LEX.get_or_init(|| RAW.lines().map(str::trim).filter(|l| !l.is_empty()).collect())
}

fn known_set() -> &'static HashSet<&'static str> {
    static SET: OnceLock<HashSet<&'static str>> = OnceLock::new();
    SET.get_or_init(|| lexicon().iter().copied().collect())
}

pub fn is_known_word(word: &str) -> bool {
    known_set().contains(word.to_ascii_lowercase().as_str())
}

/// Classify a distance-1 Damerau–Levenshtein edit; `None` when the words differ by more.
/// 0 = transposition (most plausible typo), 1 = missing/extra letter, 2 = substitution.
fn edit_kind(a: &str, b: &str) -> Option<u8> {
    let ab = a.as_bytes();
    let bb = b.as_bytes();
    if ab == bb {
        return None;
    }
    let (la, lb) = (ab.len(), bb.len());
    if la.abs_diff(lb) > 1 {
        return None;
    }
    if la == lb {
        let diffs: Vec<usize> = (0..la).filter(|&i| ab[i] != bb[i]).collect();
        return match diffs.len() {
            1 => Some(2),
            2 if diffs[1] == diffs[0] + 1
                && ab[diffs[0]] == bb[diffs[1]]
                && ab[diffs[1]] == bb[diffs[0]] =>
            {
                Some(0)
            }
            _ => None,
        };
    }
    let (shorter, longer) = if la < lb { (ab, bb) } else { (bb, ab) };
    let (mut i, mut j, mut skipped) = (0, 0, false);
    while i < shorter.len() && j < longer.len() {
        if shorter[i] == longer[j] {
            i += 1;
            j += 1;
        } else if !skipped {
            skipped = true;
            j += 1;
        } else {
            return None;
        }
    }
    Some(1)
}

fn corrections(lower: &str, limit: usize) -> Vec<&'static str> {
    let mut found: Vec<(u8, usize, &'static str)> = lexicon()
        .iter()
        .enumerate()
        .filter_map(|(idx, &w)| edit_kind(lower, w).map(|k| (k, idx, w)))
        .collect();
    found.sort_by_key(|&(k, idx, _)| (k, idx));
    found.into_iter().take(limit).map(|(_, _, w)| w).collect()
}

/// Re-apply the capitalisation style the user typed (`Hel` -> `Hello`, `HEL` -> `HELLO`).
pub fn apply_case(typed: &str, candidate: &str) -> String {
    let mut chars = typed.chars();
    let first_upper = chars.next().map(|c| c.is_ascii_uppercase()).unwrap_or(false);
    let rest_has_upper = chars.any(|c| c.is_ascii_uppercase());
    let letters = typed.chars().filter(|c| c.is_ascii_alphabetic()).count();
    if first_upper && rest_has_upper && letters >= 2 {
        candidate.to_ascii_uppercase()
    } else if first_upper {
        let mut cs = candidate.chars();
        match cs.next() {
            Some(f) => f.to_ascii_uppercase().to_string() + cs.as_str(),
            None => String::new(),
        }
    } else {
        candidate.to_string()
    }
}

/// Completions first, then (if the typed word looks misspelled) distance-1 corrections.
pub fn suggest_english(typed: &str, limit: usize) -> Vec<String> {
    if typed.is_empty() || limit == 0 {
        return Vec::new();
    }
    let lower = typed.to_ascii_lowercase();
    let mut out: Vec<String> = Vec::new();

    for &w in lexicon() {
        if w.len() > lower.len() && w.starts_with(&lower) {
            out.push(apply_case(typed, w));
            if out.len() >= limit {
                return out;
            }
        }
    }
    if out.len() < limit && lower.len() >= 3 && !is_known_word(&lower) {
        for w in corrections(&lower, limit) {
            let cand = apply_case(typed, w);
            if !out.contains(&cand) {
                out.push(cand);
                if out.len() >= limit {
                    break;
                }
            }
        }
    }
    out
}

/// A confident auto-correction for the space key: only for unknown words of length ≥ 3
/// that have exactly one best distance-1 neighbour in the (frequency-ordered) lexicon.
pub fn best_correction(typed: &str) -> Option<String> {
    let lower = typed.to_ascii_lowercase();
    if lower.len() < 3 || is_known_word(&lower) || lower.contains('\'') {
        return None;
    }
    corrections(&lower, 1).first().map(|w| apply_case(typed, w))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn completes_and_corrects() {
        assert!(suggest_english("hel", 8).iter().any(|w| w == "hello"));
        assert_eq!(best_correction("teh").as_deref(), Some("the"));
        assert!(best_correction("hello").is_none());
        assert_eq!(apply_case("Hel", "hello"), "Hello");
        assert_eq!(apply_case("HEL", "hello"), "HELLO");
        assert!(is_known_word("keyboard"));
    }
}
