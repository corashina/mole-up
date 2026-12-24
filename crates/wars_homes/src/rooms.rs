//! Furniture for houses with a room plan. Every piece has its own place, by hand, so that doorways
//! and stairs stay free. `tests/rooms.rs` checks that.

use glam::Vec3;
use wars_art::home::{Fitting, Room as Papered};
use wars_art::mesh::Material;
use wars_art::palette::{self as p, Rgb};
use wars_levels::{House, Room, Side};

use crate::furniture::Item;
use crate::shape::{Shape, v, wood};
use crate::shell::{fitting, inside, standing, turned};

const FLOOR: f32 = 0.2;
/// The top storey has a thin ceiling of its own.
const CEILING: f32 = 0.1;

/// One room to fill. Places are in house space: x in the north and south wall, z in the others.
pub struct Den {
    /// Inner faces of the walls: x min, z min, x max, z max.
    area: [f32; 4],
    floor: f32,
    high: f32,
    box_of: Room,
    pub fittings: Vec<Fitting>,
}

impl Den {
    /// `id` as in [`wars_levels::Room`], and the thickness of the walls.
    pub fn new(house: &House, id: &str, thick: f32) -> Self {
        let found = house.rooms().into_iter().find(|r| r.id == id);
        let room = found.expect("the look names a room of its house");
        let b = &house.blocks[0];
        // Outer walls stand inside the edge of the house, inner walls on both sides of the line.
        let face = |edge: f32, axis: usize, inward: f32| {
            let outer = (edge - b.at[axis]).abs() > b.size[axis] * 0.5 - 0.01;
            edge + inward * thick * if outer { 1.0 } else { 0.5 }
        };
        let top = b.plan.len() as f32 * b.storey_height;
        let ceiling = if room.max[1] > top - 0.01 {
            CEILING
        } else {
            0.0
        };
        Self {
            area: [
                face(room.min[0], 0, 1.0),
                face(room.min[2], 1, 1.0),
                face(room.max[0], 0, -1.0),
                face(room.max[2], 1, -1.0),
            ],
            floor: room.min[1] + FLOOR,
            high: room.max[1] - room.min[1] - FLOOR - ceiling,
            box_of: room,
            fittings: Vec::new(),
        }
    }

    pub fn paper(&self, color: Rgb, material: Material) -> Papered {
        Papered {
            min: self.box_of.min.into(),
            max: self.box_of.max.into(),
            paper: (color, material),
        }
    }

    /// With its back to a wall, looking into the room.
    pub fn wall(mut self, side: Side, at: f32, item: Item) -> Self {
        use std::f32::consts::{FRAC_PI_2, PI};
        let [x0, z0, x1, z1] = self.area;
        let deep = 0.02 + item.depth * 0.5;
        let (foot, yaw, back) = match side {
            Side::North => (v(at, 0.0, z0 + deep), 0.0, -Vec3::Z),
            Side::South => (v(at, 0.0, z1 - deep), PI, Vec3::Z),
            Side::West => (v(x0 + deep, 0.0, at), FRAC_PI_2, -Vec3::X),
            Side::East => (v(x1 - deep, 0.0, at), -FRAC_PI_2, Vec3::X),
        };
        let foot = foot + Vec3::Y * self.floor;
        let hangs = item.mesh.bounds().is_some_and(|(lo, _)| lo.y > 1.0);
        self.fittings.push(if hangs {
            let hold = foot + back * (deep + 0.04) + Vec3::Y * 1.5;
            inside(turned(&item.mesh, foot, yaw), hold)
        } else {
            standing(&item.mesh, foot, yaw)
        });
        self
    }

    /// Free in the room, or a rug.
    pub fn stand(mut self, x: f32, z: f32, yaw: f32, item: Item) -> Self {
        let foot = v(x, self.floor, z);
        self.fittings.push(standing(&item.mesh, foot, yaw));
        self
    }

    /// Hanging from the floor or the ceiling above.
    pub fn ceiling(mut self, x: f32, z: f32, item: Item) -> Self {
        let foot = v(x, self.floor + self.high, z);
        let mesh = turned(&item.mesh, foot, 0.0);
        // Lamps hang above everybody's head, or over a table.
        let low = item
            .mesh
            .bounds()
            .is_some_and(|(lo, _)| self.high + lo.y < 1.2);
        self.fittings.push(Fitting {
            blocks: low,
            ..inside(mesh, foot + Vec3::Y * 0.05)
        });
        self
    }
}

/// A rail around the opening above the stairs, open where the last step arrives.
pub fn railing(house: &House, trim: Rgb) -> Vec<Fitting> {
    let block = &house.blocks[0];
    let rules = wars_levels::rules().expect("the rules load");
    let thick = rules.materials[&block.walls].wall_thickness;
    let mut all = Vec::new();
    for (i, storey) in block.plan.iter().enumerate() {
        let Some(stairs) = &storey.stairs else {
            continue;
        };
        let [cx, cz] = block.at;
        let y = (i + 1) as f32 * block.storey_height + FLOOR;
        // A side that is close to a wall needs no rail.
        let middle = [
            stairs.x[0].midpoint(stairs.x[1]),
            stairs.foot.midpoint(stairs.top),
        ];
        let above =
            block.plan.get(i + 1).and_then(|storey| {
                storey.rooms.iter().map(|r| r.area).find(|a| {
                    (a[0]..a[2]).contains(&middle[0]) && (a[1]..a[3]).contains(&middle[1])
                })
            });
        let Some([west, _, east, _]) = above else {
            continue;
        };
        let away = (stairs.foot - stairs.top).signum();
        let end = stairs.foot + away * 0.06;
        let open = [stairs.x[0] - west > 0.6, east - stairs.x[1] > 0.6];
        let edge = [0, 1].map(|k| {
            let way = if k == 0 { -1.0 } else { 1.0 };
            if open[k] {
                return stairs.x[k] + way * 0.06;
            }
            // It starts at the wall and not in it.
            let wall = [west, east][k];
            let outer = wall.abs() > block.size[0] * 0.5 - 0.01;
            let face = wall - way * (thick * if outer { 1.0 } else { 0.5 } + 0.045);
            if k == 0 {
                stairs.x[k].max(face)
            } else {
                stairs.x[k].min(face)
            }
        });
        let mut rails = vec![([edge[0], end], [edge[1], end], v(0.0, 0.0, away * 0.1))];
        for k in 0..2 {
            if open[k] {
                let out = v(if k == 0 { -0.1 } else { 0.1 }, 0.0, 0.0);
                rails.push(([edge[k], stairs.top], [edge[k], end], out));
            }
        }
        for (a, b, out) in rails {
            let at = |t: f32| {
                v(
                    cx + a[0] + (b[0] - a[0]) * t,
                    y,
                    cz + a[1] + (b[1] - a[1]) * t,
                )
            };
            let length = at(0.0).distance(at(1.0));
            let n = (length / 1.0).round().max(1.0);
            for k in 0..n as i32 {
                let (from, to) = (at(k as f32 / n), at((k + 1) as f32 / n));
                let mut s = Shape::new()
                    .stick(from, from + Vec3::Y * 1.0, 0.09, 1.0, wood(trim))
                    .stick(
                        from + Vec3::Y * 0.94,
                        to + Vec3::Y * 0.94,
                        0.08,
                        1.0,
                        wood(p::WOOD_DARK),
                    );
                for j in 1..4 {
                    let q = from.lerp(to, j as f32 / 4.0);
                    s = s.stick(q, q + Vec3::Y * 0.92, 0.045, 1.0, wood(trim));
                }
                // On the floor beside the opening.
                all.push(fitting(s.done(), from.lerp(to, 0.5) + out - Vec3::Y * 0.1));
            }
        }
    }
    for f in &mut all {
        f.inside = true;
        f.blocks = true;
    }
    all
}
