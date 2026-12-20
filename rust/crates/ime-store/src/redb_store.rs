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

pub struct EncryptedHabitStore {
    db: Database,
    key: MasterKey,
}

impl EncryptedHabitStore {
    pub fn open(path: impl AsRef<Path>, key: MasterKey) -> Result<Self, StoreError> {
        let db = Database::create(path).map_err(|e| StoreError::Db(e.to_string()))?;
        let write_txn = db.begin_write().map_err(|e| StoreError::Db(e.to_string()))?;
        {
            let _ = write_txn
                .open_table(USER_WORDS_TABLE)
                .map_err(|e| StoreError::Db(e.to_string()))?;
            let _ = write_txn
                .open_table(USER_BIGRAMS_TABLE)
                .map_err(|e| StoreError::Db(e.to_string()))?;
        }
        write_txn.commit().map_err(|e| StoreError::Db(e.to_string()))?;
        Ok(Self { db, key })
    }

    pub fn flush_words(&self, records: &[UserWordRecord]) -> Result<(), StoreError> {
        if records.is_empty() {
            return Ok(());
        }
        let write_txn = self.db.begin_write().map_err(|e| StoreError::Db(e.to_string()))?;
        {
            let mut table = write_txn
                .open_table(USER_WORDS_TABLE)
                .map_err(|e| StoreError::Db(e.to_string()))?;
            for rec in records {
                let slot_key = format!("{}:{}", rec.pinyin, rec.word);
                let raw = bincode::serialize(rec).map_err(|e| StoreError::Codec(e.to_string()))?;
                let aad = format!("words:{}", slot_key);
                let enc = aead::encrypt_record(&self.key, aad.as_bytes(), &raw)?;
                table
                    .insert(slot_key.as_str(), enc.as_slice())
                    .map_err(|e| StoreError::Db(e.to_string()))?;
            }
        }
        write_txn.commit().map_err(|e| StoreError::Db(e.to_string()))?;
        Ok(())
    }

    pub fn flush_bigrams(&self, records: &[UserBigramRecord]) -> Result<(), StoreError> {
        if records.is_empty() {
            return Ok(());
        }
        let write_txn = self.db.begin_write().map_err(|e| StoreError::Db(e.to_string()))?;
        {
            let mut table = write_txn
                .open_table(USER_BIGRAMS_TABLE)
                .map_err(|e| StoreError::Db(e.to_string()))?;
            for rec in records {
                let slot_key = format!("{}->{}", rec.prev_word, rec.next_word);
                let raw = bincode::serialize(rec).map_err(|e| StoreError::Codec(e.to_string()))?;
                let aad = format!("bigrams:{}", slot_key);
                let enc = aead::encrypt_record(&self.key, aad.as_bytes(), &raw)?;
                table
                    .insert(slot_key.as_str(), enc.as_slice())
                    .map_err(|e| StoreError::Db(e.to_string()))?;
            }
        }
        write_txn.commit().map_err(|e| StoreError::Db(e.to_string()))?;
        Ok(())
    }

    pub fn load_all_words(&self) -> Result<Vec<UserWordRecord>, StoreError> {
        let read_txn = self.db.begin_read().map_err(|e| StoreError::Db(e.to_string()))?;
        let table = read_txn
            .open_table(USER_WORDS_TABLE)
            .map_err(|e| StoreError::Db(e.to_string()))?;
        let mut out = Vec::new();
        for item in table.iter().map_err(|e| StoreError::Db(e.to_string()))? {
            let (k, v) = item.map_err(|e| StoreError::Db(e.to_string()))?;
            let aad = format!("words:{}", k.value());
            let pt = aead::decrypt_record(&self.key, aad.as_bytes(), v.value())?;
            let rec: UserWordRecord =
                bincode::deserialize(&pt).map_err(|e| StoreError::Codec(e.to_string()))?;
            out.push(rec);
        }
        Ok(out)
    }

    pub fn delete_word(&self, pinyin: &str, word: &str) -> Result<(), StoreError> {
        let slot_key = format!("{}:{}", pinyin, word);
        let write_txn = self.db.begin_write().map_err(|e| StoreError::Db(e.to_string()))?;
        {
            let mut table = write_txn
                .open_table(USER_WORDS_TABLE)
                .map_err(|e| StoreError::Db(e.to_string()))?;
            let _ = table.remove(slot_key.as_str());
        }
        write_txn.commit().map_err(|e| StoreError::Db(e.to_string()))?;
        Ok(())
    }
}
