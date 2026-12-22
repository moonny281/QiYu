use std::path::PathBuf;
use std::sync::Arc;

use ime_core::{
    CoreEngine, EngineActorHandle, EngineConfig, EngineOutput, FuzzyConfig, InputMode, Scheme,
};
use ime_crypto::MasterKey;
use thiserror::Error;

uniffi::setup_scaffolding!();

#[derive(Debug, Error, uniffi::Error)]
pub enum ImeError {
    #[error("engine crashed and degraded to passthrough: {msg}")]
    EngineCrashed { msg: String },
    #[error("invalid key material")]
    InvalidKey,
    #[error("operation failed: {msg}")]
    OperationFailed { msg: String },
}

#[derive(uniffi::Enum, Clone, Copy, Debug)]
pub enum FfiInputMode {
    Chinese,
    English,
}

#[derive(uniffi::Enum, Clone, Copy, Debug)]
pub enum FfiScheme {
    Full,
    Xiaohe,
    Ziranma,
}

#[derive(uniffi::Record, Clone, Debug)]
pub struct FfiConfig {
    pub fuzzy_z_zh: bool,
    pub fuzzy_c_ch: bool,
    pub fuzzy_s_sh: bool,
    pub fuzzy_n_l: bool,
    pub fuzzy_f_h: bool,
    pub fuzzy_in_ing: bool,
    pub fuzzy_en_eng: bool,
    pub fuzzy_an_ang: bool,
    pub scheme: FfiScheme,
    pub max_candidates: u32,
    pub learn: bool,
    pub english_autocorrect: bool,
}

impl From<FfiConfig> for EngineConfig {
    fn from(c: FfiConfig) -> Self {
        EngineConfig {
            fuzzy: FuzzyConfig {
                z_zh: c.fuzzy_z_zh,
                c_ch: c.fuzzy_c_ch,
                s_sh: c.fuzzy_s_sh,
                n_l: c.fuzzy_n_l,
                f_h: c.fuzzy_f_h,
                in_ing: c.fuzzy_in_ing,
                en_eng: c.fuzzy_en_eng,
                an_ang: c.fuzzy_an_ang,
            },
            scheme: match c.scheme {
                FfiScheme::Full => Scheme::Full,
                FfiScheme::Xiaohe => Scheme::Xiaohe,
                FfiScheme::Ziranma => Scheme::Ziranma,
            },
            max_candidates: c.max_candidates.clamp(8, 100) as usize,
            learn: c.learn,
            english_autocorrect: c.english_autocorrect,
        }
    }
}

#[derive(uniffi::Record, Clone, Debug)]
pub struct FfiCandidate {
    pub id: u32,
    pub text: String,
    /// Pinyin reading shown under the candidate in the expanded panel.
    pub comment: String,
    pub is_user_word: bool,
    pub is_pinned: bool,
}

#[derive(uniffi::Record, Clone, Debug)]
pub struct FfiEngineOutput {
    pub preedit: String,
    pub commit_text: Option<String>,
    pub candidates: Vec<FfiCandidate>,
    pub next_key_hints: Vec<u8>,
    pub composing: bool,
}

impl From<EngineOutput> for FfiEngineOutput {
    fn from(o: EngineOutput) -> Self {
        Self {
            preedit: o.preedit,
            commit_text: o.commit_text,
            candidates: o
                .candidates
                .into_iter()
                .map(|c| FfiCandidate {
                    id: c.id,
                    text: c.text,
                    comment: c.comment,
                    is_user_word: c.is_user_word,
                    is_pinned: c.is_pinned,
                })
                .collect(),
            next_key_hints: o.next_key_hints,
            composing: o.composing,
        }
    }
}

#[derive(uniffi::Record, Clone, Debug)]
pub struct FfiUserWord {
    pub word: String,
    pub pinyin: String,
    pub score: f32,
    pub pinned: bool,
}

#[derive(uniffi::Record, Clone, Debug)]
pub struct FfiDictInfo {
    pub name: String,
    pub entries: u64,
    pub builtin: bool,
}

#[derive(uniffi::Record, Clone, Debug)]
pub struct FfiStats {
    pub user_words: u32,
    pub blocked_words: u32,
    pub bigrams: u32,
    pub dict_count: u32,
    pub dict_entries: u64,
}

/// Generate a fresh 32-byte DEK inside Rust for Kotlin KeystoreVault to wrap.
#[uniffi::export]
pub fn generate_fresh_dek() -> Vec<u8> {
    MasterKey::generate().as_bytes().to_vec()
}

#[derive(uniffi::Object)]
pub struct QiyuRustEngine {
    actor: EngineActorHandle,
}

fn crashed(what: &str) -> ImeError {
    ImeError::EngineCrashed { msg: format!("actor unavailable during {what}") }
}

impl QiyuRustEngine {
    fn out<F>(&self, what: &str, f: F) -> Result<FfiEngineOutput, ImeError>
    where
        F: FnOnce(&mut CoreEngine) -> EngineOutput + Send + 'static,
    {
        self.actor.out(f).map(Into::into).ok_or_else(|| crashed(what))
    }

    fn run<R, F>(&self, what: &str, f: F) -> Result<R, ImeError>
    where
        R: Send + 'static,
        F: FnOnce(&mut CoreEngine) -> R + Send + 'static,
    {
        self.actor.call(f).ok_or_else(|| crashed(what))
    }

    fn run_result<R, F>(&self, what: &str, f: F) -> Result<R, ImeError>
    where
        R: Send + 'static,
        F: FnOnce(&mut CoreEngine) -> Result<R, String> + Send + 'static,
    {
        self.run(what, f)?.map_err(|msg| ImeError::OperationFailed { msg })
    }
}

#[uniffi::export]
impl QiyuRustEngine {
    #[uniffi::constructor]
    pub fn new(
        dict_dir: String,
        user_db_path: Option<String>,
        dek_bytes: Option<Vec<u8>>,
    ) -> Result<Arc<Self>, ImeError> {
        let dek = match dek_bytes {
            Some(b) => Some(MasterKey::from_slice(&b).map_err(|_| ImeError::InvalidKey)?),
            None => None,
        };
        let actor = EngineActorHandle::spawn(PathBuf::from(dict_dir), user_db_path.map(PathBuf::from), dek);
        Ok(Arc::new(Self { actor }))
    }

    pub fn has_user_store(&self) -> Result<bool, ImeError> {
        self.run("has_user_store", |e| e.has_store())
    }

    // ---- typing -------------------------------------------------------------------------
    pub fn process_key(&self, key_code: u8, unix_secs: i64) -> Result<FfiEngineOutput, ImeError> {
        self.out("process_key", move |e| e.process_key(key_code as char, unix_secs))
    }

    pub fn backspace(&self, unix_secs: i64) -> Result<FfiEngineOutput, ImeError> {
        self.out("backspace", move |e| e.backspace(unix_secs))
    }

    pub fn select_candidate(&self, index: u32, unix_secs: i64) -> Result<FfiEngineOutput, ImeError> {
        self.out("select_candidate", move |e| e.select_candidate(index as usize, unix_secs))
    }

    pub fn commit_space(&self, unix_secs: i64) -> Result<FfiEngineOutput, ImeError> {
        self.out("commit_space", move |e| e.commit_space(unix_secs))
    }

    pub fn commit_raw(&self) -> Result<FfiEngineOutput, ImeError> {
        self.out("commit_raw", |e| e.commit_raw())
    }

    pub fn delete_candidate(&self, index: u32, unix_secs: i64) -> Result<FfiEngineOutput, ImeError> {
        self.out("delete_candidate", move |e| e.delete_candidate(index as usize, unix_secs))
    }

    pub fn pin_candidate(&self, index: u32, pinned: bool, unix_secs: i64) -> Result<FfiEngineOutput, ImeError> {
        self.out("pin_candidate", move |e| e.pin_candidate(index as usize, pinned, unix_secs))
    }

    pub fn set_mode(&self, mode: FfiInputMode) -> Result<FfiEngineOutput, ImeError> {
        let m = match mode {
            FfiInputMode::Chinese => InputMode::Chinese,
            FfiInputMode::English => InputMode::English,
        };
        self.out("set_mode", move |e| e.set_mode(m))
    }

    pub fn set_incognito(&self, enabled: bool) -> Result<FfiEngineOutput, ImeError> {
        self.out("set_incognito", move |e| e.set_incognito(enabled))
    }

    pub fn reset_composition(&self) -> Result<FfiEngineOutput, ImeError> {
        self.out("reset_composition", |e| e.reset_composition())
    }

    pub fn set_config(&self, config: FfiConfig) -> Result<FfiEngineOutput, ImeError> {
        let cfg: EngineConfig = config.into();
        self.out("set_config", move |e| e.set_config(cfg))
    }

    // ---- dictionaries -------------------------------------------------------------------
    pub fn import_dictionary(&self, source_path: String, dict_name: String) -> Result<u32, ImeError> {
        self.run_result("import_dictionary", move |e| {
            e.import_dictionary(std::path::Path::new(&source_path), &dict_name)
        })
    }

    pub fn list_dictionaries(&self) -> Result<Vec<FfiDictInfo>, ImeError> {
        self.run("list_dictionaries", |e| {
            e.list_dictionaries()
                .into_iter()
                .map(|d| FfiDictInfo { name: d.name, entries: d.entries, builtin: d.builtin })
                .collect()
        })
    }

    pub fn remove_dictionary(&self, name: String) -> Result<(), ImeError> {
        self.run_result("remove_dictionary", move |e| e.remove_dictionary(&name))
    }

    // ---- personal data ------------------------------------------------------------------
    pub fn flush_habits(&self) -> Result<(), ImeError> {
        self.run_result("flush_habits", |e| e.flush_habits())
    }

    pub fn list_user_words(&self, limit: u32, unix_secs: i64) -> Result<Vec<FfiUserWord>, ImeError> {
        self.run("list_user_words", move |e| {
            e.list_user_words(limit as usize, unix_secs)
                .into_iter()
                .map(|r| FfiUserWord { word: r.word, pinyin: r.pinyin, score: r.ewma_score, pinned: r.pinned })
                .collect()
        })
    }

    pub fn list_blocked_words(&self, limit: u32) -> Result<Vec<FfiUserWord>, ImeError> {
        self.run("list_blocked_words", move |e| {
            e.list_blocked_words(limit as usize)
                .into_iter()
                .map(|r| FfiUserWord { word: r.word, pinyin: r.pinyin, score: r.ewma_score, pinned: false })
                .collect()
        })
    }

    pub fn delete_user_word(&self, pinyin: String, word: String) -> Result<(), ImeError> {
        self.run_result("delete_user_word", move |e| e.delete_user_word(&pinyin, &word))
    }

    pub fn clear_user_data(&self) -> Result<(), ImeError> {
        self.run_result("clear_user_data", |e| e.clear_user_data())
    }

    pub fn stats(&self) -> Result<FfiStats, ImeError> {
        self.run("stats", |e| {
            let s = e.stats();
            FfiStats {
                user_words: s.user_words,
                blocked_words: s.blocked_words,
                bigrams: s.bigrams,
                dict_count: s.dict_count,
                dict_entries: s.dict_entries,
            }
        })
    }

    pub fn export_backup(&self, path: String, passphrase: String) -> Result<u32, ImeError> {
        self.run_result("export_backup", move |e| e.export_backup(std::path::Path::new(&path), &passphrase))
    }

    pub fn import_backup(&self, path: String, passphrase: String) -> Result<u32, ImeError> {
        self.run_result("import_backup", move |e| e.import_backup(std::path::Path::new(&path), &passphrase))
    }
}
