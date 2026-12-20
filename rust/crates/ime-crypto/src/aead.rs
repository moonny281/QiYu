use chacha20poly1305::{
    aead::{Aead, KeyInit, Payload},
    ChaCha20Poly1305, Nonce,
};
use rand::RngCore;

use crate::{CryptoError, MasterKey};

const NONCE_LEN: usize = 12;

/// Encrypt plaintext with ChaCha20-Poly1305 using `aad` (e.g. table name + key)
/// to bind ciphertext to its storage slot. Output format: [12-byte nonce || ciphertext+tag].
pub fn encrypt_record(
    key: &MasterKey,
    aad: &[u8],
    plaintext: &[u8],
) -> Result<Vec<u8>, CryptoError> {
    let cipher = ChaCha20Poly1305::new(key.as_bytes().into());
    let mut nonce_bytes = [0u8; NONCE_LEN];
    rand::rngs::OsRng.fill_bytes(&mut nonce_bytes);
    let nonce = Nonce::from_slice(&nonce_bytes);

    let ct = cipher
        .encrypt(nonce, Payload { msg: plaintext, aad })
        .map_err(|_| CryptoError::EncryptFailed)?;

    let mut out = Vec::with_capacity(NONCE_LEN + ct.len());
    out.extend_from_slice(&nonce_bytes);
    out.extend_from_slice(&ct);
    Ok(out)
}

pub fn decrypt_record(
    key: &MasterKey,
    aad: &[u8],
    blob: &[u8],
) -> Result<Vec<u8>, CryptoError> {
    if blob.len() < NONCE_LEN + 16 {
        return Err(CryptoError::DecryptFailed);
    }
    let cipher = ChaCha20Poly1305::new(key.as_bytes().into());
    let nonce = Nonce::from_slice(&blob[..NONCE_LEN]);
    let ct = &blob[NONCE_LEN..];

    cipher
        .decrypt(nonce, Payload { msg: ct, aad })
        .map_err(|_| CryptoError::DecryptFailed)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roundtrip_and_aad_binding() {
        let key = MasterKey::generate();
        let blob = encrypt_record(&key, b"user_words:qiyu", b"payload").unwrap();
        let pt = decrypt_record(&key, b"user_words:qiyu", &blob).unwrap();
        assert_eq!(pt, b"payload");
        assert!(decrypt_record(&key, b"user_words:other", &blob).is_err());
    }
}
