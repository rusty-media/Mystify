//! The encryption of the login file where the key is kept apart from it: in the Keychain on macOS
//! and in the Keystore on Android. The two differ in the name of the field and in what they
//! authenticate, so a file of one is never opened as the other.

use super::SpotifyError;
use base64::{engine::general_purpose::STANDARD, Engine};
use ring::aead::{Aad, LessSafeKey, Nonce, UnboundKey, AES_256_GCM, NONCE_LEN};
use ring::rand::{SecureRandom, SystemRandom};
use serde::{de::DeserializeOwned, Serialize};
use std::io;
use zeroize::Zeroizing;

pub(super) const KEY_LEN: usize = 32;

/// The key, which is wiped from memory when it is let go.
pub(super) type Key = Zeroizing<[u8; KEY_LEN]>;

/// What sets one kind of file apart from the other.
pub(super) struct Format {
    /// The only field of the file, which holds the nonce and the encrypted text.
    pub field: &'static str,
    pub aad: &'static [u8],
}

pub(super) fn encode<T: Serialize>(format: &Format, value: &T, key: &[u8; KEY_LEN]) -> Result<Vec<u8>, SpotifyError> {
    let mut buffer = Zeroizing::new(serde_json::to_vec(value)?);
    let mut nonce_bytes = [0u8; NONCE_LEN];
    SystemRandom::new()
        .fill(&mut nonce_bytes)
        .map_err(|_| io::Error::other("failed to generate session nonce"))?;
    let cipher = make_cipher(key)?;
    cipher
        .seal_in_place_append_tag(
            Nonce::assume_unique_for_key(nonce_bytes),
            Aad::from(format.aad),
            &mut *buffer,
        )
        .map_err(|_| io::Error::other("failed to encrypt session"))?;

    let mut payload = Vec::with_capacity(NONCE_LEN + buffer.len());
    payload.extend_from_slice(&nonce_bytes);
    payload.extend_from_slice(&buffer);

    Ok(serde_json::to_vec(&serde_json::json!({ format.field: STANDARD.encode(&payload) }))?)
}

/// Opens a file of [`encode`]. The key is asked for only once the file is known to be one, so a
/// damaged file never costs a question. The flag is set for a file that is still plain text.
pub(super) fn decode<T: DeserializeOwned>(
    format: &Format,
    bytes: Vec<u8>,
    key: impl FnOnce() -> io::Result<Key>,
) -> Result<(T, bool), SpotifyError> {
    let bytes = Zeroizing::new(bytes);
    let outer: serde_json::Value = serde_json::from_slice(&bytes)?;
    let Some(field) = outer.get(format.field).and_then(|v| v.as_str()) else {
        return Ok((serde_json::from_slice(&bytes)?, true));
    };
    let mut payload = Zeroizing::new(
        STANDARD
            .decode(field)
            .map_err(|_| io::Error::from(io::ErrorKind::InvalidData))?,
    );
    let min_len = NONCE_LEN + AES_256_GCM.tag_len();
    if payload.len() < min_len {
        return Err(io::Error::from(io::ErrorKind::InvalidData).into());
    }
    let key = key()?;
    let mut nonce_bytes = [0u8; NONCE_LEN];
    nonce_bytes.copy_from_slice(&payload[..NONCE_LEN]);
    let cipher = make_cipher(&key)?;
    let plaintext = cipher
        .open_in_place(
            Nonce::assume_unique_for_key(nonce_bytes),
            Aad::from(format.aad),
            &mut payload[NONCE_LEN..],
        )
        .map_err(|_| io::Error::from(io::ErrorKind::InvalidData))?;
    Ok((serde_json::from_slice(plaintext)?, false))
}

fn make_cipher(key: &[u8; KEY_LEN]) -> io::Result<LessSafeKey> {
    let unbound = UnboundKey::new(&AES_256_GCM, key)
        .map_err(|_| io::Error::other("failed to initialize session cipher"))?;
    Ok(LessSafeKey::new(unbound))
}

pub(super) fn generate_key() -> io::Result<Key> {
    let mut key = Zeroizing::new([0u8; KEY_LEN]);
    SystemRandom::new()
        .fill(&mut *key)
        .map_err(|_| io::Error::other("failed to generate session key"))?;
    Ok(key)
}
