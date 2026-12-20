use std::path::{Path, PathBuf};

use ime_crypto::MasterKey;
use ime_dict::builder::build_imedict;
use ime_dict::importers::import_auto;
use ime_dict::reader::MappedDict;
use ime_lm::{suggest_english, UserHabitModel};
use ime_store::{coarsen_to_day, EncryptedHabitStore};

use crate::fuzzy::FuzzyConfig;
use crate::syllable::segment_pinyin;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InputMode {
    Chinese,
    English,
}

#[derive(Debug, Clone)]
pub struct Candidate {
    pub id: u32,
    pub text: String,
    pub pinyin: String,
    pub consumed_len: usize,
    pub is_user_word: bool,
}

#[derive(Debug, Clone, Default)]
pub struct EngineOutput {
    pub preedit: String,
    pub commit_text: Option<String>,
    pub candidates: Vec<Candidate>,
    pub next_key_hints: Vec<u8>,
}

/// Core IME state machine owned exclusively by a single dedicated Actor thread.
pub struct CoreEngine {
    static_dicts: Vec<MappedDict>,
    dict_dir: PathBuf,
    store: Option<EncryptedHabitStore>,
    habits: UserHabitModel,
    fuzzy: FuzzyConfig,
    mode: InputMode,
    incognito: bool,
    buffer: String,
    last_committed_word: Option<String>,
    last_candidates: Vec<Candidate>,
}

impl CoreEngine {
    pub fn new(
        dict_dir: PathBuf,
        user_db_path: Option<PathBuf>,
        dek: Option<MasterKey>,
    ) -> Self {
        let mut static_dicts = Vec::new();
        if let Ok(read_dir) = std::fs::read_dir(&dict_dir) {
            for entry in read_dir.flatten() {
                let p = entry.path();
                if p.extension().and_then(|s| s.to_str()) == Some("imedict") {
                    if let Ok(d) = MappedDict::open(&p) {
                        static_dicts.push(d);
                    }
                }
            }
        }

        let mut habits = UserHabitModel::default();
        let store = match (user_db_path, dek) {
            (Some(db_path), Some(key)) => match EncryptedHabitStore::open(db_path, key) {
                Ok(s) => {
                    if let Ok(words) = s.load_all_words() {
                        habits.hydrate(words);
                    }
                    Some(s)
                }
                Err(_) => None,
            },
            _ => None,
        };

        Self {
            static_dicts,
            dict_dir,
            store,
            habits,
            fuzzy: FuzzyConfig::default(),
            mode: InputMode::Chinese,
            incognito: false,
            buffer: String::new(),
            last_committed_word: None,
            last_candidates: Vec::new(),
        }
    }

    pub fn set_mode(&mut self, mode: InputMode) -> EngineOutput {
        self.mode = mode;
        self.reset_composition()
    }

    pub fn set_incognito(&mut self, enabled: bool) -> EngineOutput {
        self.incognito = enabled;
        self.reset_composition()
    }

    pub fn reset_composition(&mut self) -> EngineOutput {
        self.buffer.clear();
        self.last_candidates.clear();
        EngineOutput::default()
    }

    pub fn process_key(&mut self, ch: char, unix_secs: i64) -> EngineOutput {
        if !ch.is_ascii_alphabetic() {
            return EngineOutput {
                commit_text: Some(ch.to_string()),
                ..Default::default()
            };
        }
        self.buffer.push(ch.to_ascii_lowercase());
        self.recompute_candidates(unix_secs)
    }

    pub fn backspace(&mut self, unix_secs: i64) -> EngineOutput {
        if self.buffer.is_empty() {
            return EngineOutput::default();
        }
        self.buffer.pop();
        if self.buffer.is_empty() {
            self.last_candidates.clear();
            return EngineOutput::default();
        }
        self.recompute_candidates(unix_secs)
    }

    pub fn select_candidate(&mut self, index: usize, unix_secs: i64) -> EngineOutput {
        let Some(chosen) = self.last_candidates.get(index).cloned() else {
            return EngineOutput::default();
        };
        if !self.incognito && self.mode == InputMode::Chinese && !chosen.pinyin.is_empty() {
            self.habits.record_selection(
                &chosen.pinyin,
                &chosen.text,
                self.last_committed_word.as_deref(),
                unix_secs,
            );
        }
        self.last_committed_word = Some(chosen.text.clone());

        // Support partial commit: if the chosen candidate only covered a prefix of the buffer,
        // keep the remaining pinyin in buffer and immediately re-decode it!
        let drain_len = chosen.consumed_len.min(self.buffer.len());
        if drain_len > 0 && drain_len < self.buffer.len() {
            self.buffer.drain(..drain_len);
            let mut next_out = self.recompute_candidates(unix_secs);
            next_out.commit_text = Some(chosen.text);
            return next_out;
        }

        self.buffer.clear();
        self.last_candidates.clear();

        let next_preds = if self.incognito {
            Vec::new()
        } else {
            self.habits
                .next_word_predictions(&chosen.text, 8)
                .into_iter()
                .enumerate()
                .map(|(i, w)| Candidate {
                    id: i as u32,
                    text: w,
                    pinyin: String::new(),
                    consumed_len: 0,
                    is_user_word: true,
                })
                .collect()
        };
        self.last_candidates = next_preds.clone();

        EngineOutput {
            preedit: String::new(),
            commit_text: Some(chosen.text),
            candidates: next_preds,
            next_key_hints: Vec::new(),
        }
    }

    pub fn delete_candidate(&mut self, index: usize) -> EngineOutput {
        if let Some(cand) = self.last_candidates.get(index).cloned() {
            self.habits.remove_or_block(&cand.pinyin, &cand.text);
            if let Some(store) = &self.store {
                let _ = store.delete_word(&cand.pinyin, &cand.text);
            }
        }
        self.recompute_candidates(0)
    }

    pub fn import_dictionary(&mut self, source_path: &Path, dict_name: &str) -> Result<u32, String> {
        let entries = import_auto(source_path).map_err(|e| e.to_string())?;
        let target = self.dict_dir.join(format!("user_{}.imedict", dict_name));
        let count = build_imedict(&entries, &target).map_err(|e| e.to_string())?;
        let mapped = MappedDict::open(&target).map_err(|e| e.to_string())?;
        self.static_dicts.push(mapped);
        Ok(count as u32)
    }

    pub fn flush_habits(&mut self) -> Result<(), String> {
        if self.incognito {
            return Ok(());
        }
        if let Some(store) = &self.store {
            let (words, bigrams) = self.habits.drain_dirty();
            store.flush_words(&words).map_err(|e| e.to_string())?;
            store.flush_bigrams(&bigrams).map_err(|e| e.to_string())?;
        }
        Ok(())
    }

    /// Greedy longest-match sentence composer across syllables (e.g. "wo'xiang'chi'fan" -> "我想吃饭").
    fn compose_sentence(&self, segs: &[String]) -> Option<String> {
        if segs.len() < 2 || self.static_dicts.is_empty() {
            return None;
        }
        let mut sentence = String::new();
        let mut i = 0;
        let mut matched_any = false;
        while i < segs.len() {
            let mut found = None;
            let max_span = (segs.len() - i).min(5);
            for span in (1..=max_span).rev() {
                let key = segs[i..i + span].join("'");
                for dict in &self.static_dicts {
                    if let Some(top) = dict.lookup_full(&key, 1).into_iter().next() {
                        found = Some((span, top.word));
                        break;
                    }
                }
                if found.is_some() {
                    break;
                }
            }
            if let Some((span, w)) = found {
                sentence.push_str(&w);
                matched_any = true;
                i += span;
            } else {
                // Stop if trailing incomplete syllable has no exact match yet
                let prefix = &segs[i];
                let mut pref_word = None;
                for dict in &self.static_dicts {
                    if let Some(top) = dict.lookup_full_prefix(prefix, 3, 1).into_iter().next() {
                        pref_word = Some(top.word);
                        break;
                    }
                }
                if let Some(w) = pref_word {
                    sentence.push_str(&w);
                    matched_any = true;
                }
                break;
            }
        }
        if matched_any && !sentence.is_empty() {
            Some(sentence)
        } else {
            None
        }
    }

    fn recompute_candidates(&mut self, unix_secs: i64) -> EngineOutput {
        if self.mode == InputMode::English {
            let mut list = vec![self.buffer.clone()];
            for w in suggest_english(&self.buffer, 9) {
                if w != self.buffer {
                    list.push(w);
                }
            }
            let buf_len = self.buffer.len();
            let cands: Vec<Candidate> = list
                .into_iter()
                .enumerate()
                .map(|(i, w)| Candidate {
                    id: i as u32,
                    text: w,
                    pinyin: self.buffer.clone(),
                    consumed_len: buf_len,
                    is_user_word: false,
                })
                .collect();
            self.last_candidates = cands.clone();
            return EngineOutput {
                preedit: self.buffer.clone(),
                commit_text: None,
                candidates: cands,
                next_key_hints: Vec::new(),
            };
        }

        let segs = segment_pinyin(&self.buffer);
        let preedit = segs.join("'");
        let today = coarsen_to_day(unix_secs);
        let full_len = self.buffer.len();

        // Tuple: (word, pinyin_key, consumed_len, score)
        let mut scored: Vec<(String, String, usize, f32)> = Vec::new();

        // 1. Exact full-pinyin match (highest priority)
        for dict in &self.static_dicts {
            for c in dict.lookup_full(&preedit, 20) {
                let boost = self.habits.habit_boost(&preedit, &c.word, today);
                scored.push((c.word, preedit.clone(), full_len, 1000.0 + (c.weight as f32) * 0.02 + boost * 20.0));
            }
        }

        // 2. Composed multi-syllable sentence candidate
        if let Some(sent) = self.compose_sentence(&segs) {
            if !scored.iter().any(|x| x.0 == sent) {
                scored.push((sent, preedit.clone(), full_len, 950.0));
            }
        }

        // 3. Abbr-pinyin match (e.g. "zg" -> "中国", "qysrf" -> "栖语输入法")
        if segs.len() >= 2 && segs.iter().all(|s| s.len() == 1) {
            for dict in &self.static_dicts {
                for c in dict.lookup_abbr(&self.buffer, 12) {
                    let boost = self.habits.habit_boost(&self.buffer, &c.word, today);
                    scored.push((c.word, self.buffer.clone(), full_len, 800.0 + (c.weight as f32) * 0.015 + boost * 15.0));
                }
            }
        }

        // 4. Prefix match over full FST (handles partial syllables like "zh", "zhon", "nih")
        if scored.len() < 12 {
            for dict in &self.static_dicts {
                for c in dict.lookup_full_prefix(&preedit, 10, 4) {
                    scored.push((c.word, preedit.clone(), full_len, 600.0 + (c.weight as f32) * 0.01));
                }
            }
        }

        // 5. Partial prefix-syllable candidates (for step-by-step selection on long input)
        if segs.len() >= 2 {
            let mut prefix_len = full_len;
            for end in (1..segs.len()).rev() {
                prefix_len -= segs[end].len();
                let sub_py = segs[..end].join("'");
                for dict in &self.static_dicts {
                    for c in dict.lookup_full(&sub_py, 8) {
                        let boost = self.habits.habit_boost(&sub_py, &c.word, today);
                        scored.push((c.word, sub_py.clone(), prefix_len, 400.0 + (end as f32) * 25.0 + (c.weight as f32) * 0.01 + boost * 10.0));
                    }
                }
                if scored.len() >= 24 {
                    break;
                }
            }
        }

        // 6. Always append raw buffer as fallback option
        scored.push((self.buffer.clone(), self.buffer.clone(), full_len, -100.0));

        scored.sort_by(|a, b| b.3.total_cmp(&a.3));
        let mut deduped: Vec<(String, String, usize)> = Vec::new();
        for (w, py, clen, _) in scored {
            if !deduped.iter().any(|x| x.0 == w) {
                deduped.push((w, py, clen));
                if deduped.len() >= 18 {
                    break;
                }
            }
        }

        let cands: Vec<Candidate> = deduped
            .into_iter()
            .enumerate()
            .map(|(i, (w, py, clen))| Candidate {
                id: i as u32,
                text: w,
                pinyin: py,
                consumed_len: clen,
                is_user_word: false,
            })
            .collect();
        self.last_candidates = cands.clone();

        EngineOutput {
            preedit,
            commit_text: None,
            candidates: cands,
            next_key_hints: Vec::new(),
        }
    }
}
