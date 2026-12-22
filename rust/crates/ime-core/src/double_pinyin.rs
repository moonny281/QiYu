//! 双拼 (Xiaohe 小鹤 / Ziranma 自然码) key-pair -> full pinyin syllable mapping.

use crate::syllable::is_valid_syllable;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Scheme {
    #[default]
    Full,
    Xiaohe,
    Ziranma,
}

fn initial_for_key(k: char) -> Option<&'static str> {
    Some(match k {
        'b' => "b",
        'p' => "p",
        'm' => "m",
        'f' => "f",
        'd' => "d",
        't' => "t",
        'n' => "n",
        'l' => "l",
        'g' => "g",
        'k' => "k",
        'h' => "h",
        'j' => "j",
        'q' => "q",
        'x' => "x",
        'r' => "r",
        'z' => "z",
        'c' => "c",
        's' => "s",
        'y' => "y",
        'w' => "w",
        'u' => "sh",
        'i' => "ch",
        'v' => "zh",
        _ => return None,
    })
}

fn finals_for_key(scheme: Scheme, k: char) -> &'static [&'static str] {
    match scheme {
        Scheme::Xiaohe => match k {
            'q' => &["iu"],
            'w' => &["ei"],
            'e' => &["e"],
            'r' => &["uan"],
            't' => &["ue", "ve"],
            'y' => &["un"],
            'u' => &["u"],
            'i' => &["i"],
            'o' => &["uo", "o"],
            'p' => &["ie"],
            'a' => &["a"],
            's' => &["ong", "iong"],
            'd' => &["ai"],
            'f' => &["en"],
            'g' => &["eng"],
            'h' => &["ang"],
            'j' => &["an"],
            'k' => &["uai", "ing"],
            'l' => &["iang", "uang"],
            'z' => &["ou"],
            'x' => &["ia", "ua"],
            'c' => &["ao"],
            'v' => &["ui", "v"],
            'b' => &["in"],
            'n' => &["iao"],
            'm' => &["ian"],
            _ => &[],
        },
        Scheme::Ziranma => match k {
            'q' => &["iu"],
            'w' => &["ia", "ua"],
            'e' => &["e"],
            'r' => &["uan"],
            't' => &["ue", "ve"],
            'y' => &["uai", "ing"],
            'u' => &["u"],
            'i' => &["i"],
            'o' => &["uo", "o"],
            'p' => &["un"],
            'a' => &["a"],
            's' => &["ong", "iong"],
            'd' => &["uang", "iang"],
            'f' => &["en"],
            'g' => &["eng"],
            'h' => &["ang"],
            'j' => &["an"],
            'k' => &["ao"],
            'l' => &["ai"],
            'z' => &["ei"],
            'x' => &["ie"],
            'c' => &["iao"],
            'v' => &["ui", "v"],
            'b' => &["ou"],
            'n' => &["in"],
            'm' => &["ian"],
            _ => &[],
        },
        Scheme::Full => &[],
    }
}

/// Compose an initial and final into a dictionary syllable (y/w/ü spelling rules applied).
fn compose(initial: &str, fin: &str) -> Option<String> {
    let s = match initial {
        "y" => match fin {
            "i" | "in" | "ing" | "u" | "ue" | "uan" | "un" => format!("y{fin}"),
            "v" => "yu".to_string(),
            "ve" => "yue".to_string(),
            "iu" => "you".to_string(),
            f if f.starts_with('i') => format!("y{}", &f[1..]),
            f => format!("y{f}"),
        },
        "w" => match fin {
            "ui" => "wei".to_string(),
            "un" => "wen".to_string(),
            "u" => "wu".to_string(),
            f if f.starts_with('u') => format!("w{}", &f[1..]),
            f => format!("w{f}"),
        },
        ini => format!("{ini}{fin}"),
    };
    is_valid_syllable(&s).then_some(s)
}

/// All valid syllables for a typed key pair (usually 0 or 1, rarely 2).
pub fn pair_to_syllables(scheme: Scheme, k1: char, k2: char) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    if scheme == Scheme::Full {
        return out;
    }
    let mut push = |s: String| {
        if !out.contains(&s) {
            out.push(s);
        }
    };
    if matches!(k1, 'a' | 'e' | 'o') {
        if k1 == 'e' && k2 == 'r' {
            push("er".to_string());
        }
        for fin in finals_for_key(scheme, k2) {
            if fin.starts_with(k1) && is_valid_syllable(fin) {
                push((*fin).to_string());
            }
        }
        return out;
    }
    if let Some(ini) = initial_for_key(k1) {
        for fin in finals_for_key(scheme, k2) {
            if let Some(s) = compose(ini, fin) {
                push(s);
            }
        }
    }
    out
}

/// Text of an initial-only trailing key (e.g. `u` -> `sh`), used for prefix completion.
pub fn partial_for_key(k: char) -> Option<&'static str> {
    match k {
        'a' => Some("a"),
        'e' => Some("e"),
        'o' => Some("o"),
        other => initial_for_key(other),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn conv(scheme: Scheme, keys: &str) -> Vec<String> {
        let cs: Vec<char> = keys.chars().collect();
        cs.chunks(2)
            .map(|p| pair_to_syllables(scheme, p[0], p[1]).first().cloned().unwrap_or_default())
            .collect()
    }

    #[test]
    fn xiaohe_sentence() {
        // 我想吃饭  wo xiang chi fan
        assert_eq!(conv(Scheme::Xiaohe, "woxliifj"), vec!["wo", "xiang", "chi", "fan"]);
        // 中国 zhong guo ; 输入法 shu ru fa ; 你好 ni hao
        assert_eq!(conv(Scheme::Xiaohe, "vsgo"), vec!["zhong", "guo"]);
        assert_eq!(conv(Scheme::Xiaohe, "uurufa"), vec!["shu", "ru", "fa"]);
        assert_eq!(conv(Scheme::Xiaohe, "nihc"), vec!["ni", "hao"]);
    }

    #[test]
    fn zero_initial_and_ziranma() {
        assert_eq!(conv(Scheme::Xiaohe, "ajadoz"), vec!["an", "ai", "ou"]);
        assert_eq!(conv(Scheme::Ziranma, "aaalobez"), vec!["a", "ai", "ou", "ei"]);
        // 自然码: 小 = xc (iao), 想 = xd (iang), 国 = go
        assert_eq!(conv(Scheme::Ziranma, "xcxdgo"), vec!["xiao", "xiang", "guo"]);
        // y / w spelling
        assert_eq!(conv(Scheme::Xiaohe, "yxwxyi"), vec!["ya", "wa", "yi"]);
        assert_eq!(pair_to_syllables(Scheme::Xiaohe, 'e', 'r'), vec!["er"]);
        // ü after l/n
        assert_eq!(pair_to_syllables(Scheme::Xiaohe, 'l', 'v'), vec!["lv"]);
        assert_eq!(pair_to_syllables(Scheme::Xiaohe, 'j', 'u'), vec!["ju"]);
    }
}
