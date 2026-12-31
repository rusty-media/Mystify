//! The login file on Android, with the same scheme as the Keychain on macOS. The random key is
//! kept by the app in the Android Keystore, which only its own code reaches, and it is handed over
//! through a [`KeyStore`] before anything is saved or read.

use super::sealed::{self, generate_key, Format, Key};
use super::SpotifyError;
use serde::{de::DeserializeOwned, Serialize};
use std::io;
use std::sync::{Arc, Mutex};
use zeroize::Zeroizing;

const FORMAT: Format = Format { field: "keystore_v1", aad: b"mystify-session-keystore-v1" };

/// Where the app keeps the key to the login file, safe from everything but itself.
///
/// Both calls may block, and may be called from any thread. An error means the system refuses the
/// key now, as when the device is locked. The login file is kept then, and nothing asks again until
/// [`ask_again`](crate::login::ask_for_key_again) is called.
pub trait KeyStore: Send + Sync {
    /// The key, or `None` when none was saved yet.
    fn load(&self) -> Result<Option<[u8; 32]>, String>;
    /// Keeps the key. It is only called when `load` found none.
    fn save(&self, key: &[u8; 32]) -> Result<(), String>;
}

/// Sets the store that holds the key, before the first login or setting is saved or read. A later
/// call replaces it, and forgets the key and any refusal.
pub fn set_key_store(store: Arc<dyn KeyStore>) {
    VAULT.set_store(store);
}

#[cfg(target_os = "android")]
pub(super) fn ask_again() {
    VAULT.ask_again();
}

#[cfg(target_os = "android")]
pub(super) fn encode<T: Serialize>(value: &T) -> Result<Vec<u8>, SpotifyError> {
    VAULT.encode(value)
}

#[cfg(target_os = "android")]
pub(super) fn decode<T: DeserializeOwned>(bytes: Vec<u8>) -> Result<(T, bool), SpotifyError> {
    VAULT.decode(bytes)
}

static VAULT: Vault = Vault::new();

/// The store, and what is known of its key.
struct Vault {
    state: Mutex<State>,
}

struct State {
    store: Option<Arc<dyn KeyStore>>,
    key: Option<Key>,
    /// Set once the store refused, so that one refusal is not followed by the same question again.
    refused: bool,
}

impl Vault {
    const fn new() -> Self {
        Self { state: Mutex::new(State { store: None, key: None, refused: false }) }
    }

    fn set_store(&self, store: Arc<dyn KeyStore>) {
        *self.lock() = State { store: Some(store), key: None, refused: false };
    }

    fn ask_again(&self) {
        self.lock().refused = false;
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn encode<T: Serialize>(&self, value: &T) -> Result<Vec<u8>, SpotifyError> {
        let key = self.key(true)?;
        sealed::encode(&FORMAT, value, &key)
    }

    fn decode<T: DeserializeOwned>(&self, bytes: Vec<u8>) -> Result<(T, bool), SpotifyError> {
        sealed::decode(&FORMAT, bytes, || self.key(false))
    }

    fn key(&self, create_if_missing: bool) -> io::Result<Key> {
        let mut state = self.lock();
        if let Some(key) = &state.key {
            return Ok(Zeroizing::new(**key));
        }
        // Without a store nothing is written, not even as plain text.
        let Some(store) = state.store.clone() else {
            return Err(io::Error::new(io::ErrorKind::Unsupported, "no Android Keystore was handed over"));
        };
        if state.refused {
            return Err(io::ErrorKind::PermissionDenied.into());
        }
        let refuse = |state: &mut State, what: &str, why: String| {
            state.refused = true;
            io::Error::other(format!("Android Keystore {what} error: {why}"))
        };
        match store.load() {
            Err(why) => return Err(refuse(&mut state, "read", why)),
            Ok(Some(key)) => {
                let key = Zeroizing::new(key);
                state.key = Some(Zeroizing::new(*key));
                return Ok(key);
            }
            Ok(None) if !create_if_missing => {
                return Err(io::Error::new(io::ErrorKind::NotFound, "Android Keystore session key not found"));
            }
            Ok(None) => (),
        }
        let key = generate_key()?;
        store.save(&key).map_err(|why| refuse(&mut state, "write", why))?;
        state.key = Some(Zeroizing::new(*key));
        Ok(key)
    }
}

#[cfg(test)]
mod tests {
    use super::sealed::KEY_LEN;
    use super::*;
    use crate::login::{open_session_with, save_or_keep_with, StoredSession};
    use std::path::Path;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::{fs, thread};

    /// Keeps the key in memory, and can be made to refuse.
    #[derive(Default)]
    struct Fake {
        key: Mutex<Option<[u8; KEY_LEN]>>,
        refuse: Mutex<bool>,
        refuse_save: Mutex<bool>,
        loads: AtomicUsize,
        saves: AtomicUsize,
    }

    impl Fake {
        fn with(key: [u8; KEY_LEN]) -> Arc<Self> {
            Arc::new(Self { key: Mutex::new(Some(key)), ..Default::default() })
        }
        fn refusing(&self, on: bool) {
            *self.refuse.lock().unwrap() = on;
        }
    }

    impl KeyStore for Fake {
        fn load(&self) -> Result<Option<[u8; 32]>, String> {
            self.loads.fetch_add(1, Ordering::Relaxed);
            if *self.refuse.lock().unwrap() {
                return Err("the device is locked".into());
            }
            Ok(*self.key.lock().unwrap())
        }
        fn save(&self, key: &[u8; 32]) -> Result<(), String> {
            self.saves.fetch_add(1, Ordering::Relaxed);
            if *self.refuse.lock().unwrap() || *self.refuse_save.lock().unwrap() {
                return Err("the device is locked".into());
            }
            *self.key.lock().unwrap() = Some(*key);
            Ok(())
        }
    }

    fn vault(store: &Arc<Fake>) -> Vault {
        let vault = Vault::new();
        vault.set_store(store.clone());
        vault
    }

    fn example() -> StoredSession {
        StoredSession {
            access_token: "fake-access-token".into(),
            refresh_token: "fake-refresh-token".into(),
            expires_at_ms: 123,
            scope: Some("streaming".into()),
            username: Some("test-listener".into()),
        }
    }

    fn save(vault: &Vault, path: &Path, session: &StoredSession, unsaved: &mut Option<StoredSession>) -> Result<bool, SpotifyError> {
        save_or_keep_with(path, session, unsaved, |s| vault.encode(s))
    }

    fn open(vault: &Vault, path: &Path) -> Result<Option<StoredSession>, SpotifyError> {
        open_session_with(path, |p| vault.decode(fs::read(p)?), |_, _| unreachable!("nothing is plain text here"))
    }

    fn temp(name: &str) -> (tempfile::TempDir, std::path::PathBuf) {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join(name).join("session.json");
        (dir, path)
    }

    #[test]
    fn a_login_is_saved_encrypted_and_opened_again() {
        let store = Arc::new(Fake::default());
        let vault = vault(&store);
        let (_dir, path) = temp("mystify");
        assert!(save(&vault, &path, &example(), &mut None).unwrap());

        let json = fs::read_to_string(&path).unwrap();
        for secret in ["fake-access-token", "fake-refresh-token", "test-listener"] {
            assert!(!json.contains(secret));
        }
        let value: serde_json::Value = serde_json::from_str(&json).unwrap();
        assert_eq!(value.as_object().unwrap().len(), 1);
        assert!(value["keystore_v1"].is_string());
        let loaded = open(&vault, &path).unwrap().unwrap();
        assert_eq!((loaded.refresh_token, loaded.username), (example().refresh_token, example().username));
        assert_eq!(store.saves.load(Ordering::Relaxed), 1, "the key is made once");
        assert!(!path.with_extension("json.tmp").exists());

        // Another start of the app finds the key in the store.
        assert!(open(&Vault::new_with(&store), &path).unwrap().is_some());
        assert_eq!(store.saves.load(Ordering::Relaxed), 1);
    }

    impl Vault {
        fn new_with(store: &Arc<Fake>) -> Self {
            vault(store)
        }
    }

    #[test]
    fn two_encryptions_differ() {
        let vault = vault(&Fake::with([9; KEY_LEN]));
        assert_ne!(vault.encode(&example()).unwrap(), vault.encode(&example()).unwrap());
    }

    #[test]
    fn a_refusal_keeps_the_file_and_counts_as_locked() {
        let store = Fake::with([5; KEY_LEN]);
        let vault = vault(&store);
        let (_dir, path) = temp("mystify");
        assert!(save(&vault, &path, &example(), &mut None).unwrap());
        let original = fs::read(&path).unwrap();

        // The app starts again while the device is locked.
        let restarted = Vault::new_with(&store);
        store.refusing(true);
        assert!(open(&restarted, &path).is_err(), "locked, and not signed out");
        assert_eq!(fs::read(&path).unwrap(), original);
        let loads = store.loads.load(Ordering::Relaxed);
        assert!(open(&restarted, &path).is_err());
        assert_eq!(store.loads.load(Ordering::Relaxed), loads, "it does not ask again by itself");

        // A new login is kept in memory, and the old file stays.
        let new = StoredSession { refresh_token: "new-refresh".into(), ..example() };
        let mut unsaved = None;
        assert!(!save(&restarted, &path, &new, &mut unsaved).unwrap());
        assert_eq!(unsaved.as_ref().unwrap().refresh_token, "new-refresh");
        assert_eq!(fs::read(&path).unwrap(), original);

        // Unlocked and asked again, it opens and the new login is written.
        store.refusing(false);
        assert!(open(&restarted, &path).is_err(), "still the answer of before");
        restarted.ask_again();
        assert_eq!(open(&restarted, &path).unwrap().unwrap().refresh_token, example().refresh_token);
        assert!(save(&restarted, &path, &new, &mut unsaved).unwrap());
        assert!(unsaved.is_none());
        assert_eq!(open(&restarted, &path).unwrap().unwrap().refresh_token, "new-refresh");
    }

    #[test]
    fn a_store_that_cannot_save_its_key_writes_nothing() {
        let store = Arc::new(Fake::default());
        *store.refuse_save.lock().unwrap() = true;
        let vault = vault(&store);
        let (_dir, path) = temp("mystify");
        let mut unsaved = None;
        assert_eq!(store.loads.load(Ordering::Relaxed), 0);
        assert!(!save(&vault, &path, &example(), &mut unsaved).unwrap());
        assert!(unsaved.is_some());
        assert!(!path.exists());
        assert!(!path.parent().unwrap().exists());
        assert_eq!(store.saves.load(Ordering::Relaxed), 1);
        assert!(vault.key(false).is_err(), "and it is not asked again");
        assert_eq!(store.saves.load(Ordering::Relaxed), 1);
    }

    #[test]
    fn the_wrong_key_does_not_open_the_file_or_change_it() {
        let (_dir, path) = temp("mystify");
        assert!(save(&vault(&Fake::with([2; KEY_LEN])), &path, &example(), &mut None).unwrap());
        let original = fs::read(&path).unwrap();

        let wrong = vault(&Fake::with([3; KEY_LEN]));
        assert!(open(&wrong, &path).is_err());
        assert_eq!(fs::read(&path).unwrap(), original);

        // A store that lost its key does not make a new one just to look.
        let lost = Fake::default();
        let lost = Arc::new(lost);
        assert!(open(&vault(&lost), &path).is_err());
        assert_eq!(lost.saves.load(Ordering::Relaxed), 0);
        assert_eq!(fs::read(&path).unwrap(), original);
    }

    #[test]
    fn without_a_store_nothing_is_written_in_plain_text() {
        let vault = Vault::new();
        assert!(vault.encode(&example()).is_err());
        let (_dir, path) = temp("mystify");
        let mut unsaved = None;
        assert!(!save(&vault, &path, &example(), &mut unsaved).unwrap(), "kept in memory");
        assert!(unsaved.is_some());
        assert!(!path.exists());
        // A file that is there stays, and counts as locked.
        let good = save(&Vault::new_with(&Fake::with([6; KEY_LEN])), &path, &example(), &mut None);
        assert!(good.unwrap());
        let original = fs::read(&path).unwrap();
        assert!(open(&vault, &path).is_err());
        assert_eq!(fs::read(&path).unwrap(), original);
    }

    #[test]
    fn damaged_files_are_not_taken_for_a_locked_login_nor_rewritten() {
        let vault = vault(&Fake::with([7; KEY_LEN]));
        let (_dir, path) = temp("mystify");
        let valid = vault.encode(&example()).unwrap();
        let mut parsed: serde_json::Value = serde_json::from_slice(&valid).unwrap();
        let mut raw = base64_decode(parsed["keystore_v1"].as_str().unwrap());
        let last = raw.len() - 1;
        raw[last] ^= 0x55;
        parsed["keystore_v1"] = serde_json::Value::String(base64_encode(&raw));
        let tampered = serde_json::to_string(&parsed).unwrap();
        fs::create_dir_all(path.parent().unwrap()).unwrap();

        for invalid in [r#"{"keystore_v1":"!!!"}"#, r#"{"keystore_v1":"YWJj"}"#, tampered.as_str()] {
            fs::write(&path, invalid).unwrap();
            assert!(open(&vault, &path).is_err(), "{invalid}");
            assert_eq!(fs::read_to_string(&path).unwrap(), invalid);
        }
        for empty in ["{", r#"{"access_token":"fake","refresh_token":"","expires_at_ms":0}"#] {
            fs::write(&path, empty).unwrap();
            assert!(open(&vault, &path).unwrap().is_none(), "{empty}");
        }
    }

    #[test]
    fn a_file_of_the_keychain_does_not_open_here() {
        // The same scheme, but another field and another text to authenticate.
        let key = [8u8; KEY_LEN];
        let keychain = Format { field: "keychain_v1", aad: b"stopify-session-keychain-v1" };
        let file = sealed::encode(&keychain, &example(), &key).unwrap();
        assert!(sealed::decode::<StoredSession>(&keychain, file.clone(), || Ok(Zeroizing::new(key))).is_ok());
        let other = Format { field: "keychain_v1", aad: FORMAT.aad };
        assert!(sealed::decode::<StoredSession>(&other, file, || Ok(Zeroizing::new(key))).is_err());
    }

    #[test]
    fn the_key_is_asked_for_by_one_thread_at_a_time() {
        let store = Arc::new(Fake::default());
        let vault = Arc::new(vault(&store));
        let handles: Vec<_> = (0..8)
            .map(|_| {
                let vault = vault.clone();
                thread::spawn(move || *vault.key(true).unwrap())
            })
            .collect();
        let keys: Vec<_> = handles.into_iter().map(|h| h.join().unwrap()).collect();
        assert!(keys.iter().all(|k| *k == keys[0]));
        assert_eq!(store.saves.load(Ordering::Relaxed), 1);
    }

    fn base64_decode(text: &str) -> Vec<u8> {
        use base64::{engine::general_purpose::STANDARD, Engine};
        STANDARD.decode(text).unwrap()
    }

    fn base64_encode(bytes: &[u8]) -> String {
        use base64::{engine::general_purpose::STANDARD, Engine};
        STANDARD.encode(bytes)
    }
}
