//! Turns bare soil and house pieces into models with colour and material.

use std::ops::Range;

use glam::{Quat, Vec2, Vec3};
use wars_art::garden::Turf;
use wars_art::home::{Coat, Fitting, Home, Room};
use wars_art::mesh::{Grain, Material, Mesh, Surface};
use wars_art::palette::{self, Rgb};
use wars_art::soil::{self, Soil};

use crate::lamps::{self, Lamp};
use crate::rooms::{self, Furnished};
use crate::trim::{self, Filling, Openings, Standing};

/// One corner of the soil surface. Normals point out of the soil.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SoilVertex {
    pub position: [f32; 3],
    pub normal: [f32; 3],
    pub soil: Soil,
}

/// One corner of a house piece, in the piece's own space.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PieceVertex {
    pub position: [f32; 3],
    pub normal: [f32; 3],
    /// On the narrow broken side, where the raw material shows.
    pub edge: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PieceMaterial {
    Wood,
    Brick,
    Stone,
    Concrete,
    Glass,
    Metal,
    RoofTile,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PieceKind {
    Footing,
    Post,
    Floor,
    Wall,
    Roof,
    Chimney,
}

/// One rigid piece of a house.
#[derive(Clone, Copy, Debug)]
pub struct Piece<'a> {
    pub vertices: &'a [PieceVertex],
    pub indices: &'a [u32],
    /// Where the piece rests in the standing house.
    pub position: [f32; 3],
    /// Resting rotation as x, y, z, w.
    pub rotation: [f32; 4],
    pub material: PieceMaterial,
    pub kind: PieceKind,
}

/// Metres between the corners of the simulation's soil.
const CELL: f32 = 0.25;

/// Lawn on top, bare soil inside.
pub fn soil(vertices: &[SoilVertex], indices: &[u32], turf: Option<&Turf>) -> Mesh {
    let mut m = Mesh::new();
    let look = |v: &SoilVertex| {
        let p = Vec3::from(v.position);
        match turf {
            Some(turf) if p.y > -0.12 && v.normal[1] > 0.45 => turf.look(p.x, p.z),
            _ => soil::surface(v.soil, p),
        }
    };
    let joined = turf.map(|turf| join_flat(vertices, indices, turf.step()));
    // Corners that joining left without a triangle stay out.
    let mut place = vec![u32::MAX; vertices.len()];
    for &i in joined.as_deref().unwrap_or(indices) {
        let v = &vertices[i as usize];
        let to = &mut place[i as usize];
        if *to == u32::MAX {
            *to = m.vertex(v.position.into(), v.normal.into(), look(v));
        }
        m.indices.push(*to);
    }
    m
}

/// Joins flat lawn into squares of up to `step` metres. Most of a large garden is flat, so this
/// saves three quarters of its triangles or more. Around a hole the small ones stay.
fn join_flat(vertices: &[SoilVertex], indices: &[u32], step: f32) -> Vec<u32> {
    let flat = |i: u32| {
        let v = &vertices[i as usize];
        v.position[1].abs() < 1e-3 && v.normal[1] > 0.999
    };
    let (lawn, mut out): (Vec<[u32; 3]>, Vec<[u32; 3]>) = indices
        .chunks_exact(3)
        .map(|t| [t[0], t[1], t[2]])
        .partition(|t| t.iter().all(|&i| flat(i)));
    let at = |i: u32| {
        Vec2::new(
            vertices[i as usize].position[0],
            vertices[i as usize].position[2],
        )
    };
    let corners = || lawn.iter().flatten().map(|&i| at(i));
    let (Some(min), Some(max)) = (corners().reduce(Vec2::min), corners().reduce(Vec2::max)) else {
        return indices.to_vec();
    };
    let cells = |p: Vec2| ((p - min) / CELL).round().as_uvec2();
    let across = cells(max).x as usize + 1;
    let number = |x: u32, z: u32| z as usize * across + x as usize;
    // The corner at each crossing of the grid, and the area of lawn in each cell.
    let mut grid = vec![None; across * (cells(max).y as usize + 1)];
    let mut filled = vec![0.0f32; grid.len()];
    let cell_of = |t: &[u32; 3]| {
        let [a, b, c] = t.map(at);
        let low = cells(a.min(b).min(c));
        number(low.x, low.y)
    };
    for t in &lawn {
        let [a, b, c] = t.map(at);
        filled[cell_of(t)] += (b - a).perp_dot(c - a).abs() * 0.5;
        for &i in t {
            let p = cells(at(i));
            grid[number(p.x, p.y)] = Some(i);
        }
    }
    let end = cells(max);
    let mut side = (step / CELL).round() as u32;
    while side > 1 {
        for z in (0..(end.y + 1).saturating_sub(side)).step_by(side as usize) {
            for x in (0..(end.x + 1).saturating_sub(side)).step_by(side as usize) {
                let all = || (0..side * side).map(|k| number(x + k % side, z + k / side));
                let whole = all().all(|c| filled[c] > CELL * CELL * 0.99);
                let square = [(0, 0), (0, side), (side, side), (side, 0)]
                    .map(|(i, j)| grid[number(x + i, z + j)]);
                if let (true, [Some(a), Some(b), Some(c), Some(d)]) = (whole, square) {
                    out.extend([[a, b, c], [a, c, d]]);
                    // Done, also for the smaller squares and the loose triangles below.
                    all().for_each(|c| filled[c] = -1.0);
                }
            }
        }
        side /= 2;
    }
    out.extend(lawn.iter().filter(|t| filled[cell_of(t)] >= 0.0));
    out.concat()
}

/// A house as one mesh. The parts that are not always needed come last.
pub struct Dressed {
    pub mesh: Mesh,
    pub skin: Skin,
    pub lamps: Vec<Lamp>,
    /// Corners of walls, floors and ceilings that look into the house, and of what hangs on walls.
    pub inner: Vec<u32>,
    /// The furniture, room by room.
    pub rooms: Vec<Furnished>,
}

/// Things fixed to the outside throw a shadow if two of their sides are longer than this, in metres.
const BROAD: f32 = 0.6;

/// Where the parts of the outside of a house end in its mesh, in triangles. They come in this
/// order, and the first throws the shadow.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Skin {
    /// The sides of walls, floors and roofs that are enough for a shadow, and the largest things
    /// fixed to them, such as the roof over the door.
    pub shadow: u32,
    /// Sides that lie against another piece or look into a room, so they show only once
    /// something moves.
    pub hidden: u32,
    /// The other sides, shutters, gutters, and the frames of doors and windows.
    pub glass: u32,
    /// Everything that shows while the house is whole. The rest is inside.
    pub outside: u32,
}

impl Skin {
    /// What to draw. `tight` means that no piece has moved and that the eye is outside, and `glass`
    /// that nobody looks through the windows.
    pub fn seen(&self, tight: bool, glass: bool) -> Vec<Range<u32>> {
        let from = if tight { self.hidden } else { self.shadow };
        let end = if glass { self.outside } else { self.glass };
        vec![0..self.shadow, from..end]
    }
}

/// All pieces in one mesh, in house space. Patterns run on across cracks because they follow the
/// resting place. A piece's number is in `info[1]` (low byte) and `info[3]` (high byte). The bodies
/// of [`Home::bodies`] have the numbers after the pieces.
pub fn pieces(pieces: &[Piece], home: &Home) -> Dressed {
    let mut m = Mesh::new();
    let openings = Openings::find(pieces);
    let plain = [Coat::default()];
    let coats = if home.coats.is_empty() {
        &plain[..]
    } else {
        &home.coats
    };
    let middle = middle(pieces);
    let standing = Standing::all(pieces);
    let mut inner = Vec::new();
    // Triangles that add nothing to the shadow.
    let mut dark = Vec::new();
    let mut hidden = Vec::new();
    // Light falls through these.
    let mut glass = Vec::new();
    for (number, piece) in pieces.iter().enumerate() {
        let turn = Quat::from_array(piece.rotation);
        let at = Vec3::from(piece.position);
        let coat = coat(coats, at);
        let base = m.vertices.len();
        let along = along(piece, turn);
        // The upright end of a gable roof is a wall.
        let kind = match piece.kind {
            PieceKind::Roof if upright(piece, turn) => PieceKind::Wall,
            kind => kind,
        };
        let opening = openings.of(number);
        // One paper for each side of a wall, also where another room starts at its edge.
        let room = |p: Vec3| paper(home, p);
        let paper = |n: Vec3| room(at + n * 0.35);
        let ends = if kind == PieceKind::Wall && opening.is_none() && !home.rooms.is_empty() {
            ends(piece, turn, &standing)
        } else {
            vec![None; piece.vertices.len()]
        };
        for ((v, by), end) in piece.vertices.iter().zip(close_gaps(piece)).zip(ends) {
            let n = turn * Vec3::from(v.normal);
            let by = if end.is_some() { Vec3::ZERO } else { by };
            let p = at + turn * (Vec3::from(v.position) + by);
            let outside = if home.coats.is_empty() {
                n.dot((at - middle) * Vec3::new(1.0, 0.0, 1.0)) > 0.0
            } else {
                outside(coat, p, n)
            };
            let surface = match opening {
                Some(o) if o.what == Filling::Door && !v.edge => Surface::wood(coat.door, Grain::Y),
                Some(o) if o.what == Filling::Pane => {
                    // From inside nobody sees the lamp in a lit window.
                    let front = n.dot(at - middle) > 0.0;
                    let number = if front { o.number } else { usize::MAX };
                    pane(coat, number, (p.y - o.lo.y) / (o.hi.y - o.lo.y))
                }
                _ => match (piece.material, kind) {
                    (PieceMaterial::Glass, _) => pane(coat, usize::MAX, 0.6),
                    (_, PieceKind::Floor) if v.edge && outside && p.y > 0.0 => {
                        // A band around the house at each floor.
                        Surface::paint(coat.trim.shade(0.94))
                    }
                    // The narrow end of a wall that shows at a corner of the house.
                    (_, PieceKind::Wall) if v.edge && outside && !home.coats.is_empty() => {
                        Surface::new(coat.wall.0, coat.wall.1)
                    }
                    (_, PieceKind::Wall) if end.is_some() => end.map_or_else(|| paper(n), room),
                    (material, _) if v.edge => broken(material, along),
                    (_, PieceKind::Floor) if n.y < -0.5 => {
                        Surface::new(palette::PLASTER.shade(0.92), Material::Plaster)
                    }
                    (_, PieceKind::Wall) if !outside => paper(n),
                    (material, kind) => look(coat, material, kind, along),
                },
            };
            let id = m.vertex(p, n, surface);
            if (!v.edge || end.is_some()) && !outside && opening.is_none() {
                inner.push(id);
            }
        }
        let sheet = sheet(piece);
        for t in piece.indices.chunks_exact(3) {
            let casts = sheet.is_none_or(|face| {
                let on = |i: &u32| {
                    let v = &piece.vertices[*i as usize];
                    !v.edge && Vec3::from(v.normal).dot(face) > 0.5
                };
                t.iter().all(on)
            });
            let list = if piece.material == PieceMaterial::Glass {
                &mut glass
            } else if casts {
                &mut m.indices
            } else {
                let [a, b, c] = [t[0], t[1], t[2]].map(|i| {
                    let v = &piece.vertices[i as usize];
                    (
                        at + turn * Vec3::from(v.position),
                        turn * Vec3::from(v.normal),
                    )
                });
                let (p, n) = ((a.0 + b.0 + c.0) / 3.0, a.1);
                let in_room = |p: Vec3| {
                    let inside = |r: &Room| p.cmpge(r.min).all() && p.cmple(r.max).all();
                    home.rooms.iter().any(inside)
                };
                if in_room(p + n * 0.3) || standing.iter().any(|s| s.fills(p + n * 0.03)) {
                    &mut hidden
                } else {
                    &mut dark
                }
            };
            list.extend(t.iter().map(|i| i + base as u32));
        }
        set_number(&mut m, base, number);
    }
    let add = |m: &mut Mesh, number: usize, bit: &Mesh| {
        let base = m.vertices.len();
        m.append(bit);
        set_number(m, base, number);
    };
    let fit = |m: &mut Mesh, fitting: &Fitting| {
        let number = trim::nearest(&standing, fitting.hold)?;
        add(m, number, &fitting.mesh);
        Some(number)
    };
    let mut bodies = pieces.len()..;
    let mut inside = Vec::new();
    let mut outer = Vec::new();
    for f in &home.fittings {
        let body = f.body.and_then(|_| bodies.next());
        if f.inside || body.is_some() {
            inside.push((f, body));
        } else {
            outer.push(f);
        }
    }
    let mut skin = Skin::default();
    // The shadow of a shutter or a gutter ends on the wall behind it, where it hardly shows.
    let (broad, slim): (Vec<_>, Vec<_>) = outer.into_iter().partition(|f| {
        let (lo, hi) = f.mesh.bounds().unwrap_or_default();
        let mut sides = (hi - lo).to_array();
        sides.sort_by(f32::total_cmp);
        sides[1] > BROAD
    });
    for f in broad {
        fit(&mut m, f);
    }
    skin.shadow = m.triangle_count() as u32;
    m.indices.append(&mut hidden);
    skin.hidden = m.triangle_count() as u32;
    m.indices.append(&mut dark);
    for f in slim {
        fit(&mut m, f);
    }
    openings.trim(
        &standing,
        |at| *coat(coats, at),
        |number, bit| add(&mut m, number, bit),
    );
    skin.glass = m.triangle_count() as u32;
    m.indices.append(&mut glass);
    skin.outside = m.triangle_count() as u32;
    let mut by_room = vec![Vec::new(); home.rooms.len() + 1];
    for (f, body) in inside {
        // Its hold can be in the floor below the room or in the one above.
        let (lo, hi) = f.mesh.bounds().unwrap_or((f.hold, f.hold));
        by_room[rooms::room(home, lo.midpoint(hi))].push((f, body));
    }
    let mut rooms = Vec::new();
    for furniture in by_room.iter().filter(|all| !all.is_empty()) {
        let start = m.triangle_count() as u32;
        let mut holders = Vec::new();
        for (f, body) in furniture {
            let from = m.vertices.len() as u32;
            let holder = match *body {
                Some(number) => {
                    add(&mut m, number, &f.mesh);
                    Some(number)
                }
                None => fit(&mut m, f),
            };
            if let Some(number) = holder {
                holders.push(number);
                if pieces
                    .get(number)
                    .is_some_and(|p| p.kind == PieceKind::Wall)
                {
                    // As light as the wall around it.
                    inner.extend(from..m.vertices.len() as u32);
                }
            }
        }
        rooms.push(Furnished::new(start..m.triangle_count() as u32, holders));
    }
    Dressed {
        mesh: m,
        skin,
        lamps: lamps::find(home, &standing),
        inner,
        rooms,
    }
}

/// The side of a thin piece that is enough for its shadow. The other side and the narrow edges
/// make up three quarters of the triangles. Thick pieces need them all, so they have no such side.
fn sheet(piece: &Piece) -> Option<Vec3> {
    let face = Vec3::from(piece.vertices.iter().find(|v| !v.edge)?.normal);
    let depths = piece.vertices.iter().map(|v| face.dot(v.position.into()));
    let (lo, hi) = depths.fold((f32::MAX, f32::MIN), |(lo, hi), d| (lo.min(d), hi.max(d)));
    (hi - lo < 0.35).then_some(face)
}

/// The coat of the wing that a point belongs to.
fn coat(coats: &[Coat], at: Vec3) -> &Coat {
    let gap = |c: &Coat| {
        let away = |i: usize, p: f32| (c.min[i] - p).max(p - c.max[i]).max(0.0);
        away(0, at.x).hypot(away(1, at.z))
    };
    coats
        .iter()
        .min_by(|a, b| gap(a).total_cmp(&gap(b)))
        .expect("there is always a coat")
}

/// Whether a face at `p` looks out of the wing.
fn outside(coat: &Coat, p: Vec3, n: Vec3) -> bool {
    let (i, side) = if n.x.abs() > n.z.abs() {
        (0, n.x)
    } else {
        (1, n.z)
    };
    let at = [p.x, p.z][i];
    if side > 0.0 {
        at > coat.max[i] - 0.06
    } else {
        at < coat.min[i] + 0.06
    }
}

/// Wallpaper of the room around a point, or of the nearest one. A gable belongs to the room below.
fn paper(home: &Home, at: Vec3) -> Surface {
    let away = |r: &Room| at.distance_squared(at.clamp(r.min, r.max));
    let room = home.rooms.iter().min_by(|a, b| away(a).total_cmp(&away(b)));
    room.map_or(
        Surface::new(palette::INTERIOR_PAPER, Material::Paper),
        |r| {
            let plain = r.paper.1 == Material::Paint;
            Surface::new(r.paper.0, if plain { Material::Paper } else { r.paper.1 })
        },
    )
}

/// Finds the ends of a wall that show in the whole house, like the side of a doorway or the end of
/// a wall that meets another one. Gives a point in the room in front of the end for each corner.
fn ends(piece: &Piece, turn: Quat, all: &[Standing]) -> Vec<Option<Vec3>> {
    let mut open = vec![None; piece.vertices.len()];
    for t in piece.indices.chunks_exact(3) {
        let v = [t[0], t[1], t[2]].map(|i| &piece.vertices[i as usize]);
        let n = turn * Vec3::from(v[0].normal);
        // Cracks run at an angle.
        if !v[0].edge || n.abs().max_element() < 0.999 {
            continue;
        }
        let middle = v.iter().map(|v| Vec3::from(v.position)).sum::<Vec3>() / 3.0;
        let end = Vec3::from(piece.position) + turn * middle;
        if !all.iter().any(|s| s.fills(end + n * 0.03)) {
            t.iter()
                .for_each(|&i| open[i as usize] = Some(end + n * 0.3));
        }
    }
    open
}

/// How far each corner moves so that no line shows between pieces that only touch: the faces reach
/// a little over their neighbours, and the narrow sides start a little below them.
fn close_gaps(piece: &Piece) -> Vec<Vec3> {
    /// Enough for the gaps where a bent house has a corner beside a straight edge.
    const OVER: f32 = 0.01;
    const BELOW: f32 = 0.004;
    let all = piece.vertices;
    let shift = |v: &PieceVertex| {
        // The other faces that meet in this corner: two sides for a face, one face for a side.
        let mut met = [Vec3::ZERO; 2];
        let mut found = 0;
        for other in all.iter().filter(|other| other.edge != v.edge) {
            let near = Vec3::from(other.position).distance_squared(v.position.into()) < 1e-8;
            let n = Vec3::from(other.normal);
            if near && found < 2 && !met[..found].contains(&n) {
                met[found] = n;
                found += 1;
            }
        }
        let [a, b] = met;
        (a + b) / (1.0 + a.dot(b)).max(0.3) * if v.edge { -BELOW } else { OVER }
    };
    all.iter().map(shift).collect()
}

/// Glass, brighter at the top. Some windows have a lamp behind them.
fn pane(coat: &Coat, number: usize, up: f32) -> Surface {
    // Spreads the lit windows over the house without a pattern.
    let lit = number != usize::MAX && (number as f32 * 0.618_034).fract() < coat.lit;
    if lit {
        let low = palette::WINDOW_GLOW.mix(palette::PIPE_COPPER, 0.7);
        Surface::new(low.mix(palette::WINDOW_GLOW, up), Material::Glow)
    } else {
        let low = palette::WINDOW_GLASS.shade(0.68);
        let top = palette::WINDOW_GLASS.mix(palette::CLOUD, 0.35);
        Surface::new(low.mix(top, up), Material::Shiny)
    }
}

/// Raw material on the narrow side of a piece.
fn broken(material: PieceMaterial, along: Grain) -> Surface {
    let raw = |c: Rgb| Surface::new(c, Material::Grit);
    match material {
        PieceMaterial::Wood => Surface::wood(palette::WOOD_LIGHT.shade(1.12), along),
        PieceMaterial::Brick => Surface::new(palette::BRICK.shade(1.15), Material::Bricks),
        PieceMaterial::RoofTile => raw(palette::ROOF_BRICK.shade(1.1)),
        PieceMaterial::Stone => raw(palette::PATH_STONE.shade(0.9)),
        PieceMaterial::Concrete => raw(palette::CONCRETE),
        PieceMaterial::Glass => Surface::new(palette::WINDOW_GLASS, Material::Shiny),
        PieceMaterial::Metal => Surface::new(palette::METAL, Material::Shiny),
    }
}

fn set_number(m: &mut Mesh, from: usize, number: usize) {
    for v in &mut m.vertices[from..] {
        v.info[1] = number as u8;
        v.info[3] = (number >> 8) as u8;
    }
}

/// Whether the large faces of a piece look sideways.
fn upright(piece: &Piece, turn: Quat) -> bool {
    let face = piece.vertices.iter().find(|v| !v.edge);
    face.is_some_and(|v| (turn * Vec3::from(v.normal)).y.abs() < 0.1)
}

fn middle(pieces: &[Piece]) -> Vec3 {
    let sum: Vec3 = pieces.iter().map(|p| Vec3::from(p.position)).sum();
    sum / pieces.len().max(1) as f32
}

/// The house axis closest to a piece's longest side, for the grain of posts.
fn along(piece: &Piece, turn: Quat) -> Grain {
    let (lo, hi) = piece
        .vertices
        .iter()
        .map(|v| turn * Vec3::from(v.position))
        .fold((Vec3::MAX, Vec3::MIN), |(lo, hi), p| (lo.min(p), hi.max(p)));
    let size = hi - lo;
    if size.y >= size.x && size.y >= size.z {
        Grain::Y
    } else if size.x >= size.z {
        Grain::X
    } else {
        Grain::Z
    }
}

fn look(coat: &Coat, material: PieceMaterial, kind: PieceKind, along: Grain) -> Surface {
    let of = |(color, material)| Surface::new(color, material);
    match kind {
        PieceKind::Wall => of(coat.wall),
        PieceKind::Roof => of(coat.roof),
        PieceKind::Chimney => of(coat.chimney),
        PieceKind::Floor if material == PieceMaterial::Wood => {
            Surface::new(coat.floor, Material::Boards)
        }
        PieceKind::Post => Surface::wood(palette::WOOD_DARK, along),
        PieceKind::Floor | PieceKind::Footing => broken(material, along),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use wars_art::garden::{Grounds, Lot};

    fn turf() -> Turf {
        let lot = Lot {
            house: (10.0, 8.0),
            grounds: &Grounds::default(),
            middle: 12.0,
        };
        Turf::new((12.0, 18.0), &[lot])
    }

    #[test]
    fn piece_numbers_pass_255() {
        let corner = |x, y| PieceVertex {
            position: [x, y, 0.0],
            normal: [0.0, 0.0, 1.0],
            edge: false,
        };
        let vertices = [corner(0.0, 0.0), corner(1.0, 0.0), corner(0.0, 1.0)];
        let piece = Piece {
            vertices: &vertices,
            indices: &[0, 1, 2],
            position: [0.0, 2.0, 0.0],
            rotation: Quat::from_rotation_y(std::f32::consts::FRAC_PI_2).to_array(),
            material: PieceMaterial::Brick,
            kind: PieceKind::Wall,
        };
        let m = pieces(&vec![piece; 700], &Home::default()).mesh;
        let last = m.vertices.last().unwrap();
        assert_eq!(
            usize::from(last.info[1]) + 256 * usize::from(last.info[3]),
            699
        );
        assert_eq!(m.indices.len(), 2100);
        // Stored where it rests, so (1, 0, 0) turned to the side is (0, 2, -1).
        let side = m.vertices[1].position();
        assert!((side - Vec3::new(0.0, 2.0, -1.0)).length() < 1e-5, "{side}");
    }

    #[test]
    fn a_whole_house_leaves_out_sides_that_touch() {
        let corner = |z: f32, n: f32| {
            [[0.0, 0.0, z], [1.0, 0.0, z], [0.0, 1.0, z]].map(|position| PieceVertex {
                position,
                normal: [0.0, 0.0, n],
                edge: false,
            })
        };
        let vertices = [corner(-0.1, -1.0), corner(0.1, 1.0)].concat();
        let piece = |z| Piece {
            vertices: &vertices,
            indices: &[0, 2, 1, 3, 4, 5],
            position: [0.0, 1.0, z],
            rotation: Quat::IDENTITY.to_array(),
            material: PieceMaterial::Brick,
            kind: PieceKind::Wall,
        };
        let skin = pieces(&[piece(0.0), piece(0.2)], &Home::default()).skin;
        let count = |tight| {
            let all = skin.seen(tight, true).into_iter();
            all.map(|r| r.len()).sum::<usize>()
        };
        assert_eq!((count(false), count(true)), (4, 3));
    }

    #[test]
    fn grass_grows_only_on_top() {
        let turf = turf();
        let v = |y, up| SoilVertex {
            position: [6.0, y, 1.0],
            normal: [0.0, up, 0.0],
            soil: Soil::Mud,
        };
        let m = soil(
            &[v(0.0, 1.0), v(-1.0, 1.0), v(0.0, -1.0)],
            &[0, 1, 2],
            Some(&turf),
        );
        let kinds: Vec<u8> = m.vertices.iter().map(|v| v.info[0]).collect();
        let (grass, wet) = (Material::Grass as u8, Material::Shiny as u8);
        assert_eq!(kinds, [grass, wet, wet]);
    }

    #[test]
    fn untouched_lawn_gets_fewer_triangles_that_face_up() {
        let turf = turf();
        let (n, step) = (16u32, 0.25);
        let mut vertices = Vec::new();
        let mut indices = Vec::new();
        for j in 0..=n {
            for i in 0..=n {
                vertices.push(SoilVertex {
                    position: [i as f32 * step, 0.0, 1.0 + j as f32 * step],
                    normal: [0.0, 1.0, 0.0],
                    soil: Soil::Topsoil,
                });
                if i > 0 && j > 0 {
                    let d = j * (n + 1) + i;
                    let (a, b, c) = (d - n - 2, d - 1, d - n - 1);
                    indices.extend([a, b, d, a, d, c]);
                }
            }
        }
        let m = soil(&vertices, &indices, Some(&turf));
        assert_eq!(m.triangle_count() * 4, indices.len() / 3);
        for t in m.indices.chunks(3) {
            let [a, b, c] = [t[0], t[1], t[2]].map(|i| m.vertices[i as usize].position());
            assert!((b - a).cross(c - a).y > 0.0);
        }
        // Around a hole the small triangles stay: one square of four cells lost one of them.
        let dug = soil(&vertices, &indices[6..], Some(&turf));
        assert_eq!(dug.triangle_count(), m.triangle_count() - 2 + 6);
        // The lawn still covers the same ground, without gaps or overlaps.
        let area = |m: &Mesh| -> f32 {
            let corner = |i: u32| m.vertices[i as usize].position();
            let one = |t: &[u32]| (corner(t[1]) - corner(t[0])).cross(corner(t[2]) - corner(t[0]));
            m.indices.chunks(3).map(|t| one(t).y * 0.5).sum()
        };
        assert!((area(&m) - 16.0).abs() < 1e-3);
        assert!((area(&dug) - 16.0 + step * step).abs() < 1e-3);
    }
}
