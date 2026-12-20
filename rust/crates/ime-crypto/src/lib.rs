pub mod aead;
pub mod backup;

use rand::RngCore;
use thiserror::Error;
use zeroize::Zeroizing;

#[derive(Debug, Error)]
pub enum CryptoError {
    #[error("invalid key length: expected 32 bytes")]
    InvalidKeyLength,
    #[error("encryption failed")]
    EncryptFailed,
    #[error("decryption or authentication failed")]
    DecryptFailed,
    #[error("key derivation failed")]
    KdfFailed,
}

/// 32-byte Data Encryption Key wrapped in Zeroizing so memory is wiped on Drop.
#[derive(Clone)]
pub struct MasterKey(Zeroizing<[u8; 32]>);

impl MasterKey {
    /// Generate a fresh random 256-bit DEK directly inside Rust.
    pub fn generate() -> Self {
        let mut raw = [0u8; 32];
        rand::rngs::OsRng.fill_bytes(&mut raw);
        Self(Zeroizing::new(raw))
    }

    pub fn from_slice(bytes: &[u8]) -> Result<Self, CryptoError> {
        if bytes.len() != 32 {
            return Err(CryptoError::InvalidKeyLength);
        }
        let mut raw = [0u8; 32];
        raw.copy_from_slice(bytes);
        Ok(Self(Zeroizing::new(raw)))
    }

    pub fn as_bytes(&self) -> &[u8; 32] {
        &self.0
    }
}
