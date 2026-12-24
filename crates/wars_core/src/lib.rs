//! Engine-free basics shared by the game crates.
//!
//! Units everywhere: metres, seconds, radians. Y points up and the lawn is at `y = 0`.

mod arm;
mod auto_resolution;
mod burst;
mod fixed_step;
mod parcel;
mod relative;
mod weather;
mod world;

pub use arm::Arm;
pub use auto_resolution::AutoResolution;
pub use burst::{Blast, BurstKind};
pub use fixed_step::FixedStep;
pub use parcel::Parcel;
pub use relative::Relative;
pub use weather::{Air, Climate, Weather};
pub use world::{GRAVITY, Owner, Who};
