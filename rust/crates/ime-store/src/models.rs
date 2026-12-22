use serde::{Deserialize, Serialize};

/// Coarsen Unix timestamp to UTC calendar day to avoid leaking fine-grained typing timelines.
pub fn coarsen_to_day(unix_secs: i64) -> u32 {
    (unix_secs.max(0) / 86_400) as u32
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UserWordRecord {
    pub word: String,
    pub pinyin: String,
    pub ewma_score: f32,
    pub last_day: u32,
    pub pinned: bool,
    pub blocked: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UserBigramRecord {
    pub prev_word: String,
    pub next_word: String,
    pub ewma_score: f32,
    pub last_day: u32,
}

/// Portable payload of an encrypted backup (`.qiyubak`).
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct BackupPayload {
    pub version: u32,
    pub words: Vec<UserWordRecord>,
    pub bigrams: Vec<UserBigramRecord>,
}
