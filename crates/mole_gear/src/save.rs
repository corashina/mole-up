//! Saving that survives crashes, damaged files and updates.
//!
//! Each document is stored as `{"version": n, "data": ...}` under its own key,
//! with the previous good copy next to it. A save written by a newer version of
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
    /// Where it is kept. Never change it, or players lose their saves.
    const KEY: &'static str;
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
    let latest = store.read(T::KEY)?;
    let backup = store.read(&backup_key::<T>())?;
    if latest.is_none() && backup.is_none() {
        return Ok(Loaded::Nothing);
    }
    match latest.as_deref().map(decode::<T>) {
        Some(Decoded::Good(document)) => return Ok(Loaded::Latest(document)),
        Some(Decoded::Newer) => return Ok(Loaded::Newer),
        Some(Decoded::Bad) | None => {}
    }
    Ok(match backup.as_deref().map(decode::<T>) {
        Some(Decoded::Good(document)) => Loaded::Backup(document),
        Some(Decoded::Newer) => Loaded::Newer,
        Some(Decoded::Bad) | None => Loaded::Damaged,
    })
}

/// Saves a document, keeping the last good save as a backup.
pub fn save<T: SaveDocument>(store: &mut dyn SaveStore, document: &T) -> Result<(), SaveError> {
    let text = serde_json::to_string(&json!({ "version": T::VERSION, "data": document }))
        .map_err(|e| SaveError::Unwritable(e.to_string()))?;
    let previous = store.read(T::KEY)?;
    match previous.as_deref().map(decode::<T>) {
        Some(Decoded::Newer) => return Err(SaveError::Newer),
        // A damaged save must not push out a good backup.
        Some(Decoded::Good(_)) => {
            store.write(&backup_key::<T>(), previous.as_deref().unwrap_or_default())?;
        }
        Some(Decoded::Bad) | None => {}
    }
    store.write(T::KEY, &text)?;
    Ok(())
}

fn backup_key<T: SaveDocument>() -> String {
    format!("{}.backup", T::KEY)
}

fn decode<T: SaveDocument>(text: &str) -> Decoded<T> {
    let Ok(mut file) = serde_json::from_str::<Value>(text) else {
        return Decoded::Bad;
    };
    let Some(version) = file["version"].as_u64() else {
        return Decoded::Bad;
    };
    if version > T::VERSION {
        return Decoded::Newer;
    }
    // Without this, a missing "data" would quietly load as an empty save.
    if !file["data"].is_object() {
        return Decoded::Bad;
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
