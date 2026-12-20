/// Lightweight built-in English lexicon + Damerau-Levenshtein distance-1 correction.
const CORE_EN_WORDS: &[&str] = &[
    "the", "and", "that", "have", "for", "not", "with", "you", "this", "but",
    "from", "they", "say", "she", "will", "one", "all", "would", "there", "their",
    "what", "out", "about", "who", "get", "which", "when", "make", "can", "like",
    "time", "just", "know", "take", "people", "into", "year", "your", "good", "some",
    "hello", "world", "android", "rust", "github", "keyboard", "qiyu", "moonny",
    "thanks", "please", "sorry", "today", "tomorrow", "meeting", "project", "build",
];

fn damerau_levenshtein_le_1(a: &str, b: &str) -> bool {
    let ab = a.as_bytes();
    let bb = b.as_bytes();
    if ab == bb {
        return true;
    }
    let la = ab.len();
    let lb = bb.len();
    if la.abs_diff(lb) > 1 {
        return false;
    }
    if la == lb {
        let mut diffs = Vec::with_capacity(2);
        for i in 0..la {
            if ab[i] != bb[i] {
                diffs.push(i);
                if diffs.len() > 2 {
                    return false;
                }
            }
        }
        return diffs.len() == 1
            || (diffs.len() == 2
                && diffs[1] == diffs[0] + 1
                && ab[diffs[0]] == bb[diffs[1]]
                && ab[diffs[1]] == bb[diffs[0]]);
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
            return false;
        }
    }
    true
}

pub fn suggest_english(prefix: &str, limit: usize) -> Vec<String> {
    if prefix.is_empty() {
        return Vec::new();
    }
    let lower = prefix.to_ascii_lowercase();
    let mut out = Vec::new();
    for &w in CORE_EN_WORDS {
        if w.starts_with(&lower) {
            out.push(w.to_string());
            if out.len() >= limit {
                return out;
            }
        }
    }
    if out.len() < limit && lower.len() >= 3 {
        for &w in CORE_EN_WORDS {
            if !out.iter().any(|x| x == w) && damerau_levenshtein_le_1(&lower, w) {
                out.push(w.to_string());
                if out.len() >= limit {
                    break;
                }
            }
        }
    }
    out
}
