use flate2::read::GzDecoder;
use std::collections::{HashMap, HashSet};
use std::fs::File;
use std::io::{BufRead, BufReader};
use std::path::Path;

const VALID_SYLLABLES_ARR: &[&str] = &[
    "a","ai","an","ang","ao",
    "ba","bai","ban","bang","bao","bei","ben","beng","bi","bian","biao","bie","bin","bing","bo","bu",
    "ca","cai","can","cang","cao","ce","cen","ceng","cha","chai","chan","chang","chao","che","chen","cheng","chi","chong","chou","chu","chua","chuai","chuan","chuang","chui","chun","chuo","ci","cong","cou","cu","cuan","cui","cun","cuo",
    "da","dai","dan","dang","dao","de","dei","den","deng","di","dia","dian","diao","die","ding","diu","dong","dou","du","duan","dui","dun","duo",
    "e","ei","en","eng","er",
    "fa","fan","fang","fei","fen","feng","fiao","fo","fou","fu",
    "ga","gai","gan","gang","gao","ge","gei","gen","geng","gong","gou","gu","gua","guai","guan","guang","gui","gun","guo",
    "ha","hai","han","hang","hao","he","hei","hen","heng","hong","hou","hu","hua","huai","huan","huang","hui","hun","huo",
    "ji","jia","jian","jiang","jiao","jie","jin","jing","jiong","jiu","ju","juan","jue","jun",
    "ka","kai","kan","kang","kao","ke","kei","ken","keng","kong","kou","ku","kua","kuai","kuan","kuang","kui","kun","kuo",
    "la","lai","lan","lang","lao","le","lei","leng","li","lia","lian","liang","liao","lie","lin","ling","liu","lo","long","lou","lu","luan","lue","lun","luo","lv","lve",
    "ma","mai","man","mang","mao","me","mei","men","meng","mi","mian","miao","mie","min","ming","miu","mo","mou","mu",
    "na","nai","nan","nang","nao","ne","nei","nen","neng","ni","nian","niang","niao","nie","nin","ning","niu","nong","nou","nu","nuan","nue","nun","nuo","nv","nve",
    "o","ou",
    "pa","pai","pan","pang","pao","pei","pen","peng","pi","pian","piao","pie","pin","ping","po","pou","pu",
    "qi","qia","qian","qiang","qiao","qie","qin","qing","qiong","qiu","qu","quan","que","qun",
    "ran","rang","rao","re","ren","reng","ri","rong","rou","ru","rua","ruan","rui","run","ruo",
    "sa","sai","san","sang","sao","se","sen","seng","sha","shai","shan","shang","shao","she","shei","shen","sheng","shi","shou","shu","shua","shuai","shuan","shuang","shui","shun","shuo","si","song","sou","su","suan","sui","sun","suo",
    "ta","tai","tan","tang","tao","te","tei","teng","ti","tian","tiao","tie","ting","tong","tou","tu","tuan","tui","tun","tuo",
    "wa","wai","wan","wang","wei","wen","weng","wo","wu",
    "xi","xia","xian","xiang","xiao","xie","xin","xing","xiong","xiu","xu","xuan","xue","xun",
    "ya","yan","yang","yao","ye","yi","yin","ying","yo","yong","you","yu","yuan","yue","yun",
    "za","zai","zan","zang","zao","ze","zei","zen","zeng","zha","zhai","zhan","zhang","zhao","zhe","zhei","zhen","zheng","zhi","zhong","zhou","zhu","zhua","zhuai","zhuan","zhuang","zhui","zhun","zhuo","zi","zong","zou","zu","zuan","zui","zun","zuo",
];

pub struct PinyinEngine {
    valid_syls: HashSet<&'static str>,
    valid_prefixes: HashSet<String>,
    pub single_map: HashMap<String, Vec<(String, u32)>>,
    pub phrase_map: HashMap<String, Vec<(String, u32)>>,
    pub abbr_map: HashMap<String, Vec<(String, u32)>>,
}

impl PinyinEngine {
    pub fn new() -> Self {
        let mut valid_syls = HashSet::new();
        let mut valid_prefixes = HashSet::new();
        for &s in VALID_SYLLABLES_ARR {
            valid_syls.insert(s);
            for i in 1..=s.len() {
                valid_prefixes.insert(s[..i].to_string());
            }
        }
        Self {
            valid_syls,
            valid_prefixes,
            single_map: HashMap::new(),
            phrase_map: HashMap::new(),
            abbr_map: HashMap::new(),
        }
    }

    pub fn load_dict_gz(&mut self, path: &Path) -> std::io::Result<usize> {
        let file = File::open(path)?;
        let gz = GzDecoder::new(BufReader::new(file));
        let reader = BufReader::new(gz);
        let mut count = 0usize;

        for line in reader.lines().map_while(Result::ok) {
            let mut parts = line.split('\t');
            let (Some(word), Some(py)) = (parts.next(), parts.next()) else { continue };
            let wt: u32 = parts.next().and_then(|s| s.parse().ok()).unwrap_or(10);
            let char_len = word.chars().count();
            count += 1;

            if char_len == 1 {
                let entry = self.single_map.entry(py.to_string()).or_default();
                if entry.len() < 80 {
                    entry.push((word.to_string(), wt));
                }
            } else {
                let entry = self.phrase_map.entry(py.to_string()).or_default();
                if entry.len() < 12 {
                    entry.push((word.to_string(), wt));
                }
                if (2..=6).contains(&char_len) && wt >= 200 {
                    let abbr: String = py
                        .split_whitespace()
                        .filter_map(|s| s.chars().next())
                        .collect();
                    let a_entry = self.abbr_map.entry(abbr).or_default();
                    if a_entry.len() < 8 {
                        a_entry.push((word.to_string(), wt));
                    }
                }
            }
        }
        Ok(count)
    }

    pub fn segment_pinyin(&self, raw: &str) -> Vec<String> {
        let mut out = Vec::new();
        for piece in raw.split(|c: char| c.is_whitespace() || c == '\'') {
            let s: String = piece
                .to_lowercase()
                .replace('ü', "v")
                .chars()
                .filter(|c| c.is_ascii_lowercase())
                .collect();
            if s.is_empty() {
                continue;
            }
            out.extend(self.segment_piece(&s));
        }
        out
    }

    fn segment_piece(&self, s: &str) -> Vec<String> {
        let n = s.len();
        let inf = 1e9f32;
        let mut dp: Vec<(f32, Vec<String>)> = vec![(inf, Vec::new()); n + 1];
        dp[0] = (0.0, Vec::new());

        for i in 0..n {
            if dp[i].0 >= inf {
                continue;
            }
            let base_cost = dp[i].0;
            let base_toks = dp[i].1.clone();
            let max_len = 6.min(n - i);
            for len in 1..=max_len {
                let sub = &s[i..i + len];
                let step_cost = if self.valid_syls.contains(sub) {
                    10.0 - (len as f32) * 0.2
                } else if self.valid_prefixes.contains(sub) {
                    if len == 2 && matches!(sub, "zh" | "ch" | "sh") {
                        25.0
                    } else if len == 1 {
                        30.0
                    } else {
                        28.0
                    }
                } else {
                    continue;
                };
                let nc = base_cost + step_cost;
                if nc < dp[i + len].0 {
                    let mut nt = base_toks.clone();
                    nt.push(sub.to_string());
                    dp[i + len] = (nc, nt);
                }
            }
        }
        if dp[n].0 < inf {
            dp[n].1.clone()
        } else {
            s.chars().map(|c| c.to_string()).collect()
        }
    }

    pub fn lookup_exact(&self, syls: &[String], top_n: usize) -> Vec<(String, u32)> {
        if syls.is_empty() {
            return Vec::new();
        }
        let key = syls.join(" ");
        if syls.len() == 1 {
            return self
                .single_map
                .get(&key)
                .map(|v| v.iter().take(top_n).cloned().collect())
                .unwrap_or_default();
        }
        if let Some(v) = self.phrase_map.get(&key) {
            return v.iter().take(top_n).cloned().collect();
        }
        if syls.iter().all(|s| s.len() == 1) {
            let abbr: String = syls.iter().map(|s| s.as_str()).collect();
            if let Some(v) = self.abbr_map.get(&abbr) {
                return v.iter().take(top_n).cloned().collect();
            }
        }
        Vec::new()
    }

    pub fn dp_segment_sentence(&self, syls: &[String], top_k: usize) -> Vec<(String, f32)> {
        let n = syls.len();
        if n < 2 {
            return Vec::new();
        }
        let mut dp: Vec<Vec<(f32, String)>> = vec![Vec::new(); n + 1];
        dp[0].push((0.0, String::new()));

        for i in 0..n {
            if dp[i].is_empty() {
                continue;
            }
            let max_span = 8.min(n - i);
            let cur_states = dp[i].clone();
            for span in 1..=max_span {
                let key = syls[i..i + span].join(" ");
                let cands: Option<&Vec<(String, u32)>> = if span == 1 {
                    self.single_map.get(&key)
                } else {
                    self.phrase_map.get(&key)
                };
                let Some(cands) = cands else { continue };
                for (word, wt) in cands.iter().take(4) {
                    let w_score = if span == 1 {
                        ((*wt as f32) + 1.0).ln() - 22.0
                    } else {
                        ((*wt as f32) + 10.0).ln() - 6.0
                    };
                    for (base_sc, base_txt) in &cur_states {
                        let mut nt = base_txt.clone();
                        nt.push_str(word);
                        dp[i + span].push((base_sc + w_score, nt));
                    }
                }
            }
            if !dp[i + 1].is_empty() {
                dp[i + 1].sort_by(|a, b| b.0.partial_cmp(&a.0).unwrap_or(std::cmp::Ordering::Equal));
                let mut seen = HashSet::new();
                dp[i + 1].retain(|(_, txt)| seen.insert(txt.clone()));
                dp[i + 1].truncate(top_k * 2);
            }
        }
        dp[n].sort_by(|a, b| b.0.partial_cmp(&a.0).unwrap_or(std::cmp::Ordering::Equal));
        let mut seen = HashSet::new();
        dp[n]
            .iter()
            .filter(|(_, t)| seen.insert(t.clone()))
            .take(top_k)
            .map(|(s, t)| (t.clone(), *s))
            .collect()
    }
}
