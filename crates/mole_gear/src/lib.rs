//! What the player keeps: coins and results, and saving them safely.
//!
//! Nothing here knows about a browser or a screen.
#![warn(missing_docs)]

pub mod progress;
pub mod save;

pub use progress::Progress;
