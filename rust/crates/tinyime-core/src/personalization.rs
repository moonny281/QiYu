use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MemoryEntry {
    pub word: String,
    pub count: f32,
    pub last_ts: u64,
}

/// L1 实时记忆侧载（毫秒级生效：个人新词、二元上下文、时间衰减、黑名单、L3 干净语料缓冲）
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct UserMemory {
    pub custom_words: HashMap<String, Vec<MemoryEntry>>, // "jin tian" -> [...]
    pub bigrams: HashMap<String, Vec<MemoryEntry>>,      // "我在|gs" -> [...]
    pub banned_words: HashSet<String>,                   // 长按删词黑名单
    pub skip_counts: HashMap<String, u32>,               // 被跳过负反馈次数
    pub clean_history: Vec<String>,                      // 最多保留 500 句干净上屏句，供 L3 LoRA 微调
}

impl UserMemory {
    pub fn load_or_default(path: &Path) -> Self {
        std::fs::read_to_string(path)
            .ok()
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default()
    }

    pub fn save(&self, path: &Path) -> std::io::Result<()> {
        let json = serde_json::to_string(self)?;
        std::fs::write(path, json)
    }

    pub fn now_secs() -> u64 {
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0)
    }

    /// 指数时间衰减分（每 24 小时温和衰减，避免旧词永久霸榜）
    pub fn decayed_score(entry: &MemoryEntry, now: u64) -> f32 {
        let delta_hours = now.saturating_sub(entry.last_ts) as f32 / 3600.0;
        let decay = (-0.0025 * delta_hours).exp();
        (entry.count * decay + 1.0).ln()
    }

    pub fn lookup_user_words(&self, py_key: &str) -> Vec<(String, f32)> {
        let now = Self::now_secs();
        let Some(list) = self.custom_words.get(py_key) else {
            return Vec::new();
        };
        let mut out: Vec<(String, f32)> = list
            .iter()
            .filter(|e| !self.banned_words.contains(&e.word))
            .map(|e| (e.word.clone(), Self::decayed_score(e, now)))
            .collect();
        out.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal));
        out
    }

    pub fn lookup_bigram_score(&self, prev_ctx: &str, py_key: &str, word: &str) -> f32 {
        let tail: String = prev_ctx.chars().rev().take(2).collect::<Vec<_>>().into_iter().rev().collect();
        if tail.is_empty() {
            return 0.0;
        }
        let key = format!("{}|{}", tail, py_key);
        let now = Self::now_secs();
        self.bigrams
            .get(&key)
            .and_then(|list| list.iter().find(|e| e.word == word))
            .map(|e| Self::decayed_score(e, now))
            .unwrap_or(0.0)
    }

    pub fn record_commit(&mut self, prev_ctx: &str, py_key: &str, word: &str, skipped: &[String]) {
        if word.is_empty() || word == "-" {
            return;
        }
        let now = Self::now_secs();
        self.banned_words.remove(word);

        // 1. 更新个人词频表（秒级生效）
        let list = self.custom_words.entry(py_key.to_string()).or_default();
        if let Some(e) = list.iter_mut().find(|e| e.word == word) {
            e.count = (e.count + 1.0).min(500.0);
            e.last_ts = now;
        } else {
            list.push(MemoryEntry {
                word: word.to_string(),
                count: 1.0,
                last_ts: now,
            });
            if list.len() > 16 {
                list.sort_by(|a, b| b.last_ts.cmp(&a.last_ts));
                list.truncate(16);
            }
        }

        // 2. 更新上下文二元搭配
        let tail: String = prev_ctx.chars().rev().take(2).collect::<Vec<_>>().into_iter().rev().collect();
        if !tail.is_empty() {
            let bkey = format!("{}|{}", tail, py_key);
            let blist = self.bigrams.entry(bkey).or_default();
            if let Some(e) = blist.iter_mut().find(|e| e.word == word) {
                e.count = (e.count + 1.0).min(200.0);
                e.last_ts = now;
            } else {
                blist.push(MemoryEntry {
                    word: word.to_string(),
                    count: 1.0,
                    last_ts: now,
                });
                if blist.len() > 8 {
                    blist.sort_by(|a, b| b.last_ts.cmp(&a.last_ts));
                    blist.truncate(8);
                }
            }
        }

        // 3. 记录跳过负反馈
        for sw in skipped {
            if sw != word {
                let c = self.skip_counts.entry(sw.clone()).or_insert(0);
                *c = (*c + 1).min(50);
            }
        }

        // 4. 脏数据过滤后写入 L3 历史句缓冲
        let combined = format!("{}{}", prev_ctx, word);
        let tail_sent: String = combined.chars().rev().take(36).collect::<Vec<_>>().into_iter().rev().collect();
        if is_clean_sentence(&tail_sent) {
            self.clean_history.push(tail_sent);
            if self.clean_history.len() > 500 {
                let drain = self.clean_history.len() - 500;
                self.clean_history.drain(0..drain);
            }
        }
    }

    pub fn demote_or_ban(&mut self, word: &str) {
        self.banned_words.insert(word.to_string());
        for list in self.custom_words.values_mut() {
            list.retain(|e| e.word != word);
        }
    }
}

/// 脏数据过滤：过滤验证码、纯数字、密码样字符、超短碎片
pub fn is_clean_sentence(s: &str) -> bool {
    let len = s.chars().count();
    if len < 4 {
        return false;
    }
    let cjk = s.chars().filter(|c| ('\u{4e00}'..='\u{9fff}').contains(c)).count();
    let digits = s.chars().filter(|c| c.is_ascii_digit()).count();
    if digits * 2 > len {
        return false;
    }
    (cjk as f32) / (len as f32) >= 0.6
}

/// L2 轻量在线偏好重排器（8 维特征 Pairwise SGD，微秒级实时学习排序）
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OnlineReranker {
    /// [0: gru_score, 1: dict_score, 2: user_exact, 3: user_freq_decayed,
    ///  4: bigram_hit, 5: word_len_norm, 6: scene_bias, 7: skip_penalty]
    pub weights: [f32; 8],
    pub updates: u64,
}

impl Default for OnlineReranker {
    fn default() -> Self {
        Self {
            weights: [1.0, 0.75, 2.6, 1.5, 1.8, 0.35, 0.15, -0.55],
            updates: 0,
        }
    }
}

impl OnlineReranker {
    pub fn load_or_default(path: &Path) -> Self {
        std::fs::read_to_string(path)
            .ok()
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default()
    }

    pub fn save(&self, path: &Path) -> std::io::Result<()> {
        let json = serde_json::to_string(self)?;
        std::fs::write(path, json)
    }

    pub fn score(&self, feat: &[f32; 8]) -> f32 {
        let mut s = 0.0f32;
        for i in 0..8 {
            s += self.weights[i] * feat[i];
        }
        s
    }

    /// Pairwise Ranking SGD：选中词 > 排在它前面的跳过词
    pub fn update_pairwise(&mut self, pos: &[f32; 8], negs: &[[f32; 8]], lr: f32) {
        if negs.is_empty() {
            return;
        }
        let s_pos = self.score(pos);
        for neg in negs {
            let diff = s_pos - self.score(neg);
            let prob = 1.0 / (1.0 + (-diff).exp());
            let grad_scale = 1.0 - prob; // Logistic Pairwise Loss 梯度
            for i in 0..8 {
                let g = grad_scale * (pos[i] - neg[i]);
                let reg = 0.002 * self.weights[i];
                self.weights[i] = (self.weights[i] + lr * (g - reg)).clamp(-4.0, 5.0);
            }
        }
        self.updates += 1;
    }
}
