use std::fs::File;
use std::io::{BufRead, BufReader};
use std::path::Path;

use crate::{DictEntry, DictError};

pub fn parse_plain_text(path: &Path) -> Result<Vec<DictEntry>, DictError> {
    let file = File::open(path)?;
    let reader = BufReader::new(file);
    let mut entries = Vec::new();

    for line in reader.lines() {
        let line = line?;
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        let cols: Vec<&str> = trimmed.split(['\t', ',']).collect();
        if cols.len() >= 2 {
            let word = cols[0].trim();
            let py = cols[1].trim().replace(' ', "'");
            let weight = cols.get(2).and_then(|s| s.trim().parse().ok()).unwrap_or(100);
            if !word.is_empty() && !py.is_empty() {
                entries.push(DictEntry {
                    word: word.to_string(),
                    pinyin: py,
                    weight,
                });
            }
        }
    }
    Ok(entries)
}
