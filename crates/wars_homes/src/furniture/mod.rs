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
pub use seats::{armchair, banquet, coffee_table, hammock, lounge, rug, sofa, table};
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

#[derive(Clone, Debug)]
pub struct Item {
    pub mesh: Mesh,
    pub spot: Spot,
    /// Room it takes from the wall into the room.
    pub depth: f32,
}

impl Item {
    /// The same piece a little smaller, for a low window or a narrow place.
    #[must_use]
    pub fn scale(self, k: f32) -> Self {
        item(Shape(self.mesh).scale(k), self.spot)
    }
}

fn item(shape: Shape, spot: Spot) -> Item {
    let mesh = shape.done();
    let (lo, hi) = mesh.bounds().unwrap_or_default();
    Item {
        depth: 2.0 * hi.z.max(-lo.z),
        mesh,
        spot,
    }
}

fn wall(shape: Shape) -> Item {
    item(shape, Spot::Wall)
}

fn middle(shape: Shape) -> Item {
    item(shape, Spot::Middle)
}

fn ceiling(shape: Shape) -> Item {
    item(shape, Spot::Ceiling)
}
