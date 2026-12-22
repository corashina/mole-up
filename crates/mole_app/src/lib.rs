//! The browser page: start-up, frame loop and the wiring between the game crates.
//!
//! For now it clears the screen, shows the menus and reads the controls. The other parts of the
//! game join here.

pub mod career;
mod controls;
#[cfg(target_arch = "wasm32")]
mod menus;
#[cfg(target_arch = "wasm32")]
mod page;

pub use controls::{Controls, Intent};
