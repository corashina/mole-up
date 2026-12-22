//! Turns bare soil and house pieces into models with colour and material.

use glam::{Quat, Vec2, Vec3};
use mole_art::garden::Turf;
use mole_art::mesh::{Grain, Material, Mesh, Surface};
use mole_art::palette::{self, Rgb};
use mole_art::soil::{self, Soil};

use crate::trim::{self, Filling};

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

/// Metres between the corners of lawn that nobody has dug yet.
const LAWN_STEP: f32 = 0.5;

/// Lawn on top, bare soil inside.
pub fn soil(vertices: &[SoilVertex], indices: &[u32], turf: Option<&Turf>) -> Mesh {
    let mut m = Mesh::new();
    if let (Some(turf), Some((min, max))) = (turf, untouched(vertices, indices)) {
        // Most of a large garden is flat, so this saves three quarters of its triangles.
        let steps = ((max - min) / LAWN_STEP).round().max(Vec2::ONE);
        let across = steps.x as u32 + 1;
        for j in 0..=steps.y as u32 {
            for i in 0..across {
                let p = min + (max - min) * Vec2::new(i as f32, j as f32) / steps;
                m.vertex(Vec3::new(p.x, 0.0, p.y), Vec3::Y, turf.look(p.x, p.y));
                if i > 0 && j > 0 {
                    let d = j * across + i;
                    m.quad(d - across - 1, d - 1, d, d - across);
                }
            }
        }
        return m;
    }
    for v in vertices {
        let (p, n) = (Vec3::from(v.position), Vec3::from(v.normal));
        let look = match turf {
            Some(turf) if p.y > -0.12 && n.y > 0.45 => turf.look(p.x, p.z),
            _ => soil::surface(v.soil, p),
        };
        m.vertex(p, n, look);
    }
    m.indices.extend_from_slice(indices);
    m
}

/// The rectangle that a chunk covers, if it is all flat lawn without holes.
fn untouched(vertices: &[SoilVertex], indices: &[u32]) -> Option<(Vec2, Vec2)> {
    let at = |v: &SoilVertex| Vec2::new(v.position[0], v.position[2]);
    let first = at(vertices.first()?);
    if vertices.iter().any(|v| v.position[1].abs() > 1e-3) {
        return None;
    }
    let (min, max) = vertices
        .iter()
        .fold((first, first), |(lo, hi), v| (lo.min(at(v)), hi.max(at(v))));
    let covered: f32 = indices
        .chunks_exact(3)
        .map(|t| {
            let [a, b, c] = [t[0], t[1], t[2]].map(|i| at(&vertices[i as usize]));
            (b - a).perp_dot(c - a).abs() * 0.5
        })
        .sum();
    let whole = (max - min).element_product();
    ((covered - whole).abs() < whole * 1e-3).then_some((min, max))
}

/// All pieces in one mesh, in house space. Patterns run on across cracks because they follow the
/// resting place. A piece's number is in `info[1]` (low byte) and `info[3]` (high byte).
/// Also returns the number of triangles before the trim starts: enough for a shadow.
pub fn pieces(pieces: &[Piece]) -> (Mesh, u32) {
    let mut m = Mesh::new();
    let middle = middle(pieces);
    for (number, piece) in pieces.iter().enumerate() {
        let turn = Quat::from_array(piece.rotation);
        let at = Vec3::from(piece.position);
        let base = m.vertices.len() as u32;
        let along = along(piece, turn);
        let filling = trim::filling(piece);
        for v in piece.vertices {
            let n = turn * Vec3::from(v.normal);
            let p = at + turn * Vec3::from(v.position);
            let outside = n.dot((at - middle) * Vec3::new(1.0, 0.0, 1.0)) > 0.0;
            let surface = if filling == Some(Filling::Door) && !v.edge {
                Surface::wood(palette::DOOR_RED, Grain::Y)
            } else {
                // The upright end of a gable roof is a wall.
                let kind = match piece.kind {
                    PieceKind::Roof if upright(piece, turn) => PieceKind::Wall,
                    kind => kind,
                };
                look(piece.material, kind, v.edge, outside, along)
            };
            m.vertex(p, n, surface);
        }
        m.indices.extend(piece.indices.iter().map(|i| i + base));
        set_number(&mut m, base as usize, number);
    }
    let plain = m.triangle_count() as u32;
    trim::trim(pieces, |number, bit| {
        let base = m.vertices.len();
        m.append(bit);
        set_number(&mut m, base, number);
    });
    (m, plain)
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

fn look(
    material: PieceMaterial,
    kind: PieceKind,
    edge: bool,
    outside: bool,
    along: Grain,
) -> Surface {
    use PieceKind::{Chimney, Floor, Footing, Post, Roof, Wall};
    use PieceMaterial::{Brick, Concrete, Glass, Metal, RoofTile, Stone, Wood};
    let raw = |c: Rgb| Surface::new(c, Material::Grit);
    match (material, kind) {
        (Wood, _) if edge => Surface::wood(palette::WOOD_LIGHT.shade(1.12), along),
        (Wood, Wall) if outside => Surface::new(palette::WALL_TEAL, Material::Boards),
        (Wood, Wall) => Surface::new(palette::WOOD_LIGHT, Material::Boards),
        (Wood, Roof) => Surface::new(palette::ROOF_BRICK, Material::Tiles),
        (Wood, Floor) => Surface::new(palette::WOOD_LIGHT.shade(0.9), Material::Boards),
        (Wood, Footing | Post | Chimney) => Surface::wood(palette::WOOD_DARK, along),
        (Brick, _) if edge => raw(palette::BRICK.shade(1.15)),
        (Brick, Wall) if !outside => Surface::paint(palette::INTERIOR_PAPER),
        (Brick, _) => Surface::new(palette::BRICK, Material::Bricks),
        (RoofTile, _) if edge => raw(palette::ROOF_BRICK.shade(1.1)),
        (RoofTile, _) => Surface::new(palette::ROOF_PLUM, Material::Tiles),
        (Stone, _) => raw(palette::PATH_STONE.shade(0.9)),
        (Concrete, _) => raw(palette::CONCRETE),
        (Glass, _) => Surface::new(palette::WINDOW_GLASS, Material::Shiny),
        (Metal, _) => Surface::new(palette::METAL, Material::Shiny),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
        let (m, _) = pieces(&vec![piece; 700]);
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
    fn grass_grows_only_on_top() {
        let turf = Turf::new((12.0, 12.0), (5.0, 4.0));
        let v = |y, up| SoilVertex {
            position: [6.0, y, 0.0],
            normal: [0.0, up, 0.0],
            soil: Soil::Clay,
        };
        let m = soil(
            &[v(0.0, 1.0), v(-1.0, 1.0), v(0.0, -1.0)],
            &[0, 1, 2],
            Some(&turf),
        );
        let kinds: Vec<u8> = m.vertices.iter().map(|v| v.info[0]).collect();
        let (soft, grit) = (Material::Soft as u8, Material::Grit as u8);
        assert_eq!(kinds, [soft, grit, grit]);
    }

    #[test]
    fn untouched_lawn_gets_fewer_triangles_that_face_up() {
        let turf = Turf::new((12.0, 12.0), (5.0, 4.0));
        let (n, step) = (16u32, 0.25);
        let mut vertices = Vec::new();
        let mut indices = Vec::new();
        for j in 0..=n {
            for i in 0..=n {
                vertices.push(SoilVertex {
                    position: [i as f32 * step, 0.0, j as f32 * step],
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
        // A hole keeps every triangle of the simulation.
        let dug = soil(&vertices, &indices[6..], Some(&turf));
        assert_eq!(dug.triangle_count(), indices.len() / 3 - 2);
    }
}
