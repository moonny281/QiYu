use std::fs::File;
use std::io::{BufRead, BufReader};
use std::path::Path;

use crate::{DictEntry, DictError};

pub fn parse_rime_yaml(path: &Path) -> Result<Vec<DictEntry>, DictError> {
    let file = File::open(path)?;
    let reader = BufReader::new(file);
    let mut in_body = false;
    let mut entries = Vec::new();

    for line in reader.lines() {
        let line = line?;
        let trimmed = line.trim();
        if trimmed == "..." {
            in_body = true;
            continue;
        }
        if !in_body || trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        let mut parts = trimmed.split('\t');
        let Some(word) = parts.next() else { continue };
        let Some(pinyin) = parts.next() else { continue };
        let weight = parts
            .next()
            .and_then(|s| s.parse::<i32>().ok())
            .unwrap_or(100);
        let norm_py = pinyin.split_whitespace().collect::<Vec<_>>().join("'");
        entries.push(DictEntry {
            word: word.to_string(),
            pinyin: norm_py,
            weight,
        });
    }
    Ok(entries)
}
