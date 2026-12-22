//! Frames, bars and knobs for doors and windows. Each bit belongs to the piece that it sits on, so
//! it breaks off together with that piece.

use glam::{Quat, Vec3};
use mole_art::mesh::{Material, Mesh, Surface};
use mole_art::palette;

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
struct Standing {
    lo: Vec3,
    hi: Vec3,
    /// Normal and distance of every face.
    planes: Vec<(Vec3, f32)>,
    wall: bool,
    filling: Option<Filling>,
}

impl Standing {
    fn new(piece: &Piece) -> Self {
        let turn = Quat::from_array(piece.rotation);
        let at = Vec3::from(piece.position);
        let (mut lo, mut hi) = (Vec3::MAX, Vec3::MIN);
        let mut planes: Vec<(Vec3, f32)> = Vec::new();
        for v in piece.vertices {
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
            filling: filling(piece),
        }
    }

    fn holds(&self, p: Vec3) -> bool {
        self.planes.iter().all(|(n, d)| n.dot(p) <= d + 0.01)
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

/// Calls `add` with a piece number and the trim that belongs to it.
pub fn trim(pieces: &[Piece], mut add: impl FnMut(usize, &Mesh)) {
    let all: Vec<Standing> = pieces.iter().map(Standing::new).collect();
    let mut open: Vec<usize> = (0..all.len())
        .filter(|&i| all[i].filling.is_some())
        .collect();
    while let Some(first) = open.pop() {
        let what = all[first].filling;
        let (mut lo, mut hi) = (all[first].lo, all[first].hi);
        let mut group = vec![first];
        while let Some(k) = open
            .iter()
            .position(|&i| all[i].filling == what && all[i].touches(lo, hi))
        {
            let i = open.swap_remove(k);
            (lo, hi) = (lo.min(all[i].lo), hi.max(all[i].hi));
            group.push(i);
        }
        let near: Vec<usize> = (0..all.len())
            .filter(|&i| all[i].wall && all[i].filling.is_none() && all[i].touches(lo, hi))
            .collect();
        let hole = Hole {
            all: &all,
            lo,
            hi,
            across: if hi.x - lo.x < hi.z - lo.z { 0 } else { 2 },
        };
        match what {
            Some(Filling::Door) => hole.door(&group, &near, &mut add),
            _ => hole.window(&group, &near, &mut add),
        }
    }
}

struct Hole<'a> {
    all: &'a [Standing],
    lo: Vec3,
    hi: Vec3,
    /// The axis through the wall: 0 for x, 2 for z.
    across: usize,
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
                add(
                    i,
                    &plain_box(
                        self.point(p.0 - du, p.1 - dy, -deep),
                        self.point(q.0 + du, q.1 + dy, deep),
                        Surface::paint(palette::TRIM_CREAM),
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
        let (x, y) = ((l + r) * 0.5, (d + u) * 0.5);
        self.bar(panes, [(x, d), (x, u)], 0.05, 0.02, add);
        self.bar(panes, [(l, y), (r, y)], 0.05, 0.02, add);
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
    let (lo, hi) = (a.min(b), a.max(b));
    let mut m = Mesh::new();
    for axis in 0..3 {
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

    fn corners(size: Vec3) -> (Vec<PieceVertex>, Vec<u32>) {
        let m = plain_box(size * -0.5, size * 0.5, Surface::paint(palette::METAL));
        let look = |v: &mole_art::mesh::Vertex| PieceVertex {
            position: v.position().to_array(),
            normal: v.normal_vec().to_array(),
            edge: false,
        };
        (m.vertices.iter().map(look).collect(), m.indices)
    }

    #[test]
    fn boxes_face_outward() {
        let (vertices, indices) = corners(Vec3::new(1.0, 2.0, 3.0));
        for t in indices.chunks(3) {
            let [a, b, c] = [0, 1, 2].map(|i| Vec3::from(vertices[t[i] as usize].position));
            assert!((b - a).cross(c - a).dot(a) > 0.0);
        }
    }

    #[test]
    fn a_window_gets_a_frame_on_the_wall_and_bars_on_the_pane() {
        let side = corners(Vec3::new(1.0, 3.0, 0.2));
        let beam = corners(Vec3::new(1.0, 1.0, 0.2));
        let glass = corners(Vec3::new(1.0, 1.0, 0.04));
        let piece = |of: &'static (Vec<PieceVertex>, Vec<u32>), x, y, material| Piece {
            vertices: &of.0,
            indices: &of.1,
            position: [x, y, 0.0],
            rotation: Quat::IDENTITY.to_array(),
            material,
            kind: PieceKind::Wall,
        };
        let [side, beam, glass] = [side, beam, glass].map(|m| &*Box::leak(Box::new(m)));
        let all = [
            piece(side, -1.0, 1.5, PieceMaterial::Brick),
            piece(side, 1.0, 1.5, PieceMaterial::Brick),
            piece(beam, 0.0, 0.5, PieceMaterial::Brick),
            piece(beam, 0.0, 2.5, PieceMaterial::Brick),
            piece(glass, 0.0, 1.5, PieceMaterial::Glass),
        ];
        let mut found = [0; 5];
        trim(&all, |i, m| found[i] += m.triangle_count());
        assert!(found.iter().all(|&n| n >= 12), "{found:?}");
        assert_eq!(found[4], 24, "two bars");
    }
}
