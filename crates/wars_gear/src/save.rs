//! Saving that survives crashes, damaged files and updates.
//!
//! Each document is stored under its own key as a checksum, a space and
//! `{"version": n, "data": ...}`, with the previous good copy next to it. A save written by a newer version of
//! the game is never loaded and never overwritten.

use serde::{Serialize, de::DeserializeOwned};
use serde_json::{Value, json};
use std::fmt;

/// Somewhere to keep text, such as the browser's local storage.
pub trait SaveStore {
    /// Reads the text under a key, or `None` if there is none.
    fn read(&self, key: &str) -> Result<Option<String>, StoreError>;
    /// Replaces the text under a key, all or nothing.
    fn write(&mut self, key: &str, text: &str) -> Result<(), StoreError>;
}

/// The store refused, for example because the browser blocks storage.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StoreError(pub String);

impl fmt::Display for StoreError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "storage is unavailable: {}", self.0)
    }
}

impl std::error::Error for StoreError {}

/// Something that can be saved.
pub trait SaveDocument: Serialize + DeserializeOwned {
    /// Where it is kept. To change it, add the old one to `OLD_KEYS`, or players lose their saves.
    const KEY: &'static str;
    /// Where it was kept under earlier names of the game, newest first. Read only while there is
    /// nothing under `KEY`, and never written.
    const OLD_KEYS: &'static [&'static str] = &[];
    /// Raise it whenever the saved shape changes, and extend `migrate`.
    const VERSION: u64;

    /// Turns data of version `from` into version `from + 1`. Keep every step
    /// forever. `None` means the data can't be converted.
    fn migrate(from: u64, data: Value) -> Option<Value>;

    /// Brings loaded values back into range.
    fn repair(self) -> Self {
        self
    }
}

/// What loading found.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Loaded<T> {
    /// Nothing saved yet.
    Nothing,
    /// The latest save.
    Latest(T),
    /// The latest save was damaged, so this is the one before it.
    Backup(T),
    /// Something is saved, but no copy of it can be read.
    Damaged,
    /// The save comes from a newer version of the game.
    Newer,
}

/// Why saving failed. The previous save is untouched.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SaveError {
    /// Saving would overwrite a save from a newer version of the game.
    Newer,
    /// The store refused.
    Store(StoreError),
    /// The document can't be written as text.
    Unwritable(String),
}

impl fmt::Display for SaveError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Newer => write!(f, "the existing save is from a newer version of the game"),
            Self::Store(error) => error.fmt(f),
            Self::Unwritable(reason) => write!(f, "the save can't be written: {reason}"),
        }
    }
}

impl std::error::Error for SaveError {}

impl From<StoreError> for SaveError {
    fn from(error: StoreError) -> Self {
        Self::Store(error)
    }
}

enum Decoded<T> {
    Good(T),
    Newer,
    Bad,
}

/// Loads a document, falling back to the previous copy if needed.
pub fn load<T: SaveDocument>(store: &dyn SaveStore) -> Result<Loaded<T>, StoreError> {
    for key in std::iter::once(&T::KEY).chain(T::OLD_KEYS) {
        let loaded = load_from(store, key)?;
        if !matches!(loaded, Loaded::Nothing) {
            return Ok(loaded);
        }
    }
    Ok(Loaded::Nothing)
}

fn load_from<T: SaveDocument>(store: &dyn SaveStore, key: &str) -> Result<Loaded<T>, StoreError> {
    let latest = store.read(key)?;
    match latest.as_deref().map(decode::<T>) {
        Some(Decoded::Good(document)) => return Ok(Loaded::Latest(document)),
        Some(Decoded::Newer) => return Ok(Loaded::Newer),
        Some(Decoded::Bad) | None => {}
    }
    let backup = store.read(&backup_key(key))?;
    Ok(match backup.as_deref().map(decode::<T>) {
        Some(Decoded::Good(document)) => Loaded::Backup(document),
        Some(Decoded::Newer) => Loaded::Newer,
        None if latest.is_none() => Loaded::Nothing,
        Some(Decoded::Bad) | None => Loaded::Damaged,
    })
}

/// Saves a document, keeping the last good save as a backup.
pub fn save<T: SaveDocument>(store: &mut dyn SaveStore, document: &T) -> Result<(), SaveError> {
    let json = serde_json::to_string(&json!({ "version": T::VERSION, "data": document }))
        .map_err(|e| SaveError::Unwritable(e.to_string()))?;
    let backup_key = backup_key(T::KEY);
    let previous = store.read(T::KEY)?;
    match (&previous, previous.as_deref().map(decode::<T>)) {
        (_, Some(Decoded::Newer)) => return Err(SaveError::Newer),
        (Some(previous), Some(Decoded::Good(_))) => store.write(&backup_key, previous)?,
        // A damaged or missing save must not push out the backup.
        _ => {
            let backup = store.read(&backup_key)?;
            if matches!(backup.as_deref().map(decode::<T>), Some(Decoded::Newer)) {
                return Err(SaveError::Newer);
            }
            if let Some(previous) = previous {
                // Kept in case an update can read it again. Not worth failing over.
                let _ = store.write(&format!("{}.damaged", T::KEY), &previous);
            }
        }
    }
    store.write(T::KEY, &format!("{:08x} {json}", checksum(&json)))?;
    Ok(())
}

fn backup_key(key: &str) -> String {
    format!("{key}.backup")
}

/// 32-bit FNV-1a. Catches accidental damage; it is no protection from cheating.
fn checksum(text: &str) -> u32 {
    text.bytes().fold(0x811c_9dc5, |hash, byte| {
        (hash ^ u32::from(byte)).wrapping_mul(0x0100_0193)
    })
}

fn decode<T: SaveDocument>(text: &str) -> Decoded<T> {
    let Some((sum, json)) = text.split_once(' ') else {
        return Decoded::Bad;
    };
    if sum != format!("{:08x}", checksum(json)) {
        return Decoded::Bad;
    }
    let Ok(mut file) = serde_json::from_str::<Value>(json) else {
        return Decoded::Bad;
    };
    let Some(version) = file["version"].as_u64() else {
        return Decoded::Bad;
    };
    if version > T::VERSION {
        return Decoded::Newer;
    }
    let mut data = file["data"].take();
    for from in version..T::VERSION {
        match T::migrate(from, data) {
            Some(converted) => data = converted,
            None => return Decoded::Bad,
        }
    }
    serde_json::from_value::<T>(data)
        .map_or(Decoded::Bad, |document| Decoded::Good(document.repair()))
}

/// A store that forgets everything when the game closes. For tests, and for
/// browsers that block storage.
#[derive(Debug, Clone, Default)]
pub struct MemoryStore(std::collections::BTreeMap<String, String>);

impl SaveStore for MemoryStore {
    fn read(&self, key: &str) -> Result<Option<String>, StoreError> {
        Ok(self.0.get(key).cloned())
    }

    fn write(&mut self, key: &str, text: &str) -> Result<(), StoreError> {
        self.0.insert(key.to_owned(), text.to_owned());
        Ok(())
    }
}
