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

#[cfg(test)]
mod tests {
    use super::*;
    use wars_art::palette as p;

    /// Every piece with the most triangles that it may have. Two houses share 150,000 with
    /// gardens and people, so a room of five pieces should stay near 4,000.
    fn all() -> Vec<(&'static str, usize, Item)> {
        let c = p::WALL_TEAL;
        vec![
            ("armchair", 600, armchair(c)),
            ("armour", 1000, armour()),
            ("banquet", 4400, banquet(3.0)),
            ("barrel", 400, barrel()),
            ("bath", 1000, bath()),
            ("bed", 1000, bed(1.6, c)),
            ("bunk", 1200, bunk(c, c)),
            ("car", 1900, car(c)),
            ("chandelier", 1000, chandelier()),
            ("clock", 600, clock()),
            ("coffee table", 600, coffee_table(c)),
            ("counter", 2000, counter(2.2, c)),
            ("crates", 1100, crates()),
            ("desk", 700, desk(c)),
            ("dresser", 1000, dresser(c)),
            ("fireplace", 1200, fireplace()),
            ("four-poster", 2300, four_poster(c)),
            ("fridge", 500, fridge(c)),
            ("hammock", 500, hammock(c)),
            ("hay", 800, hay()),
            ("jars", 1400, shelf(1.3, true)),
            ("lamp", 400, lamp(c)),
            ("lounge", 1200, lounge(c)),
            ("mower", 1300, mower()),
            ("nightstand", 500, nightstand(c)),
            ("pendant", 300, pendant(c)),
            ("piano", 1100, piano()),
            ("picture", 300, picture(c)),
            ("plant", 600, plant(1.2)),
            ("rug", 300, rug(2.6, 1.7, c)),
            ("sacks", 700, sacks(c)),
            ("shelf", 1100, shelf(1.4, false)),
            ("sofa", 1000, sofa(2.0, c)),
            ("stove", 1000, stove()),
            ("table", 1700, table(1.6)),
            ("television", 500, television()),
            ("toilet", 600, toilet()),
            ("toys", 700, toys()),
            ("wardrobe", 500, wardrobe(c)),
            ("washer", 600, washer()),
            ("washstand", 800, washstand()),
            ("workbench", 1200, workbench(1.8)),
            ("arcade", 300, arcade(c)),
            ("surfboards", 500, surf_rack()),
            ("clothes rail", 500, clothes_rail()),
            ("cradle", 400, cradle(c)),
            ("easel", 400, easel(c)),
            ("hot tub", 700, hot_tub(c)),
            ("manger", 500, manger()),
            ("ping-pong table", 300, ping_pong(c)),
            ("punchbag", 200, punchbag(c)),
            ("railway", 700, railway()),
            ("fishing rods", 500, rods()),
            ("sewing table", 500, sewing(c)),
            ("spinning wheel", 500, spinning_wheel()),
            ("trophies", 1000, trophies()),
            ("weights", 500, weights(c)),
        ]
    }

    #[test]
    fn every_piece_is_cheap_and_has_its_place() {
        for (name, most, item) in all() {
            let count = item.mesh.triangle_count();
            assert!(count <= most, "{name} has {count} triangles");
            let (lo, hi) = item.mesh.bounds().unwrap();
            match item.spot {
                Spot::Ceiling => assert!(hi.y.abs() < 0.02, "{name} hangs at {hi}"),
                _ => assert!(lo.y > -0.02, "{name} is {lo} deep in the floor"),
            }
            assert!(hi.y < 2.6, "{name} is {} m high", hi.y);
            let broken = item.mesh.vertices.iter().any(|v| !v.position().is_finite());
            assert!(!broken, "{name} has a broken corner");
            for t in item.mesh.indices.chunks(3) {
                let v = [t[0], t[1], t[2]].map(|i| item.mesh.vertices[i as usize]);
                let [a, b, c] = v.map(|v| v.position());
                let face = (b - a).cross(c - a);
                let normal: glam::Vec3 = v.iter().map(|v| v.normal_vec()).sum();
                let right = face.length() < 1e-4 || face.dot(normal) > 0.0;
                assert!(right, "{name} has an inverted face at {a}");
            }
        }
    }
}
