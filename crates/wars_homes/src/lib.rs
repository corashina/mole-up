//! What each level looks like: colours, roof shapes, rooms with furniture, garden things and time
//! of day. It holds no rules. Furniture and garden things are decoration, so they pay nothing and
//! never count as damage. Large furniture, lamps and pictures fall by themselves:
//! `wars_art::home::Home::bodies` lists them for the simulation, and [`solids`] lists what else is in
//! the way of people. `wars_render` draws the result.

mod fine;
pub mod furniture;
mod looks;
mod rooms;
mod shape;
mod shell;
mod solids;
pub mod things;
pub mod trimmings;

use std::f32::consts::PI;

use wars_art::home::{Body, Home};
use wars_core::Owner;
use wars_levels::Plot;

pub use looks::{home, sky};
pub use solids::{Solid, lot, solids};

/// The furniture of a house that falls by itself, where it stands on the plot.
pub fn furniture(home: &Home, plot: &Plot, owner: Owner) -> impl Iterator<Item = Body> {
    home.bodies().map(move |body| Body {
        middle: plot.place(owner, body.middle.to_array()).into(),
        yaw: match owner {
            Owner::You => body.yaw + PI,
            Owner::Neighbour => body.yaw,
        },
        hangs: body.hangs.map(|at| plot.place(owner, at.to_array()).into()),
        ..*body
    })
}
