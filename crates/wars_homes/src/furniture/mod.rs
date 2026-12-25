//! What stands in the rooms. Everything has its back at the wall, faces +Z and stands on `y = 0`.
//! It is decoration: nothing here pays or counts as damage. People run into it.

mod bathroom;
mod beds;
mod hobbies;
mod kitchen;
mod parlour;
mod seats;
mod small;
mod stores;

pub use bathroom::{bath, toilet, washstand};
pub use beds::{bed, bunk, curtain, desk, dresser, four_poster, nightstand, toys, wardrobe};
pub use hobbies::{
    arcade, clothes_rail, cradle, easel, hot_tub, manger, ping_pong, punchbag, railway, rods,
    sewing, spinning_wheel, surf_rack, trophies, weights,
};
pub use kitchen::{counter, fridge, stove, washer};
pub use parlour::{
    armour, chandelier, clock, fireplace, lamp, pendant, piano, picture, plant, shelf, television,
};
pub use seats::{armchair, coffee_table, hammock, lounge, rug, sofa, table};
pub use stores::{bale, barrel, car, crates, hay, mower, sacks, wheel, workbench};

use wars_art::mesh::Mesh;

use crate::shape::Shape;

/// Where in a room a piece of furniture goes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Spot {
    Wall,
    Middle,
    Ceiling,
}

/// The name of a thing on the screen, as in "Take the sofa", and its weight in kilograms.
pub type Label = (&'static str, f32);

#[derive(Clone, Debug)]
pub struct Item {
    pub mesh: Mesh,
    pub spot: Spot,
    /// Room it takes from the wall into the room.
    pub depth: f32,
    /// What the game calls it, and its weight in kilograms.
    pub label: Label,
}

impl Item {
    /// The same piece a little smaller, for a low window or a narrow place.
    #[must_use]
    pub fn scale(self, k: f32) -> Self {
        let (name, kilograms) = self.label;
        let label = (name, kilograms * k * k * k);
        item(label, Shape(self.mesh).scale(k), self.spot)
    }
}

fn item(label: Label, shape: Shape, spot: Spot) -> Item {
    let mesh = shape.done();
    let (lo, hi) = mesh.bounds().unwrap_or_default();
    Item {
        depth: 2.0 * hi.z.max(-lo.z),
        mesh,
        spot,
        label,
    }
}

fn wall(label: Label, shape: Shape) -> Item {
    item(label, shape, Spot::Wall)
}

fn middle(label: Label, shape: Shape) -> Item {
    item(label, shape, Spot::Middle)
}

fn ceiling(label: Label, shape: Shape) -> Item {
    item(label, shape, Spot::Ceiling)
}
