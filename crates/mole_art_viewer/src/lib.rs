//! Shows every model, light mood and effect in a browser.

pub mod level;
pub mod scenes;
pub mod terrain;

#[cfg(target_arch = "wasm32")]
mod gl;
#[cfg(target_arch = "wasm32")]
mod play;
#[cfg(target_arch = "wasm32")]
mod web;
