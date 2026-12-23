//! The neighbour played by the computer.
//!
//! This crate knows nothing about drawing, physics or the browser. Once for every fixed step the
//! game describes the fight in a [`Scene`] and calls [`Rival::step`]. The answer is
//! the same [`Intent`] that the player's mouse and keys give, so the neighbour throws, phones and
//! repairs by the player's rules. The neighbour walks by themselves; ask [`Rival::view`] where
//! they are.
//!
//! The neighbour knows where the player is only from seeing them.
//!
//! Distances are metres, `y` is up and the lawn is at `y = 0`.

mod character;
mod math;
mod mind;
mod nav;
mod rival;
mod scene;
pub mod tools;

pub use character::Character;
pub use math::Vec3;
pub use nav::NavGrid;
pub use rival::{Rival, View};
pub use scene::{Doing, Event, Foe, Job, JobKind, Scene, Threat, Yard};
pub use tools::{Intent, Tool};

/// Seconds that one call of [`Rival::step`] takes.
pub const STEP: f32 = 1.0 / 60.0;
