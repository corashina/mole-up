//! Parts fixed to the outside of a house, and furniture spread through its rooms. All of it is
//! made for the straight house of `mole_levels`; the renderer bends it together with the walls.

use glam::{Affine3A, Quat, Vec3};
use mole_art::home::{Body, Fitting, Room};
use mole_art::house::kit::slab;
use mole_art::mesh::{Material, Mesh, Surface};
use mole_art::palette::{self as p, Rgb};
use mole_levels::{Axis, Block, Chimney, Foundation, House, RoofShape, Side};

use crate::furniture::{Item, Spot};
use crate::shape::{Shape, cloth, glow, grit, paint, shiny, v, wood};

const FLOOR: f32 = 0.2;
/// Half a roof plate.
const PLATE: f32 = 0.075;

/// The surfaces of a part that has walls and a roof of its own.
#[derive(Clone, Copy, Debug)]
pub struct Style {
    pub wall: Surface,
    pub roof: Surface,
    pub trim: Rgb,
}

impl Style {
    /// The roof seen from below or at its edge.
    fn dark(&self) -> Surface {
        Surface::new(self.roof.color.shade(0.82), self.roof.material)
    }
}

/// One block of a house, measured from its middle: `along` the span and `across` the bays.
pub struct Wing<'a> {
    pub block: &'a Block,
    house: &'a House,
    /// Half its length along the span and across it.
    pub s: f32,
    pub c: f32,
    /// Where the ground floor starts, and where the roof does.
    pub base: f32,
    pub top: f32,
}

impl<'a> Wing<'a> {
    pub fn new(house: &'a House, id: &str) -> Self {
        let block = house
            .blocks
            .iter()
            .find(|b| b.id == id)
            .expect("the look names a block of its house");
        let [w, d] = block.size;
        let (s, c) = match block.span {
            Axis::Z => (d, w),
            Axis::X => (w, d),
        };
        let base = match block.foundation {
            Foundation::Stilts { height, .. } => height,
            _ => 0.0,
        };
        Self {
            block,
            house,
            s: s * 0.5,
            c: c * 0.5,
            base,
            top: base + block.storeys as f32 * block.storey_height,
        }
    }

    /// A point in house space.
    pub fn at(&self, along: f32, y: f32, across: f32) -> Vec3 {
        let [x, z] = self.block.at;
        match self.block.span {
            Axis::Z => v(x + across, y, z + along),
            Axis::X => v(x + along, y, z + across),
        }
    }

    /// The turn that makes +Z look along the span, forward or back.
    fn yaw(&self, forward: bool) -> f32 {
        let turn = match self.block.span {
            Axis::Z => 0.0,
            Axis::X => std::f32::consts::FRAC_PI_2,
        };
        if forward {
            turn
        } else {
            turn + std::f32::consts::PI
        }
    }

    /// Height of the middle of the roof plate.
    fn slope(&self, along: f32) -> f32 {
        self.top + self.block.roof.height * (1.0 - along.abs() / self.s)
    }

    /// Whether another wing already fills this place.
    fn covered(&self, q: Vec3) -> bool {
        self.house.blocks.iter().any(|b| {
            let other = Wing::new(self.house, &b.id);
            let away = |i: usize, q: f32| (q - b.at[i]).abs() - b.size[i] * 0.5;
            let top = other.top
                + if b.roof.shape == RoofShape::Gable {
                    0.0
                } else {
                    b.roof.height
                };
            b.id != self.block.id && away(0, q.x) < 0.02 && away(1, q.z) < 0.02 && q.y < top
        })
    }

    /// Four corners in house space, turned to face `out`.
    fn quad(&self, q: [(f32, f32, f32); 4], out: Vec3) -> [Vec3; 4] {
        let q = q.map(|(s, y, c)| self.at(s, y, c));
        if (q[1] - q[0]).cross(q[2] - q[0]).dot(out) < 0.0 {
            [q[3], q[2], q[1], q[0]]
        } else {
            q
        }
    }

    /// A gable roof that hangs over its walls, with a ridge and boards along the gables.
    pub fn eaves(&self, over: f32, roof: Surface, trim: Rgb) -> Vec<Fitting> {
        let mut all = Vec::new();
        if self.block.roof.shape == RoofShape::Flat {
            return all;
        }
        let rise = self.block.roof.height / self.s;
        let lift = PLATE * (1.0 + rise * rise).sqrt();
        let up = |s: f32, by: f32| self.slope(s) + by * lift;
        let edge = Surface::new(roof.color.shade(0.82), roof.material);
        let board = paint(trim);
        let steps = |length: f32| {
            let n = (length / 1.25).round().max(1.0);
            (0..n as i32).map(move |i| (length * i as f32 / n, length * (i + 1) as f32 / n))
        };
        for side in [1.0f32, -1.0] {
            let out = |s: f32| s * side;
            // The lower edge.
            for (a, b) in steps(2.0 * self.c) {
                let (a, b) = (a - self.c, b - self.c);
                let middle = (a + b) * 0.5;
                if self.covered(self.at(out(self.s + 0.2), self.top - 0.2, middle)) {
                    continue;
                }
                let (near, far) = (self.s - 0.12, self.s + over);
                let sheet = |by: f32| {
                    [(near, a), (far, a), (far, b), (near, b)]
                        .map(|(s, c)| (out(s), self.top + (self.s - s) * rise + by * lift, c))
                };
                let mut m = Mesh::new();
                let front = self.quad(sheet(1.35), Vec3::Y);
                let back = self.quad(sheet(-0.9), Vec3::Y);
                slab(&mut m, front, back, roof, edge, edge);
                all.push(fitting(
                    m,
                    self.at(out(self.s - 0.15), up(self.s - 0.15, 0.0), middle),
                ));
            }
            // The boards up the gable.
            let length = self.s + over;
            for end in [1.0f32, -1.0] {
                for (a, b) in steps(length) {
                    let (a, b) = (a * side, b * side);
                    let middle = (a + b) * 0.5;
                    let inside = middle.clamp(-self.s + 0.2, self.s - 0.2);
                    if self.covered(self.at(
                        inside,
                        self.slope(inside) - 0.3,
                        end * (self.c + 0.15),
                    )) {
                        continue;
                    }
                    let height = |s: f32| self.top + (self.s - s.abs()) * rise;
                    let (near, far) = (end * (self.c - 0.06), end * (self.c + over * 0.75));
                    let sheet = |by: f32| {
                        [(a, near), (b, near), (b, far), (a, far)]
                            .map(|(s, c)| (s, height(s) + by * lift, c))
                    };
                    let mut m = Mesh::new();
                    let front = self.quad(sheet(1.35), Vec3::Y);
                    let back = self.quad(sheet(-0.9), Vec3::Y);
                    slab(&mut m, front, back, roof, edge, edge);
                    let face = [(a, 1.1), (b, 1.1), (b, -2.6), (a, -2.6)]
                        .map(|(s, by)| (s, height(s) + by * lift, far + end * 0.03));
                    let rear = face.map(|(s, y, c)| (s, y, c - end * 0.09));
                    let ahead = self.at(0.0, 0.0, end) - self.at(0.0, 0.0, 0.0);
                    let front = self.quad(face, ahead);
                    let back = self.quad(rear, ahead);
                    slab(&mut m, front, back, board, board, board);
                    all.push(fitting(
                        m,
                        self.at(inside, up(inside, 0.0), end * (self.c - 0.2)),
                    ));
                }
            }
        }
        // The ridge.
        let reach = self.c + over * 0.75;
        for (i, (a, b)) in steps(2.0 * reach).enumerate() {
            let (a, b) = (a - reach, b - reach);
            let y = self.top + self.block.roof.height + lift;
            let mut m = Mesh::new();
            let wobble = 0.02 * (i % 3) as f32;
            for side in [1.0f32, -1.0] {
                let at = |s: f32, y: f32| (s * side, y + wobble);
                let ((s0, y0), (s1, y1)) = (at(0.0, y + 0.11), at(0.24, y - 0.24 * rise + 0.05));
                let q = self.quad(
                    [(s1, y1, a), (s1, y1, b), (s0, y0, b), (s0, y0, a)],
                    Vec3::Y,
                );
                m.panel(q, edge);
                let low = y1 - 0.1;
                let out = self.at(side, 0.0, 0.0) - self.at(0.0, 0.0, 0.0);
                m.panel(
                    self.quad([(s1, low, a), (s1, low, b), (s1, y1, b), (s1, y1, a)], out),
                    edge,
                );
            }
            let middle = ((a + b) * 0.5).clamp(0.1 - self.c, self.c - 0.1);
            all.push(fitting(m, self.at(0.02, y - lift, middle)));
        }
        all
    }

    /// A low wall or a kerb around a flat roof.
    pub fn parapet(&self, height: f32, over: f32, s: Surface) -> Vec<Fitting> {
        let mut all = Vec::new();
        let y = self.top + self.block.roof.height;
        let [w, d] = self.block.size;
        let [x, z] = self.block.at;
        let (hx, hz) = (w * 0.5 + over, d * 0.5 + over);
        let thick = 0.22;
        for (a, b) in [
            (v(-hx, 0.0, hz), v(hx, 0.0, hz)),
            (v(hx, 0.0, -hz), v(-hx, 0.0, -hz)),
            (v(hx, 0.0, hz), v(hx, 0.0, -hz)),
            (v(-hx, 0.0, -hz), v(-hx, 0.0, hz)),
        ] {
            let n = ((b - a).length() / 1.6).round().max(1.0);
            let dir = (b - a).normalize();
            let inward = v(dir.z, 0.0, -dir.x);
            for i in 0..n as i32 {
                let (q, r) = (a.lerp(b, i as f32 / n), a.lerp(b, (i + 1) as f32 / n));
                let middle = (q + r) * 0.5 + inward * thick * 0.5 + v(x, 0.0, z);
                if self.covered(middle - inward * (thick * 0.5 + over + 0.1) + Vec3::Y * (y - 0.1))
                {
                    continue;
                }
                let along = (r - q).abs();
                let size = v(
                    along.x.max(thick),
                    height + self.block.roof.height * 0.5,
                    along.z.max(thick),
                );
                let m = Shape::new()
                    .slab(middle + Vec3::Y * (y + height - size.y * 0.5), size, s)
                    .done();
                all.push(fitting(m, middle + inward * 0.3 + Vec3::Y * (y - 0.1)));
            }
        }
        all
    }

    /// Boards or stones up the four corners, one length for each storey.
    pub fn corners(&self, w: f32, s: Surface, stones: bool) -> Vec<Fitting> {
        let mut all = Vec::new();
        for storey in 0..self.block.storeys {
            let y0 = self.base + storey as f32 * self.block.storey_height + FLOOR;
            let y1 = y0 + self.block.storey_height - FLOOR;
            for (i, k) in [(1.0f32, 1.0f32), (1.0, -1.0), (-1.0, 1.0), (-1.0, -1.0)] {
                let corner = |y: f32| self.at(i * self.s, y, k * self.c);
                let probe = self.at(i * (self.s - 0.1), y0 + 1.0, k * (self.c + 0.1));
                let other = self.at(i * (self.s + 0.1), y0 + 1.0, k * (self.c - 0.1));
                if self.covered(probe) || self.covered(other) {
                    continue;
                }
                let inward =
                    (self.at(0.0, 0.0, 0.0) - self.at(i * self.s, 0.0, k * self.c)).signum();
                let mut shape = Shape::new();
                let n = if stones { 5 } else { 1 };
                for j in 0..n {
                    let h = (y1 - y0) / n as f32;
                    let big = if stones && j % 2 == 0 { 1.45 } else { 1.0 };
                    let size = v(
                        w * big,
                        h * if stones { 0.88 } else { 1.0 },
                        w * if stones { 2.45 - big } else { 1.0 },
                    );
                    // Two thin boards round the corner, so that nothing shows in the room.
                    let at = corner(y0 + h * (j as f32 + 0.5));
                    shape = shape
                        .slab(
                            at + inward * v(size.x * 0.5 - 0.05, 0.0, 0.0),
                            v(size.x, size.y, 0.1),
                            s,
                        )
                        .slab(
                            at + inward * v(0.0, 0.0, size.z * 0.5 - 0.05),
                            v(0.1, size.y, size.z),
                            s,
                        );
                }
                all.push(fitting(
                    shape.done(),
                    corner((y0 + y1) * 0.5) + inward * v(0.05, 0.0, 0.05),
                ));
            }
        }
        all
    }

    /// Crossed timbers in the gables.
    pub fn gable_timbers(&self, trim: Rgb) -> Vec<Fitting> {
        let mut all = Vec::new();
        let h = self.block.roof.height;
        for end in [1.0f32, -1.0] {
            let c = end * (self.c + 0.03);
            if self.covered(self.at(0.0, self.top + h * 0.4, c + end * 0.1)) {
                continue;
            }
            let at = |s: f32, y: f32| self.at(s * self.s, self.top + y * h, c);
            let mut shape = Shape::new();
            for (a, b) in [
                (at(-0.96, 0.02), at(0.96, 0.02)),
                (at(0.0, 0.0), at(0.0, 0.94)),
                (at(-0.5, 0.02), at(-0.02, 0.5)),
                (at(0.5, 0.02), at(0.02, 0.5)),
            ] {
                shape = shape.stick(a, b, 0.17, 1.0, wood(trim));
            }
            all.push(fitting(
                shape.done(),
                self.at(0.3, self.top + 0.3 * h, end * (self.c - 0.05)),
            ));
        }
        all
    }

    /// A small window with its own roof. `side` is 1 for the high end of the span, and `share`
    /// says how far up the slope it sits.
    pub fn dormer(&self, side: f32, across: f32, share: f32, style: &Style, lit: bool) -> Fitting {
        let Style { wall, roof, trim } = *style;
        let s0 = self.s * (1.0 - share);
        let y0 = self.slope(s0);
        let rise = self.block.roof.height / self.s;
        let (w, h) = (1.35, 1.05);
        let deep = |up: f32| (up / rise).min(s0 - 0.1);
        let pane = if lit {
            glow(p::WINDOW_GLOW)
        } else {
            shiny(p::WINDOW_GLASS)
        };
        // Built facing +Z with the foot of its front at the origin.
        let back = deep(h);
        let top = 0.62;
        let mut s = Shape::new()
            .slab(v(0.0, h * 0.5, -0.05), v(w, h, 0.1), wall)
            .slab(
                v(0.0, h * 0.52, 0.02),
                v(w * 0.66, h * 0.74, 0.08),
                paint(trim),
            )
            .face(v(0.0, h * 0.52, 0.075), w * 0.54, h * 0.6, pane)
            .face(v(0.0, h * 0.52, 0.095), 0.05, h * 0.6, paint(trim));
        for x in [-1.0f32, 1.0] {
            let x = x * w * 0.5;
            let q = [
                v(x, -0.04, 0.0),
                v(x, h, 0.0),
                v(x, h, -back),
                v(x, h, -back),
            ];
            s = s.sheet(q, wall);
        }
        let front = [
            v(-w * 0.5, h, 0.0),
            v(w * 0.5, h, 0.0),
            v(0.0, h + top, 0.0),
            v(0.0, h + top, 0.0),
        ];
        s = s.panel(front, wall);
        let (far, near) = (deep(h + top) + 0.05, 0.28);
        for x in [-1.0f32, 1.0] {
            let low = v(x * (w * 0.5 + 0.2), h - 0.17, 0.0);
            let high = v(0.0, h + top + 0.07, 0.0);
            let q = [
                low + Vec3::Z * near,
                high + Vec3::Z * near,
                high - Vec3::Z * far,
                low - Vec3::Z * deep(h - 0.17),
            ];
            let q = if (q[1] - q[0]).cross(q[2] - q[0]).y < 0.0 {
                [q[3], q[2], q[1], q[0]]
            } else {
                q
            };
            slab(
                &mut s.0,
                q,
                q.map(|p| p - Vec3::Y * 0.1),
                roof,
                roof,
                style.dark(),
            );
        }
        let at = self.at(side * s0, y0, across);
        fitting(
            turned(&s.0, at, self.yaw(side > 0.0)),
            at - Vec3::Y * 0.02 - (self.at(side, 0.0, 0.0) - self.at(0.0, 0.0, 0.0)) * 0.3,
        )
    }

    /// Height of the ground floor above the lawn.
    pub fn floor(&self) -> f32 {
        self.base + FLOOR
    }

    /// Middle of a bay, across.
    pub fn bay(&self, i: u32) -> f32 {
        self.c * (2.0 * (i as f32 + 0.5) / self.block.bays as f32 - 1.0)
    }

    /// Doors at the ends of the span: 1 or -1, then across.
    pub fn doors(&self) -> Vec<(f32, f32)> {
        let end = |side: Side| match (self.block.span, side) {
            (Axis::Z, Side::South) | (Axis::X, Side::East) => 1.0,
            _ => -1.0,
        };
        let plain = self.block.doors.iter();
        let plain = plain.map(|d| (end(d.side), self.bay(d.bay)));
        let ends = |side: Side| match self.block.span {
            Axis::Z => matches!(side, Side::North | Side::South),
            Axis::X => matches!(side, Side::West | Side::East),
        };
        let planned = self.block.garden_doors();
        let planned = planned.filter(|d| ends(d.side));
        plain.chain(planned.map(|d| (end(d.side), d.at))).collect()
    }

    /// A little roof on brackets over a door.
    pub fn porch(&self, (side, across): (f32, f32), w: f32, style: &Style) -> Fitting {
        let Style { roof, trim, .. } = *style;
        let y = self.base + FLOOR + 2.2;
        let mut s = Shape::new();
        for x in [-w * 0.42, w * 0.42] {
            s = s
                .stick(v(x, 0.0, 0.0), v(x, 0.0, 0.85), 0.09, 1.0, wood(trim))
                .stick(v(x, -0.62, 0.02), v(x, -0.02, 0.7), 0.09, 1.0, wood(trim));
        }
        let q = [
            v(-w * 0.5, -0.03, 1.02),
            v(w * 0.5, -0.03, 1.02),
            v(w * 0.5, 0.42, 0.0),
            v(-w * 0.5, 0.42, 0.0),
        ];
        slab(
            &mut s.0,
            q,
            q.map(|p| p - Vec3::Y * 0.1),
            roof,
            roof,
            style.dark(),
        );
        let at = self.at(side * self.s, y, across);
        // The wall above the door holds it, not the door.
        let hold = self.at(side * (self.s - 0.05), y + 0.12, across);
        fitting(turned(&s.0, at, self.yaw(side > 0.0)), hold)
    }

    /// A lit lamp on the wall beside a door.
    pub fn lantern(&self, (side, across): (f32, f32), beside: f32) -> Fitting {
        let iron = shiny(p::METAL_DARK);
        let lamp = Shape::new()
            .stick(v(0.0, 0.2, 0.0), v(0.0, 0.26, 0.22), 0.05, 1.0, iron)
            .turned(
                v(0.0, -0.12, 0.2),
                &[(0.05, 0.0), (0.11, 0.26), (0.0, 0.27)],
                6,
                glow(p::WINDOW_GLOW),
            )
            .turned(
                v(0.0, 0.14, 0.2),
                &[(0.17, 0.0), (0.04, 0.13), (0.0, 0.13)],
                6,
                iron,
            );
        let at = self.at(side * self.s, self.base + FLOOR + 1.6, across + beside);
        let hold = at - (self.at(side, 0.0, 0.0) - self.at(0.0, 0.0, 0.0)) * 0.04;
        fitting(turned(&lamp.0, at, self.yaw(side > 0.0)), hold)
    }

    /// A round tower that hangs on a corner from the first floor up. Each storey is one part.
    pub fn turret(
        &self,
        along: f32,
        across: f32,
        r: f32,
        style: &Style,
        lit: bool,
    ) -> Vec<Fitting> {
        let Style { wall, roof, trim } = *style;
        let (i, k) = (along.signum(), across.signum());
        let at = |y: f32| self.at(along, y, across);
        let hold = |y: f32| self.at(along - i * 0.1, y, across - k * 0.1);
        let sides = 10;
        let mut all = Vec::new();
        let first = self.base + self.block.storey_height;
        let stone = paint(trim);
        let foot = Shape::new().turned(
            at(first),
            &[
                (0.0, -1.5),
                (0.22, -1.35),
                (r * 0.55, -0.7),
                (r * 1.06, -0.05),
                (r * 1.06, 0.1),
                (r, 0.12),
            ],
            sides,
            wall,
        );
        all.push(fitting(foot.done(), hold(first - 0.5)));
        for storey in 1..self.block.storeys {
            let y = self.base + storey as f32 * self.block.storey_height;
            let h = self.block.storey_height;
            let mut s = Shape::new()
                .turned(at(y), &[(r, 0.1), (r, h - 0.12)], sides, wall)
                .turned(
                    at(y),
                    &[(r, h - 0.14), (r * 1.09, h - 0.02), (r, h + 0.12)],
                    sides,
                    stone,
                );
            let look = self.at(i, 0.0, k) - self.at(0.0, 0.0, 0.0);
            let middle = look.x.atan2(look.z);
            for turn in [-0.95, 0.0, 0.95] {
                let pane = if lit && (storey + (turn > 0.0) as u32).is_multiple_of(2) {
                    glow(p::WINDOW_GLOW)
                } else {
                    shiny(p::WINDOW_GLASS)
                };
                let window = Shape::new()
                    .slab(v(0.0, h * 0.5, r * 0.97), v(0.62, 1.5, 0.12), stone)
                    .face(v(0.0, h * 0.5, r * 0.97 + 0.08), 0.44, 1.32, pane)
                    .face(v(0.0, h * 0.5, r * 0.97 + 0.095), 0.44, 0.05, stone);
                s = s.with(&window.0, at(y), middle + turn);
            }
            all.push(fitting(s.done(), hold(y + h * 0.5)));
        }
        let dark = style.dark();
        let y = self.top;
        let cap = Shape::new()
            .turned(
                at(y),
                &[
                    (r * 1.3, 0.02),
                    (r * 0.85, r * 0.9),
                    (r * 0.4, r * 2.3),
                    (0.05, r * 3.4),
                ],
                sides,
                roof,
            )
            .turned(at(y), &[(r * 0.9, 0.0), (r * 1.3, 0.02)], sides, dark)
            .ball(at(y + r * 3.45), 0.16, shiny(p::MONEY))
            .stick(
                at(y + r * 3.4),
                at(y + r * 3.4 + 0.9),
                0.05,
                1.0,
                shiny(p::METAL_DARK),
            )
            .sheet(
                [(0.35, 0.0), (0.62, 0.62), (0.88, 0.62), (0.88, 0.0)]
                    .map(|(y1, x)| at(y + r * 3.4 + y1) + Vec3::X * x),
                cloth(p::DOOR_RED),
            );
        all.push(fitting(cap.done(), hold(y - 0.3)));
        all
    }

    /// Wallpaper for every room, from the ground floor up and along the span.
    pub fn papers(&self, papers: &[(Rgb, Material)]) -> Vec<Room> {
        let mut all = Vec::new();
        for (i, r) in self.rooms().into_iter().enumerate() {
            let a = self.at(r.from, r.floor - FLOOR, -self.c);
            let b = self.at(r.to, r.floor - FLOOR + self.block.storey_height, self.c);
            all.push(Room {
                min: a.min(b),
                max: a.max(b),
                paper: papers[i % papers.len()],
            });
        }
        all
    }

    /// The rooms: each floor, from the low end of the span to the high end.
    pub fn rooms(&self) -> Vec<Space> {
        let mut lines = vec![-self.s];
        lines.extend(self.block.inner_walls.iter().map(|w| w - self.s));
        lines.push(self.s);
        let cellar = match self.block.foundation {
            Foundation::Cellar { height, .. } => Some((-height + FLOOR, height)),
            _ => None,
        };
        let floors = (0..self.block.storeys).map(|i| {
            (
                self.base + i as f32 * self.block.storey_height + FLOOR,
                self.block.storey_height,
            )
        });
        let mut all = Vec::new();
        for (floor, high) in floors.chain(cellar) {
            for w in lines.windows(2) {
                all.push(Space {
                    from: w[0],
                    to: w[1],
                    floor,
                    high: high - FLOOR,
                });
            }
        }
        all
    }

    /// Spreads furniture through a room: along both walls, down the middle and on the ceiling.
    pub fn furnish(&self, room: &Space, items: Vec<Item>) -> Vec<Fitting> {
        let mut all = Vec::new();
        let edge = self.c - 0.3;
        let mut walls: [Vec<Item>; 2] = [Vec::new(), Vec::new()];
        let mut used = [0.0f32; 2];
        let (mut middle, mut ceiling, mut rugs) = (Vec::new(), Vec::new(), Vec::new());
        for item in items {
            let flat = item.mesh.bounds().is_some_and(|(_, hi)| hi.y < 0.12);
            match item.spot {
                Spot::Wall => {
                    let i = usize::from(used[0] > used[1]);
                    // Too much for this room.
                    if used[i] + item.width + 0.1 <= 2.0 * edge {
                        used[i] += item.width + 0.1;
                        walls[i].push(item);
                    }
                }
                Spot::Middle if flat => rugs.push(item),
                Spot::Middle => middle.push(item),
                Spot::Ceiling => ceiling.push(item),
            }
        }
        for (i, row) in walls.into_iter().enumerate() {
            let gap = (2.0 * edge - used[i]) / (row.len() + 1) as f32;
            let mut c = -edge;
            for item in row {
                c += gap + item.width * 0.5;
                let (line, inward) = if i == 0 {
                    (room.from, 1.0)
                } else {
                    (room.to, -1.0)
                };
                let along = line + inward * (0.2 + item.depth * 0.5);
                let foot = self.at(along, room.floor, c);
                let hangs = item.mesh.bounds().is_some_and(|(lo, _)| lo.y > 1.0);
                let yaw = self.yaw(i == 0);
                all.push(if hangs {
                    let hold = self.at(line + inward * 0.05, room.floor + 1.5, c);
                    inside(turned(&item.mesh, foot, yaw), hold)
                } else {
                    standing(&item.mesh, foot, yaw)
                });
                c += item.width * 0.5 + 0.1;
            }
        }
        let along = (room.from + room.to) * 0.5;
        for (row, up) in [(rugs, 0.0), (middle, 0.0), (ceiling, room.high)] {
            let n = row.len() as f32;
            for (i, item) in row.into_iter().enumerate() {
                let c = edge * (2.0 * (i as f32 + 0.5) / n - 1.0);
                let foot = self.at(along, room.floor + up, c);
                let yaw = self.yaw(true);
                all.push(if up > 0.0 {
                    inside(turned(&item.mesh, foot, yaw), foot + Vec3::Y * 0.1)
                } else {
                    standing(&item.mesh, foot, yaw)
                });
            }
        }
        all
    }
}

/// One storey between two inner walls.
#[derive(Clone, Copy, Debug)]
pub struct Space {
    pub from: f32,
    pub to: f32,
    pub floor: f32,
    pub high: f32,
}

/// A rim and pots on top of a chimney.
pub fn chimney_top(chimney: &Chimney, rim: Surface, pots: u32) -> Fitting {
    let [x, z] = chimney.at;
    let [w, d] = chimney.size;
    let y = chimney.height;
    let mut s = Shape::new()
        .slab(v(x, y - 0.42, z), v(w + 0.16, 0.14, d + 0.16), rim)
        .slab(v(x, y + 0.02, z), v(w + 0.26, 0.2, d + 0.26), rim);
    for i in 0..pots {
        let at = (i as f32 + 0.5) / pots as f32 - 0.5;
        let place = if w > d {
            v(at * w, 0.0, 0.0)
        } else {
            v(0.0, 0.0, at * d)
        };
        s = s.turned(
            v(x, y + 0.1, z) + place,
            &[
                (0.17, 0.0),
                (0.13, 0.4),
                (0.18, 0.46),
                (0.16, 0.52),
                (0.0, 0.4),
            ],
            8,
            grit(p::PIPE_COPPER),
        );
    }
    fitting(s.done(), v(x, y - 0.1, z))
}

pub fn turned(m: &Mesh, at: Vec3, yaw: f32) -> Mesh {
    let mut out = m.clone();
    out.transform_from(
        0,
        Affine3A::from_rotation_translation(Quat::from_rotation_y(yaw), at),
    );
    out
}

pub fn fitting(mesh: Mesh, hold: Vec3) -> Fitting {
    Fitting {
        mesh,
        hold,
        inside: false,
        body: None,
    }
}

pub fn inside(mesh: Mesh, hold: Vec3) -> Fitting {
    Fitting {
        mesh,
        hold,
        inside: true,
        body: None,
    }
}

/// An object that stands on the floor at `foot`. It falls by itself, unless it is small.
pub fn standing(mesh: &Mesh, foot: Vec3, yaw: f32) -> Fitting {
    Fitting {
        body: body(mesh, foot, yaw),
        ..inside(turned(mesh, foot, yaw), foot - Vec3::Y * 0.1)
    }
}

/// The box around a large object. Rugs and small things have none, and stay on the floor.
fn body(mesh: &Mesh, foot: Vec3, yaw: f32) -> Option<Body> {
    /// Smallest object with a box of its own: its height, and the space that it takes.
    const LEAST: (f32, f32) = (0.3, 0.1);
    /// The box is a little smaller, so that it does not press on walls beside it.
    const SNUG: f32 = 0.94;
    /// Furniture is mostly air. Kilograms for each cubic metre of its box.
    const DENSITY: f32 = 110.0;
    let (lo, hi) = mesh.bounds()?;
    let size = hi - lo;
    let space = size.x * size.y * size.z;
    if size.y < LEAST.0 || space < LEAST.1 {
        return None;
    }
    let half = size * 0.5 * Vec3::new(SNUG, 1.0, SNUG);
    Some(Body {
        middle: foot + Quat::from_rotation_y(yaw) * ((lo + hi) * 0.5),
        half: half - Vec3::Y * 0.01,
        yaw,
        mass: (space * DENSITY).clamp(10.0, 150.0),
    })
}
