pub mod english;
pub mod user_model;

pub use english::{apply_case, best_correction, is_known_word, suggest_english};
pub use user_model::{UserHabitModel, UserWordHit, MAX_AUTO_BOOST};
