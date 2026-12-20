#[derive(Debug, Clone, Default)]
pub struct FuzzyConfig {
    pub z_zh: bool,
    pub c_ch: bool,
    pub s_sh: bool,
    pub n_l: bool,
    pub in_ing: bool,
}

impl FuzzyConfig {
    /// Expand a single syllable at DAG edge construction time (no complex FST automaton needed).
    pub fn expand_syllable(&self, syl: &str) -> Vec<String> {
        let mut out = vec![syl.to_string()];
        if self.z_zh {
            if let Some(rest) = syl.strip_prefix("zh") {
                out.push(format!("z{}", rest));
            } else if let Some(rest) = syl.strip_prefix('z') {
                out.push(format!("zh{}", rest));
            }
        }
        if self.c_ch {
            if let Some(rest) = syl.strip_prefix("ch") {
                out.push(format!("c{}", rest));
            } else if let Some(rest) = syl.strip_prefix('c') {
                out.push(format!("ch{}", rest));
            }
        }
        if self.s_sh {
            if let Some(rest) = syl.strip_prefix("sh") {
                out.push(format!("s{}", rest));
            } else if let Some(rest) = syl.strip_prefix('s') {
                out.push(format!("sh{}", rest));
            }
        }
        if self.n_l {
            if let Some(rest) = syl.strip_prefix('n') {
                out.push(format!("l{}", rest));
            } else if let Some(rest) = syl.strip_prefix('l') {
                out.push(format!("n{}", rest));
            }
        }
        if self.in_ing {
            if let Some(stem) = syl.strip_suffix("ing") {
                out.push(format!("{}in", stem));
            } else if let Some(stem) = syl.strip_suffix("in") {
                out.push(format!("{}ing", stem));
            }
        }
        out
    }
}
