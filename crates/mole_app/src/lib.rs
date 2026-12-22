//! The browser page: start-up, frame loop and the wiring between the game crates.
//!
//! For now it plays a level with controls and sound, but draws only a sky.

mod controls;
mod level;
#[cfg(target_arch = "wasm32")]
mod page;

pub use controls::{Controls, Intent};
pub use level::Level;
