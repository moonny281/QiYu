use std::collections::{BTreeMap, HashMap, HashSet};

use ime_store::{coarsen_to_day, BackupPayload, UserBigramRecord, UserWordRecord};

/// Cap automatic habit boost so an accidental mis-tap can never permanently lock rank #1.
pub const MAX_AUTO_BOOST: f32 = 6.0;
const HALF_LIFE_DAYS: f32 = 21.0;
const MAX_WORDS: usize = 30_000;
const MAX_BIGRAMS: usize = 60_000;

type WordKey = (String, String);

fn decayed(score: f32, last_day: u32, today: u32) -> f32 {
    let delta = today.saturating_sub(last_day) as f32;
    score * 2.0_f32.powf(-delta / HALF_LIFE_DAYS)
}

/// A user-learned word surfaced to the decoder.
#[derive(Debug, Clone)]
pub struct UserWordHit {
    pub word: String,
    pub boost: f32,
    pub pinned: bool,
}

#[derive(Default)]
pub struct UserHabitModel {
    words: HashMap<WordKey, UserWordRecord>,
    by_key: BTreeMap<String, Vec<String>>,
    bigrams: HashMap<WordKey, UserBigramRecord>,
    dirty_words: HashSet<WordKey>,
    dirty_bigrams: HashSet<WordKey>,
    deleted_words: Vec<WordKey>,
    deleted_bigrams: Vec<WordKey>,
}

impl UserHabitModel {
    // ---------------------------------------------------------------- hydrate / index
    pub fn hydrate(&mut self, records: Vec<UserWordRecord>) {
        for rec in records {
            self.insert_word(rec);
        }
    }

    pub fn hydrate_bigrams(&mut self, records: Vec<UserBigramRecord>) {
        for rec in records {
            self.bigrams
                .insert((rec.prev_word.clone(), rec.next_word.clone()), rec);
        }
    }

    fn insert_word(&mut self, rec: UserWordRecord) {
        let k = (rec.pinyin.clone(), rec.word.clone());
        self.index_add_or_remove(&k, !rec.blocked);
        self.words.insert(k, rec);
    }

    fn index_add_or_remove(&mut self, k: &WordKey, present: bool) {
        let list = self.by_key.entry(k.0.clone()).or_default();
        let pos = list.iter().position(|w| *w == k.1);
        match (present, pos) {
            (true, None) => list.push(k.1.clone()),
            (false, Some(i)) => {
                list.swap_remove(i);
            }
            _ => {}
        }
        if list.is_empty() {
            self.by_key.remove(&k.0);
        }
    }

    // ---------------------------------------------------------------- learning
    pub fn record_selection(
        &mut self,
        pinyin: &str,
        word: &str,
        prev_word: Option<&str>,
        unix_secs: i64,
    ) {
        let today = coarsen_to_day(unix_secs);
        let key = (pinyin.to_string(), word.to_string());
        let entry = self.words.entry(key.clone()).or_insert_with(|| UserWordRecord {
            word: word.to_string(),
            pinyin: pinyin.to_string(),
            ewma_score: 0.0,
            last_day: today,
            pinned: false,
            blocked: false,
        });
        entry.ewma_score = (decayed(entry.ewma_score, entry.last_day, today) + 1.0).min(100.0);
        entry.last_day = today;
        let was_blocked = entry.blocked;
        entry.blocked = false;
        self.dirty_words.insert(key.clone());
        if was_blocked || !self.by_key.get(pinyin).map_or(false, |l| l.iter().any(|w| w == word)) {
            self.index_add_or_remove(&key, true);
        }
        if let Some(prev) = prev_word {
            self.record_bigram(prev, word, today);
        }
        if self.words.len() > MAX_WORDS || self.bigrams.len() > MAX_BIGRAMS {
            self.prune(today);
        }
    }

    pub fn record_bigram(&mut self, prev: &str, next: &str, today: u32) {
        if prev.is_empty() || next.is_empty() {
            return;
        }
        let bkey = (prev.to_string(), next.to_string());
        let b = self.bigrams.entry(bkey.clone()).or_insert_with(|| UserBigramRecord {
            prev_word: prev.to_string(),
            next_word: next.to_string(),
            ewma_score: 0.0,
            last_day: today,
        });
        b.ewma_score = (decayed(b.ewma_score, b.last_day, today) + 1.0).min(100.0);
        b.last_day = today;
        self.dirty_bigrams.insert(bkey);
    }

    /// Hide a word everywhere (also hides static-dictionary words); persisted as `blocked`.
    pub fn block(&mut self, pinyin: &str, word: &str, unix_secs: i64) {
        let today = coarsen_to_day(unix_secs);
        let key = (pinyin.to_string(), word.to_string());
        let rec = self.words.entry(key.clone()).or_insert_with(|| UserWordRecord {
            word: word.to_string(),
            pinyin: pinyin.to_string(),
            ewma_score: 0.0,
            last_day: today,
            pinned: false,
            blocked: true,
        });
        rec.blocked = true;
        rec.pinned = false;
        self.dirty_words.insert(key.clone());
        self.index_add_or_remove(&key, false);
    }

    pub fn is_blocked(&self, pinyin: &str, word: &str) -> bool {
        self.words
            .get(&(pinyin.to_string(), word.to_string()))
            .map_or(false, |r| r.blocked)
    }

    pub fn set_pinned(&mut self, pinyin: &str, word: &str, pinned: bool, unix_secs: i64) {
        let today = coarsen_to_day(unix_secs);
        let key = (pinyin.to_string(), word.to_string());
        let rec = self.words.entry(key.clone()).or_insert_with(|| UserWordRecord {
            word: word.to_string(),
            pinyin: pinyin.to_string(),
            ewma_score: 1.0,
            last_day: today,
            pinned: false,
            blocked: false,
        });
        rec.pinned = pinned;
        rec.blocked = false;
        self.dirty_words.insert(key.clone());
        self.index_add_or_remove(&key, true);
    }

    pub fn is_pinned(&self, pinyin: &str, word: &str) -> bool {
        self.words
            .get(&(pinyin.to_string(), word.to_string()))
            .map_or(false, |r| r.pinned && !r.blocked)
    }

    /// Hard-delete a learned record (and unblock) so the word returns to its static ranking.
    pub fn remove(&mut self, pinyin: &str, word: &str) -> bool {
        let key = (pinyin.to_string(), word.to_string());
        if self.words.remove(&key).is_some() {
            self.index_add_or_remove(&key, false);
            self.dirty_words.remove(&key);
            self.deleted_words.push(key);
            true
        } else {
            false
        }
    }

    pub fn clear(&mut self) {
        self.words.clear();
        self.by_key.clear();
        self.bigrams.clear();
        self.dirty_words.clear();
        self.dirty_bigrams.clear();
        self.deleted_words.clear();
        self.deleted_bigrams.clear();
    }

    fn prune(&mut self, today: u32) {
        if self.words.len() > MAX_WORDS {
            let mut scored: Vec<(f32, WordKey)> = self
                .words
                .iter()
                .filter(|(_, r)| !r.pinned && !r.blocked)
                .map(|(k, r)| (decayed(r.ewma_score, r.last_day, today), k.clone()))
                .collect();
            scored.sort_by(|a, b| a.0.total_cmp(&b.0));
            let drop_n = self.words.len() - (MAX_WORDS * 9 / 10);
            for (_, k) in scored.into_iter().take(drop_n) {
                self.remove(&k.0, &k.1);
            }
        }
        if self.bigrams.len() > MAX_BIGRAMS {
            let mut scored: Vec<(f32, WordKey)> = self
                .bigrams
                .iter()
                .map(|(k, r)| (decayed(r.ewma_score, r.last_day, today), k.clone()))
                .collect();
            scored.sort_by(|a, b| a.0.total_cmp(&b.0));
            let drop_n = self.bigrams.len() - (MAX_BIGRAMS * 9 / 10);
            for (_, k) in scored.into_iter().take(drop_n) {
                self.bigrams.remove(&k);
                self.dirty_bigrams.remove(&k);
                self.deleted_bigrams.push(k);
            }
        }
    }

    // ---------------------------------------------------------------- scoring
    /// Does any learned (non-blocked) word key start with `prefix`?
    pub fn has_key_prefix(&self, prefix: &str) -> bool {
        self.by_key
            .range(prefix.to_string()..)
            .next()
            .map_or(false, |(k, _)| k.starts_with(prefix))
    }

    pub fn habit_boost(&self, pinyin: &str, word: &str, today: u32) -> f32 {
        let Some(rec) = self.words.get(&(pinyin.to_string(), word.to_string())) else {
            return 0.0;
        };
        Self::record_boost(rec, today)
    }

    fn record_boost(rec: &UserWordRecord, today: u32) -> f32 {
        if rec.blocked {
            return -100.0;
        }
        let eff = decayed(rec.ewma_score, rec.last_day, today);
        let boost = (1.0 + eff).ln().min(MAX_AUTO_BOOST);
        if rec.pinned {
            boost + 6.0
        } else {
            boost
        }
    }

    /// Words the user taught the IME for an exact pinyin key (not necessarily in any dictionary).
    pub fn user_words_for(&self, pinyin: &str, today: u32) -> Vec<UserWordHit> {
        let Some(list) = self.by_key.get(pinyin) else {
            return Vec::new();
        };
        list.iter()
            .filter_map(|w| {
                let rec = self.words.get(&(pinyin.to_string(), w.clone()))?;
                if rec.blocked {
                    return None;
                }
                Some(UserWordHit {
                    word: w.clone(),
                    boost: Self::record_boost(rec, today),
                    pinned: rec.pinned,
                })
            })
            .collect()
    }

    pub fn bigram_boost(&self, prev: &str, next: &str, today: u32) -> f32 {
        let Some(b) = self.bigrams.get(&(prev.to_string(), next.to_string())) else {
            return 0.0;
        };
        let eff = decayed(b.ewma_score, b.last_day, today);
        ((1.0 + eff).ln() * 0.9).min(4.0)
    }

    pub fn next_word_predictions(&self, prev_word: &str, limit: usize, today: u32) -> Vec<String> {
        let mut matches: Vec<(&String, f32)> = self
            .bigrams
            .values()
            .filter(|b| b.prev_word == prev_word)
            .map(|b| (&b.next_word, decayed(b.ewma_score, b.last_day, today)))
            .collect();
        matches.sort_by(|a, b| b.1.total_cmp(&a.1));
        matches.into_iter().take(limit).map(|(w, _)| w.clone()).collect()
    }

    // ---------------------------------------------------------------- management UI
    pub fn list_words(&self, limit: usize, today: u32) -> Vec<UserWordRecord> {
        let mut v: Vec<&UserWordRecord> = self.words.values().filter(|r| !r.blocked).collect();
        v.sort_by(|a, b| {
            let sa = decayed(a.ewma_score, a.last_day, today) + if a.pinned { 100.0 } else { 0.0 };
            let sb = decayed(b.ewma_score, b.last_day, today) + if b.pinned { 100.0 } else { 0.0 };
            sb.total_cmp(&sa)
        });
        v.into_iter().take(limit).cloned().collect()
    }

    pub fn list_blocked(&self, limit: usize) -> Vec<UserWordRecord> {
        self.words.values().filter(|r| r.blocked).take(limit).cloned().collect()
    }

    pub fn word_count(&self) -> usize {
        self.words.values().filter(|r| !r.blocked).count()
    }

    pub fn blocked_count(&self) -> usize {
        self.words.values().filter(|r| r.blocked).count()
    }

    pub fn bigram_count(&self) -> usize {
        self.bigrams.len()
    }

    // ---------------------------------------------------------------- persistence
    pub fn drain_dirty(&mut self) -> (Vec<UserWordRecord>, Vec<UserBigramRecord>) {
        let w_out = self
            .dirty_words
            .drain()
            .filter_map(|k| self.words.get(&k).cloned())
            .collect();
        let b_out = self
            .dirty_bigrams
            .drain()
            .filter_map(|k| self.bigrams.get(&k).cloned())
            .collect();
        (w_out, b_out)
    }

    pub fn drain_deleted(&mut self) -> (Vec<WordKey>, Vec<WordKey>) {
        (
            std::mem::take(&mut self.deleted_words),
            std::mem::take(&mut self.deleted_bigrams),
        )
    }

    pub fn dirty_len(&self) -> usize {
        self.dirty_words.len() + self.dirty_bigrams.len()
    }

    pub fn export_payload(&self) -> BackupPayload {
        BackupPayload {
            version: 1,
            words: self.words.values().cloned().collect(),
            bigrams: self.bigrams.values().cloned().collect(),
        }
    }

    /// Merge a backup into the live model (keeps the higher/fresher score). Returns merged word count.
    pub fn import_payload(&mut self, payload: BackupPayload) -> usize {
        let mut n = 0;
        for rec in payload.words {
            let k = (rec.pinyin.clone(), rec.word.clone());
            let keep_existing = self
                .words
                .get(&k)
                .map_or(false, |cur| cur.last_day >= rec.last_day && cur.ewma_score >= rec.ewma_score);
            if !keep_existing {
                self.dirty_words.insert(k);
                self.insert_word(rec);
                n += 1;
            }
        }
        for rec in payload.bigrams {
            let k = (rec.prev_word.clone(), rec.next_word.clone());
            let keep_existing = self
                .bigrams
                .get(&k)
                .map_or(false, |cur| cur.last_day >= rec.last_day && cur.ewma_score >= rec.ewma_score);
            if !keep_existing {
                self.dirty_bigrams.insert(k.clone());
                self.bigrams.insert(k, rec);
            }
        }
        n
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn learns_boosts_blocks_and_caps() {
        let mut m = UserHabitModel::default();
        let day0 = 20_000 * 86_400;
        for _ in 0..200 {
            m.record_selection("qi'yu", "栖语", Some("你好"), day0);
        }
        let today = coarsen_to_day(day0);
        assert!(m.habit_boost("qi'yu", "栖语", today) <= MAX_AUTO_BOOST + 0.001);
        assert_eq!(m.user_words_for("qi'yu", today).len(), 1);
        assert_eq!(m.next_word_predictions("你好", 3, today), vec!["栖语".to_string()]);
        m.block("qi'yu", "栖语", day0);
        assert!(m.is_blocked("qi'yu", "栖语"));
        assert!(m.user_words_for("qi'yu", today).is_empty());
        m.record_selection("qi'yu", "栖语", None, day0);
        assert!(!m.is_blocked("qi'yu", "栖语"));
        assert!(m.remove("qi'yu", "栖语"));
        assert_eq!(m.word_count(), 0);
    }

    #[test]
    fn decay_reduces_boost() {
        let mut m = UserHabitModel::default();
        let day0 = 20_000 * 86_400;
        m.record_selection("ni'hao", "你好", None, day0);
        let fresh = m.habit_boost("ni'hao", "你好", coarsen_to_day(day0));
        let old = m.habit_boost("ni'hao", "你好", coarsen_to_day(day0) + 63);
        assert!(old < fresh);
    }

    #[test]
    fn backup_roundtrip_merges() {
        let mut a = UserHabitModel::default();
        a.record_selection("ni'hao", "你好", Some("嗨"), 20_000 * 86_400);
        let payload = a.export_payload();
        let mut b = UserHabitModel::default();
        assert_eq!(b.import_payload(payload), 1);
        assert_eq!(b.word_count(), 1);
        assert_eq!(b.bigram_count(), 1);
    }
}
