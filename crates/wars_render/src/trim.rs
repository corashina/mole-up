//! Frames, bars and knobs for doors and windows. Each bit belongs to the piece that it sits on, so
//! it breaks off together with that piece.

use glam::{Quat, UVec3, Vec3};
use wars_art::home::Coat;
use wars_art::house::kit::blossom;
use wars_art::mesh::{Material, Mesh, Surface};
use wars_art::palette;

use crate::dress::{Piece, PieceKind, PieceMaterial};

/// Doors and panes are thinner than any wall.
const THIN: f32 = 0.08;
/// Trim is split into steps this long, to find the piece below each one.
const STEP: f32 = 0.15;
const FRAME: f32 = 0.1;

/// What fills a hole in a wall.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Filling {
    Door,
    Pane,
}

/// A piece as it stands in the house.
pub struct Standing {
    lo: Vec3,
    hi: Vec3,
    /// Normal and distance of every face.
    planes: Vec<(Vec3, f32)>,
    wall: bool,
}

impl Standing {
    pub fn all(pieces: &[Piece]) -> Vec<Self> {
        pieces.iter().map(Self::new).collect()
    }

    fn new(piece: &Piece) -> Self {
        let turn = Quat::from_array(piece.rotation);
        let at = Vec3::from(piece.position);
        let (mut lo, mut hi) = (Vec3::MAX, Vec3::MIN);
        let mut planes: Vec<(Vec3, f32)> = Vec::new();
        for v in &piece.vertices {
            let (p, n) = (
                at + turn * Vec3::from(v.position),
                turn * Vec3::from(v.normal),
            );
            (lo, hi) = (lo.min(p), hi.max(p));
            if planes.last().is_none_or(|(last, _)| last.dot(n) < 0.9999) {
                planes.push((n, n.dot(p)));
            }
        }
        Self {
            lo,
            hi,
            planes,
            wall: piece.kind == PieceKind::Wall,
        }
    }

    fn holds(&self, p: Vec3) -> bool {
        self.planes.iter().all(|(n, d)| n.dot(p) <= d + 0.01)
    }

    /// Whether a point is in this piece, for many points.
    fn fills(&self, p: Vec3) -> bool {
        p.cmpge(self.lo).all() && p.cmple(self.hi).all() && self.holds(p)
    }

    fn touches(&self, lo: Vec3, hi: Vec3) -> bool {
        self.lo.cmple(hi + 0.03).all() && self.hi.cmpge(lo - 0.03).all()
    }
}

/// Tells doors and panes from walls by how thin they are.
pub fn filling(piece: &Piece) -> Option<Filling> {
    let along = |axis: usize| {
        let values = piece.vertices.iter().map(|v| v.position[axis]);
        values.clone().fold(f32::MIN, f32::max) - values.fold(f32::MAX, f32::min)
    };
    let thin = (0..3).map(along).fold(f32::MAX, f32::min);
    match (piece.kind, piece.material) {
        (PieceKind::Wall, PieceMaterial::Glass) => Some(Filling::Pane),
        (PieceKind::Wall, PieceMaterial::Wood) if thin < THIN => Some(Filling::Door),
        _ => None,
    }
}

/// The piece that a point is in or closest to.
pub fn nearest(all: &[Standing], p: Vec3) -> Option<usize> {
    let mut best = (f32::INFINITY, None);
    'pieces: for (i, s) in all.iter().enumerate() {
        let mut gap = f32::MIN;
        for (n, d) in &s.planes {
            gap = gap.max(n.dot(p) - d);
            // One face is enough to tell that another piece is closer.
            if gap >= best.0 {
                continue 'pieces;
            }
        }
        best = (gap, Some(i));
    }
    best.1
}

/// Finds the pieces around a point without a look at each one.
pub struct Crowd<'a> {
    all: &'a [Standing],
    lo: Vec3,
    /// Number of cells along each axis.
    size: UVec3,
    /// The pieces that reach into each cell.
    cells: Vec<Vec<u32>>,
}

impl<'a> Crowd<'a> {
    /// Side of a cell in metres, about as large as a piece.
    const CELL: f32 = 0.8;

    pub fn new(all: &'a [Standing]) -> Self {
        let corners = all.iter().map(|s| (s.lo, s.hi));
        let (lo, hi) = corners
            .reduce(|a, b| (a.0.min(b.0), a.1.max(b.1)))
            .unwrap_or_default();
        let cell = |p: Vec3| ((p - lo) / Self::CELL).as_uvec3();
        let size = cell(hi) + 1;
        let mut cells = vec![Vec::new(); (size.x * size.y * size.z) as usize];
        for (i, s) in (0..).zip(all) {
            let (from, to) = (cell(s.lo), cell(s.hi));
            for y in from.y..=to.y {
                for z in from.z..=to.z {
                    for x in from.x..=to.x {
                        cells[((y * size.z + z) * size.x + x) as usize].push(i);
                    }
                }
            }
        }
        Self {
            all,
            lo,
            size,
            cells,
        }
    }

    /// Whether a point is in any piece.
    pub fn fills(&self, p: Vec3) -> bool {
        let at = (p - self.lo) / Self::CELL;
        if at.min_element() < 0.0 || !at.as_uvec3().cmplt(self.size).all() {
            return false;
        }
        let (at, size) = (at.as_uvec3(), self.size);
        self.cells[((at.y * size.z + at.z) * size.x + at.x) as usize]
            .iter()
            .any(|&i| self.all[i as usize].fills(p))
    }
}

/// One door or window: the pieces that fill it and the hole they fill.
pub struct Opening {
    pub what: Filling,
    pub number: usize,
    pub lo: Vec3,
    pub hi: Vec3,
    pieces: Vec<usize>,
}

pub struct Openings {
    all: Vec<Opening>,
    /// For each piece, the opening that it fills.
    owner: Vec<Option<usize>>,
}

impl Openings {
    pub fn find(pieces: &[Piece]) -> Self {
        let mut open: Vec<(usize, Standing, Filling)> = pieces
            .iter()
            .enumerate()
            .filter_map(|(i, p)| Some((i, Standing::new(p), filling(p)?)))
            .collect();
        let mut all = Vec::new();
        let mut owner = vec![None; pieces.len()];
        while let Some((first, piece, what)) = open.pop() {
            let (mut lo, mut hi) = (piece.lo, piece.hi);
            let mut group = vec![first];
            while let Some(k) = open
                .iter()
                .position(|(_, s, w)| *w == what && s.touches(lo, hi) && in_line(s, lo, hi))
            {
                let (i, s, _) = open.swap_remove(k);
                (lo, hi) = (lo.min(s.lo), hi.max(s.hi));
                group.push(i);
            }
            for &i in &group {
                owner[i] = Some(all.len());
            }
            all.push(Opening {
                what,
                number: all.len(),
                lo,
                hi,
                pieces: group,
            });
        }
        Self { all, owner }
    }

    pub fn of(&self, piece: usize) -> Option<&Opening> {
        self.owner[piece].map(|i| &self.all[i])
    }

    /// Calls `add` with a piece number and the trim that belongs to it.
    pub fn trim(
        &self,
        all: &[Standing],
        coat: impl Fn(Vec3) -> Coat,
        mut add: impl FnMut(usize, &Mesh),
    ) {
        for o in &self.all {
            let near: Vec<usize> = (0..all.len())
                .filter(|&i| all[i].wall && self.owner[i].is_none() && all[i].touches(o.lo, o.hi))
                .collect();
            let hole = Hole {
                all,
                lo: o.lo,
                hi: o.hi,
                across: if o.hi.x - o.lo.x < o.hi.z - o.lo.z {
                    0
                } else {
                    2
                },
                coat: coat((o.lo + o.hi) * 0.5),
            };
            match o.what {
                Filling::Door => hole.door(&o.pieces, &near, &mut add),
                Filling::Pane => {
                    hole.window(&o.pieces, &near, &mut add);
                    hole.outside(&mut add);
                }
            }
        }
    }
}

/// Whether a pane lies in the same wall as the others. Two glass walls that meet at a corner are
/// two windows.
fn in_line(s: &Standing, lo: Vec3, hi: Vec3) -> bool {
    let (lo, hi) = (lo.min(s.lo), hi.max(s.hi));
    (hi.x - lo.x).min(hi.z - lo.z) < 0.3
}

struct Hole<'a> {
    all: &'a [Standing],
    lo: Vec3,
    hi: Vec3,
    /// The axis through the wall: 0 for x, 2 for z.
    across: usize,
    coat: Coat,
}

impl Hole<'_> {
    /// A point on the wall: along it, up, and through it from the middle.
    fn point(&self, along: f32, y: f32, through: f32) -> Vec3 {
        let middle = (self.lo[self.across] + self.hi[self.across]) * 0.5 + through;
        if self.across == 0 {
            Vec3::new(middle, y, along)
        } else {
            Vec3::new(along, y, middle)
        }
    }

    fn sides(&self) -> (f32, f32) {
        let along = 2 - self.across;
        (self.lo[along], self.hi[along])
    }

    /// Lays a bar from `a` to `b` (along, up), cut wherever the piece below changes. `lip` is how
    /// far it stands out on both sides.
    fn bar(
        &self,
        on: &[usize],
        [a, b]: [(f32, f32); 2],
        width: f32,
        lip: f32,
        add: &mut impl FnMut(usize, &Mesh),
    ) {
        let upright = a.0 == b.0;
        let at = |t: f32| (a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t);
        let length = (b.0 - a.0).hypot(b.1 - a.1);
        let steps = (length / STEP).ceil().max(1.0) as usize;
        let below = |k: usize| {
            let (u, y) = at((k as f32 + 0.5) / steps as f32);
            let p = self.point(u, y, 0.0);
            on.iter().copied().find(|&i| self.all[i].holds(p))
        };
        let mut from = 0;
        while from < steps {
            let owner = below(from);
            let mut to = from + 1;
            while to < steps && below(to) == owner {
                to += 1;
            }
            if let Some(i) = owner {
                let (p, q) = (at(from as f32 / steps as f32), at(to as f32 / steps as f32));
                let deep = (self.all[i].hi - self.all[i].lo)[self.across] * 0.5 + lip;
                let w = width * 0.5;
                let (du, dy) = if upright { (w, 0.0) } else { (0.0, w) };
                // The ends of glazing bars are inside the frame.
                let along = if upright { 1 } else { 2 - self.across };
                add(
                    i,
                    &open_box(
                        self.point(p.0 - du, p.1 - dy, -deep),
                        self.point(q.0 + du, q.1 + dy, deep),
                        Surface::paint(self.coat.trim),
                        (width < FRAME).then_some(along),
                    ),
                );
            }
            from = to;
        }
    }

    fn window(&self, panes: &[usize], walls: &[usize], add: &mut impl FnMut(usize, &Mesh)) {
        let ((l, r), (d, u)) = (self.sides(), (self.lo.y, self.hi.y));
        let (h, w) = (FRAME * 0.5, FRAME);
        self.bar(walls, [(l - h, d), (l - h, u)], w, 0.04, add);
        self.bar(walls, [(r + h, d), (r + h, u)], w, 0.04, add);
        self.bar(walls, [(l - w, u + h), (r + w, u + h)], w, 0.05, add);
        // The sill stands out more.
        self.bar(walls, [(l - w, d - h), (r + w, d - h)], w, 0.12, add);
        // One bar each way in a small window, more in a glass wall.
        let across = ((r - l) / 1.3).ceil().max(2.0);
        for k in 1..across as u32 {
            let x = l + (r - l) * k as f32 / across;
            self.bar(panes, [(x, d), (x, u)], 0.05, 0.02, add);
        }
        let y = d + (u - d) * if across > 2.0 { 0.62 } else { 0.5 };
        self.bar(panes, [(l, y), (r, y)], 0.05, 0.02, add);
    }

    /// Shutters and a flower box, on the outer side only.
    fn outside(&self, add: &mut impl FnMut(usize, &Mesh)) {
        let ((l, r), (d, u)) = (self.sides(), (self.lo.y, self.hi.y));
        if r - l > 1.9 {
            return;
        }
        let axis = self.across / 2;
        let middle = (self.lo[self.across] + self.hi[self.across]) * 0.5;
        let [near, far] = [self.coat.min[axis], self.coat.max[axis]];
        if !near.is_finite() || !far.is_finite() {
            return;
        }
        let (face, side) = if middle - near < far - middle {
            (near - middle, -1.0)
        } else {
            (far - middle, 1.0)
        };
        let mut put = |x: f32, y: f32, mesh: &Mesh| {
            let p = self.point(x, y, face - side * 0.05);
            // Only where there is wall behind it.
            if let Some(i) = (0..self.all.len()).find(|&i| self.all[i].wall && self.all[i].holds(p))
            {
                add(i, mesh);
            }
        };
        let boxed = |[x0, x1]: [f32; 2], [y0, y1]: [f32; 2], out: [f32; 2], look| {
            plain_box(
                self.point(x0, y0, face + side * out[0]),
                self.point(x1, y1, face + side * out[1]),
                look,
            )
        };
        if let Some(color) = self.coat.shutters {
            let w = (r - l) * 0.42;
            for (x0, x1) in [(l - FRAME - w, l - FRAME), (r + FRAME, r + FRAME + w)] {
                let paint = Surface::paint(color);
                let mut m = boxed([x0, x1], [d - 0.08, u + 0.08], [0.0, 0.06], paint);
                let dark = Surface::paint(color.shade(0.78));
                for y in [d + (u - d) * 0.28, d + (u - d) * 0.72] {
                    let half = (u - d) * 0.17;
                    m.append(&boxed(
                        [x0 + 0.07, x1 - 0.07],
                        [y - half, y + half],
                        [0.05, 0.075],
                        dark,
                    ));
                }
                put((x0 + x1) * 0.5, (d + u) * 0.5, &m);
            }
        }
        if self.coat.flowers {
            let wood = Surface::paint(self.coat.door);
            let mut m = boxed(
                [l - 0.06, r + 0.06],
                [d - 0.34, d - 0.1],
                [0.02, 0.28],
                wood,
            );
            let leaf = Surface::new(palette::HEDGE.mix(palette::GRASS, 0.4), Material::Soft);
            m.append(&boxed([l, r], [d - 0.12, d + 0.02], [0.04, 0.25], leaf));
            let petals = [palette::BLOSSOM, palette::CLOUD, palette::WALL_BUTTER];
            let count = ((r - l) / 0.27).round().max(2.0) as usize;
            for k in 0..count {
                let x = l + (r - l) * (k as f32 + 0.5) / count as f32;
                let at = self.point(x, d + 0.07 + 0.05 * (k % 2) as f32, face + side * 0.17);
                let out = self.point(0.0, 0.0, side) - self.point(0.0, 0.0, 0.0);
                let look = Surface::new(petals[k % 3], Material::Soft);
                let heart = Surface::paint(palette::MONEY);
                blossom(&mut m, at, Vec3::Y + out, 0.12, look, heart);
            }
            put((l + r) * 0.5, d - 0.25, &m);
        }
    }

    fn door(&self, leaves: &[usize], walls: &[usize], add: &mut impl FnMut(usize, &Mesh)) {
        let ((l, r), (d, u)) = (self.sides(), (self.lo.y, self.hi.y));
        let (h, w) = (FRAME * 0.5, FRAME);
        self.bar(walls, [(l - h, d), (l - h, u)], w, 0.04, add);
        self.bar(walls, [(r + h, d), (r + h, u)], w, 0.04, add);
        self.bar(walls, [(l - w, u + h), (r + w, u + h)], w, 0.05, add);
        for k in [0.12, 0.62] {
            let y = d + (u - d) * k;
            self.bar(leaves, [(l + 0.04, y), (r - 0.04, y)], 0.12, 0.015, add);
        }
        let knob = self.point(r - 0.12, d + 0.95, 0.0);
        if let Some(&i) = leaves.iter().find(|&&i| self.all[i].holds(knob)) {
            let brass = Surface::new(palette::METAL, Material::Shiny);
            let a = self.point(r - 0.16, d + 0.91, -0.1);
            let b = self.point(r - 0.08, d + 0.99, 0.1);
            add(i, &plain_box(a, b, brass));
        }
    }
}

/// A box of twelve triangles between two opposite corners.
fn plain_box(a: Vec3, b: Vec3, look: Surface) -> Mesh {
    open_box(a, b, look, None)
}

/// The same, without the two ends along one axis.
fn open_box(a: Vec3, b: Vec3, look: Surface, open: Option<usize>) -> Mesh {
    let (lo, hi) = (a.min(b), a.max(b));
    let mut m = Mesh::new();
    for axis in (0..3).filter(|&axis| Some(axis) != open) {
        let (u, v) = ((axis + 1) % 3, (axis + 2) % 3);
        for (side, sign) in [(lo, -1.0), (hi, 1.0)] {
            let mut n = Vec3::ZERO;
            n[axis] = sign;
            let ids = [(lo, lo), (hi, lo), (hi, hi), (lo, hi)].map(|(s, t)| {
                let mut p = side;
                (p[u], p[v]) = (s[u], t[v]);
                m.vertex(p, n, look)
            });
            if sign > 0.0 {
                m.quad(ids[0], ids[1], ids[2], ids[3]);
            } else {
                m.quad(ids[3], ids[2], ids[1], ids[0]);
            }
        }
    }
    m
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dress::PieceVertex;

    fn corners(size: Vec3) -> Vec<PieceVertex> {
        let m = plain_box(size * -0.5, size * 0.5, Surface::paint(palette::METAL));
        let look = |&i: &u32| PieceVertex {
            position: m.vertices[i as usize].position().to_array(),
            normal: m.vertices[i as usize].normal_vec().to_array(),
            edge: false,
        };
        m.indices.iter().map(look).collect()
    }

    #[test]
    fn boxes_face_outward() {
        for t in corners(Vec3::new(1.0, 2.0, 3.0)).chunks(3) {
            let [a, b, c] = [0, 1, 2].map(|i| Vec3::from(t[i].position));
            assert!((b - a).cross(c - a).dot(a) > 0.0);
        }
    }

    #[test]
    fn a_window_gets_a_frame_on_the_wall_and_bars_on_the_pane() {
        let side = corners(Vec3::new(1.0, 3.0, 0.2));
        let beam = corners(Vec3::new(1.0, 1.0, 0.2));
        let glass = corners(Vec3::new(1.0, 1.0, 0.04));
        let piece = |of: &[PieceVertex], x, y, material| Piece {
            vertices: of.to_vec(),
            position: [x, y, 0.0],
            rotation: Quat::IDENTITY.to_array(),
            material,
            kind: PieceKind::Wall,
        };
        let all = [
            piece(&side, -1.0, 1.5, PieceMaterial::Brick),
            piece(&side, 1.0, 1.5, PieceMaterial::Brick),
            piece(&beam, 0.0, 0.5, PieceMaterial::Brick),
            piece(&beam, 0.0, 2.5, PieceMaterial::Brick),
            piece(&glass, 0.0, 1.5, PieceMaterial::Glass),
        ];
        let mut found = [0; 5];
        let openings = Openings::find(&all);
        let standing = Standing::all(&all);
        openings.trim(
            &standing,
            |_| Coat::default(),
            |i, m| found[i] += m.triangle_count(),
        );
        assert!(found.iter().all(|&n| n >= 12), "{found:?}");
        assert_eq!(found[4], 16, "two bars");
    }
}
