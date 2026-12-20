use std::collections::HashMap;

use ime_store::{coarsen_to_day, UserBigramRecord, UserWordRecord};

/// Cap automatic habit boost so an accidental mis-tap can never permanently lock rank #1.
pub const MAX_AUTO_BOOST: f32 = 6.0;
const HALF_LIFE_DAYS: f32 = 21.0;

#[derive(Default)]
pub struct UserHabitModel {
    words: HashMap<(String, String), UserWordRecord>,
    bigrams: HashMap<(String, String), UserBigramRecord>,
    dirty_words: Vec<(String, String)>,
    dirty_bigrams: Vec<(String, String)>,
}

impl UserHabitModel {
    pub fn hydrate(&mut self, records: Vec<UserWordRecord>) {
        for rec in records {
            self.words
                .insert((rec.pinyin.clone(), rec.word.clone()), rec);
        }
    }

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
        let delta_days = today.saturating_sub(entry.last_day) as f32;
        let decay = 2.0_f32.powf(-delta_days / HALF_LIFE_DAYS);
        entry.ewma_score = (entry.ewma_score * decay + 1.0).min(100.0);
        entry.last_day = today;
        entry.blocked = false;
        self.dirty_words.push(key);

        if let Some(prev) = prev_word {
            if !prev.is_empty() {
                let bkey = (prev.to_string(), word.to_string());
                let b = self
                    .bigrams
                    .entry(bkey.clone())
                    .or_insert_with(|| UserBigramRecord {
                        prev_word: prev.to_string(),
                        next_word: word.to_string(),
                        ewma_score: 0.0,
                        last_day: today,
                    });
                let bdelta = today.saturating_sub(b.last_day) as f32;
                let bdecay = 2.0_f32.powf(-bdelta / HALF_LIFE_DAYS);
                b.ewma_score = (b.ewma_score * bdecay + 1.0).min(100.0);
                b.last_day = today;
                self.dirty_bigrams.push(bkey);
            }
        }
    }

    pub fn remove_or_block(&mut self, pinyin: &str, word: &str) {
        self.words.remove(&(pinyin.to_string(), word.to_string()));
    }

    pub fn habit_boost(&self, pinyin: &str, word: &str, today: u32) -> f32 {
        let Some(rec) = self.words.get(&(pinyin.to_string(), word.to_string())) else {
            return 0.0;
        };
        if rec.blocked {
            return -100.0;
        }
        let delta_days = today.saturating_sub(rec.last_day) as f32;
        let eff = rec.ewma_score * 2.0_f32.powf(-delta_days / HALF_LIFE_DAYS);
        let boost = (1.0 + eff).ln().min(MAX_AUTO_BOOST);
        if rec.pinned {
            boost + 3.0
        } else {
            boost
        }
    }

    pub fn next_word_predictions(&self, prev_word: &str, limit: usize) -> Vec<String> {
        let mut matches: Vec<(&String, f32)> = self
            .bigrams
            .values()
            .filter(|b| b.prev_word == prev_word)
            .map(|b| (&b.next_word, b.ewma_score))
            .collect();
        matches.sort_by(|a, b| b.1.total_cmp(&a.1));
        matches.into_iter().take(limit).map(|(w, _)| w.clone()).collect()
    }

    pub fn drain_dirty(&mut self) -> (Vec<UserWordRecord>, Vec<UserBigramRecord>) {
        let mut w_out = Vec::new();
        for k in self.dirty_words.drain(..) {
            if let Some(rec) = self.words.get(&k) {
                w_out.push(rec.clone());
            }
        }
        let mut b_out = Vec::new();
        for k in self.dirty_bigrams.drain(..) {
            if let Some(rec) = self.bigrams.get(&k) {
                b_out.push(rec.clone());
            }
        }
        (w_out, b_out)
    }
}
