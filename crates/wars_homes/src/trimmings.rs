//! What makes bare walls a room: skirting boards, panels, mouldings under the ceiling, frames
//! around the inner doorways, and curtains or blinds at the windows. It comes in short lengths,
//! each held by the piece of wall behind it, so it breaks off together with the wall.

use std::f32::consts::{FRAC_PI_2, PI};

use glam::{Affine3A, Quat, Vec3};
use wars_art::home::Fitting;
use wars_art::mesh::Mesh;
use wars_art::palette::{self as p, Rgb};
use wars_levels::{Opening, Part, PartKind, Room};

use crate::furniture::curtain;
use crate::shape::{Shape, cloth, paint, pole, shiny, v, wood};

/// About the size of a piece of wall, so that little hangs over a break.
const LENGTH: f32 = 0.6;
const SKIRTING: f32 = 0.14;
/// Ends below the window sills.
const PANELS: f32 = 0.68;
/// Width of the frame that `wars_render` puts around doors and windows.
const FRAME: f32 = 0.1;
/// How far a door frame covers the edge of its hole.
const LAP: f32 = 0.025;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Hanging {
    Nothing,
    /// Two curtains with a band around each.
    Curtains(Rgb),
    /// Cloth on a roller, for kitchens and bathrooms.
    Blind(Rgb),
}

/// How the walls of one room are finished.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Finish {
    /// Skirting board, door frames and the moulding under the ceiling.
    pub trim: Rgb,
    /// Wooden panels on the lower part of the walls.
    pub panels: Option<Rgb>,
    /// A moulding under the ceiling.
    pub moulding: bool,
    pub windows: Hanging,
}

impl Default for Finish {
    fn default() -> Self {
        Self {
            trim: p::TRIM_CREAM,
            panels: None,
            moulding: true,
            windows: Hanging::Nothing,
        }
    }
}

/// Everything for the rooms of a house. `parts` and `rooms` come from [`wars_levels::House`], and
/// `finish` gets the id of a room, like `cottage.s0.living`. The frame of a doorway follows the
/// first of its two rooms.
pub fn trimmings(parts: &[Part], rooms: &[Room], finish: impl Fn(&str) -> Finish) -> Vec<Fitting> {
    let mut all = Vec::new();
    let mut framed = Vec::new();
    for room in rooms {
        let look = finish(&room.id);
        let mut sides: Vec<(usize, Side)> = parts
            .iter()
            .enumerate()
            .filter_map(|(i, wall)| Some((i, Side::of(wall, room)?)))
            .collect();
        Side::fit(&mut sides);
        for (i, side) in &sides {
            let wall = side.wall;
            let hole = wall.hole();
            // Behind glass everybody would see the back of the boards.
            if wall.material != "glass" {
                side.boards(hole, &look, &mut all);
            }
            let Some((lo, hi)) = hole else { continue };
            match wall.opening {
                Some(Opening::Window) => side.window(lo, hi, look.windows, &mut all),
                Some(Opening::Passage) if !framed.contains(i) => {
                    framed.push(*i);
                    side.doorway(lo, hi, look.trim, &mut all);
                }
                _ => {}
            }
        }
    }
    all
}

/// The face of a piece of wall that looks into a room. Shapes on it have X along the wall, Y up
/// and Z into the room.
struct Side<'a> {
    wall: &'a Part,
    /// The axis along the wall: 0 or 2.
    along: usize,
    /// 1 if the room is on the high side of the wall, -1 if on the low side.
    inward: f32,
    face: f32,
    /// The ends of the wall inside the room.
    from: f32,
    to: f32,
}

impl<'a> Side<'a> {
    fn of(wall: &'a Part, room: &Room) -> Option<Self> {
        let size = |i: usize| wall.max[i] - wall.min[i];
        let along = if size(0) > size(2) { 0 } else { 2 };
        let across = 2 - along;
        let thick = size(across);
        let same_floor = wall.min[1] > room.min[1] - 0.01 && wall.max[1] < room.max[1] + 0.01;
        if wall.kind != PartKind::Wall || !same_floor {
            return None;
        }
        // An outer wall stands inside the edge of the room, an inner one halfway in it.
        let (lo, hi) = (wall.min[across], wall.max[across]);
        let inward = if (lo..=hi).contains(&(room.min[across] + thick * 0.25)) {
            1.0
        } else if (lo..=hi).contains(&(room.max[across] - thick * 0.25)) {
            -1.0
        } else {
            return None;
        };
        Some(Self {
            wall,
            along,
            inward,
            face: if inward > 0.0 { hi } else { lo },
            from: wall.min[along],
            to: wall.max[along],
        })
    }

    /// Ends all walls of a room at the faces of the walls that they meet.
    fn fit(sides: &mut Vec<(usize, Self)>) {
        // For both axes, the faces on the low and on the high side of the room.
        let mut inner = [[f32::MIN, f32::MAX]; 3];
        for (_, s) in sides.iter() {
            let [lo, hi] = &mut inner[2 - s.along];
            if s.inward > 0.0 {
                *lo = lo.max(s.face);
            } else {
                *hi = hi.min(s.face);
            }
        }
        for (_, s) in sides.iter_mut() {
            let [lo, hi] = inner[s.along];
            (s.from, s.to) = (s.from.max(lo), s.to.min(hi));
        }
        sides.retain(|(_, s)| s.to - s.from > 0.05);
        // The end of a wall behind may lie between two lengths of this one.
        let starts: Vec<_> = sides
            .iter()
            .map(|(_, s)| (s.along, s.face, s.from))
            .collect();
        for (_, s) in sides.iter_mut() {
            let next = starts.iter().find(|(along, face, from)| {
                (*along, *face) == (s.along, s.face) && (0.01..0.4).contains(&(from - s.to))
            });
            s.to = next.map_or(s.to, |(_, _, from)| *from);
        }
    }

    /// A point on the face: along the wall and up, in house space. `out` leads into the room.
    fn point(&self, a: f32, y: f32, out: f32) -> Vec3 {
        let across = self.face + self.inward * out;
        if self.along == 0 {
            v(a, y, across)
        } else {
            v(across, y, a)
        }
    }

    /// Fixes a shape to the wall at a point, held by the wall at `hold`.
    fn put(&self, shape: Shape, (a, y): (f32, f32), hold: (f32, f32), all: &mut Vec<Fitting>) {
        let yaw = match (self.along, self.inward > 0.0) {
            (0, true) => 0.0,
            (0, false) => PI,
            (_, true) => FRAC_PI_2,
            (_, false) => -FRAC_PI_2,
        };
        let mut mesh: Mesh = shape.done();
        let place =
            Affine3A::from_rotation_translation(Quat::from_rotation_y(yaw), self.point(a, y, 0.0));
        mesh.transform_from(0, place);
        all.push(Fitting {
            mesh,
            hold: self.point(hold.0, hold.1, -0.02),
            inside: true,
            body: None,
            blocks: false,
        });
    }

    /// Skirting, panels and moulding along the wall, but not across a doorway.
    fn boards(&self, hole: Option<([f32; 3], [f32; 3])>, look: &Finish, all: &mut Vec<Fitting>) {
        let (floor, top) = (self.wall.min[1], self.wall.max[1]);
        let door = hole.filter(|_| self.wall.opening != Some(Opening::Window));
        let runs = match door {
            Some((lo, hi)) => vec![
                (self.from, lo[self.along] - FRAME),
                (hi[self.along] + FRAME, self.to),
            ],
            None => vec![(self.from, self.to)],
        };
        for (from, to) in runs {
            for (a, w) in lengths(from, to) {
                let shape = match look.panels {
                    Some(color) => panels(w, color, look.trim),
                    None => skirting(w, look.trim),
                };
                let hold = if look.panels.is_some() {
                    PANELS * 0.5
                } else {
                    SKIRTING * 0.5
                };
                self.put(shape, (a, floor), (a, floor + hold), all);
            }
        }
        if look.moulding {
            for (a, w) in lengths(self.from, self.to) {
                self.put(moulding(w, look.trim), (a, top), (a, top - 0.05), all);
            }
        }
    }

    /// Lines the edges of a doorway, on both sides of the wall.
    fn doorway(&self, lo: [f32; 3], hi: [f32; 3], trim: Rgb, all: &mut Vec<Fitting>) {
        let (l, r) = (lo[self.along], hi[self.along]);
        let (floor, top) = (lo[1], hi[1]);
        let across = 2 - self.along;
        let thick = hi[across] - lo[across];
        let (upright, level) = (pole(trim), wood(trim));
        for (edge, way) in [(l, -1.0), (r, 1.0)] {
            for (y, h) in lengths(floor, top) {
                // The side of the shape that looks into the doorway.
                let inner = -way * self.turn();
                let shape = jamb(h, thick, inner, upright);
                let a = edge + way * FRAME * 0.5;
                self.put(shape, (a, y), (a, y), all);
            }
        }
        for (a, w) in lengths(l - FRAME, r + FRAME) {
            let shape = lintel(w, thick, level);
            let y = top + FRAME * 0.5;
            self.put(shape, (a, y), (a, y), all);
        }
    }

    /// 1 if X of a shape runs the same way as the wall, else -1.
    fn turn(&self) -> f32 {
        let same = (self.along == 0) == (self.inward > 0.0);
        if same { 1.0 } else { -1.0 }
    }

    fn window(&self, lo: [f32; 3], hi: [f32; 3], hanging: Hanging, all: &mut Vec<Fitting>) {
        let (l, r) = (lo[self.along], hi[self.along]);
        let (sill, top) = (lo[1], hi[1]);
        let (a, w) = ((l + r) * 0.5, r - l);
        let high = top - sill;
        let rail = top + FRAME + 0.06;
        match hanging {
            Hanging::Nothing => {}
            Hanging::Curtains(color) => {
                // In front of the frame, and on top of the sill.
                let z = 0.12;
                let long = w + 0.5;
                let brass = shiny(p::MONEY.shade(0.85));
                let mut rod = Shape::new().rod(
                    v(-long * 0.5, 0.0, z),
                    v(long * 0.5, 0.0, z),
                    (0.014, 0.014),
                    5,
                    brass,
                );
                for x in [-0.5, 0.5] {
                    rod = rod
                        .slab(v(x * long, 0.0, z), Vec3::splat(0.045), brass)
                        .rod(
                            v(x * (long - 0.1), 0.0, 0.0),
                            v(x * (long - 0.1), 0.0, z),
                            (0.012, 0.012),
                            4,
                            brass,
                        );
                }
                self.put(rod, (a, rail), (a, rail), all);
                let wide = (w * 0.42).max(0.32);
                for x in [-1.0, 1.0] {
                    let at = a + x * (long * 0.5 - 0.04 - wide * 0.5);
                    let cloth = curtain(wide, high + FRAME + 0.05, cloth(color), Some(0.36));
                    self.put(cloth.shift(Vec3::Z * z), (at, sill + 0.01), (at, rail), all);
                }
            }
            Hanging::Blind(color) => {
                let wide = w + 0.16;
                let drop = high * 0.36 + FRAME;
                let shape = Shape::new()
                    .rod(
                        v(-wide * 0.5, 0.0, 0.08),
                        v(wide * 0.5, 0.0, 0.08),
                        (0.035, 0.035),
                        6,
                        cloth(color.shade(0.9)),
                    )
                    .slab(
                        v(0.0, -drop * 0.5, 0.075),
                        v(wide - 0.06, drop, 0.012),
                        cloth(color),
                    )
                    .slab(
                        v(0.0, -drop, 0.075),
                        v(wide - 0.04, 0.035, 0.03),
                        paint(p::TRIM_CREAM),
                    )
                    .rod(
                        v(0.0, -drop, 0.08),
                        v(0.0, -drop - 0.12, 0.08),
                        (0.004, 0.004),
                        3,
                        paint(p::TRIM_CREAM),
                    )
                    .ball(v(0.0, -drop - 0.13, 0.08), 0.016, paint(p::TRIM_CREAM));
                self.put(shape, (a, rail), (a, rail), all);
            }
        }
    }
}

/// Splits a line into lengths: the middle and the size of each.
fn lengths(from: f32, to: f32) -> impl Iterator<Item = (f32, f32)> {
    let n = if to - from < 0.03 {
        0.0
    } else {
        ((to - from) / LENGTH).round().max(1.0)
    };
    let w = (to - from) / n;
    (0..n as u32).map(move |i| (from + (i as f32 + 0.5) * w, w))
}

/// A strip along X that follows an outline of (up, out) from the bottom to the top.
fn strip(shape: Shape, w: f32, outline: &[(f32, f32)], c: wars_art::mesh::Surface) -> Shape {
    let h = w * 0.5;
    outline.windows(2).fold(shape, |s, q| {
        let [(y0, z0), (y1, z1)] = [q[0], q[1]];
        s.panel(
            [v(-h, y0, z0), v(h, y0, z0), v(h, y1, z1), v(-h, y1, z1)],
            c,
        )
    })
}

fn skirting(w: f32, trim: Rgb) -> Shape {
    let outline = [(0.0, 0.022), (SKIRTING - 0.03, 0.022), (SKIRTING, 0.0)];
    strip(Shape::new(), w, &outline, paint(trim))
}

fn moulding(w: f32, trim: Rgb) -> Shape {
    let outline = [(-0.1, 0.015), (-0.025, 0.07), (0.0, 0.07)];
    strip(Shape::new(), w, &outline, paint(trim))
}

fn panels(w: f32, color: Rgb, trim: Rgb) -> Shape {
    let board = [(SKIRTING - 0.02, 0.018), (PANELS - 0.05, 0.018)];
    let foot = [(0.0, 0.03), (SKIRTING - 0.02, 0.03), (SKIRTING, 0.018)];
    let rail = [
        (PANELS - 0.06, 0.018),
        (PANELS - 0.015, 0.035),
        (PANELS, 0.0),
    ];
    let middle = (SKIRTING + PANELS - 0.06) * 0.5;
    let shape = strip(Shape::new(), w, &board, wood(color));
    let shape = strip(shape, w, &foot, paint(trim));
    let shape = strip(shape, w, &rail, paint(trim));
    if w < 0.2 {
        return shape;
    }
    shape.raised(
        v(0.0, middle, 0.018),
        w - 0.09,
        PANELS - SKIRTING - 0.15,
        0.016,
        wood(color.shade(1.08)),
    )
}

/// One upright length of a door frame, around the end of the wall. `inner` is the side of the
/// doorway along X.
fn jamb(h: f32, thick: f32, inner: f32, c: wars_art::mesh::Surface) -> Shape {
    let (front, back) = (0.03, -thick - 0.03);
    let (out, lap) = (-inner * FRAME * 0.5, inner * (FRAME * 0.5 + LAP));
    let (x0, x1) = (out.min(lap), out.max(lap));
    let h = h * 0.5;
    let side = |s: Shape, x: f32, way: f32| {
        let (near, far) = if way > 0.0 {
            (front, back)
        } else {
            (back, front)
        };
        s.panel(
            [v(x, -h, near), v(x, -h, far), v(x, h, far), v(x, h, near)],
            c,
        )
    };
    let shape = Shape::new()
        .panel(
            [
                v(x0, -h, front),
                v(x1, -h, front),
                v(x1, h, front),
                v(x0, h, front),
            ],
            c,
        )
        .panel(
            [
                v(x1, -h, back),
                v(x0, -h, back),
                v(x0, h, back),
                v(x1, h, back),
            ],
            c,
        );
    side(side(shape, x0, -1.0), x1, 1.0)
}

/// One length of the board over a doorway, a little thicker than the sides.
fn lintel(w: f32, thick: f32, c: wars_art::mesh::Surface) -> Shape {
    let deep = thick + 0.09;
    let high = FRAME + LAP;
    Shape::new().slab(v(0.0, -LAP * 0.5, -thick * 0.5), v(w, high, deep), c)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn all(finish: Finish) -> Vec<(Vec<Part>, Vec<Room>, Vec<Fitting>)> {
        let campaign = wars_levels::campaign().expect("the levels load");
        let planned = campaign.houses.iter().filter(|h| !h.rooms().is_empty());
        planned
            .map(|h| {
                let (parts, rooms) = (h.parts(&campaign.rules), h.rooms());
                let made = trimmings(&parts, &rooms, |_| finish);
                (parts, rooms, made)
            })
            .collect()
    }

    fn rich() -> Finish {
        Finish {
            panels: Some(p::WOOD_LIGHT),
            windows: Hanging::Curtains(p::DOOR_RED),
            ..Finish::default()
        }
    }

    #[test]
    fn every_length_is_held_by_a_wall_and_faces_out() {
        for (parts, _, made) in all(rich()) {
            assert!(made.len() > 200);
            for f in &made {
                let held = parts.iter().any(|p| {
                    p.kind == PartKind::Wall
                        && f.hold.cmpge(Vec3::from(p.min) - 0.001).all()
                        && f.hold.cmple(Vec3::from(p.max) + 0.001).all()
                });
                assert!(held, "nothing holds {}", f.hold);
                for t in f.mesh.indices.chunks(3) {
                    let corner = [t[0], t[1], t[2]].map(|i| f.mesh.vertices[i as usize]);
                    let [a, b, c] = corner.map(|v| v.position());
                    let normal: Vec3 = corner.iter().map(|v| v.normal_vec()).sum();
                    assert!((b - a).cross(c - a).dot(normal) >= -1e-6, "inverted at {a}");
                }
            }
        }
    }

    #[test]
    fn doorways_stay_free() {
        for (parts, _, made) in all(rich()) {
            let doors = parts.iter().filter(|p| p.opening != Some(Opening::Window));
            for (lo, hi) in doors.filter_map(Part::hole) {
                let (lo, hi) = (Vec3::from(lo) + 0.05, Vec3::from(hi) - 0.05);
                let blocks = |f: &&Fitting| {
                    let (a, b) = f.mesh.bounds().expect("not empty");
                    a.cmplt(hi).all() && b.cmpgt(lo).all()
                };
                let wrong = made.iter().find(blocks).map(|f| f.hold);
                assert_eq!(wrong, None, "in the way at {lo}");
            }
        }
    }

    #[test]
    fn a_room_costs_little() {
        for (_, rooms, made) in all(rich()) {
            let total: usize = made.iter().map(|f| f.mesh.triangle_count()).sum();
            assert!(
                total < 2_500 * rooms.len(),
                "{total} for {} rooms",
                rooms.len()
            );
        }
    }
}
