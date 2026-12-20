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
    pub is_user_word: bool,
}

#[derive(Debug, Clone, Default)]
pub struct EngineOutput {
    pub preedit: String,
    pub commit_text: Option<String>,
    pub candidates: Vec<Candidate>,
    pub next_key_hints: Vec<u8>,
}

/// Core IME state machine. Owned exclusively by a single dedicated Actor thread (no locks needed).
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
        if !self.incognito && self.mode == InputMode::Chinese {
            self.habits.record_selection(
                &chosen.pinyin,
                &chosen.text,
                self.last_committed_word.as_deref(),
                unix_secs,
            );
        }
        self.last_committed_word = Some(chosen.text.clone());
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

    fn recompute_candidates(&mut self, unix_secs: i64) -> EngineOutput {
        if self.mode == InputMode::English {
            let mut list = vec![self.buffer.clone()];
            for w in suggest_english(&self.buffer, 9) {
                if w != self.buffer {
                    list.push(w);
                }
            }
            let cands: Vec<Candidate> = list
                .into_iter()
                .enumerate()
                .map(|(i, w)| Candidate {
                    id: i as u32,
                    text: w,
                    pinyin: self.buffer.clone(),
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
        let mut scored: Vec<(String, f32)> = Vec::new();

        for dict in &self.static_dicts {
            for c in dict.lookup_full(&preedit, 16) {
                let boost = self.habits.habit_boost(&preedit, &c.word, today);
                scored.push((c.word, (c.weight as f32) * 0.01 + boost));
            }
            if segs.len() >= 2 && segs.iter().all(|s| s.len() == 1) {
                for c in dict.lookup_abbr(&self.buffer, 12) {
                    let boost = self.habits.habit_boost(&self.buffer, &c.word, today);
                    scored.push((c.word, (c.weight as f32) * 0.008 + boost));
                }
            }
        }

        // Built-in fallback so brand-name & basic demo words work even before external dict import.
        if scored.is_empty() {
            match preedit.as_str() {
                "qi'yu" => scored.push(("栖语".into(), 10.0)),
                "ni'hao" => scored.push(("你好".into(), 10.0)),
                "zhong'guo" => scored.push(("中国".into(), 10.0)),
                "shu'ru'fa" => scored.push(("输入法".into(), 10.0)),
                _ => scored.push((self.buffer.clone(), 0.0)),
            }
        }

        scored.sort_by(|a, b| b.1.total_cmp(&a.1));
        scored.dedup_by(|a, b| a.0 == b.0);

        let cands: Vec<Candidate> = scored
            .into_iter()
            .take(12)
            .enumerate()
            .map(|(i, (w, _))| Candidate {
                id: i as u32,
                text: w,
                pinyin: preedit.clone(),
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
