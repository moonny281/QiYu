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
