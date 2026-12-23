//! How the game feels. It turns what the simulation did into small camera movements and slow
//! motion.
//!
//! Nothing here changes the simulation. [`Feel`] only reads it.

mod camera;
mod feel;
mod slow;

pub use camera::Sway;
pub use feel::Feel;
