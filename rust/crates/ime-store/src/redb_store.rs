use std::path::Path;

use ime_crypto::{aead, MasterKey};
use redb::{Database, ReadableTable, TableDefinition};
use thiserror::Error;

use crate::models::{UserBigramRecord, UserWordRecord};

const USER_WORDS_TABLE: TableDefinition<&str, &[u8]> = TableDefinition::new("user_words_enc");
const USER_BIGRAMS_TABLE: TableDefinition<&str, &[u8]> = TableDefinition::new("user_bigrams_enc");

#[derive(Debug, Error)]
pub enum StoreError {
    #[error("database error: {0}")]
    Db(String),
    #[error("crypto error: {0}")]
    Crypto(#[from] ime_crypto::CryptoError),
    #[error("serialization error: {0}")]
    Codec(String),
}

fn db_err<E: std::fmt::Display>(e: E) -> StoreError {
    StoreError::Db(e.to_string())
}

pub fn word_slot(pinyin: &str, word: &str) -> String {
    format!("{}:{}", pinyin, word)
}

pub fn bigram_slot(prev: &str, next: &str) -> String {
    format!("{}->{}", prev, next)
}

/// Encrypted key/value persistence for personal typing habits.
/// Every value is sealed with ChaCha20-Poly1305 and bound to its table + slot via AAD.
pub struct EncryptedHabitStore {
    db: Database,
    key: MasterKey,
}

impl EncryptedHabitStore {
    pub fn open(path: impl AsRef<Path>, key: MasterKey) -> Result<Self, StoreError> {
        let db = Database::create(path).map_err(db_err)?;
        let write_txn = db.begin_write().map_err(db_err)?;
        {
            let _ = write_txn.open_table(USER_WORDS_TABLE).map_err(db_err)?;
            let _ = write_txn.open_table(USER_BIGRAMS_TABLE).map_err(db_err)?;
        }
        write_txn.commit().map_err(db_err)?;
        Ok(Self { db, key })
    }

    pub fn flush_words(&self, records: &[UserWordRecord]) -> Result<(), StoreError> {
        if records.is_empty() {
            return Ok(());
        }
        let write_txn = self.db.begin_write().map_err(db_err)?;
        {
            let mut table = write_txn.open_table(USER_WORDS_TABLE).map_err(db_err)?;
            for rec in records {
                let slot = word_slot(&rec.pinyin, &rec.word);
                let raw = bincode::serialize(rec).map_err(|e| StoreError::Codec(e.to_string()))?;
                let enc = aead::encrypt_record(&self.key, format!("words:{}", slot).as_bytes(), &raw)?;
                table.insert(slot.as_str(), enc.as_slice()).map_err(db_err)?;
            }
        }
        write_txn.commit().map_err(db_err)?;
        Ok(())
    }

    pub fn flush_bigrams(&self, records: &[UserBigramRecord]) -> Result<(), StoreError> {
        if records.is_empty() {
            return Ok(());
        }
        let write_txn = self.db.begin_write().map_err(db_err)?;
        {
            let mut table = write_txn.open_table(USER_BIGRAMS_TABLE).map_err(db_err)?;
            for rec in records {
                let slot = bigram_slot(&rec.prev_word, &rec.next_word);
                let raw = bincode::serialize(rec).map_err(|e| StoreError::Codec(e.to_string()))?;
                let enc =
                    aead::encrypt_record(&self.key, format!("bigrams:{}", slot).as_bytes(), &raw)?;
                table.insert(slot.as_str(), enc.as_slice()).map_err(db_err)?;
            }
        }
        write_txn.commit().map_err(db_err)?;
        Ok(())
    }

    pub fn load_all_words(&self) -> Result<Vec<UserWordRecord>, StoreError> {
        let read_txn = self.db.begin_read().map_err(db_err)?;
        let table = read_txn.open_table(USER_WORDS_TABLE).map_err(db_err)?;
        let mut out = Vec::new();
        for item in table.iter().map_err(db_err)? {
            let (k, v) = item.map_err(db_err)?;
            let aad = format!("words:{}", k.value());
            // A record that fails authentication is skipped instead of poisoning the whole load.
            let Ok(pt) = aead::decrypt_record(&self.key, aad.as_bytes(), v.value()) else {
                continue;
            };
            if let Ok(rec) = bincode::deserialize::<UserWordRecord>(&pt) {
                out.push(rec);
            }
        }
        Ok(out)
    }

    pub fn load_all_bigrams(&self) -> Result<Vec<UserBigramRecord>, StoreError> {
        let read_txn = self.db.begin_read().map_err(db_err)?;
        let table = read_txn.open_table(USER_BIGRAMS_TABLE).map_err(db_err)?;
        let mut out = Vec::new();
        for item in table.iter().map_err(db_err)? {
            let (k, v) = item.map_err(db_err)?;
            let aad = format!("bigrams:{}", k.value());
            let Ok(pt) = aead::decrypt_record(&self.key, aad.as_bytes(), v.value()) else {
                continue;
            };
            if let Ok(rec) = bincode::deserialize::<UserBigramRecord>(&pt) {
                out.push(rec);
            }
        }
        Ok(out)
    }

    pub fn delete_word(&self, pinyin: &str, word: &str) -> Result<(), StoreError> {
        let slot = word_slot(pinyin, word);
        let write_txn = self.db.begin_write().map_err(db_err)?;
        {
            let mut table = write_txn.open_table(USER_WORDS_TABLE).map_err(db_err)?;
            let _ = table.remove(slot.as_str());
        }
        write_txn.commit().map_err(db_err)?;
        Ok(())
    }

    pub fn delete_words(&self, slots: &[(String, String)]) -> Result<(), StoreError> {
        if slots.is_empty() {
            return Ok(());
        }
        let write_txn = self.db.begin_write().map_err(db_err)?;
        {
            let mut table = write_txn.open_table(USER_WORDS_TABLE).map_err(db_err)?;
            for (py, w) in slots {
                let _ = table.remove(word_slot(py, w).as_str());
            }
        }
        write_txn.commit().map_err(db_err)?;
        Ok(())
    }

    pub fn delete_bigrams(&self, slots: &[(String, String)]) -> Result<(), StoreError> {
        if slots.is_empty() {
            return Ok(());
        }
        let write_txn = self.db.begin_write().map_err(db_err)?;
        {
            let mut table = write_txn.open_table(USER_BIGRAMS_TABLE).map_err(db_err)?;
            for (a, b) in slots {
                let _ = table.remove(bigram_slot(a, b).as_str());
            }
        }
        write_txn.commit().map_err(db_err)?;
        Ok(())
    }

    /// Wipe every learned word and bigram ("clear personal data").
    pub fn clear_all(&self) -> Result<(), StoreError> {
        let write_txn = self.db.begin_write().map_err(db_err)?;
        write_txn.delete_table(USER_WORDS_TABLE).map_err(db_err)?;
        write_txn.delete_table(USER_BIGRAMS_TABLE).map_err(db_err)?;
        {
            let _ = write_txn.open_table(USER_WORDS_TABLE).map_err(db_err)?;
            let _ = write_txn.open_table(USER_BIGRAMS_TABLE).map_err(db_err)?;
        }
        write_txn.commit().map_err(db_err)?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tmp(name: &str) -> std::path::PathBuf {
        std::env::temp_dir().join(format!("qiyu_{}_{}.redb", name, std::process::id()))
    }

    #[test]
    fn roundtrip_delete_clear() {
        let path = tmp("store");
        let _ = std::fs::remove_file(&path);
        let key = MasterKey::generate();
        let store = EncryptedHabitStore::open(&path, key.clone()).unwrap();
        let w = UserWordRecord {
            word: "栖语".into(),
            pinyin: "qi'yu".into(),
            ewma_score: 2.0,
            last_day: 20000,
            pinned: false,
            blocked: false,
        };
        let b = UserBigramRecord {
            prev_word: "栖语".into(),
            next_word: "输入法".into(),
            ewma_score: 1.0,
            last_day: 20000,
        };
        store.flush_words(&[w.clone()]).unwrap();
        store.flush_bigrams(&[b]).unwrap();
        assert_eq!(store.load_all_words().unwrap().len(), 1);
        assert_eq!(store.load_all_bigrams().unwrap().len(), 1);
        store.delete_word("qi'yu", "栖语").unwrap();
        assert!(store.load_all_words().unwrap().is_empty());
        store.clear_all().unwrap();
        assert!(store.load_all_bigrams().unwrap().is_empty());
        drop(store);
        let _ = std::fs::remove_file(&path);
    }
}
