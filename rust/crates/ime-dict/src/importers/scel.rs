use std::collections::HashMap;
use std::fs;
use std::path::Path;

use crate::{DictEntry, DictError};

const SCEL_MAGIC: [u8; 4] = [0x40, 0x15, 0x00, 0x00];
const PY_TABLE_OFFSET: usize = 0x1540;
const WORD_OFFSET: usize = 0x2628;

fn read_u16_le(data: &[u8], pos: usize) -> Option<u16> {
    let b = data.get(pos..pos + 2)?;
    Some(u16::from_le_bytes([b[0], b[1]]))
}

fn decode_utf16le(bytes: &[u8]) -> String {
    let u16s: Vec<u16> = bytes
        .chunks_exact(2)
        .map(|c| u16::from_le_bytes([c[0], c[1]]))
        .collect();
    String::from_utf16_lossy(&u16s)
}

/// Bounds-checked Sogou `.scel` parser (no panics on malformed files).
pub fn parse_scel(path: &Path) -> Result<Vec<DictEntry>, DictError> {
    let data = fs::read(path)?;
    if data.len() < WORD_OFFSET || data[0..4] != SCEL_MAGIC {
        return Err(DictError::InvalidFormat);
    }

    let mut py_table: HashMap<u16, String> = HashMap::new();
    let mut pos = PY_TABLE_OFFSET + 4; // skip 0x9D 0x01 0x00 0x00
    while pos + 4 <= WORD_OFFSET.min(data.len()) {
        let Some(idx) = read_u16_le(&data, pos) else { break };
        let Some(len) = read_u16_le(&data, pos + 2).map(|v| v as usize) else { break };
        pos += 4;
        if pos + len > data.len() {
            break;
        }
        let py = decode_utf16le(&data[pos..pos + len]);
        py_table.insert(idx, py);
        pos += len;
    }

    let mut entries = Vec::new();
    let mut wpos = WORD_OFFSET;
    while wpos + 4 <= data.len() {
        let Some(same_count) = read_u16_le(&data, wpos).map(|v| v as usize) else { break };
        let Some(py_bytes) = read_u16_le(&data, wpos + 2).map(|v| v as usize) else { break };
        wpos += 4;
        if wpos + py_bytes > data.len() || py_bytes % 2 != 0 {
            break;
        }
        let mut syls = Vec::with_capacity(py_bytes / 2);
        for i in (0..py_bytes).step_by(2) {
            if let Some(id) = read_u16_le(&data, wpos + i) {
                if let Some(s) = py_table.get(&id) {
                    syls.push(s.as_str());
                }
            }
        }
        wpos += py_bytes;
        let pinyin = syls.join("'");

        for _ in 0..same_count {
            let Some(word_bytes) = read_u16_le(&data, wpos).map(|v| v as usize) else { break };
            wpos += 2;
            if wpos + word_bytes > data.len() {
                break;
            }
            let word = decode_utf16le(&data[wpos..wpos + word_bytes]);
            wpos += word_bytes;
            let Some(ext_len) = read_u16_le(&data, wpos).map(|v| v as usize) else { break };
            wpos += 2;
            let weight = if ext_len >= 2 && wpos + 2 <= data.len() {
                read_u16_le(&data, wpos).unwrap_or(100) as i32
            } else {
                100
            };
            if wpos + ext_len > data.len() {
                break;
            }
            wpos += ext_len;
            if !word.is_empty() && !pinyin.is_empty() {
                entries.push(DictEntry {
                    word,
                    pinyin: pinyin.clone(),
                    weight,
                });
            }
        }
    }
    Ok(entries)
}
