pub mod actor;
pub mod double_pinyin;
pub mod engine;
pub mod fuzzy;
pub mod lattice;
pub mod syllable;
mod syllable_table;

pub use actor::EngineActorHandle;
pub use double_pinyin::Scheme;
pub use engine::{
    Candidate, CoreEngine, DictInfo, EngineConfig, EngineOutput, EngineStats, InputMode,
};
pub use fuzzy::FuzzyConfig;
pub use ime_store::UserWordRecord;
