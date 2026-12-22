use std::fs::File;
use std::path::Path;

use fst::automaton::Str;
use fst::{Automaton, IntoStreamer, Map, Streamer};
use memmap2::Mmap;

use crate::format::DictHeader;
use crate::{DictCandidate, DictError};

pub struct MappedDict {
    mmap: Mmap,
    header: DictHeader,
}

impl MappedDict {
    pub fn open(path: impl AsRef<Path>) -> Result<Self, DictError> {
        let file = File::open(path)?;
        let mmap = unsafe { Mmap::map(&file)? };
        let header = DictHeader::parse(&mmap).ok_or(DictError::InvalidFormat)?;

        #[cfg(unix)]
        unsafe {
            let warm_len = (header.posting_offset as usize).min(mmap.len());
            let _ = libc::madvise(
                mmap.as_ptr() as *mut libc::c_void,
                warm_len,
                libc::MADV_WILLNEED,
            );
        }

        Ok(Self { mmap, header })
    }

    pub fn entry_count(&self) -> u64 {
        self.header.entry_count
    }

    fn full_fst(&self) -> Result<Map<&[u8]>, DictError> {
        let start = self.header.full_fst_offset as usize;
        let end = start + self.header.full_fst_len as usize;
        Map::new(&self.mmap[start..end]).map_err(|_| DictError::InvalidFormat)
    }

    fn abbr_fst(&self) -> Result<Map<&[u8]>, DictError> {
        let start = self.header.abbr_fst_offset as usize;
        let end = start + self.header.abbr_fst_len as usize;
        Map::new(&self.mmap[start..end]).map_err(|_| DictError::InvalidFormat)
    }

    pub fn lookup_full(&self, pinyin: &str, limit: usize) -> Vec<DictCandidate> {
        let Ok(fst) = self.full_fst() else {
            return Vec::new();
        };
        match fst.get(pinyin.as_bytes()) {
            Some(off) => self.read_posting(off as usize, limit),
            None => Vec::new(),
        }
    }

    /// Prefix search over the full-pinyin FST (e.g. "zhon" -> "zhong", "zhong'guo").
    pub fn lookup_full_prefix(&self, prefix: &str, max_keys: usize, per_key_limit: usize) -> Vec<DictCandidate> {
        if prefix.is_empty() {
            return Vec::new();
        }
        let Ok(fst) = self.full_fst() else {
            return Vec::new();
        };
        let aut = Str::new(prefix).starts_with();
        let mut stream = fst.search(aut).into_stream();
        let mut out = Vec::new();
        let mut seen_keys = 0;
        while let Some((_k, off)) = stream.next() {
            out.extend(self.read_posting(off as usize, per_key_limit));
            seen_keys += 1;
            if seen_keys >= max_keys {
                break;
            }
        }
        out
    }

    /// Cheap existence test: does any full-pinyin key start with `prefix`?
    pub fn has_prefix(&self, prefix: &str) -> bool {
        if prefix.is_empty() {
            return true;
        }
        let Ok(fst) = self.full_fst() else {
            return false;
        };
        let aut = Str::new(prefix).starts_with();
        let mut stream = fst.search(aut).into_stream();
        stream.next().is_some()
    }

    /// Like [`lookup_full_prefix`] but also returns the full pinyin key of every hit.
    pub fn prefix_entries(
        &self,
        prefix: &str,
        max_keys: usize,
        per_key_limit: usize,
    ) -> Vec<(String, DictCandidate)> {
        if prefix.is_empty() {
            return Vec::new();
        }
        let Ok(fst) = self.full_fst() else {
            return Vec::new();
        };
        let aut = Str::new(prefix).starts_with();
        let mut stream = fst.search(aut).into_stream();
        let mut out = Vec::new();
        let mut seen_keys = 0;
        while let Some((k, off)) = stream.next() {
            let key = String::from_utf8_lossy(k).into_owned();
            for c in self.read_posting(off as usize, per_key_limit) {
                out.push((key.clone(), c));
            }
            seen_keys += 1;
            if seen_keys >= max_keys {
                break;
            }
        }
        out
    }

    pub fn lookup_abbr(&self, abbr: &str, limit: usize) -> Vec<DictCandidate> {
        let Ok(fst) = self.abbr_fst() else {
            return Vec::new();
        };
        match fst.get(abbr.as_bytes()) {
            Some(off) => self.read_posting(off as usize, limit),
            None => Vec::new(),
        }
    }

    fn read_posting(&self, rel_offset: usize, limit: usize) -> Vec<DictCandidate> {
        let base = self.header.posting_offset as usize + rel_offset;
        if base + 2 > self.mmap.len() {
            return Vec::new();
        }
        let count = u16::from_le_bytes([self.mmap[base], self.mmap[base + 1]]) as usize;
        let mut cursor = base + 2;
        let mut out = Vec::with_capacity(count.min(limit));

        for _ in 0..count.min(limit) {
            if cursor + 2 > self.mmap.len() {
                break;
            }
            let wlen = u16::from_le_bytes([self.mmap[cursor], self.mmap[cursor + 1]]) as usize;
            cursor += 2;
            if cursor + wlen + 2 > self.mmap.len() {
                break;
            }
            let word = String::from_utf8_lossy(&self.mmap[cursor..cursor + wlen]).into_owned();
            cursor += wlen;
            let weight = i16::from_le_bytes([self.mmap[cursor], self.mmap[cursor + 1]]);
            cursor += 2;
            out.push(DictCandidate { word, weight });
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::builder::build_imedict;
    use crate::DictEntry;

    fn tmp(name: &str) -> std::path::PathBuf {
        std::env::temp_dir().join(format!("qiyu_{}_{}.imedict", name, std::process::id()))
    }

    #[test]
    fn prefix_and_abbr_lookup() {
        let entries = vec![
            DictEntry { word: "中国".into(), pinyin: "zhong'guo".into(), weight: 20000 },
            DictEntry { word: "中".into(), pinyin: "zhong".into(), weight: 15000 },
            DictEntry { word: "你好".into(), pinyin: "ni'hao".into(), weight: 22000 },
        ];
        let p = tmp("reader");
        build_imedict(&entries, &p).unwrap();
        let d = MappedDict::open(&p).unwrap();
        assert!(d.has_prefix("zhon"));
        assert!(d.has_prefix("zhong'g"));
        assert!(!d.has_prefix("zhx"));
        assert_eq!(d.lookup_full("ni'hao", 3)[0].word, "你好");
        assert_eq!(d.lookup_abbr("zg", 3)[0].word, "中国");
        let pe = d.prefix_entries("zhong", 5, 2);
        assert!(pe.iter().any(|(k, c)| k == "zhong'guo" && c.word == "中国"));
        let _ = std::fs::remove_file(p);
    }
}
