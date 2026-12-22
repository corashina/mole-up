//! How the game feels. It turns what the simulation did into small camera movements, the rhythm
//! of the paws and slow motion, and it finds the way to an open hole.
//!
//! Nothing here changes the simulation. [`Feel`] only reads it, and [`Escape`] only holds the
//! controls for the player.

mod camera;
mod escape;
mod feel;
mod paws;
mod slow;

pub use camera::Sway;
pub use escape::{Escape, Lead};
pub use feel::{Cue, Feel};
pub use paws::Paws;
