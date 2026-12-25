//! File-level authenticated encryption primitives.
//!
//! Each file revision should receive its own random data-encryption key (DEK).
//! The DEK is then wrapped by an account/device key and stored with the
//! encrypted manifest. This crate deliberately does not manage user keys,
//! recovery phrases, device enrollment or server-side key distribution.

use chacha20poly1305::{
    KeyInit, XChaCha20Poly1305, XNonce,
    aead::{Aead, Payload},
};
use thiserror::Error;
use zeroize::Zeroize;

const NONCE_SIZE: usize = 24;
const KEY_SIZE: usize = 32;
const FORMAT_VERSION: u8 = 1;
pub const MAX_PLAINTEXT_CHUNK_BYTES: usize = 8 * 1024 * 1024;

#[derive(Debug, Error)]
pub enum CryptoError {
    #[error("the operating system could not provide secure random bytes: {0}")]
    Random(#[from] getrandom::Error),
    #[error("cipher initialization failed because the key length is invalid")]
    InvalidKey,
    #[error("nonce must contain exactly 24 bytes")]
    InvalidNonceLength,
    #[error("authenticated encryption nonce has an invalid length")]
    InvalidNonce,
    #[error("encrypted data failed authentication or has been modified")]
    AuthenticationFailed,
    #[error("unsupported encrypted object format version")]
    UnsupportedVersion,
    #[error("wrapped key had an invalid plaintext length")]
    InvalidWrappedKey,
    #[error("plaintext chunk exceeds the 8 MiB transfer-memory bound")]
    ChunkTooLarge,
    #[error("encryption context fields must be non-empty and cannot contain NUL bytes")]
    InvalidContext,
}

/// Non-cloneable file key that is cleared from memory on drop.
pub struct FileKey([u8; KEY_SIZE]);

impl FileKey {
    pub fn generate() -> Result<Self, CryptoError> {
        let mut bytes = [0_u8; KEY_SIZE];
        getrandom::fill(&mut bytes)?;
        Ok(Self(bytes))
    }

    pub fn from_bytes(bytes: [u8; KEY_SIZE]) -> Self {
        Self(bytes)
    }

    pub fn expose_bytes(&self) -> &[u8; KEY_SIZE] {
        &self.0
    }
}

impl Drop for FileKey {
    fn drop(&mut self) {
        self.0.zeroize();
    }
}

/// Associated data binds ciphertext to the account, item and immutable revision.
/// It is authenticated but not encrypted.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EncryptionContext {
    pub account_id: String,
    pub item_id: String,
    pub revision: String,
}

impl EncryptionContext {
    pub fn new(
        account_id: impl Into<String>,
        item_id: impl Into<String>,
        revision: impl Into<String>,
    ) -> Result<Self, CryptoError> {
        let context = Self {
            account_id: account_id.into(),
            item_id: item_id.into(),
            revision: revision.into(),
        };
        if context.account_id.is_empty()
            || context.item_id.is_empty()
            || context.revision.is_empty()
            || context.account_id.contains('\0')
            || context.item_id.contains('\0')
            || context.revision.contains('\0')
        {
            return Err(CryptoError::InvalidContext);
        }
        Ok(context)
    }

    pub fn associated_data(&self) -> Vec<u8> {
        let mut result = Vec::with_capacity(
            self.account_id.len() + self.item_id.len() + self.revision.len() + 2,
        );
        result.extend_from_slice(self.account_id.as_bytes());
        result.push(0);
        result.extend_from_slice(self.item_id.as_bytes());
        result.push(0);
        result.extend_from_slice(self.revision.as_bytes());
        result
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EncryptedObject {
    pub format_version: u8,
    pub nonce: [u8; NONCE_SIZE],
    pub plaintext_size: u64,
    pub ciphertext: Vec<u8>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EncryptedChunk {
    pub format_version: u8,
    pub index: u64,
    pub nonce: [u8; NONCE_SIZE],
    pub plaintext_size: u32,
    pub ciphertext: Vec<u8>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WrappedKey {
    pub format_version: u8,
    pub nonce: [u8; NONCE_SIZE],
    pub ciphertext: Vec<u8>,
}

/// Encrypts one independently authenticated chunk. Large files should be read
/// and written a chunk at a time so the client never needs the entire file in RAM.
/// The random nonce is stored with the chunk; the index is bound as associated data.
pub fn encrypt_chunk(
    key: &FileKey,
    plaintext: &[u8],
    context: &EncryptionContext,
    index: u64,
) -> Result<EncryptedChunk, CryptoError> {
    if plaintext.len() > MAX_PLAINTEXT_CHUNK_BYTES {
        return Err(CryptoError::ChunkTooLarge);
    }

    let mut nonce_bytes = [0_u8; NONCE_SIZE];
    getrandom::fill(&mut nonce_bytes)?;
    let nonce = XNonce::try_from(&nonce_bytes[..]).map_err(|_| CryptoError::InvalidNonce)?;
    let mut aad = context.associated_data();
    aad.extend_from_slice(&index.to_le_bytes());
    aad.extend_from_slice(&(plaintext.len() as u32).to_le_bytes());
    let cipher = XChaCha20Poly1305::new_from_slice(key.expose_bytes())
        .map_err(|_| CryptoError::InvalidKey)?;
    let ciphertext = cipher
        .encrypt(
            &nonce,
            Payload {
                msg: plaintext,
                aad: &aad,
            },
        )
        .map_err(|_| CryptoError::AuthenticationFailed)?;

    Ok(EncryptedChunk {
        format_version: FORMAT_VERSION,
        index,
        nonce: nonce_bytes,
        plaintext_size: plaintext.len() as u32,
        ciphertext,
    })
}

pub fn decrypt_chunk(
    key: &FileKey,
    chunk: &EncryptedChunk,
    context: &EncryptionContext,
    expected_index: u64,
) -> Result<Vec<u8>, CryptoError> {
    if chunk.format_version != FORMAT_VERSION {
        return Err(CryptoError::UnsupportedVersion);
    }
    if chunk.index != expected_index || chunk.plaintext_size as usize > MAX_PLAINTEXT_CHUNK_BYTES {
        return Err(CryptoError::AuthenticationFailed);
    }

    let nonce = XNonce::try_from(&chunk.nonce[..]).map_err(|_| CryptoError::InvalidNonce)?;
    let mut aad = context.associated_data();
    aad.extend_from_slice(&chunk.index.to_le_bytes());
    aad.extend_from_slice(&chunk.plaintext_size.to_le_bytes());
    let cipher = XChaCha20Poly1305::new_from_slice(key.expose_bytes())
        .map_err(|_| CryptoError::InvalidKey)?;
    let plaintext = cipher
        .decrypt(
            &nonce,
            Payload {
                msg: &chunk.ciphertext,
                aad: &aad,
            },
        )
        .map_err(|_| CryptoError::AuthenticationFailed)?;

    if plaintext.len() != chunk.plaintext_size as usize {
        return Err(CryptoError::AuthenticationFailed);
    }
    Ok(plaintext)
}

pub fn encrypt_object(
    key: &FileKey,
    plaintext: &[u8],
    context: &EncryptionContext,
) -> Result<EncryptedObject, CryptoError> {
    let mut nonce_bytes = [0_u8; NONCE_SIZE];
    getrandom::fill(&mut nonce_bytes)?;
    let nonce = XNonce::try_from(&nonce_bytes[..]).map_err(|_| CryptoError::InvalidNonce)?;
    let cipher = XChaCha20Poly1305::new_from_slice(key.expose_bytes())
        .map_err(|_| CryptoError::InvalidKey)?;
    let ciphertext = cipher
        .encrypt(
            &nonce,
            Payload {
                msg: plaintext,
                aad: &context.associated_data(),
            },
        )
        .map_err(|_| CryptoError::AuthenticationFailed)?;

    Ok(EncryptedObject {
        format_version: FORMAT_VERSION,
        nonce: nonce_bytes,
        plaintext_size: plaintext.len() as u64,
        ciphertext,
    })
}

pub fn decrypt_object(
    key: &FileKey,
    object: &EncryptedObject,
    context: &EncryptionContext,
) -> Result<Vec<u8>, CryptoError> {
    if object.format_version != FORMAT_VERSION {
        return Err(CryptoError::UnsupportedVersion);
    }
    let nonce = XNonce::try_from(&object.nonce[..]).map_err(|_| CryptoError::InvalidNonce)?;
    let cipher = XChaCha20Poly1305::new_from_slice(key.expose_bytes())
        .map_err(|_| CryptoError::InvalidKey)?;
    let plaintext = cipher
        .decrypt(
            &nonce,
            Payload {
                msg: &object.ciphertext,
                aad: &context.associated_data(),
            },
        )
        .map_err(|_| CryptoError::AuthenticationFailed)?;

    if plaintext.len() as u64 != object.plaintext_size {
        return Err(CryptoError::AuthenticationFailed);
    }
    Ok(plaintext)
}

/// Wraps one per-file DEK with a device/account wrapping key. The caller is
/// responsible for protecting the wrapping key in an OS key store or recovery flow.
pub fn wrap_file_key(
    file_key: &FileKey,
    wrapping_key: &FileKey,
    key_scope: &str,
) -> Result<WrappedKey, CryptoError> {
    if key_scope.is_empty() || key_scope.contains('\0') {
        return Err(CryptoError::InvalidContext);
    }
    let mut nonce_bytes = [0_u8; NONCE_SIZE];
    getrandom::fill(&mut nonce_bytes)?;
    let nonce = XNonce::try_from(&nonce_bytes[..]).map_err(|_| CryptoError::InvalidNonce)?;
    let cipher = XChaCha20Poly1305::new_from_slice(wrapping_key.expose_bytes())
        .map_err(|_| CryptoError::InvalidKey)?;
    let ciphertext = cipher
        .encrypt(
            &nonce,
            Payload {
                msg: file_key.expose_bytes(),
                aad: key_scope.as_bytes(),
            },
        )
        .map_err(|_| CryptoError::AuthenticationFailed)?;

    Ok(WrappedKey {
        format_version: FORMAT_VERSION,
        nonce: nonce_bytes,
        ciphertext,
    })
}

pub fn unwrap_file_key(
    wrapped: &WrappedKey,
    wrapping_key: &FileKey,
    key_scope: &str,
) -> Result<FileKey, CryptoError> {
    if wrapped.format_version != FORMAT_VERSION {
        return Err(CryptoError::UnsupportedVersion);
    }
    if key_scope.is_empty() || key_scope.contains('\0') {
        return Err(CryptoError::InvalidContext);
    }

    let nonce = XNonce::try_from(&wrapped.nonce[..]).map_err(|_| CryptoError::InvalidNonce)?;
    let cipher = XChaCha20Poly1305::new_from_slice(wrapping_key.expose_bytes())
        .map_err(|_| CryptoError::InvalidKey)?;
    let plaintext = cipher
        .decrypt(
            &nonce,
            Payload {
                msg: &wrapped.ciphertext,
                aad: key_scope.as_bytes(),
            },
        )
        .map_err(|_| CryptoError::AuthenticationFailed)?;

    let bytes: [u8; KEY_SIZE] = plaintext
        .try_into()
        .map_err(|_| CryptoError::InvalidWrappedKey)?;
    Ok(FileKey::from_bytes(bytes))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn encrypted_objects_round_trip_and_authenticate_the_context() {
        let key = FileKey::generate().expect("secure key");
        let context =
            EncryptionContext::new("account-a", "item-7", "revision-3").expect("valid context");
        let object = encrypt_object(&key, b"private document", &context).expect("encrypt");

        assert_eq!(
            decrypt_object(&key, &object, &context).expect("decrypt"),
            b"private document"
        );

        let other_revision =
            EncryptionContext::new("account-a", "item-7", "revision-4").expect("valid context");
        assert!(matches!(
            decrypt_object(&key, &object, &other_revision),
            Err(CryptoError::AuthenticationFailed)
        ));
    }

    #[test]
    fn chunk_encryption_is_bounded_and_binds_chunk_order() {
        let key = FileKey::generate().expect("key");
        let context = EncryptionContext::new("account-a", "item-1", "revision-9").expect("context");
        let plaintext = vec![42_u8; 64 * 1024];
        let encrypted = encrypt_chunk(&key, &plaintext, &context, 3).expect("encrypt chunk");
        assert_eq!(
            decrypt_chunk(&key, &encrypted, &context, 3).expect("decrypt chunk"),
            plaintext
        );
        assert!(matches!(
            decrypt_chunk(&key, &encrypted, &context, 4),
            Err(CryptoError::AuthenticationFailed)
        ));
    }

    #[test]
    fn chunk_encryption_rejects_unbounded_plaintext() {
        let key = FileKey::generate().expect("key");
        let context = EncryptionContext::new("account-a", "item-1", "revision-1").expect("context");
        let too_large = vec![0_u8; MAX_PLAINTEXT_CHUNK_BYTES + 1];
        assert!(matches!(
            encrypt_chunk(&key, &too_large, &context, 0),
            Err(CryptoError::ChunkTooLarge)
        ));
    }

    #[test]
    fn modified_ciphertext_is_rejected() {
        let key = FileKey::generate().expect("secure key");
        let context = EncryptionContext::new("account-a", "item-1", "revision-1").expect("context");
        let mut object = encrypt_object(&key, b"secret", &context).expect("encrypt");
        object.ciphertext[0] ^= 0x80;
        assert!(matches!(
            decrypt_object(&key, &object, &context),
            Err(CryptoError::AuthenticationFailed)
        ));
    }

    #[test]
    fn file_keys_can_be_wrapped_and_unwrapped() {
        let file_key = FileKey::generate().expect("file key");
        let wrapping_key = FileKey::generate().expect("wrapping key");
        let wrapped = wrap_file_key(&file_key, &wrapping_key, "account-a/device-1").expect("wrap");
        let restored =
            unwrap_file_key(&wrapped, &wrapping_key, "account-a/device-1").expect("unwrap");

        assert_eq!(file_key.expose_bytes(), restored.expose_bytes());
        assert!(matches!(
            unwrap_file_key(&wrapped, &wrapping_key, "account-b/device-2"),
            Err(CryptoError::AuthenticationFailed)
        ));
    }
}
