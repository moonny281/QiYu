pub mod builder;
pub mod format;
pub mod importers;
pub mod reader;

use thiserror::Error;

#[derive(Debug, Clone)]
pub struct DictEntry {
    pub word: String,
    pub pinyin: String,
    pub weight: i32,
}

#[derive(Debug, Clone)]
pub struct DictCandidate {
    pub word: String,
    pub weight: i16,
}

#[derive(Debug, Error)]
pub enum DictError {
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
    #[error("invalid dictionary format")]
    InvalidFormat,
    #[error("dictionary build failed: {0}")]
    Build(String),
}
