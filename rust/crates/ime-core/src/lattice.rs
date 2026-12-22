//! Pinyin word lattice + beam Viterbi decoder.
//!
//! Every valid syllable at every position becomes an edge (fuzzy variants included);
//! dictionary words are found by walking syllable edges with FST prefix pruning;
//! Viterbi then picks the best sentence(s), with user bigrams as the transition model.

use crate::double_pinyin::{pair_to_syllables, partial_for_key, Scheme};
use crate::fuzzy::FuzzyConfig;
use crate::syllable::{is_syllable_prefix, is_valid_syllable};

/// `build_base_dict.py` stores weights as `ln(1+freq) * 1800 + offset`.
pub const WEIGHT_SCALE: f32 = 1800.0;
/// Per-word cost (≈ ln of corpus size): makes longer words beat chains of single characters.
pub const WORD_COST: f32 = 16.0;
/// Extra cost for one-character words: prefers real words over chains of single characters.
pub const SINGLE_CHAR_COST: f32 = 0.0;
pub const BEAM: usize = 6;
pub const MAX_SYLLABLES_PER_WORD: usize = 6;
pub const PARTIAL_PENALTY: f32 = 2.5;
pub const LITERAL_SCORE: f32 = -14.0;
pub const MAX_LETTERS: usize = 48;

#[derive(Debug, Clone)]
pub struct Hit {
    pub word: String,
    /// Full dictionary key of the entry (differs from the typed key for prefix completions).
    pub key: String,
    /// Log-ish score (dictionary weight / WEIGHT_SCALE + habit boost).
    pub score: f32,
    pub user: bool,
}

pub trait WordSource {
    fn exact(&self, key: &str, limit: usize) -> Vec<Hit>;
    fn prefix(&self, key: &str, max_keys: usize, per_key: usize) -> Vec<Hit>;
    fn has_prefix(&self, key: &str) -> bool;
    fn bigram(&self, prev: &str, next: &str) -> f32;
}

#[derive(Debug, Clone)]
pub struct SylEdge {
    pub end: usize,
    pub syl: String,
    pub shown: String,
    pub penalty: f32,
    pub partial: bool,
}

pub struct Analysis {
    pub letters: Vec<char>,
    /// `raw_off[p]` = raw-buffer chars consumed once `p` letters are consumed.
    pub raw_off: Vec<usize>,
    pub edges: Vec<Vec<SylEdge>>,
}

impl Analysis {
    pub fn n(&self) -> usize {
        self.letters.len()
    }
}

pub fn analyze(raw: &str, scheme: Scheme, fuzzy: &FuzzyConfig) -> Analysis {
    let mut letters: Vec<char> = Vec::new();
    let mut brk: Vec<bool> = Vec::new();
    let mut raw_off: Vec<usize> = Vec::new();
    let mut pending_break = false;
    for (i, c) in raw.chars().enumerate() {
        if c == '\'' {
            pending_break = true;
        } else if c.is_ascii_alphabetic() && letters.len() < MAX_LETTERS {
            letters.push(c.to_ascii_lowercase());
            brk.push(pending_break);
            raw_off.push(i);
            pending_break = false;
        }
    }
    raw_off.push(raw.chars().count());
    let n = letters.len();
    let mut edges: Vec<Vec<SylEdge>> = vec![Vec::new(); n];

    let add_with_fuzzy = |list: &mut Vec<SylEdge>, end: usize, syl: String| {
        for (alt, pen) in fuzzy.expand_syllable(&syl) {
            list.push(SylEdge { end, syl: alt, shown: syl.clone(), penalty: pen, partial: false });
        }
        list.push(SylEdge { end, shown: syl.clone(), syl, penalty: 0.0, partial: false });
    };

    for i in 0..n {
        let mut list: Vec<SylEdge> = Vec::new();
        if scheme == Scheme::Full {
            for len in 1..=6usize {
                if i + len > n {
                    break;
                }
                if (i + 1..i + len).any(|k| brk[k]) {
                    break;
                }
                let s: String = letters[i..i + len].iter().collect();
                if is_valid_syllable(&s) {
                    add_with_fuzzy(&mut list, i + len, s);
                }
            }
            // trailing incomplete syllable (only valid at the very end of the input)
            let tail: String = letters[i..].iter().collect();
            if tail.len() <= 5
                && !(i + 1..n).any(|k| brk[k])
                && !is_valid_syllable(&tail)
                && is_syllable_prefix(&tail)
            {
                list.push(SylEdge { end: n, syl: tail.clone(), shown: tail, penalty: 0.0, partial: true });
            }
        } else {
            if i + 1 < n && !brk[i + 1] {
                for s in pair_to_syllables(scheme, letters[i], letters[i + 1]) {
                    add_with_fuzzy(&mut list, i + 2, s);
                }
            }
            if i + 1 == n {
                if let Some(p) = partial_for_key(letters[i]) {
                    list.push(SylEdge { end: n, syl: p.to_string(), shown: p.to_string(), penalty: 0.0, partial: true });
                }
            }
        }
        edges[i] = list;
    }
    Analysis { letters, raw_off, edges }
}

#[derive(Debug, Clone)]
pub struct WordEdge {
    pub end: usize,
    pub shown: String,
    pub hits: Vec<Hit>,
    pub partial: bool,
    pub penalty: f32,
}

pub fn build_word_edges(an: &Analysis, lex: &dyn WordSource) -> Vec<Vec<WordEdge>> {
    let n = an.n();
    let mut out: Vec<Vec<WordEdge>> = vec![Vec::new(); n];
    for start in 0..n {
        let mut acc = Vec::new();
        dfs(an, lex, start, start, "", "", 0, 0.0, &mut acc);
        out[start] = acc;
    }
    out
}

#[allow(clippy::too_many_arguments)]
fn dfs(
    an: &Analysis,
    lex: &dyn WordSource,
    start: usize,
    pos: usize,
    key: &str,
    shown: &str,
    depth: usize,
    pen: f32,
    out: &mut Vec<WordEdge>,
) {
    let n = an.n();
    for e in &an.edges[pos] {
        let new_key = if depth == 0 { e.syl.clone() } else { format!("{key}'{}", e.syl) };
        let new_shown = if depth == 0 { e.shown.clone() } else { format!("{shown}'{}", e.shown) };
        let new_pen = pen + e.penalty;
        if e.partial {
            let hits = lex.prefix(&new_key, 10, 3);
            if !hits.is_empty() {
                out.push(WordEdge { end: e.end, shown: new_shown, hits, partial: true, penalty: new_pen + PARTIAL_PENALTY });
            }
            continue;
        }
        let hits = lex.exact(&new_key, 10);
        if !hits.is_empty() {
            let _ = start;
            out.push(WordEdge { end: e.end, shown: new_shown.clone(), hits, partial: false, penalty: new_pen });
        }
        if depth + 1 < MAX_SYLLABLES_PER_WORD && e.end < n && lex.has_prefix(&format!("{new_key}'")) {
            dfs(an, lex, start, e.end, &new_key, &new_shown, depth + 1, new_pen, out);
        }
    }
}

#[derive(Debug, Clone)]
pub struct PathWord {
    pub word: String,
    pub key: String,
    pub shown: String,
    pub start: usize,
    pub end: usize,
    pub user: bool,
    pub literal: bool,
    pub partial: bool,
}

#[derive(Debug, Clone)]
pub struct Path {
    pub words: Vec<PathWord>,
    pub score: f32,
}

impl Path {
    pub fn text(&self) -> String {
        self.words.iter().map(|w| w.word.as_str()).collect()
    }
    pub fn has_literal(&self) -> bool {
        self.words.iter().any(|w| w.literal)
    }
    pub fn has_partial(&self) -> bool {
        self.words.iter().any(|w| w.partial)
    }
    pub fn preedit(&self) -> String {
        self.words.iter().map(|w| w.shown.as_str()).collect::<Vec<_>>().join("'")
    }
}

struct Node {
    score: f32,
    text: String,
    last: String,
    parent: Option<(usize, usize)>,
    word: Option<PathWord>,
}

pub fn viterbi(
    an: &Analysis,
    edges: &[Vec<WordEdge>],
    lex: &dyn WordSource,
    prev_word: Option<&str>,
) -> Vec<Path> {
    let n = an.n();
    if n == 0 {
        return Vec::new();
    }
    let mut beams: Vec<Vec<Node>> = (0..=n).map(|_| Vec::new()).collect();
    beams[0].push(Node {
        score: 0.0,
        text: String::new(),
        last: prev_word.unwrap_or("").to_string(),
        parent: None,
        word: None,
    });

    for i in 0..=n {
        // prune beam i
        {
            let beam = &mut beams[i];
            beam.sort_by(|a, b| b.score.total_cmp(&a.score));
            let mut seen = std::collections::HashSet::new();
            beam.retain(|nd| seen.insert(nd.text.clone()));
            beam.truncate(BEAM);
        }
        if i == n {
            break;
        }
        if beams[i].is_empty() {
            continue;
        }
        let mut pushes: Vec<(usize, Node)> = Vec::new();
        for we in &edges[i] {
            for hit in &we.hits {
                let single = if hit.word.chars().count() == 1 { SINGLE_CHAR_COST } else { 0.0 };
                let base = hit.score - WORD_COST - we.penalty - single;
                for (bi, node) in beams[i].iter().enumerate() {
                    let bg = if node.last.is_empty() { 0.0 } else { lex.bigram(&node.last, &hit.word) };
                    pushes.push((
                        we.end,
                        Node {
                            score: node.score + base + bg,
                            text: format!("{}{}", node.text, hit.word),
                            last: hit.word.clone(),
                            parent: Some((i, bi)),
                            word: Some(PathWord {
                                word: hit.word.clone(),
                                key: hit.key.clone(),
                                shown: we.shown.clone(),
                                start: i,
                                end: we.end,
                                user: hit.user,
                                literal: false,
                                partial: we.partial,
                            }),
                        },
                    ));
                }
            }
        }
        // literal pass-through keeps the lattice connected for any input
        let lit = an.letters[i].to_string();
        for (bi, node) in beams[i].iter().enumerate() {
            pushes.push((
                i + 1,
                Node {
                    score: node.score + LITERAL_SCORE,
                    text: format!("{}{}", node.text, lit),
                    last: String::new(),
                    parent: Some((i, bi)),
                    word: Some(PathWord {
                        word: lit.clone(),
                        key: String::new(),
                        shown: lit.clone(),
                        start: i,
                        end: i + 1,
                        user: false,
                        literal: true,
                        partial: false,
                    }),
                },
            ));
        }
        for (end, nd) in pushes {
            beams[end].push(nd);
        }
    }

    let mut paths = Vec::new();
    for (idx, node) in beams[n].iter().enumerate() {
        let mut words: Vec<PathWord> = Vec::new();
        let (mut pos, mut bi) = (n, idx);
        loop {
            let nd = &beams[pos][bi];
            if let Some(w) = &nd.word {
                words.push(w.clone());
            }
            match nd.parent {
                Some((pp, pb)) => {
                    pos = pp;
                    bi = pb;
                }
                None => break,
            }
        }
        words.reverse();
        paths.push(Path { words, score: node.score });
    }
    paths
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn analysis_handles_ambiguity_and_apostrophes() {
        let an = analyze("xian", Scheme::Full, &FuzzyConfig::default());
        let at0: Vec<&str> = an.edges[0].iter().map(|e| e.syl.as_str()).collect();
        assert!(at0.contains(&"xi") && at0.contains(&"xian"));
        let an = analyze("xi'an", Scheme::Full, &FuzzyConfig::default());
        assert_eq!(an.n(), 4);
        assert!(!an.edges[0].iter().any(|e| e.syl == "xian"));
        assert_eq!(an.raw_off[2], 3);
        assert_eq!(an.raw_off[4], 5);
    }

    #[test]
    fn partial_tail_detected() {
        let an = analyze("nih", Scheme::Full, &FuzzyConfig::default());
        assert!(an.edges[2].iter().any(|e| e.partial && e.syl == "h"));
        let an = analyze("zhon", Scheme::Full, &FuzzyConfig::default());
        assert!(an.edges[0].iter().any(|e| e.partial && e.syl == "zhon"));
    }
}
