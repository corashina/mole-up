//! Soil, houses and the mole, without any browser code.
//!
//! [`Sim`] is one level while it is played. Call [`Sim::step`] 60 times a second, then read
//! [`Sim::events`] and the state for drawing.
//!
//! ```
//! use mole_sim::{Intent, Sim};
//!
//! let campaign = mole_levels::campaign().unwrap();
//! let mut sim = Sim::new(&campaign.houses[0], &campaign.rules);
//! sim.step(&Intent { forward: 1.0, dig: true, ..Intent::default() });
//! assert_eq!(sim.damage_share(), 0.0);
//! ```

mod builder;
mod collapse;
mod event;
mod hazards;
mod mole;
mod random;
mod sand;
mod sim;
mod slab;
mod soil;
mod soil_mesh;
mod structure;

pub use builder::SimBuilder;
pub use collapse::{RoomState, RoomStatus};
pub use event::{Event, Strain};
pub use hazards::{Flood, Utility};
pub use mole::{Intent, Mole, RADIUS as MOLE_RADIUS};
pub use mole_levels::UtilityKind;
pub use rapier3d::math::{Pose, Rotation, Vector};
pub use sim::Sim;
pub use slab::{Corner, Slab};
pub use soil::{CELL, Claws, Dug, Kind, Soil};
pub use soil_mesh::{SoilCorner, SoilMesh};
pub use structure::Piece;

/// Length of one simulation step in seconds.
pub const STEP: f32 = 1.0 / 60.0;
