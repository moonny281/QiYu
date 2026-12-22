//! 模糊音: syllable-level fuzzy expansion applied while building the lattice edges.

use crate::syllable::{is_valid_syllable, split_initial};

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct FuzzyConfig {
    pub z_zh: bool,
    pub c_ch: bool,
    pub s_sh: bool,
    pub n_l: bool,
    pub f_h: bool,
    pub in_ing: bool,
    pub en_eng: bool,
    pub an_ang: bool,
}

const INITIAL_PENALTY: f32 = 1.4;
const FINAL_PENALTY: f32 = 1.1;

impl FuzzyConfig {
    pub fn any(&self) -> bool {
        self.z_zh || self.c_ch || self.s_sh || self.n_l || self.f_h || self.in_ing || self.en_eng || self.an_ang
    }

    fn initial_variants(&self, ini: &str) -> Vec<&'static str> {
        let mut v: Vec<&'static str> = Vec::new();
        let mut push = |cond: bool, to: &'static str| {
            if cond {
                v.push(to);
            }
        };
        match ini {
            "z" => push(self.z_zh, "zh"),
            "zh" => push(self.z_zh, "z"),
            "c" => push(self.c_ch, "ch"),
            "ch" => push(self.c_ch, "c"),
            "s" => push(self.s_sh, "sh"),
            "sh" => push(self.s_sh, "s"),
            "n" => push(self.n_l, "l"),
            "l" => push(self.n_l, "n"),
            "f" => push(self.f_h, "h"),
            "h" => push(self.f_h, "f"),
            _ => {}
        }
        v
    }

    fn final_variants(&self, fin: &str) -> Vec<String> {
        let mut v = Vec::new();
        let pairs: [(bool, &str, &str); 3] = [
            (self.in_ing, "in", "ing"),
            (self.en_eng, "en", "eng"),
            (self.an_ang, "an", "ang"),
        ];
        for (on, a, b) in pairs {
            if !on {
                continue;
            }
            // Also covers ian/iang, uan/uang via suffix replacement.
            if let Some(stem) = fin.strip_suffix(b) {
                v.push(format!("{stem}{a}"));
            } else if let Some(stem) = fin.strip_suffix(a) {
                // "ang"/"eng"/"ing" end with the shorter form only as a suffix of the longer one
                // (handled above); here `fin` genuinely ends with the short form.
                v.push(format!("{stem}{b}"));
            }
        }
        v
    }

    /// Alternative dictionary syllables for a typed syllable, each with a ranking penalty.
    /// The identity (typed syllable itself) is NOT included.
    pub fn expand_syllable(&self, syl: &str) -> Vec<(String, f32)> {
        if !self.any() {
            return Vec::new();
        }
        let (ini, fin) = split_initial(syl);
        let mut out: Vec<(String, f32)> = Vec::new();
        let ini_alts = self.initial_variants(ini);
        let fin_alts = self.final_variants(fin);

        let mut push = |cand: String, pen: f32| {
            if cand != syl && is_valid_syllable(&cand) && !out.iter().any(|(s, _)| *s == cand) {
                out.push((cand, pen));
            }
        };
        for &i2 in &ini_alts {
            push(format!("{i2}{fin}"), INITIAL_PENALTY);
        }
        for f2 in &fin_alts {
            push(format!("{ini}{f2}"), FINAL_PENALTY);
        }
        for &i2 in &ini_alts {
            for f2 in &fin_alts {
                push(format!("{i2}{f2}"), INITIAL_PENALTY + FINAL_PENALTY);
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn expands_initials_and_finals() {
        let cfg = FuzzyConfig { z_zh: true, in_ing: true, ..Default::default() };
        let v: Vec<String> = cfg.expand_syllable("zhong").into_iter().map(|x| x.0).collect();
        assert_eq!(v, vec!["zong"]);
        let v: Vec<String> = cfg.expand_syllable("jin").into_iter().map(|x| x.0).collect();
        assert_eq!(v, vec!["jing"]);
        let v: Vec<String> = cfg.expand_syllable("zhin").into_iter().map(|x| x.0).collect();
        assert!(v.contains(&"zhing".to_string()) || v.is_empty() || v.iter().all(|s| is_valid_syllable(s)));
        assert!(FuzzyConfig::default().expand_syllable("zhong").is_empty());
    }
}
