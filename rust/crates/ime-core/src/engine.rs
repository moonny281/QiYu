use std::collections::HashMap;
use std::path::{Path, PathBuf};

use ime_crypto::{backup, MasterKey};
use ime_dict::builder::build_imedict;
use ime_dict::importers::import_auto;
use ime_dict::reader::MappedDict;
use ime_lm::{best_correction, suggest_english, UserHabitModel};
use ime_store::{coarsen_to_day, BackupPayload, EncryptedHabitStore, UserWordRecord};

use crate::double_pinyin::Scheme;
use crate::fuzzy::FuzzyConfig;
use crate::lattice::{
    analyze, build_word_edges, viterbi, Hit, WordSource, WEIGHT_SCALE, WORD_COST,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InputMode {
    Chinese,
    English,
}

#[derive(Debug, Clone)]
pub struct EngineConfig {
    pub fuzzy: FuzzyConfig,
    pub scheme: Scheme,
    pub max_candidates: usize,
    pub learn: bool,
    pub english_autocorrect: bool,
}

impl Default for EngineConfig {
    fn default() -> Self {
        Self {
            fuzzy: FuzzyConfig::default(),
            scheme: Scheme::Full,
            max_candidates: 40,
            learn: true,
            english_autocorrect: false,
        }
    }
}

#[derive(Debug, Clone)]
pub struct Candidate {
    pub id: u32,
    pub text: String,
    pub pinyin: String,
    pub comment: String,
    pub consumed_len: usize,
    pub is_user_word: bool,
    pub is_pinned: bool,
}

#[derive(Debug, Clone, Default)]
pub struct EngineOutput {
    pub preedit: String,
    pub commit_text: Option<String>,
    pub candidates: Vec<Candidate>,
    pub next_key_hints: Vec<u8>,
    pub composing: bool,
}

#[derive(Debug, Clone, Default)]
pub struct EngineStats {
    pub user_words: u32,
    pub blocked_words: u32,
    pub bigrams: u32,
    pub dict_count: u32,
    pub dict_entries: u64,
}

#[derive(Debug, Clone)]
pub struct DictInfo {
    pub name: String,
    pub entries: u64,
    pub builtin: bool,
}

#[derive(Debug, Clone)]
struct Cand {
    text: String,
    key: String,
    comment: String,
    consumed: usize,
    user: bool,
    parts: Vec<(String, String)>,
    score: f32,
}

struct NamedDict {
    name: String,
    dict: MappedDict,
}

/// Dictionary + habit view handed to the lattice decoder.
struct Lex<'a> {
    dicts: &'a [NamedDict],
    habits: &'a UserHabitModel,
    today: u32,
}

const USER_WORD_BASE: f32 = 9.0;

impl WordSource for Lex<'_> {
    fn exact(&self, key: &str, limit: usize) -> Vec<Hit> {
        let mut map: HashMap<String, (f32, bool)> = HashMap::new();
        for nd in self.dicts {
            for c in nd.dict.lookup_full(key, limit) {
                if self.habits.is_blocked(key, &c.word) {
                    continue;
                }
                let sc = c.weight as f32 / WEIGHT_SCALE + self.habits.habit_boost(key, &c.word, self.today);
                let e = map.entry(c.word).or_insert((sc, false));
                if sc > e.0 {
                    e.0 = sc;
                }
            }
        }
        for h in self.habits.user_words_for(key, self.today) {
            map.entry(h.word).or_insert((USER_WORD_BASE + h.boost, true));
        }
        let mut v: Vec<Hit> = map
            .into_iter()
            .map(|(word, (score, user))| Hit { word, key: key.to_string(), score, user })
            .collect();
        v.sort_by(|a, b| b.score.total_cmp(&a.score).then_with(|| a.word.cmp(&b.word)));
        v.truncate(limit);
        v
    }

    fn prefix(&self, key: &str, max_keys: usize, per_key: usize) -> Vec<Hit> {
        let mut best: HashMap<String, Hit> = HashMap::new();
        for nd in self.dicts {
            for (k, c) in nd.dict.prefix_entries(key, max_keys, per_key) {
                if self.habits.is_blocked(&k, &c.word) {
                    continue;
                }
                let sc = c.weight as f32 / WEIGHT_SCALE + self.habits.habit_boost(&k, &c.word, self.today);
                let hit = Hit { word: c.word.clone(), key: k, score: sc, user: false };
                match best.get(&c.word) {
                    Some(old) if old.score >= sc => {}
                    _ => {
                        best.insert(c.word, hit);
                    }
                }
            }
        }
        let mut v: Vec<Hit> = best.into_values().collect();
        v.sort_by(|a, b| b.score.total_cmp(&a.score).then_with(|| a.word.cmp(&b.word)));
        v.truncate(max_keys.max(8));
        v
    }

    fn has_prefix(&self, key: &str) -> bool {
        self.dicts.iter().any(|d| d.dict.has_prefix(key)) || self.habits.has_key_prefix(key)
    }

    fn bigram(&self, prev: &str, next: &str) -> f32 {
        self.habits.bigram_boost(prev, next, self.today)
    }
}

/// Core IME state machine owned exclusively by a single dedicated Actor thread.
pub struct CoreEngine {
    dicts: Vec<NamedDict>,
    dict_dir: PathBuf,
    store: Option<EncryptedHabitStore>,
    habits: UserHabitModel,
    config: EngineConfig,
    mode: InputMode,
    incognito: bool,
    buffer: String,
    last_committed_word: Option<String>,
    cands: Vec<Cand>,
    chain: Vec<(String, String)>,
}

fn sanitize_name(name: &str) -> String {
    let s: String = name
        .chars()
        .map(|c| if c.is_alphanumeric() || c == '_' || c == '-' { c } else { '_' })
        .collect();
    if s.is_empty() { "dict".to_string() } else { s }
}

impl CoreEngine {
    pub fn new(dict_dir: PathBuf, user_db_path: Option<PathBuf>, dek: Option<MasterKey>) -> Self {
        let mut dicts = Vec::new();
        if let Ok(read_dir) = std::fs::read_dir(&dict_dir) {
            let mut paths: Vec<PathBuf> = read_dir.flatten().map(|e| e.path()).collect();
            paths.sort();
            for p in paths {
                if p.extension().and_then(|s| s.to_str()) == Some("imedict") {
                    if let Ok(d) = MappedDict::open(&p) {
                        let stem = p.file_stem().and_then(|s| s.to_str()).unwrap_or("dict").to_string();
                        dicts.push(NamedDict { name: stem, dict: d });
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
                    if let Ok(bigrams) = s.load_all_bigrams() {
                        habits.hydrate_bigrams(bigrams);
                    }
                    Some(s)
                }
                Err(_) => None,
            },
            _ => None,
        };
        Self {
            dicts,
            dict_dir,
            store,
            habits,
            config: EngineConfig::default(),
            mode: InputMode::Chinese,
            incognito: false,
            buffer: String::new(),
            last_committed_word: None,
            cands: Vec::new(),
            chain: Vec::new(),
        }
    }

    pub fn has_store(&self) -> bool {
        self.store.is_some()
    }

    // ------------------------------------------------------------------ configuration
    pub fn set_config(&mut self, cfg: EngineConfig) -> EngineOutput {
        self.config = cfg;
        self.reset_composition()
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
        self.cands.clear();
        self.chain.clear();
        EngineOutput::default()
    }

    fn learning_enabled(&self) -> bool {
        !self.incognito && self.config.learn
    }

    // ------------------------------------------------------------------ key handling
    pub fn process_key(&mut self, ch: char, unix_secs: i64) -> EngineOutput {
        let accept = match self.mode {
            InputMode::Chinese => ch.is_ascii_alphabetic() || (ch == '\'' && !self.buffer.is_empty()),
            InputMode::English => {
                ch.is_ascii_alphabetic() || ((ch == '\'' || ch == '-') && !self.buffer.is_empty())
            }
        };
        if !accept {
            return EngineOutput { commit_text: Some(ch.to_string()), ..Default::default() };
        }
        if self.buffer.len() >= 64 {
            return self.recompute(unix_secs);
        }
        if ch == '\'' && self.buffer.ends_with('\'') {
            return self.recompute(unix_secs);
        }
        match self.mode {
            InputMode::Chinese => self.buffer.push(ch.to_ascii_lowercase()),
            InputMode::English => self.buffer.push(ch),
        }
        self.recompute(unix_secs)
    }

    pub fn backspace(&mut self, unix_secs: i64) -> EngineOutput {
        if self.buffer.is_empty() {
            return EngineOutput::default();
        }
        self.buffer.pop();
        if self.buffer.is_empty() {
            self.cands.clear();
            self.chain.clear();
            return EngineOutput::default();
        }
        self.recompute(unix_secs)
    }

    /// Enter while composing: commit exactly what was typed.
    pub fn commit_raw(&mut self) -> EngineOutput {
        if self.buffer.is_empty() {
            return EngineOutput::default();
        }
        let text = self.buffer.replace('\'', if self.mode == InputMode::English { "'" } else { "" });
        self.buffer.clear();
        self.cands.clear();
        self.chain.clear();
        EngineOutput { commit_text: Some(text), ..Default::default() }
    }

    /// Space while composing.
    pub fn commit_space(&mut self, unix_secs: i64) -> EngineOutput {
        if self.buffer.is_empty() {
            return EngineOutput::default();
        }
        if self.mode == InputMode::English {
            let typed = self.buffer.clone();
            let word = if self.config.english_autocorrect {
                best_correction(&typed).unwrap_or(typed)
            } else {
                typed
            };
            self.buffer.clear();
            self.cands.clear();
            return EngineOutput { commit_text: Some(format!("{word} ")), ..Default::default() };
        }
        self.select_candidate(0, unix_secs)
    }

    pub fn select_candidate(&mut self, index: usize, unix_secs: i64) -> EngineOutput {
        let Some(chosen) = self.cands.get(index).cloned() else {
            return EngineOutput::default();
        };
        let today = coarsen_to_day(unix_secs);

        if self.mode == InputMode::English {
            self.buffer.clear();
            self.cands.clear();
            return EngineOutput { commit_text: Some(format!("{} ", chosen.text)), ..Default::default() };
        }

        if self.learning_enabled() {
            let mut prev = self.last_committed_word.clone();
            for (key, word) in &chosen.parts {
                if !key.is_empty() {
                    self.habits.record_selection(key, word, prev.as_deref(), unix_secs);
                }
                prev = Some(word.clone());
            }
        }
        self.chain.extend(chosen.parts.iter().cloned());
        self.last_committed_word = Some(chosen.text.clone());

        let drain = chosen.consumed.min(self.buffer.len());
        if drain > 0 && drain < self.buffer.len() {
            self.buffer.drain(..drain);
            let mut next = self.recompute(unix_secs);
            next.commit_text = Some(chosen.text);
            return next;
        }

        self.buffer.clear();
        self.finish_phrase(unix_secs);
        self.maybe_autoflush();

        let preds: Vec<Cand> = if self.incognito {
            Vec::new()
        } else {
            self.habits
                .next_word_predictions(&chosen.text, 8, today)
                .into_iter()
                .map(|w| Cand {
                    text: w,
                    key: String::new(),
                    comment: String::new(),
                    consumed: 0,
                    user: true,
                    parts: Vec::new(),
                    score: 0.0,
                })
                .collect()
        };
        self.cands = preds.clone();
        EngineOutput {
            preedit: String::new(),
            commit_text: Some(chosen.text),
            candidates: self.export(&preds),
            next_key_hints: Vec::new(),
            composing: false,
        }
    }

    /// When a composition ends after several selections, remember the whole phrase.
    fn finish_phrase(&mut self, unix_secs: i64) {
        let chain = std::mem::take(&mut self.chain);
        if !self.learning_enabled() || chain.len() < 2 {
            return;
        }
        let real: Vec<&(String, String)> = chain.iter().filter(|(k, _)| !k.is_empty()).collect();
        if real.len() < 2 || real.len() != chain.len() {
            return;
        }
        let text: String = real.iter().map(|(_, w)| w.as_str()).collect();
        if text.chars().count() > 12 {
            return;
        }
        let key = real.iter().map(|(k, _)| k.as_str()).collect::<Vec<_>>().join("'");
        let today = coarsen_to_day(unix_secs);
        let lex = Lex { dicts: &self.dicts, habits: &self.habits, today };
        if lex.exact(&key, 4).iter().any(|h| h.word == text) && !lex.exact(&key, 4).iter().any(|h| h.user) {
            return;
        }
        self.habits.record_selection(&key, &text, None, unix_secs);
    }

    fn maybe_autoflush(&mut self) {
        if self.habits.dirty_len() >= 24 {
            let _ = self.flush_habits();
        }
    }

    pub fn delete_candidate(&mut self, index: usize, unix_secs: i64) -> EngineOutput {
        if let Some(c) = self.cands.get(index).cloned() {
            if self.mode == InputMode::Chinese && !c.key.is_empty() {
                self.habits.block(&c.key, &c.text, unix_secs);
                if !c.parts.is_empty() && c.parts.len() == 1 && c.parts[0].0 != c.key {
                    self.habits.block(&c.parts[0].0, &c.parts[0].1, unix_secs);
                }
            }
        }
        if self.buffer.is_empty() {
            self.cands.remove(index.min(self.cands.len().saturating_sub(1)).min(self.cands.len()));
            let list = self.cands.clone();
            return EngineOutput { candidates: self.export(&list), ..Default::default() };
        }
        self.recompute(unix_secs)
    }

    pub fn pin_candidate(&mut self, index: usize, pinned: bool, unix_secs: i64) -> EngineOutput {
        if let Some(c) = self.cands.get(index).cloned() {
            if self.mode == InputMode::Chinese && !c.key.is_empty() {
                self.habits.set_pinned(&c.key, &c.text, pinned, unix_secs);
            }
        }
        if self.buffer.is_empty() {
            return EngineOutput::default();
        }
        self.recompute(unix_secs)
    }

    // ------------------------------------------------------------------ dictionaries
    pub fn import_dictionary(&mut self, source_path: &Path, dict_name: &str) -> Result<u32, String> {
        let entries = import_auto(source_path).map_err(|e| e.to_string())?;
        if entries.is_empty() {
            return Err("词库中没有可用词条".to_string());
        }
        let name = sanitize_name(dict_name);
        let stem = format!("user_{name}");
        self.dicts.retain(|d| d.name != stem);
        let target = self.dict_dir.join(format!("{stem}.imedict"));
        let count = build_imedict(&entries, &target).map_err(|e| e.to_string())?;
        let mapped = MappedDict::open(&target).map_err(|e| e.to_string())?;
        self.dicts.push(NamedDict { name: stem, dict: mapped });
        Ok(count as u32)
    }

    pub fn list_dictionaries(&self) -> Vec<DictInfo> {
        self.dicts
            .iter()
            .map(|d| DictInfo {
                name: d.name.strip_prefix("user_").unwrap_or(&d.name).to_string(),
                entries: d.dict.entry_count(),
                builtin: !d.name.starts_with("user_"),
            })
            .collect()
    }

    pub fn remove_dictionary(&mut self, name: &str) -> Result<(), String> {
        let stem = format!("user_{}", sanitize_name(name));
        let before = self.dicts.len();
        self.dicts.retain(|d| d.name != stem);
        if self.dicts.len() == before {
            return Err("词库不存在或为内置词库".to_string());
        }
        let _ = std::fs::remove_file(self.dict_dir.join(format!("{stem}.imedict")));
        Ok(())
    }

    // ------------------------------------------------------------------ personal data
    pub fn flush_habits(&mut self) -> Result<(), String> {
        if let Some(store) = &self.store {
            let (words, bigrams) = self.habits.drain_dirty();
            store.flush_words(&words).map_err(|e| e.to_string())?;
            store.flush_bigrams(&bigrams).map_err(|e| e.to_string())?;
            let (dw, db) = self.habits.drain_deleted();
            store.delete_words(&dw).map_err(|e| e.to_string())?;
            store.delete_bigrams(&db).map_err(|e| e.to_string())?;
        }
        Ok(())
    }

    pub fn list_user_words(&self, limit: usize, unix_secs: i64) -> Vec<UserWordRecord> {
        self.habits.list_words(limit, coarsen_to_day(unix_secs))
    }

    pub fn list_blocked_words(&self, limit: usize) -> Vec<UserWordRecord> {
        self.habits.list_blocked(limit)
    }

    pub fn delete_user_word(&mut self, pinyin: &str, word: &str) -> Result<(), String> {
        self.habits.remove(pinyin, word);
        self.flush_habits()
    }

    pub fn clear_user_data(&mut self) -> Result<(), String> {
        self.habits.clear();
        self.last_committed_word = None;
        if let Some(store) = &self.store {
            store.clear_all().map_err(|e| e.to_string())?;
        }
        Ok(())
    }

    pub fn stats(&self) -> EngineStats {
        EngineStats {
            user_words: self.habits.word_count() as u32,
            blocked_words: self.habits.blocked_count() as u32,
            bigrams: self.habits.bigram_count() as u32,
            dict_count: self.dicts.len() as u32,
            dict_entries: self.dicts.iter().map(|d| d.dict.entry_count()).sum(),
        }
    }

    pub fn export_backup(&mut self, path: &Path, passphrase: &str) -> Result<u32, String> {
        if passphrase.chars().count() < 6 {
            return Err("备份口令至少 6 位".to_string());
        }
        let payload = self.habits.export_payload();
        let count = payload.words.len() as u32;
        let raw = bincode::serialize(&payload).map_err(|e| e.to_string())?;
        let sealed = backup::seal_backup(passphrase, &raw).map_err(|e| e.to_string())?;
        std::fs::write(path, sealed).map_err(|e| e.to_string())?;
        Ok(count)
    }

    pub fn import_backup(&mut self, path: &Path, passphrase: &str) -> Result<u32, String> {
        let blob = std::fs::read(path).map_err(|e| e.to_string())?;
        let raw = backup::open_backup(passphrase, &blob).map_err(|_| "口令错误或备份文件已损坏".to_string())?;
        let payload: BackupPayload = bincode::deserialize(&raw).map_err(|e| e.to_string())?;
        let n = self.habits.import_payload(payload) as u32;
        self.flush_habits()?;
        Ok(n)
    }

    // ------------------------------------------------------------------ decoding
    fn export(&self, list: &[Cand]) -> Vec<Candidate> {
        list.iter()
            .enumerate()
            .map(|(i, c)| Candidate {
                id: i as u32,
                text: c.text.clone(),
                pinyin: c.key.clone(),
                comment: c.comment.clone(),
                consumed_len: c.consumed,
                is_user_word: c.user,
                is_pinned: !c.key.is_empty() && self.habits.is_pinned(&c.key, &c.text),
            })
            .collect()
    }

    fn recompute(&mut self, unix_secs: i64) -> EngineOutput {
        if self.buffer.is_empty() {
            self.cands.clear();
            return EngineOutput::default();
        }
        let (preedit, mut pool) = if self.mode == InputMode::English {
            self.decode_english()
        } else {
            self.decode_chinese(unix_secs)
        };
        pool.sort_by(|a, b| b.score.total_cmp(&a.score));
        let mut seen = std::collections::HashSet::new();
        pool.retain(|c| seen.insert(c.text.clone()));
        pool.truncate(self.config.max_candidates.max(8));
        self.cands = pool.clone();
        EngineOutput {
            preedit,
            commit_text: None,
            candidates: self.export(&pool),
            next_key_hints: Vec::new(),
            composing: true,
        }
    }

    fn decode_english(&self) -> (String, Vec<Cand>) {
        let typed = self.buffer.clone();
        let full = typed.len();
        let mut pool = vec![Cand {
            text: typed.clone(),
            key: String::new(),
            comment: String::new(),
            consumed: full,
            user: false,
            parts: Vec::new(),
            score: 1000.0,
        }];
        for (i, w) in suggest_english(&typed, 12).into_iter().enumerate() {
            pool.push(Cand {
                text: w,
                key: String::new(),
                comment: String::new(),
                consumed: full,
                user: false,
                parts: Vec::new(),
                score: 900.0 - i as f32,
            });
        }
        (typed, pool)
    }

    fn decode_chinese(&self, unix_secs: i64) -> (String, Vec<Cand>) {
        let today = coarsen_to_day(unix_secs);
        let lex = Lex { dicts: &self.dicts, habits: &self.habits, today };
        let an = analyze(&self.buffer, self.config.scheme, &self.config.fuzzy);
        let n = an.n();
        let full_len = self.buffer.len();
        let edges = build_word_edges(&an, &lex);
        let paths = viterbi(&an, &edges, &lex, self.last_committed_word.as_deref());

        let mut pool: Vec<Cand> = Vec::new();
        let preedit = paths.first().map(|p| p.preedit()).unwrap_or_default();

        // A. sentence paths covering the whole input
        for p in &paths {
            let tier = if p.has_literal() {
                200.0
            } else if p.has_partial() {
                300.0
            } else {
                1000.0
            };
            let parts: Vec<(String, String)> = p
                .words
                .iter()
                .filter(|w| !w.literal)
                .map(|w| (w.key.clone(), w.word.clone()))
                .collect();
            let key = parts.iter().map(|(k, _)| k.as_str()).collect::<Vec<_>>().join("'");
            pool.push(Cand {
                text: p.text(),
                key: if p.has_literal() { String::new() } else { key },
                comment: p.preedit(),
                consumed: full_len,
                user: p.words.iter().any(|w| w.user),
                parts: if p.has_literal() { Vec::new() } else { parts },
                score: tier + p.score,
            });
        }

        // B. every exact full-length word (homophones)
        for we in edges.first().into_iter().flatten() {
            if we.end == n && !we.partial {
                for h in &we.hits {
                    pool.push(Cand {
                        text: h.word.clone(),
                        key: h.key.clone(),
                        comment: we.shown.clone(),
                        consumed: full_len,
                        user: h.user,
                        parts: vec![(h.key.clone(), h.word.clone())],
                        score: 1000.0 + (h.score - WORD_COST - we.penalty),
                    });
                }
            }
        }

        // C. abbreviation (简拼) words
        let letters: String = an.letters.iter().collect();
        if (2..=12).contains(&n) && self.config.scheme == Scheme::Full && !self.buffer.contains('\'') {
            for nd in &self.dicts {
                for c in nd.dict.lookup_abbr(&letters, 12) {
                    if self.habits.is_blocked(&letters, &c.word) {
                        continue;
                    }
                    pool.push(Cand {
                        text: c.word,
                        key: letters.clone(),
                        comment: letters.clone(),
                        consumed: full_len,
                        user: false,
                        parts: Vec::new(),
                        score: 800.0 + c.weight as f32 / WEIGHT_SCALE,
                    });
                }
            }
        }

        // D. completions of the best reading (e.g. `nihao` -> 你好吗)
        if let Some(best) = paths.first() {
            if !best.has_literal() && !best.has_partial() {
                let typed_key = best
                    .words
                    .iter()
                    .map(|w| w.key.as_str())
                    .collect::<Vec<_>>()
                    .join("'");
                if !typed_key.is_empty() {
                    for h in lex.prefix(&typed_key, 8, 2) {
                        if h.key.len() > typed_key.len() {
                            pool.push(Cand {
                                text: h.word.clone(),
                                key: h.key.clone(),
                                comment: h.key.clone(),
                                consumed: full_len,
                                user: false,
                                parts: vec![(h.key, h.word)],
                                score: 300.0 + h.score - WORD_COST,
                            });
                        }
                    }
                }
            }
        }

        // E. leading words for step-by-step selection of long input
        let mut prefix_pool: Vec<Cand> = Vec::new();
        for we in edges.first().into_iter().flatten() {
            if we.end < n && !we.partial {
                for h in we.hits.iter().take(4) {
                    prefix_pool.push(Cand {
                        text: h.word.clone(),
                        key: h.key.clone(),
                        comment: we.shown.clone(),
                        consumed: an.raw_off[we.end],
                        user: h.user,
                        parts: vec![(h.key.clone(), h.word.clone())],
                        score: 500.0 + we.end as f32 * 20.0 + (h.score - WORD_COST - we.penalty),
                    });
                }
            }
        }
        prefix_pool.sort_by(|a, b| b.score.total_cmp(&a.score));
        prefix_pool.truncate(12);
        pool.extend(prefix_pool);

        // F. the raw letters as typed
        pool.push(Cand {
            text: self.buffer.replace('\'', ""),
            key: String::new(),
            comment: String::new(),
            consumed: full_len,
            user: false,
            parts: Vec::new(),
            score: -100.0,
        });
        (preedit, pool)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DAY: i64 = 20_000 * 86_400;

    fn test_engine(name: &str, entries: &[(&str, &str, i32)]) -> CoreEngine {
        let dir = std::env::temp_dir().join(format!("qiyu_eng_{}_{}", name, std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let list: Vec<ime_dict::DictEntry> = entries
            .iter()
            .map(|(w, p, wt)| ime_dict::DictEntry { word: w.to_string(), pinyin: p.to_string(), weight: *wt })
            .collect();
        build_imedict(&list, dir.join("base.imedict")).unwrap();
        CoreEngine::new(dir, None, None)
    }

    fn type_str(e: &mut CoreEngine, s: &str) -> EngineOutput {
        let mut out = EngineOutput::default();
        for c in s.chars() {
            out = e.process_key(c, DAY);
        }
        out
    }

    fn base_entries() -> Vec<(&'static str, &'static str, i32)> {
        vec![
            ("我", "wo", 26000),
            ("想", "xiang", 25000),
            ("吃", "chi", 24000),
            ("饭", "fan", 23000),
            ("吃饭", "chi'fan", 27000),
            ("我想", "wo'xiang", 26500),
            ("你好", "ni'hao", 29000),
            ("你", "ni", 28000),
            ("好", "hao", 27000),
            ("西安", "xi'an", 26000),
            ("先", "xian", 25000),
            ("中国", "zhong'guo", 28500),
            ("中", "zhong", 26000),
            ("是", "shi", 28000),
            ("时", "shi", 25000),
            ("事", "shi", 24500),
            ("栖语", "qi'yu", 20000),
        ]
    }

    #[test]
    fn sentence_decoding_prefers_words() {
        let mut e = test_engine("sent", &base_entries());
        let out = type_str(&mut e, "woxiangchifan");
        assert_eq!(out.candidates[0].text, "我想吃饭");
        assert!(out.preedit.contains("wo'xiang'chi'fan"));
    }

    #[test]
    fn ambiguity_and_homophones() {
        let mut e = test_engine("amb", &base_entries());
        let out = type_str(&mut e, "xian");
        assert!(out.candidates.iter().any(|c| c.text == "先"));
        let mut e2 = test_engine("amb2", &base_entries());
        let out = type_str(&mut e2, "xi'an");
        assert_eq!(out.candidates[0].text, "西安");
        let mut e3 = test_engine("amb3", &base_entries());
        let out = type_str(&mut e3, "shi");
        let texts: Vec<&str> = out.candidates.iter().map(|c| c.text.as_str()).collect();
        assert_eq!(&texts[..3], &["是", "时", "事"]);
    }

    #[test]
    fn abbreviation_and_partial() {
        let mut e = test_engine("abbr", &base_entries());
        let out = type_str(&mut e, "zg");
        assert!(out.candidates.iter().any(|c| c.text == "中国"));
        let mut e2 = test_engine("part", &base_entries());
        let out = type_str(&mut e2, "zhon");
        assert!(out.candidates.iter().any(|c| c.text == "中国" || c.text == "中"));
        let mut e3 = test_engine("part2", &base_entries());
        let out = type_str(&mut e3, "nih");
        assert!(out.candidates.iter().any(|c| c.text == "你好"));
    }

    #[test]
    fn partial_commit_keeps_remaining_input() {
        let mut e = test_engine("pc", &base_entries());
        let out = type_str(&mut e, "nihaoshi");
        let idx = out.candidates.iter().position(|c| c.text == "你好").expect("你好 prefix candidate");
        let out2 = e.select_candidate(idx, DAY);
        assert_eq!(out2.commit_text.as_deref(), Some("你好"));
        assert!(out2.preedit.contains("shi"));
    }

    #[test]
    fn fuzzy_and_double_pinyin() {
        let mut e = test_engine("fz", &base_entries());
        e.set_config(EngineConfig {
            fuzzy: FuzzyConfig { z_zh: true, ..Default::default() },
            ..Default::default()
        });
        let out = type_str(&mut e, "zongguo");
        assert!(out.candidates.iter().any(|c| c.text == "中国"));
        let mut d = test_engine("dp", &base_entries());
        d.set_config(EngineConfig { scheme: Scheme::Xiaohe, ..Default::default() });
        let out = type_str(&mut d, "woxlii");
        assert!(out.candidates.iter().any(|c| c.text == "我想" || c.text == "我"));
        let mut d2 = test_engine("dp2", &base_entries());
        d2.set_config(EngineConfig { scheme: Scheme::Xiaohe, ..Default::default() });
        let out = type_str(&mut d2, "vsgo");
        assert_eq!(out.candidates[0].text, "中国");
    }

    #[test]
    fn learns_phrases_and_blocks_words() {
        let mut e = test_engine("learn", &base_entries());
        type_str(&mut e, "woxiangchifan");
        let out = e.select_candidate(0, DAY);
        assert_eq!(out.commit_text.as_deref(), Some("我想吃饭"));
        // the learned phrase must now be an exact candidate for its pinyin
        let out = type_str(&mut e, "woxiangchifan");
        assert_eq!(out.candidates[0].text, "我想吃饭");
        assert!(e.stats().user_words >= 3, "phrase and its parts are remembered");
        // blocking hides a static word
        let mut e2 = test_engine("block", &base_entries());
        let out = type_str(&mut e2, "shi");
        let idx = out.candidates.iter().position(|c| c.text == "时").unwrap();
        let out = e2.delete_candidate(idx, DAY);
        assert!(!out.candidates.iter().any(|c| c.text == "时"));
        assert!(out.candidates.iter().any(|c| c.text == "是"));
    }

    #[test]
    fn english_mode_keeps_case_and_suggests() {
        let mut e = test_engine("en", &base_entries());
        e.set_mode(InputMode::English);
        let out = type_str(&mut e, "Hel");
        assert_eq!(out.candidates[0].text, "Hel");
        assert!(out.candidates.iter().any(|c| c.text == "Hello"));
        let out = e.commit_space(DAY);
        assert_eq!(out.commit_text.as_deref(), Some("Hel "));
        let mut e2 = test_engine("en2", &base_entries());
        e2.set_mode(InputMode::English);
        e2.set_config(EngineConfig { english_autocorrect: true, ..Default::default() });
        type_str(&mut e2, "teh");
        assert_eq!(e2.commit_space(DAY).commit_text.as_deref(), Some("the "));
    }

    #[test]
    fn user_dict_import_and_removal() {
        let mut e = test_engine("imp", &base_entries());
        let src = std::env::temp_dir().join(format!("qiyu_imp_{}.txt", std::process::id()));
        std::fs::write(&src, "月光\tyue'guang\t20000\n").unwrap();
        assert_eq!(e.import_dictionary(&src, "my dict").unwrap(), 1);
        assert!(type_str(&mut e, "yueguang").candidates.iter().any(|c| c.text == "月光"));
        assert_eq!(e.list_dictionaries().iter().filter(|d| !d.builtin).count(), 1);
        e.remove_dictionary("my dict").unwrap();
        assert!(e.list_dictionaries().iter().all(|d| d.builtin));
    }

    #[test]
    fn backup_roundtrip_via_engine() {
        let mut e = test_engine("bak", &base_entries());
        type_str(&mut e, "nihao");
        let sel = e.select_candidate(0, DAY);
        assert_eq!(sel.commit_text.as_deref(), Some("你好"));
        let f = std::env::temp_dir().join(format!("qiyu_bak_{}.qiyubak", std::process::id()));
        assert!(e.export_backup(&f, "123").is_err());
        assert_eq!(e.export_backup(&f, "secret-pass").unwrap(), 1);
        let mut e2 = test_engine("bak2", &base_entries());
        assert!(e2.import_backup(&f, "wrong-pass").is_err());
        assert_eq!(e2.import_backup(&f, "secret-pass").unwrap(), 1);
        assert_eq!(e2.stats().user_words, 1);
    }

    /// Quality harness against the real built-in dictionary.
    /// Run: QIYU_TEST_DICT=/path/to/dicts cargo test -p ime-core real_dict -- --ignored --nocapture
    #[test]
    #[ignore]
    fn real_dict_quality() {
        let Ok(dir) = std::env::var("QIYU_TEST_DICT") else { return };
        let cases: &[(&str, &str)] = &[
            ("nihao", "你好"),
            ("woxiangchifan", "我想吃饭"),
            ("zhongguo", "中国"),
            ("jintiantianqihenhao", "今天天气很好"),
            ("womenyiqiquchifan", "我们一起去吃饭"),
            ("shurufa", "输入法"),
            ("zhongwenshurufa", "中文输入法"),
            ("woaizhongguo", "我爱中国"),
            ("xianzai", "现在"),
            ("tamenzaizuoshenme", "他们在做什么"),
            ("pingguoshouji", "苹果手机"),
            ("mingtianjian", "明天见"),
            ("woxiangshuijiao", "我想睡觉"),
            ("zheshiyigeceshi", "这是一个测试"),
            ("xiexienihendehelp", ""),
        ];
        let mut ok = 0;
        for (py, want) in cases {
            let mut e = CoreEngine::new(std::path::PathBuf::from(&dir), None, None);
            let out = type_str(&mut e, py);
            let top: Vec<String> = out.candidates.iter().take(5).map(|c| c.text.clone()).collect();
            let hit = want.is_empty() || top.first().map(|t| t == want).unwrap_or(false);
            if hit { ok += 1; }
            println!("{:<22} want={:<10} top5={:?} {}", py, want, top, if hit { "OK" } else { "MISS" });
        }
        println!("score {}/{}", ok, cases.len());
    }

    #[test]
    #[ignore]
    fn real_dict_latency() {
        let Ok(dir) = std::env::var("QIYU_TEST_DICT") else { return };
        let mut e = CoreEngine::new(std::path::PathBuf::from(&dir), None, None);
        e.set_config(EngineConfig {
            fuzzy: FuzzyConfig { z_zh: true, c_ch: true, s_sh: true, n_l: true, in_ing: true, en_eng: true, an_ang: true, f_h: true },
            ..Default::default()
        });
        let text = "womenmingtianyiqiquzhongguoshangchangmaidongxi";
        let mut worst = std::time::Duration::ZERO;
        for c in text.chars() {
            let t = std::time::Instant::now();
            let _ = e.process_key(c, DAY);
            worst = worst.max(t.elapsed());
        }
        println!("worst keystroke with all fuzzy rules on: {:?}", worst);
    }
}
