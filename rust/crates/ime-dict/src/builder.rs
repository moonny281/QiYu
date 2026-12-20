use std::collections::BTreeMap;
use std::fs::File;
use std::io::Write;
use std::path::Path;

use fst::MapBuilder;

use crate::format::{DictHeader, HEADER_SIZE};
use crate::{DictEntry, DictError};

/// Build a dual-FST `.imedict` (separate full-pinyin and abbr-pinyin FSTs).
pub fn build_imedict(entries: &[DictEntry], output_path: impl AsRef<Path>) -> Result<u64, DictError> {
    let mut full_groups: BTreeMap<String, Vec<(String, i16)>> = BTreeMap::new();
    let mut abbr_groups: BTreeMap<String, Vec<(String, i16)>> = BTreeMap::new();

    for e in entries {
        let norm_full = e.pinyin.trim().to_ascii_lowercase();
        if norm_full.is_empty() || e.word.is_empty() {
            continue;
        }
        let score = e.weight.clamp(i16::MIN as i32, i16::MAX as i32) as i16;
        full_groups
            .entry(norm_full.clone())
            .or_default()
            .push((e.word.clone(), score));

        let abbr: String = norm_full
            .split(|c: char| c == '\'' || c == ' ')
            .filter_map(|syl| syl.chars().next())
            .collect();
        if abbr.len() >= 2 {
            abbr_groups
                .entry(abbr)
                .or_default()
                .push((e.word.clone(), score));
        }
    }

    let mut posting_buf: Vec<u8> = Vec::new();
    let mut full_index: BTreeMap<String, u64> = BTreeMap::new();
    let mut abbr_index: BTreeMap<String, u64> = BTreeMap::new();

    let encode_group = |list: &mut Vec<(String, i16)>, buf: &mut Vec<u8>| -> u64 {
        list.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
        list.dedup_by(|a, b| a.0 == b.0);
        let offset = buf.len() as u64;
        let count = list.len().min(u16::MAX as usize) as u16;
        buf.extend_from_slice(&count.to_le_bytes());
        for (word, score) in list.iter().take(count as usize) {
            let wb = word.as_bytes();
            let wlen = wb.len().min(u16::MAX as usize) as u16;
            buf.extend_from_slice(&wlen.to_le_bytes());
            buf.extend_from_slice(&wb[..wlen as usize]);
            buf.extend_from_slice(&score.to_le_bytes());
        }
        offset
    };

    for (k, mut v) in full_groups {
        let off = encode_group(&mut v, &mut posting_buf);
        full_index.insert(k, off);
    }
    for (k, mut v) in abbr_groups {
        let off = encode_group(&mut v, &mut posting_buf);
        abbr_index.insert(k, off);
    }

    let mut full_fst_bytes = Vec::new();
    {
        let mut builder = MapBuilder::new(&mut full_fst_bytes)
            .map_err(|e| DictError::Build(e.to_string()))?;
        for (k, off) in full_index {
            builder
                .insert(k.as_bytes(), off)
                .map_err(|e| DictError::Build(e.to_string()))?;
        }
        builder.finish().map_err(|e| DictError::Build(e.to_string()))?;
    }

    let mut abbr_fst_bytes = Vec::new();
    {
        let mut builder = MapBuilder::new(&mut abbr_fst_bytes)
            .map_err(|e| DictError::Build(e.to_string()))?;
        for (k, off) in abbr_index {
            builder
                .insert(k.as_bytes(), off)
                .map_err(|e| DictError::Build(e.to_string()))?;
        }
        builder.finish().map_err(|e| DictError::Build(e.to_string()))?;
    }

    let full_fst_offset = HEADER_SIZE as u64;
    let full_fst_len = full_fst_bytes.len() as u64;
    let abbr_fst_offset = full_fst_offset + full_fst_len;
    let abbr_fst_len = abbr_fst_bytes.len() as u64;
    let posting_offset = abbr_fst_offset + abbr_fst_len;

    let header = DictHeader {
        full_fst_offset,
        full_fst_len,
        abbr_fst_offset,
        abbr_fst_len,
        posting_offset,
        entry_count: entries.len() as u64,
    };

    let mut file = File::create(output_path)?;
    file.write_all(&header.to_bytes())?;
    file.write_all(&full_fst_bytes)?;
    file.write_all(&abbr_fst_bytes)?;
    file.write_all(&posting_buf)?;
    file.sync_all()?;
    Ok(header.entry_count)
}
