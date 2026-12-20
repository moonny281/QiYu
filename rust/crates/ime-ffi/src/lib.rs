use std::panic::{catch_unwind, AssertUnwindSafe};
use std::path::PathBuf;
use std::sync::Arc;

use ime_core::{EngineActorHandle, EngineOutput, InputMode};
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

#[derive(uniffi::Record, Clone, Debug)]
pub struct FfiCandidate {
    pub id: u32,
    pub text: String,
    pub is_user_word: bool,
}

#[derive(uniffi::Record, Clone, Debug)]
pub struct FfiEngineOutput {
    pub preedit: String,
    pub commit_text: Option<String>,
    pub candidates: Vec<FfiCandidate>,
    pub next_key_hints: Vec<u8>,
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
                    is_user_word: c.is_user_word,
                })
                .collect(),
            next_key_hints: o.next_key_hints,
        }
    }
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

#[uniffi::export]
impl QiyuRustEngine {
    #[uniffi::constructor]
    pub fn new(
        dict_dir: String,
        user_db_path: Option<String>,
        dek_bytes: Option<Vec<u8>>,
    ) -> Result<Arc<Self>, ImeError> {
        let res = catch_unwind(AssertUnwindSafe(|| {
            let dek = match dek_bytes {
                Some(b) => Some(MasterKey::from_slice(&b).map_err(|_| ImeError::InvalidKey)?),
                None => None,
            };
            let actor = EngineActorHandle::spawn(
                PathBuf::from(dict_dir),
                user_db_path.map(PathBuf::from),
                dek,
            );
            Ok(Arc::new(Self { actor }))
        }));
        match res {
            Ok(inner) => inner,
            Err(_) => Err(ImeError::EngineCrashed {
                msg: "panic during engine init".into(),
            }),
        }
    }

    pub fn process_key(&self, key_code: u8, unix_secs: i64) -> Result<FfiEngineOutput, ImeError> {
        let res = catch_unwind(AssertUnwindSafe(|| {
            self.actor
                .process_key(key_code as char, unix_secs)
                .map(Into::into)
                .ok_or_else(|| ImeError::EngineCrashed {
                    msg: "actor channel closed".into(),
                })
        }));
        res.unwrap_or_else(|_| {
            Err(ImeError::EngineCrashed {
                msg: "panic in process_key".into(),
            })
        })
    }

    pub fn backspace(&self, unix_secs: i64) -> Result<FfiEngineOutput, ImeError> {
        let res = catch_unwind(AssertUnwindSafe(|| {
            self.actor
                .backspace(unix_secs)
                .map(Into::into)
                .ok_or_else(|| ImeError::EngineCrashed {
                    msg: "actor channel closed".into(),
                })
        }));
        res.unwrap_or_else(|_| {
            Err(ImeError::EngineCrashed {
                msg: "panic in backspace".into(),
            })
        })
    }

    pub fn select_candidate(&self, index: u32, unix_secs: i64) -> Result<FfiEngineOutput, ImeError> {
        let res = catch_unwind(AssertUnwindSafe(|| {
            self.actor
                .select_candidate(index as usize, unix_secs)
                .map(Into::into)
                .ok_or_else(|| ImeError::EngineCrashed {
                    msg: "actor channel closed".into(),
                })
        }));
        res.unwrap_or_else(|_| {
            Err(ImeError::EngineCrashed {
                msg: "panic in select_candidate".into(),
            })
        })
    }

    pub fn delete_candidate(&self, index: u32) -> Result<FfiEngineOutput, ImeError> {
        let res = catch_unwind(AssertUnwindSafe(|| {
            self.actor
                .delete_candidate(index as usize)
                .map(Into::into)
                .ok_or_else(|| ImeError::EngineCrashed {
                    msg: "actor channel closed".into(),
                })
        }));
        res.unwrap_or_else(|_| {
            Err(ImeError::EngineCrashed {
                msg: "panic in delete_candidate".into(),
            })
        })
    }

    pub fn set_mode(&self, mode: FfiInputMode) -> Result<FfiEngineOutput, ImeError> {
        let m = match mode {
            FfiInputMode::Chinese => InputMode::Chinese,
            FfiInputMode::English => InputMode::English,
        };
        self.actor
            .set_mode(m)
            .map(Into::into)
            .ok_or_else(|| ImeError::EngineCrashed {
                msg: "actor channel closed".into(),
            })
    }

    pub fn set_incognito(&self, enabled: bool) -> Result<FfiEngineOutput, ImeError> {
        self.actor
            .set_incognito(enabled)
            .map(Into::into)
            .ok_or_else(|| ImeError::EngineCrashed {
                msg: "actor channel closed".into(),
            })
    }

    pub fn reset_composition(&self) -> Result<FfiEngineOutput, ImeError> {
        self.actor
            .reset()
            .map(Into::into)
            .ok_or_else(|| ImeError::EngineCrashed {
                msg: "actor channel closed".into(),
            })
    }

    pub fn import_dictionary(&self, source_path: String, dict_name: String) -> Result<u32, ImeError> {
        self.actor
            .import_dictionary(PathBuf::from(source_path), dict_name)
            .map_err(|msg| ImeError::OperationFailed { msg })
    }

    pub fn flush_habits(&self) -> Result<(), ImeError> {
        self.actor
            .flush()
            .map_err(|msg| ImeError::OperationFailed { msg })
    }
}
