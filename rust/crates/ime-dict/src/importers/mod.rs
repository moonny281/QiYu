pub mod plain_text;
pub mod rime_yaml;
pub mod scel;

use std::path::Path;

use crate::{DictEntry, DictError};

pub fn import_auto(path: impl AsRef<Path>) -> Result<Vec<DictEntry>, DictError> {
    let path = path.as_ref();
    let ext = path
        .extension()
        .and_then(|s| s.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();

    match ext.as_str() {
        "scel" | "qcel" => scel::parse_scel(path),
        "yaml" | "yml" => rime_yaml::parse_rime_yaml(path),
        _ => plain_text::parse_plain_text(path),
    }
}
