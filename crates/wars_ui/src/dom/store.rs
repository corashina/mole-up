//! Saves in the browser's local storage.

use wars_gear::save::{SaveStore, StoreError};
use wasm_bindgen::JsValue;
use web_sys::Storage;

/// Local storage as a [`SaveStore`]. Every way a browser can refuse, such as
/// blocked site data or a full disk, comes back as a [`StoreError`].
#[derive(Debug, Clone, Copy, Default)]
pub struct LocalStore;

impl SaveStore for LocalStore {
    fn read(&self, key: &str) -> Result<Option<String>, StoreError> {
        storage()?.get_item(key).map_err(refused)
    }

    fn write(&mut self, key: &str, text: &str) -> Result<(), StoreError> {
        storage()?.set_item(key, text).map_err(refused)
    }
}

fn storage() -> Result<Storage, StoreError> {
    // Only looking at `localStorage` already throws when site data is blocked.
    web_sys::window()
        .ok_or_else(|| StoreError("no window".to_owned()))?
        .local_storage()
        .map_err(refused)?
        .ok_or_else(|| StoreError("no local storage".to_owned()))
}

fn refused(error: JsValue) -> StoreError {
    StoreError(format!("{error:?}"))
}
