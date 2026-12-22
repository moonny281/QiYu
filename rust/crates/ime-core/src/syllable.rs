//! Mandarin syllable inventory used by the lattice builder.

use std::collections::HashSet;
use std::sync::OnceLock;

pub use crate::syllable_table::VALID_SYLLABLES;

/// Consonant initials (two-letter ones first so `zh` wins over `z`).
pub const INITIALS: [&str; 23] = [
    "zh", "ch", "sh", "b", "p", "m", "f", "d", "t", "n", "l", "g", "k", "h", "j", "q", "x", "r", "z",
    "c", "s", "y", "w",
];

pub fn is_valid_syllable(s: &str) -> bool {
    VALID_SYLLABLES.contains(s)
}

fn prefix_set() -> &'static HashSet<&'static str> {
    static SET: OnceLock<HashSet<&'static str>> = OnceLock::new();
    SET.get_or_init(|| {
        let mut set = HashSet::new();
        for syl in VALID_SYLLABLES.iter() {
            for end in 1..=syl.len() {
                set.insert(&syl[..end]);
            }
        }
        set
    })
}

/// `true` when `s` is a (possibly complete) prefix of some syllable, e.g. `zh`, `zhon`, `xia`.
pub fn is_syllable_prefix(s: &str) -> bool {
    !s.is_empty() && prefix_set().contains(s)
}

/// Split a syllable into (initial, final). Zero-initial syllables return an empty initial.
pub fn split_initial(syl: &str) -> (&str, &str) {
    for ini in INITIALS {
        if let Some(rest) = syl.strip_prefix(ini) {
            // `yi`, `wu`, `ya`… keep y/w as the initial; callers that care re-normalise.
            if !rest.is_empty() {
                return (ini, rest);
            }
        }
    }
    ("", syl)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn inventory_is_complete_enough() {
        for s in ["chuan", "chuai", "zhuang", "ei", "lve", "nv", "er", "xiong", "ju", "qu"] {
            assert!(is_valid_syllable(s), "{} missing", s);
        }
        assert!(!is_valid_syllable("xyz"));
        assert!(is_syllable_prefix("zhon"));
        assert!(is_syllable_prefix("zh"));
        assert!(!is_syllable_prefix("zq"));
    }

    #[test]
    fn splits_initials() {
        assert_eq!(split_initial("zhang"), ("zh", "ang"));
        assert_eq!(split_initial("an"), ("", "an"));
        assert_eq!(split_initial("xian"), ("x", "ian"));
    }
}
