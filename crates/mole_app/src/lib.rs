//! The browser page: start-up, frame loop and the wiring between the game crates.
//!
//! For now it clears the screen. It exists so the build, the browser test and the speed checks
//! run on a real page from the first day.

#[cfg(target_arch = "wasm32")]
mod page;
