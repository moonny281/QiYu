use argon2::{Algorithm, Argon2, Params, Version};
use rand::RngCore;

use crate::{aead, CryptoError, MasterKey};

const MAGIC: &[u8; 8] = b"QIYUBAK1";
const SALT_LEN: usize = 16;

fn derive_backup_key(passphrase: &str, salt: &[u8; SALT_LEN]) -> Result<MasterKey, CryptoError> {
    let params = Params::new(32 * 1024, 3, 1, Some(32)).map_err(|_| CryptoError::KdfFailed)?;
    let argon2 = Argon2::new(Algorithm::Argon2id, Version::V0x13, params);
    let mut out = [0u8; 32];
    argon2
        .hash_password_into(passphrase.as_bytes(), salt, &mut out)
        .map_err(|_| CryptoError::KdfFailed)?;
    MasterKey::from_slice(&out)
}

/// Seal a user backup payload using Argon2id + ChaCha20-Poly1305.
pub fn seal_backup(passphrase: &str, plaintext: &[u8]) -> Result<Vec<u8>, CryptoError> {
    let mut salt = [0u8; SALT_LEN];
    rand::rngs::OsRng.fill_bytes(&mut salt);
    let key = derive_backup_key(passphrase, &salt)?;
    let encrypted = aead::encrypt_record(&key, MAGIC, plaintext)?;

    let mut out = Vec::with_capacity(MAGIC.len() + SALT_LEN + encrypted.len());
    out.extend_from_slice(MAGIC);
    out.extend_from_slice(&salt);
    out.extend_from_slice(&encrypted);
    Ok(out)
}

pub fn open_backup(passphrase: &str, blob: &[u8]) -> Result<Vec<u8>, CryptoError> {
    if blob.len() < MAGIC.len() + SALT_LEN + 28 || &blob[..MAGIC.len()] != MAGIC {
        return Err(CryptoError::DecryptFailed);
    }
    let mut salt = [0u8; SALT_LEN];
    salt.copy_from_slice(&blob[MAGIC.len()..MAGIC.len() + SALT_LEN]);
    let key = derive_backup_key(passphrase, &salt)?;
    aead::decrypt_record(&key, MAGIC, &blob[MAGIC.len() + SALT_LEN..])
}
