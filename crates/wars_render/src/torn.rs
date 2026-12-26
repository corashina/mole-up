//! What stands out where a house broke: loose ends of bricks and splinters of wood. Only fast PCs
//! draw it.
//!
//! All of it is made while the house is built. As long as the piece beside an edge stands, that
//! piece hides what sticks out of the edge, so [`Torn::shown`] leaves it out.

use std::ops::Range;

use glam::{Quat, Vec3};
use wars_art::detail;
use wars_art::home::{Coat, Home};
use wars_art::mesh::{Grain, Material, Mesh, Rng, Surface};
use wars_art::palette::{self, Rgb};

use crate::dress::{self, Piece, PieceKind, PieceMaterial};
use crate::renderer::Place;
use crate::trim::{Crowd, Openings, Standing};

/// Two pieces are apart when one moved this much farther than the other, in metres.
const APART: f32 = 0.05;
/// Shapes stay so far below the faces of the piece that hides them.
const BELOW: f32 = 0.012;

/// All of it for one house.
#[derive(Default)]
pub struct Torn {
    /// Its indices are all shapes, also hidden ones.
    pub mesh: Mesh,
    edges: Vec<Edge>,
    /// Whether each edge shows now.
    open: Vec<bool>,
    work: Option<Box<Work>>,
    /// So many triangles at once.
    most: usize,
}

/// What is still to do.
struct Work {
    pieces: Vec<Piece>,
    standing: Vec<Standing>,
    openings: Openings,
    rng: Rng,
    /// The next piece.
    next: usize,
}

/// What sticks out of `piece` into the piece `beside` it.
struct Edge {
    piece: usize,
    beside: usize,
    indices: Range<usize>,
}

/// One narrow side of a piece in the whole house.
struct Side {
    /// Out of the piece, along the side, and out of the large face.
    out: Vec3,
    along: Vec3,
    face: Vec3,
    /// The middle of the side.
    at: Vec3,
    long: f32,
    deep: f32,
}

impl Torn {
    /// For a house of these pieces, with up to `most` triangles. [`Self::step`] does the work.
    pub fn new(pieces: Vec<Piece>, most: usize) -> Self {
        let work = Work {
            standing: Standing::all(&pieces),
            openings: Openings::find(&pieces),
            pieces,
            rng: Rng::new(1213),
            next: 0,
        };
        Self {
            work: Some(Box::new(work)),
            most,
            ..Self::default()
        }
    }

    /// Goes through the next `count` pieces. Returns whether it was at work.
    pub fn step(&mut self, home: &Home, count: usize) -> bool {
        let Some(mut work) = self.work.take() else {
            return false;
        };
        let end = (work.next + count).min(work.pieces.len());
        self.tear(&mut work, end, home);
        if end < work.pieces.len() {
            work.next = end;
            self.work = Some(work);
        }
        true
    }

    /// Whether [`Self::mesh`] is complete.
    pub fn done(&self) -> bool {
        self.work.is_none()
    }

    fn tear(&mut self, work: &mut Work, end: usize, home: &Home) {
        let Work {
            pieces,
            standing,
            openings,
            rng,
            next,
        } = work;
        let crowd = Crowd::new(standing);
        let start = self.mesh.vertices.len();
        let mut found = Vec::new();
        for (number, piece) in pieces.iter().enumerate().take(end).skip(*next) {
            if openings.of(number).is_some() {
                continue;
            }
            let coat = dress::coat(&home.coats, piece.position.into());
            for side in sides(piece) {
                let first = self.mesh.vertices.len();
                let beside = |p: Vec3| {
                    let i = crowd.at(p).filter(|&i| i != number)?;
                    openings.of(i).is_none().then_some(i)
                };
                let m = &mut self.mesh;
                match piece.material {
                    PieceMaterial::Brick => bricks(m, &side, home, coat, beside, rng, &mut found),
                    PieceMaterial::Wood | PieceMaterial::RoofTile => {
                        if piece.kind == PieceKind::Wall {
                            boards(m, &side, home, coat, beside, rng, &mut found);
                        }
                        splinters(m, &side, piece.kind, coat, beside, rng, &mut found);
                    }
                    _ => {}
                }
                dress::set_number(&mut self.mesh, first, number);
            }
            // All that sticks into one neighbour belongs together.
            found.sort_by_key(|(beside, _)| *beside);
            for group in found.chunk_by(|a, b| a.0 == b.0) {
                let from = self.mesh.indices.len();
                for (_, shape) in group {
                    self.mesh.indices.extend(shape);
                }
                self.edges.push(Edge {
                    piece: number,
                    beside: group[0].0,
                    indices: from..self.mesh.indices.len(),
                });
            }
            found.clear();
        }
        // Only the new ones bend.
        let mut new = Mesh::new();
        new.vertices = self.mesh.vertices.split_off(start);
        for v in &mut new.vertices {
            v.color[3] = 215;
        }
        if let Some(crook) = &home.crook {
            crook.bend(&mut new);
        }
        self.mesh.vertices.append(&mut new.vertices);
        self.open.resize(self.edges.len(), false);
    }

    /// The indices to draw while the pieces are at these places, if they are others than the last
    /// time. `rest` are the places in the whole house.
    pub fn shown(&mut self, places: &[Place], rest: impl Fn(usize) -> Vec3) -> Option<Vec<u32>> {
        let moved = |i: usize| Vec3::from(places[i].position) - rest(i);
        let mut other = false;
        for (edge, open) in self.edges.iter().zip(&mut self.open) {
            let (own, beside) = (&places[edge.piece], &places[edge.beside]);
            let apart = own.size > 0.1
                && (beside.size < 0.9
                    || moved(edge.piece).distance_squared(moved(edge.beside)) > APART * APART);
            other |= *open != apart;
            *open = apart;
        }
        other.then(|| {
            let mut all: Vec<&Edge> = self
                .edges
                .iter()
                .zip(&self.open)
                .filter_map(|(edge, open)| open.then_some(edge))
                .collect();
            // What still stands comes first, because it shows most.
            all.sort_by_key(|edge| moved(edge.piece).length_squared() > 0.25);
            let mut left = self.most * 3;
            let mut out = Vec::new();
            for edge in all {
                if edge.indices.len() > left {
                    break;
                }
                left -= edge.indices.len();
                out.extend_from_slice(&self.mesh.indices[edge.indices.clone()]);
            }
            out
        })
    }
}

/// The narrow sides of a flat piece that has more than a crumb of length.
fn sides(piece: &Piece) -> Vec<Side> {
    let turn = Quat::from_array(piece.rotation);
    let at = |v: &dress::PieceVertex| Vec3::from(piece.position) + turn * Vec3::from(v.position);
    let normal = |v: &dress::PieceVertex| turn * Vec3::from(v.normal);
    let Some(face) = piece.vertices.iter().find(|v| !v.edge).map(normal) else {
        return Vec::new();
    };
    let mut planes: Vec<(Vec3, Vec3, Vec3)> = Vec::new();
    for v in piece.vertices.iter().filter(|v| v.edge) {
        let (p, n) = (at(v), normal(v));
        let along = face.cross(n);
        let p = Vec3::new(p.dot(along), p.dot(face), p.dot(n));
        match planes
            .iter_mut()
            .find(|(m, lo, _)| m.dot(n) > 0.999 && (lo.z - p.z).abs() < 0.01)
        {
            Some((_, lo, hi)) => (*lo, *hi) = (lo.min(p), hi.max(p)),
            None => planes.push((n, p, p)),
        }
    }
    let all = planes.into_iter().map(|(out, lo, hi)| {
        let (along, middle, size) = (face.cross(out), (lo + hi) * 0.5, hi - lo);
        Side {
            out,
            along,
            face,
            at: along * middle.x + face * middle.y + out * middle.z,
            long: size.x,
            deep: size.y,
        }
    });
    all.filter(|s| s.long > 0.15 && s.deep < 0.5).collect()
}

/// The shapes of one piece: what each sticks into, and its triangles.
type Found = Vec<(usize, Vec<u32>)>;

fn bent(home: &Home, p: Vec3) -> Vec3 {
    home.crook.map_or(p, |c| c.apply(p))
}

/// Finds the point of the straight wall that the bent house has at a place of the pattern, along
/// `level` and up.
fn grid<'a>(side: &Side, home: &'a Home, level: Vec3) -> impl Fn(f32, f32) -> Vec3 + 'a {
    let deep = side.face * side.at.dot(side.face);
    move |u, y| {
        let (mut a, mut b) = (u, y);
        for _ in 0..3 {
            let p = bent(home, level * a + Vec3::Y * b + deep);
            (a, b) = (a + u - p.dot(level), b + y - p.y);
        }
        level * a + Vec3::Y * b + deep
    }
}

/// The level direction along a wall. The pattern counts along X or Z and not along the wall.
fn level(side: &Side) -> Vec3 {
    let level = Vec3::Y.cross(side.face).normalize_or_zero();
    level * level.element_sum().signum()
}

/// Whole bricks of the pattern that reach over the side of a wall.
fn bricks(
    m: &mut Mesh,
    side: &Side,
    home: &Home,
    coat: &Coat,
    beside: impl Fn(Vec3) -> Option<usize>,
    rng: &mut Rng,
    found: &mut Found,
) {
    /// How far the middle of a brick may be out.
    const OUT: f32 = 0.13;
    let [columns, rows] = detail::rows(Material::Bricks).unwrap_or([1, 1]);
    let [wide, high] = detail::metres(Material::Bricks);
    let size = Vec3::new(wide / columns as f32, high / rows as f32, 0.0);
    let level = level(side);
    if level == Vec3::ZERO {
        return;
    }
    let settle = grid(side, home, level);
    let middle = bent(home, side.at);
    let reach = side.long * 0.5 + 0.2;
    let (u, y) = (middle.dot(level), middle.y);
    for row in ((y - reach) / size.y).floor() as i32..=((y + reach) / size.y) as i32 {
        let shift = detail::shift(row.rem_euclid(rows as i32) as u32);
        for column in ((u - reach) / size.x).floor() as i32..=((u + reach) / size.x) as i32 + 1 {
            let low = Vec3::new((column as f32 - shift) * size.x, row as f32 * size.y, 0.0);
            let center = settle(low.x + size.x * 0.5, low.y + size.y * 0.5);
            let from = center - side.at;
            let out = from.dot(side.out);
            let near =
                (-0.02..OUT).contains(&out) && from.dot(side.along).abs() < side.long * 0.5 - 0.02;
            if !near || rng.unit() > 0.62 - out * 2.0 {
                continue;
            }
            let Some(other) = beside(center) else {
                continue;
            };
            // Some broke in the middle.
            let cut = if rng.unit() < 0.4 {
                rng.range(0.35, 0.8)
            } else {
                1.0
            };
            let ends = if side.out.dot(level) > 0.0 {
                [0.0, cut]
            } else {
                [1.0 - cut, 1.0]
            };
            let gap = 0.006;
            let corners = [(0, 0), (1, 0), (1, 1), (0, 1)].map(|(i, j)| {
                let edge = |k: i32| gap * (1 - 2 * k) as f32;
                settle(
                    low.x + ends[i as usize] * size.x + edge(i),
                    low.y + j as f32 * size.y + edge(j),
                )
            });
            if !corners
                .iter()
                .all(|c| (c - side.at).dot(side.out) < 0.0 || beside(*c).is_some())
            {
                continue;
            }
            let half = side.deep * 0.5 - BELOW;
            let first = m.indices.len();
            let raw = Surface::new(
                palette::BRICK.shade(rng.range(0.85, 1.25)),
                Material::Plaster,
            );
            let [front, back] = [1.0f32, -1.0].map(|k| corners.map(|c| c + side.face * (k * half)));
            for (q, k) in [(front, 1.0f32), (back, -1.0)] {
                let outer = dress::outside(coat, q[0], side.face * k);
                let s = if outer {
                    Surface::new(coat.wall.0, coat.wall.1)
                } else {
                    raw
                };
                facing(m, q, side.face * k, s);
            }
            for k in 0..4 {
                let j = (k + 1) % 4;
                let q = [front[k], front[j], back[j], back[k]];
                let to = (corners[k] + corners[j]) * 0.5 - center;
                // The end inside the own piece never shows.
                if to.normalize_or_zero().dot(side.out) > -0.7 {
                    facing(m, q, to, raw);
                }
            }
            found.push((other, m.indices.split_off(first)));
        }
    }
}

/// Ends of the boards of a wall. Beside an upright side each board sticks out, and over a level one
/// there are stubs and the posts behind them.
fn boards(
    m: &mut Mesh,
    side: &Side,
    home: &Home,
    coat: &Coat,
    beside: impl Fn(Vec3) -> Option<usize>,
    rng: &mut Rng,
    found: &mut Found,
) {
    let level = level(side);
    if level == Vec3::ZERO {
        return;
    }
    let [_, rows] = detail::rows(Material::Boards).unwrap_or([1, 1]);
    let high = detail::metres(Material::Boards)[1] / rows as f32;
    let settle = grid(side, home, level);
    let middle = bent(home, side.at);
    let half = side.deep * 0.5 - BELOW;
    let raw = |rng: &mut Rng| {
        let color = palette::WOOD_LIGHT.shade(rng.range(0.9, 1.25));
        Surface::wood(color, Grain::X)
    };
    // The outer face of the wall, or either one between two rooms.
    let front = if dress::outside(coat, side.at - side.face * half, -side.face) {
        -1.0f32
    } else {
        1.0
    };
    let plate = |m: &mut Mesh, points: &[Vec3], [far, near]: [f32; 2], s, raw| {
        let first = m.indices.len();
        let hub = points.iter().sum::<Vec3>() / points.len() as f32;
        let other = beside(hub)?;
        let hidden = |p: &Vec3| (*p - side.at).dot(side.out) < 0.0 || beside(*p).is_some();
        if !points.iter().all(hidden) {
            return None;
        }
        let out = side.face * front;
        for (at, to, s) in [(near, out, s), (far, -out, raw)] {
            let hub = m.vertex(hub + out * at, to, s);
            let rim: Vec<u32> = points
                .iter()
                .map(|p| m.vertex(*p + out * at, to, s))
                .collect();
            for k in 0..rim.len() {
                let (a, b) = (rim[k], rim[(k + 1) % rim.len()]);
                let [p, q, o] = [a, b, hub].map(|i| m.vertices[i as usize].position());
                if (p - o).cross(q - o).dot(to) > 0.0 {
                    m.tri(hub, a, b);
                } else {
                    m.tri(hub, b, a);
                }
            }
        }
        for k in 0..points.len() {
            let (p, q) = (points[k], points[(k + 1) % points.len()]);
            let q = [p + out * far, q + out * far, q + out * near, p + out * near];
            facing(m, q, (q[0] + q[2]) * 0.5 - hub, raw);
        }
        Some((other, m.indices.split_off(first)))
    };
    let paint = Surface::new(coat.wall.0, coat.wall.1);
    let with = side.out.dot(level);
    let reach = side.long * 0.5 * side.along.y.abs() + 0.02;
    let sheet = [half - 0.035, half];
    if with.abs() > 0.5 {
        let way = with.signum();
        for row in ((middle.y - reach) / high).floor() as i32..=((middle.y + reach) / high) as i32 {
            let (low, top) = (row as f32 * high + 0.006, (row + 1) as f32 * high - 0.006);
            let y = low.midpoint(top);
            // Where the slanted side is at this height.
            let lean = (y - middle.y) * side.along.dot(level) / side.along.y;
            if (y - middle.y).abs() > reach || rng.unit() > 0.8 {
                continue;
            }
            let far = 0.05 + 0.36 * rng.unit() * rng.unit();
            let u = middle.dot(level) + lean;
            let point = |out: f32, y: f32| settle(u + way * out, y);
            let points = [
                point(-0.03, low),
                point(far * rng.range(0.3, 1.0), low),
                point(far * rng.range(0.7, 1.2), low + (top - low) * 0.3),
                point(far * rng.range(0.3, 0.8), low + (top - low) * 0.6),
                point(far * rng.range(0.5, 1.1), top),
                point(-0.03, top),
            ];
            found.extend(plate(m, &points, sheet, paint, raw(rng)));
        }
        return;
    }
    let from = middle.dot(level) - side.long * 0.5;
    for i in 0..(side.long / 0.34).round() as i32 {
        if rng.unit() > 0.72 {
            continue;
        }
        let u = from + (i as f32 + rng.range(0.25, 0.75)) * 0.34;
        let up = side.out.y.signum();
        // The lower edge of the first board that is not in the own piece.
        let y = middle.y
            + (u - middle.dot(level)) * side.along.y / side.along.dot(level).abs().max(0.2)
                * side.along.dot(level).signum();
        let (a, b) = (rng.range(0.10, 0.17), rng.range(0.10, 0.17));
        let far = rng.range(0.10, 0.30);
        let jag = |rng: &mut Rng| rng.range(-0.05, 0.05);
        let points = [
            settle(u - a, y - up * 0.03),
            settle(u + b, y - up * 0.03),
            settle(u + b + jag(rng), y + up * far * 0.5),
            settle(u + b * 0.5 + jag(rng), y + up * far * rng.range(0.7, 1.0)),
            settle(u + jag(rng), y + up * far * rng.range(0.4, 0.8)),
            settle(u - a * 0.6 + jag(rng), y + up * far * rng.range(0.8, 1.2)),
        ];
        found.extend(plate(m, &points, sheet, paint, raw(rng)));
        if rng.unit() < 0.5 {
            // A post in the wall, broken at a slant.
            let far = rng.range(0.14, 0.42);
            let points = [
                settle(u - 0.03, y - up * 0.03),
                settle(u + 0.03, y - up * 0.03),
                settle(u + 0.03, y + up * far * rng.range(0.6, 1.0)),
                settle(u - 0.03, y + up * far),
            ];
            let post = Surface::wood(palette::WOOD_LIGHT.shade(rng.range(0.8, 1.1)), Grain::Y);
            found.extend(plate(m, &points, [-half + 0.02, half - 0.05], post, post));
        }
    }
}

/// Splinters that run along the grain. A side along the grain has only short ones.
fn splinters(
    m: &mut Mesh,
    side: &Side,
    kind: PieceKind,
    coat: &Coat,
    beside: impl Fn(Vec3) -> Option<usize>,
    rng: &mut Rng,
    found: &mut Found,
) {
    let wall = side.face.y.abs() < 0.5;
    let grain = if wall {
        Vec3::Y.cross(side.face).normalize_or_zero()
    } else {
        Vec3::Z.reject_from(side.face).normalize_or(Vec3::X)
    };
    let with = grain.dot(side.out);
    let (way, long) = if with.abs() > 0.35 {
        (grain * with.signum(), [0.10, 0.42])
    } else {
        (side.out, [0.04, 0.12])
    };
    let count = (side.long / 0.13) as i32;
    for i in 0..count {
        if rng.unit() > 0.85 {
            continue;
        }
        let along = ((i as f32 + rng.unit()) / count as f32 - 0.5) * (side.long - 0.08);
        // Most of them are short.
        let far = long[0] + (long[1] - long[0]) * rng.unit() * rng.unit();
        let half = rng.range(0.02, 0.06);
        let thick = side.deep * rng.range(0.12, 0.3);
        let deep = rng.range(-1.0, 1.0) * (side.deep * 0.5 - BELOW - thick);
        let foot = side.at + side.along * along + side.face * deep - side.out * 0.02;
        let tip = foot + way * far + side.along * rng.range(-0.03, 0.03);
        let Some(other) = beside(tip) else { continue };
        if beside(foot + way * (far * 0.5) + side.out * 0.02) != Some(other) {
            continue;
        }
        let paint = match kind {
            PieceKind::Wall => coat.wall.0,
            PieceKind::Roof => coat.roof.0,
            _ => coat.floor,
        };
        let raw: Rgb = palette::WOOD_LIGHT.shade(rng.range(0.85, 1.3));
        let color = if deep.abs() + thick > side.deep * 0.3 && rng.unit() < 0.4 {
            paint
        } else {
            raw
        };
        let axis = way.abs();
        let grain = if axis.x > axis.z.max(axis.y) {
            Grain::X
        } else if axis.z > axis.y {
            Grain::Z
        } else {
            Grain::Y
        };
        let s = Surface::wood(color, grain);
        let across = side.along * half;
        let first = m.indices.len();
        // Two sharp wedges: one looks up from the front, one from the back.
        let mut at = |p: Vec3, n: Vec3| m.vertex(p, n, s);
        let up = side.face * thick;
        let front = [
            at(foot - across + up, side.face - side.along),
            at(foot + across + up, side.face + side.along),
            at(tip + up * 0.5, side.face),
        ];
        let back = [
            at(foot - across - up, -side.face - side.along),
            at(foot + across - up, -side.face + side.along),
            at(tip - up * 0.5, -side.face),
        ];
        let around = side.along.cross(way).dot(side.face) > 0.0;
        let mut tri = |a, b, c| {
            if around {
                m.tri(a, b, c)
            } else {
                m.tri(a, c, b)
            }
        };
        tri(front[0], front[1], front[2]);
        tri(back[1], back[0], back[2]);
        tri(front[1], back[1], back[2]);
        tri(front[1], back[2], front[2]);
        tri(back[0], front[0], front[2]);
        tri(back[0], front[2], back[2]);
        found.push((other, m.indices.split_off(first)));
    }
}

/// Four corners in the order that looks towards `to`.
fn facing(m: &mut Mesh, q: [Vec3; 4], to: Vec3, s: Surface) {
    let turned = (q[1] - q[0]).cross(q[2] - q[0]).dot(to) < 0.0;
    m.panel(if turned { [q[3], q[2], q[1], q[0]] } else { q }, s);
}
