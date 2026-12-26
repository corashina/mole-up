//! Small shapes on the outside of a house that only fast PCs draw: stones over windows, sashes,
//! slats, hinges, a door knob, bricks that stand out. They lie on the plain walls, frames and doors,
//! and each belongs to the piece below it, so it breaks off together with that piece.
//!
//! From afar each corner lies back in what it stands on, see [`Grow`].

use std::ops::Range;

use glam::Vec3;
use wars_art::detail;
use wars_art::foliage;
use wars_art::home::{Coat, Home};
use wars_art::mesh::{Grow, Material, Mesh, Rng, Surface};
use wars_art::palette::{self, Rgb};

use crate::dress::{Piece, PieceKind};
use crate::trim::{Crowd, FRAME, Filling, Hole, Opening, Openings, Standing, open_box};

/// Share of the bricks of a wall that stand out or lie loose.
const LOOSE: f32 = 0.07;

/// The wall around one hole, measured along it, up, and out from its outer face.
struct Front<'a> {
    hole: &'a Hole<'a>,
    crowd: &'a Crowd<'a>,
    face: f32,
    side: f32,
}

impl Front<'_> {
    fn at(&self, along: f32, y: f32, out: f32) -> Vec3 {
        self.hole.point(along, y, self.face + self.side * out)
    }

    fn out(&self) -> Vec3 {
        self.at(0.0, 0.0, 1.0) - self.at(0.0, 0.0, 0.0)
    }

    /// A box that stands on something whose face is `out[0]` away from the wall.
    fn boxed(&self, [x0, x1]: [f32; 2], [y0, y1]: [f32; 2], out: [f32; 2], s: Surface) -> Mesh {
        let back = self.at(x0, y0, out[0] - 0.01);
        let mut m = open_box(back, self.at(x1, y1, out[1]), s, None);
        // Nobody sees its back.
        let away = self.out();
        let of = |i: u32| m.vertices[i as usize].normal_vec().dot(away);
        m.indices = m
            .indices
            .chunks_exact(3)
            .filter(|t| of(t[0]) > -0.5)
            .flatten()
            .copied()
            .collect();
        self.settle(&mut m, out[0]);
        m
    }

    /// Lets all corners lie back to `base` from afar.
    fn settle(&self, m: &mut Mesh, base: f32) {
        let (zero, away) = (self.at(0.0, 0.0, base).dot(self.out()), self.out());
        for v in &mut m.vertices {
            let depth = v.position().dot(away) - zero;
            if depth > 0.0 {
                v.grow(Grow::towards(away), depth + 0.012);
            }
        }
    }

    /// The piece of wall behind a point.
    fn wall(&self, along: f32, y: f32) -> Option<usize> {
        let i = self.crowd.at(self.at(along, y, -0.05))?;
        self.crowd.piece(i).wall.then_some(i)
    }

    /// The same for one of the pieces that fill the hole.
    fn filling(&self, pieces: &[usize], along: f32, y: f32) -> Option<usize> {
        let i = self.crowd.at(self.hole.point(along, y, 0.0))?;
        pieces.contains(&i).then_some(i)
    }

    /// How far the outer face of the filling is from that of the wall. It is negative.
    fn recess(&self, piece: usize) -> f32 {
        let s = self.crowd.piece(piece);
        (s.hi - s.lo)[self.hole.across] * 0.5 - self.side * self.face
    }
}

/// Splits a length into equal parts that are not longer than `step`.
fn parts([a, b]: [f32; 2], step: f32) -> impl Iterator<Item = [f32; 2]> {
    let n = ((b - a) / step).ceil().max(1.0);
    (0..n as u32).map(move |i| [i, i + 1].map(|i| a + (b - a) * i as f32 / n))
}

/// A house and where all its parts are.
pub struct Walls<'a> {
    pub pieces: &'a [Piece],
    pub openings: &'a Openings,
    pub all: &'a [Standing],
    pub crowd: &'a Crowd<'a>,
    pub home: &'a Home,
}

/// Makes everything fine of a house in parts.
pub struct Maker {
    rng: Rng,
    /// The next part: first what the house brings along, then its holes, then its bricks.
    next: usize,
}

impl Default for Maker {
    fn default() -> Self {
        Self {
            rng: Rng::new(907),
            next: 0,
        }
    }
}

impl Maker {
    /// Does the next part: calls `add` with the number of a piece and what lies on it. `close` says
    /// that the player walks around this house. Only then it gets what nobody sees from the other
    /// garden. Returns whether there is more to do.
    pub fn step(
        &mut self,
        walls: &Walls,
        coat: impl Fn(Vec3) -> Coat,
        close: bool,
        mut add: impl FnMut(usize, &Mesh),
    ) -> bool {
        /// In one part.
        const FITTINGS: usize = 400;
        const HOLES: usize = 6;
        let (fine, holes) = (walls.home.fine.len(), walls.openings.len());
        let start = self.next;
        if start < fine {
            self.next = (start + FITTINGS).min(fine);
            brought(walls, start..self.next, &mut add);
        } else if start < fine + holes {
            self.next = (start + HOLES).min(fine + holes);
            let part = start - fine..self.next - fine;
            around(walls, part, coat, close, &mut self.rng, &mut add);
        } else {
            if close {
                for coat in &walls.home.coats {
                    loose_bricks(walls, coat, &mut self.rng, &mut add);
                }
            }
            return false;
        }
        true
    }
}

/// Puts some of [`Home::fine`] on the pieces that hold them.
fn brought(walls: &Walls, part: Range<usize>, add: &mut impl FnMut(usize, &Mesh)) {
    let Walls {
        all, crowd, home, ..
    } = *walls;
    for f in &home.fine[part] {
        let piece = crowd
            .at(f.hold)
            .or_else(|| crate::trim::nearest(all, f.hold));
        if let Some(i) = piece {
            add(i, &f.mesh);
        }
    }
}

/// What lies around some of the doors and windows.
fn around(
    walls: &Walls,
    part: Range<usize>,
    coat: impl Fn(Vec3) -> Coat,
    close: bool,
    rng: &mut Rng,
    add: &mut impl FnMut(usize, &Mesh),
) {
    let Walls {
        openings,
        all,
        crowd,
        ..
    } = *walls;
    for (o, hole) in openings.holes(all, coat).skip(part.start).take(part.len()) {
        if close {
            inside(o, &hole, crowd, add);
        }
        let Some((face, side)) = hole.face() else {
            continue;
        };
        let front = Front {
            hole: &hole,
            crowd,
            face,
            side,
        };
        // Doors between two rooms have no outer side, and nobody sees the back from the other garden.
        if face.abs() > 0.4 || !close && front.out().z < -0.5 {
            continue;
        }
        front.lintel(o.what == Filling::Pane, rng, add);
        match o.what {
            Filling::Pane => front.window(&o.pieces, close, rng, add),
            Filling::Door => front.door(&o.pieces, close, add),
        }
        if close {
            front.moulding(o.what == Filling::Pane, add);
        }
    }
}

/// The same frames, sashes and knobs on the sides of a hole that look into a room.
fn inside(o: &Opening, hole: &Hole, crowd: &Crowd, add: &mut impl FnMut(usize, &Mesh)) {
    let outer = hole.face().filter(|(face, _)| face.abs() <= 0.4);
    let ((l, r), top) = (hole.sides(), hole.hi.y + FRAME * 0.5);
    let Some(wall) = crowd.at(hole.point(l.midpoint(r), top, 0.0)) else {
        return;
    };
    let wall = crowd.piece(wall);
    let middle = hole.point(0.0, 0.0, 0.0)[hole.across];
    for (face, side) in [
        (wall.lo[hole.across] - middle, -1.0f32),
        (wall.hi[hole.across] - middle, 1.0),
    ] {
        if outer.is_some_and(|(_, out)| out == side) {
            continue;
        }
        let front = Front {
            hole,
            crowd,
            face,
            side,
        };
        front.moulding(o.what == Filling::Pane, add);
        match o.what {
            Filling::Pane => front.sash(&o.pieces, add),
            Filling::Door => front.leaf(&o.pieces, add),
        }
    }
}

impl Front<'_> {
    /// Bricks on end over the hole of a brick wall, or a board that keeps the rain off.
    fn lintel(&self, window: bool, rng: &mut Rng, add: &mut impl FnMut(usize, &Mesh)) {
        let ((l, r), top) = (self.hole.sides(), self.hole.hi.y + FRAME);
        let (color, material) = self.hole.coat.wall;
        if material == Material::Bricks {
            let ends = [l - FRAME - 0.09, r + FRAME + 0.09];
            for [a, b] in parts(ends, 0.105) {
                let tone = color.shade(rng.range(0.9, 1.25));
                let s = Surface::new(tone, Material::Plaster);
                let high = [top + 0.012, top + 0.225];
                let bit = self.boxed(
                    [a + 0.006, b - 0.006],
                    high,
                    [0.0, rng.range(0.022, 0.034)],
                    s,
                );
                if let Some(i) = self.wall(a.midpoint(b), top + 0.1) {
                    add(i, &bit);
                }
            }
            return;
        }
        // Doors have a roof of their own.
        if !window || !self.hole.coat.hoods {
            return;
        }
        let s = Surface::paint(self.hole.coat.trim);
        for x in parts([l - FRAME - 0.05, r + FRAME + 0.05], 0.7) {
            let mut bit = self.boxed(x, [top, top + 0.05], [0.0, 0.13], s);
            // The rain runs off to the front.
            let zero = self.at(0.0, 0.0, 0.0).dot(self.out());
            for v in &mut bit.vertices {
                let out = v.position().dot(self.out()) - zero;
                v.pos[1] += (0.13 - out.max(0.0)) * 0.35;
            }
            if let Some(i) = self.wall(x[0].midpoint(x[1]), top + 0.05) {
                add(i, &bit);
            }
        }
    }

    /// A narrow raised edge around the frame, which also covers the gap to the shutters.
    fn moulding(&self, sill: bool, add: &mut impl FnMut(usize, &Mesh)) {
        let ((l, r), d, u) = (self.hole.sides(), self.hole.lo.y, self.hole.hi.y);
        let s = Surface::paint(self.hole.coat.trim);
        let inner = s.color(s.color.shade(0.92));
        for (x, sign) in [(l, -1.0f32), (r, 1.0)] {
            for y in parts([d, u + FRAME], 0.6) {
                let edge = |a: f32, b: f32| [x + sign * a, x + sign * b];
                let mut bit = self.boxed(edge(FRAME - 0.022, FRAME + 0.012), y, [0.0, 0.066], s);
                bit.append(&self.boxed(edge(0.0, 0.016), y, [0.03, 0.054], inner));
                if let Some(i) = self.wall(x + sign * FRAME * 0.5, y[0].midpoint(y[1])) {
                    add(i, &bit);
                }
            }
        }
        for x in parts([l - FRAME, r + FRAME], 0.6) {
            let mut bit = self.boxed(x, [u + FRAME - 0.022, u + FRAME + 0.012], [0.0, 0.078], s);
            if sill {
                // The front of the sill, with a drip edge below it.
                bit.append(&self.boxed(x, [d - 0.036, d + 0.006], [0.0, 0.158], s));
                bit.append(&self.boxed(x, [d - 0.118, d - 0.088], [0.0, 0.10], inner));
            }
            if let Some(i) = self.wall(x[0].midpoint(x[1]), u + FRAME * 0.5) {
                add(i, &bit);
            }
        }
    }

    /// The wood that holds the glass.
    fn sash(&self, panes: &[usize], add: &mut impl FnMut(usize, &Mesh)) {
        let ((l, r), d, u) = (self.hole.sides(), self.hole.lo.y, self.hole.hi.y);
        let s = Surface::paint(self.hole.coat.trim.shade(0.95));
        let wide = 0.055;
        let bars = parts([d, u], 0.6)
            .flat_map(|y| [([l, l + wide], y), ([r - wide, r], y)])
            .chain(
                parts([l + wide, r - wide], 0.6)
                    .flat_map(|x| [(x, [d, d + wide]), (x, [u - wide, u])]),
            );
        for (x, y) in bars {
            if let Some(i) = self.filling(panes, x[0].midpoint(x[1]), y[0].midpoint(y[1])) {
                let base = self.recess(i);
                add(i, &self.boxed(x, y, [base, base + 0.042], s));
            }
        }
    }

    fn window(
        &self,
        panes: &[usize],
        close: bool,
        rng: &mut Rng,
        add: &mut impl FnMut(usize, &Mesh),
    ) {
        let ((l, r), d, u) = (self.hole.sides(), self.hole.lo.y, self.hole.hi.y);
        self.sash(panes, add);
        if r - l > 1.9 {
            return;
        }
        if let Some(color) = self.hole.coat.shutters {
            let w = (r - l) * 0.42;
            for (x0, x1, hinge) in [
                (l - FRAME - w, l - FRAME, 1.0f32),
                (r + FRAME, r + FRAME + w, -1.0),
            ] {
                let Some(i) = self.wall(x0.midpoint(x1), d.midpoint(u)) else {
                    continue;
                };
                let mut m = Mesh::new();
                for middle in [d + (u - d) * 0.28, d + (u - d) * 0.72] {
                    let half = (u - d) * 0.17;
                    self.slats(
                        &mut m,
                        [x0 + 0.07, x1 - 0.07],
                        [middle - half, middle + half],
                        color,
                        close,
                    );
                }
                if close {
                    let iron = Surface::new(palette::METAL_DARK, Material::Paint);
                    let edge = if hinge > 0.0 { x1 } else { x0 };
                    for y in [d + 0.02, u - 0.02] {
                        let strap = [edge + hinge * 0.03, edge - hinge * w * 0.55];
                        m.append(&self.boxed(strap, [y - 0.017, y + 0.017], [0.06, 0.071], iron));
                        m.append(&self.boxed(
                            [edge - 0.016, edge + 0.016],
                            [y - 0.045, y + 0.045],
                            [0.05, 0.088],
                            iron,
                        ));
                    }
                }
                add(i, &m);
            }
        }
        if self.hole.coat.flowers && close {
            let Some(i) = self.wall(l.midpoint(r), d - 0.25) else {
                return;
            };
            let paint = Surface::paint(self.hole.coat.door.shade(1.12));
            let mut m = self.boxed(
                [l - 0.085, r + 0.085],
                [d - 0.135, d - 0.09],
                [0.0, 0.305],
                paint,
            );
            for x in [l + 0.12, r - 0.12] {
                let iron = Surface::new(palette::METAL_DARK, Material::Paint);
                m.append(&self.boxed(
                    [x - 0.018, x + 0.018],
                    [d - 0.365, d - 0.335],
                    [0.0, 0.30],
                    iron,
                ));
                m.append(&self.boxed(
                    [x - 0.018, x + 0.018],
                    [d - 0.36, d - 0.12],
                    [0.27, 0.30],
                    iron,
                ));
            }
            // Green that hangs over the edge.
            let green = palette::HEDGE.mix(palette::GRASS, 0.4);
            let first = m.vertices.len();
            for _ in 0..((r - l) * 62.0) as u32 {
                let hang = rng.unit();
                let y = d + 0.03 - 0.22 * hang * hang * rng.unit();
                let at = self.at(rng.range(l - 0.05, r + 0.05), y, 0.10 + 0.19 * hang.sqrt());
                let up = (self.out() * (0.3 + hang) + Vec3::Y * (1.0 - 0.6 * hang)).normalize();
                foliage::leaf(
                    &mut m,
                    at,
                    up,
                    green.shade(rng.range(0.75, 1.3)),
                    rng.range(0.07, 0.13),
                    rng,
                );
            }
            for v in &mut m.vertices[first..] {
                v.grow(Grow::Down, 0.12);
            }
            add(i, &m);
        }
    }

    /// Sloping slats in one field of a shutter.
    fn slats(&self, m: &mut Mesh, x: [f32; 2], [low, high]: [f32; 2], color: Rgb, close: bool) {
        const BASE: f32 = 0.075;
        let count = ((high - low) / if close { 0.052 } else { 0.10 })
            .round()
            .max(2.0);
        let (light, dark) = (
            Surface::paint(color.shade(0.94)),
            Surface::paint(color.shade(0.5)),
        );
        let first = m.vertices.len();
        for k in 0..count as u32 {
            let y = low + (high - low) * k as f32 / count;
            let top = y + (high - low) / count * 0.94;
            let quads = [
                (
                    [
                        (0, y, BASE + 0.026),
                        (1, y, BASE + 0.026),
                        (1, top, BASE),
                        (0, top, BASE),
                    ],
                    light,
                ),
                (
                    [
                        (0, y, BASE),
                        (1, y, BASE),
                        (1, y, BASE + 0.026),
                        (0, y, BASE + 0.026),
                    ],
                    dark,
                ),
            ];
            for (q, s) in quads {
                let q = q.map(|(i, y, out)| self.at(x[i], y, out));
                let wants = self.out() + Vec3::Y * if s.color == dark.color { -4.0 } else { 0.5 };
                let turned = (q[1] - q[0]).cross(q[2] - q[0]).dot(wants) < 0.0;
                m.panel(if turned { [q[3], q[2], q[1], q[0]] } else { q }, s);
            }
        }
        let mut own = Mesh::new();
        own.vertices = m.vertices.split_off(first);
        self.settle(&mut own, BASE);
        m.vertices.append(&mut own.vertices);
    }

    fn door(&self, leaves: &[usize], close: bool, add: &mut impl FnMut(usize, &Mesh)) {
        let ((l, r), d) = (self.hole.sides(), self.hole.lo.y);
        let stone = Surface::new(palette::PATH_STONE, Material::Plaster);
        // Two steps of stone.
        let mut steps = self.boxed([l - 0.22, r + 0.22], [-0.05, d - 0.10], [0.0, 0.34], stone);
        steps.append(&self.boxed(
            [l - 0.12, r + 0.12],
            [d - 0.11, d - 0.005],
            [0.0, 0.17],
            stone,
        ));
        if let Some(i) = self.crowd.at(self.at(l.midpoint(r), d - 0.1, -0.1)) {
            add(i, &steps);
        }
        if close {
            self.leaf(leaves, add);
        }
    }

    /// Hinges, a knob and a slot for letters on the door itself.
    fn leaf(&self, leaves: &[usize], add: &mut impl FnMut(usize, &Mesh)) {
        let ((l, r), d, u) = (self.hole.sides(), self.hole.lo.y, self.hole.hi.y);
        let iron = Surface::new(palette::METAL_DARK, Material::Paint);
        let brass = Surface::new(palette::METAL.mix(palette::MONEY, 0.45), Material::Shiny);
        let mut on_leaf = |x: f32, y: f32, make: &dyn Fn(f32) -> Mesh| {
            if let Some(i) = self.filling(leaves, x, y) {
                add(i, &make(self.recess(i)));
            }
        };
        for k in [0.12, 0.62] {
            let y = d + (u - d) * k;
            on_leaf(l + 0.2, y, &|base| {
                let base = base + 0.015;
                let mut m = self.boxed(
                    [l + 0.01, l + 0.42],
                    [y - 0.026, y + 0.026],
                    [base, base + 0.012],
                    iron,
                );
                m.append(&self.boxed(
                    [l + 0.42, l + 0.54],
                    [y - 0.014, y + 0.014],
                    [base, base + 0.012],
                    iron,
                ));
                m.append(&self.boxed(
                    [l - 0.005, l + 0.03],
                    [y - 0.06, y + 0.06],
                    [base, base + 0.03],
                    iron,
                ));
                for x in [0.09, 0.22, 0.36] {
                    self.knob(&mut m, [l + x, y], base + 0.012, 0.014, iron);
                }
                m
            });
        }
        // The plain knob is a small box. This one hides it.
        on_leaf(r - 0.12, d + 0.95, &|base| {
            let mut m = self.boxed(
                [r - 0.155, r - 0.085],
                [d + 0.80, d + 1.06],
                [base, base + 0.012],
                brass,
            );
            self.ball(&mut m, [r - 0.12, d + 0.95], base + 0.075, 0.056, brass);
            let hole = Surface::new(palette::METAL_DARK.shade(0.4), Material::Paint);
            m.append(&self.boxed(
                [r - 0.128, r - 0.112],
                [d + 0.825, d + 0.865],
                [base + 0.008, base + 0.0135],
                hole,
            ));
            m
        });
        on_leaf(l.midpoint(r), d + (u - d) * 0.45, &|base| {
            let y = d + (u - d) * 0.45;
            let mut m = self.boxed(
                [l.midpoint(r) - 0.15, l.midpoint(r) + 0.15],
                [y - 0.035, y + 0.035],
                [base, base + 0.010],
                brass,
            );
            let flap = brass.color(brass.color.shade(0.75));
            m.append(&self.boxed(
                [l.midpoint(r) - 0.12, l.midpoint(r) + 0.12],
                [y - 0.018, y + 0.018],
                [base + 0.006, base + 0.018],
                flap,
            ));
            m
        });
    }

    /// The round head of a nail or a bolt.
    fn knob(&self, m: &mut Mesh, [x, y]: [f32; 2], base: f32, r: f32, s: Surface) {
        const SIDES: u32 = 6;
        let first = m.vertices.len();
        let hub = m.vertex(self.at(x, y, base + r * 0.6), self.out(), s);
        let rim: Vec<u32> = (0..SIDES)
            .map(|i| {
                let (sin, cos) = (std::f32::consts::TAU * i as f32 / SIDES as f32).sin_cos();
                let p = self.at(x + cos * r, y + sin * r, base);
                let n = p - self.at(x, y, base - r * 0.6);
                m.vertex(p, n, s)
            })
            .collect();
        for i in 0..SIDES as usize {
            let (a, b) = (rim[i], rim[(i + 1) % SIDES as usize]);
            let [p, q, o] = [a, b, hub].map(|i| m.vertices[i as usize].position());
            if (p - o).cross(q - o).dot(self.out()) > 0.0 {
                m.tri(hub, a, b);
            } else {
                m.tri(hub, b, a);
            }
        }
        let mut own = Mesh::new();
        own.vertices = m.vertices.split_off(first);
        self.settle(&mut own, base);
        m.vertices.append(&mut own.vertices);
    }

    fn ball(&self, m: &mut Mesh, [x, y]: [f32; 2], out: f32, r: f32, s: Surface) {
        let mut own = Mesh::new();
        let flat = Vec3::ONE - self.out().abs() * 0.1;
        own.ball(self.at(x, y, out), flat * r, glam::Quat::IDENTITY, 5, s);
        self.settle(&mut own, out - r - 0.01);
        m.append(&own);
    }
}

/// Bricks that stand out of the wall by a finger's width. They lie exactly on bricks of the pattern,
/// which stays level while the house bends.
fn loose_bricks(walls: &Walls, coat: &Coat, rng: &mut Rng, add: &mut impl FnMut(usize, &Mesh)) {
    let Walls {
        pieces,
        openings,
        crowd,
        home,
        ..
    } = *walls;
    let (color, material) = coat.wall;
    if material != Material::Bricks || !coat.min[0].is_finite() {
        return;
    }
    let [columns, rows] = detail::rows(material).unwrap_or([1, 1]);
    let [wide, high] = detail::metres(material);
    let (wide, high) = (wide / columns as f32, high / rows as f32);
    let top = pieces
        .iter()
        .filter(|p| p.kind == PieceKind::Wall)
        .map(|p| p.position[1])
        .fold(0.0, f32::max)
        + 1.0;
    let bent = |p: Vec3| home.crook.map_or(p, |c| c.apply(p));
    for (axis, side) in [(0, -1.0f32), (0, 1.0), (1, -1.0), (1, 1.0)] {
        let face = if side < 0.0 {
            coat.min[axis]
        } else {
            coat.max[axis]
        };
        let (across, along) = (axis * 2, 2 - axis * 2);
        let (from, to) = (coat.min[1 - axis], coat.max[1 - axis]);
        let place = |u: f32, y: f32, out: f32| {
            let mut p = Vec3::ZERO;
            (p[across], p[along], p.y) = (face + side * out, u, y);
            p
        };
        let settle = |u: f32, y: f32| {
            let (mut a, mut b) = (u, y);
            for _ in 0..3 {
                let p = bent(place(a, b, 0.0));
                (a, b) = (a + u - p[along], b + y - p.y);
            }
            [a, b]
        };
        for row in 3..(top / high) as u32 {
            let shift = detail::shift(row % rows);
            for column in (from / wide) as i32 - 1..=(to / wide) as i32 + 1 {
                if rng.unit() > LOOSE {
                    continue;
                }
                let (u, y) = ((column as f32 - shift) * wide, row as f32 * high);
                let edge = 0.007;
                let corners = [(0.0, 0.0), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0)].map(|(i, j)| {
                    let gap = |k: f32| edge * (1.0 - 2.0 * k);
                    settle(u + i * wide + gap(i), y + j * high + gap(j))
                });
                let [p, q] = [corners[0], corners[2]];
                let owner = crowd.at(place(p[0].midpoint(q[0]), p[1].midpoint(q[1]), -0.05));
                let Some(i) = owner else { continue };
                let whole = corners
                    .iter()
                    .all(|c| crowd.at(place(c[0], c[1], -0.05)) == owner);
                if !whole || pieces[i].kind != PieceKind::Wall || openings.of(i).is_some() {
                    continue;
                }
                let out = rng.range(0.010, 0.026);
                let s = Surface::new(color, material);
                let mut m = Mesh::new();
                let front = corners.map(|c| place(c[0], c[1], out));
                let back = corners.map(|c| place(c[0], c[1], -0.01));
                let n = place(0.0, 0.0, 1.0) - place(0.0, 0.0, 0.0);
                let mut facing = |q: [Vec3; 4], to: Vec3, s| {
                    let turned = (q[1] - q[0]).cross(q[2] - q[0]).dot(to) < 0.0;
                    m.panel(if turned { [q[3], q[2], q[1], q[0]] } else { q }, s);
                };
                facing(front, n, s);
                let middle = (front[0] + front[2]) * 0.5;
                let raw = Surface::new(color.shade(0.85), Material::Plaster);
                for k in 0..4 {
                    let j = (k + 1) % 4;
                    let q = [front[k], front[j], back[j], back[k]];
                    facing(q, (front[k] + front[j]) * 0.5 - middle, raw);
                }
                for v in &mut m.vertices {
                    v.grow(Grow::towards(n), out + 0.012);
                }
                add(i, &m);
            }
        }
    }
}
