pub const DICT_MAGIC: &[u8; 8] = b"QIYUDIC2";
pub const DICT_VERSION: u32 = 2;
pub const HEADER_SIZE: usize = 64;

/// Binary layout of `.imedict` (v2):
/// [0..8]   MAGIC ("QIYUDIC2")
/// [8..12]  VERSION (u32 LE)
/// [12..16] reserved
/// [16..24] full_fst_offset (u64 LE)
/// [24..32] full_fst_len    (u64 LE)
/// [32..40] abbr_fst_offset (u64 LE)
/// [40..48] abbr_fst_len    (u64 LE)
/// [48..56] posting_offset  (u64 LE)
/// [56..64] entry_count     (u64 LE)
#[derive(Debug, Clone, Copy)]
pub struct DictHeader {
    pub full_fst_offset: u64,
    pub full_fst_len: u64,
    pub abbr_fst_offset: u64,
    pub abbr_fst_len: u64,
    pub posting_offset: u64,
    pub entry_count: u64,
}

impl DictHeader {
    pub fn to_bytes(&self) -> [u8; HEADER_SIZE] {
        let mut buf = [0u8; HEADER_SIZE];
        buf[0..8].copy_from_slice(DICT_MAGIC);
        buf[8..12].copy_from_slice(&DICT_VERSION.to_le_bytes());
        buf[16..24].copy_from_slice(&self.full_fst_offset.to_le_bytes());
        buf[24..32].copy_from_slice(&self.full_fst_len.to_le_bytes());
        buf[32..40].copy_from_slice(&self.abbr_fst_offset.to_le_bytes());
        buf[40..48].copy_from_slice(&self.abbr_fst_len.to_le_bytes());
        buf[48..56].copy_from_slice(&self.posting_offset.to_le_bytes());
        buf[56..64].copy_from_slice(&self.entry_count.to_le_bytes());
        buf
    }

    pub fn parse(buf: &[u8]) -> Option<Self> {
        if buf.len() < HEADER_SIZE || &buf[0..8] != DICT_MAGIC {
            return None;
        }
        let ver = u32::from_le_bytes(buf[8..12].try_into().ok()?);
        if ver != DICT_VERSION {
            return None;
        }
        Some(Self {
            full_fst_offset: u64::from_le_bytes(buf[16..24].try_into().ok()?),
            full_fst_len: u64::from_le_bytes(buf[24..32].try_into().ok()?),
            abbr_fst_offset: u64::from_le_bytes(buf[32..40].try_into().ok()?),
            abbr_fst_len: u64::from_le_bytes(buf[40..48].try_into().ok()?),
            posting_offset: u64::from_le_bytes(buf[48..56].try_into().ok()?),
            entry_count: u64::from_le_bytes(buf[56..64].try_into().ok()?),
        })
    }
}
