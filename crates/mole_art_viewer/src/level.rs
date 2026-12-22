//! Level 1 as the simulation will hand it to `mole_render`: soil in chunks and a house in cracked
//! pieces. The digging and the fall here are fakes, only to see how they look.

use crate::terrain::carve;
use glam::{Quat, Vec3};
use mole_art::mesh::{Material, Rng, Surface};
use mole_art::palette;
use mole_art::soil::Soil;
use mole_levels::{Axis, House, Opening, Part, PartKind, Rules};
use mole_render::{PieceKind, PieceMaterial, PieceVertex, SoilVertex};

/// About the size of a piece, in metres.
const PIECE: f32 = 0.75;
const CELL: f32 = 0.2;
const CHUNKS: i32 = 4;

pub struct Slab {
    pub vertices: Vec<PieceVertex>,
    pub indices: Vec<u32>,
    pub position: Vec3,
    pub rotation: Quat,
    pub material: PieceMaterial,
    pub kind: PieceKind,
}

/// Every piece of a house, standing.
pub fn slabs(house: &House, rules: &Rules) -> Vec<Slab> {
    let mut rng = Rng::new(7);
    let mut out = Vec::new();
    for part in house.parts(rules) {
        let (min, max) = (Vec3::from(part.min), Vec3::from(part.max));
        match part.gable {
            Some(axis) => {
                for low_end in [true, false] {
                    let (at, turn, size) = slope(min, max, axis, low_end);
                    crack(&part, at, turn, size, &mut rng, &mut out);
                }
            }
            None => {
                let at = (min + max) * 0.5;
                crack(&part, at, Quat::IDENTITY, max - min, &mut rng, &mut out);
            }
        }
    }
    out
}

/// One side of a gable roof as a tilted plate: middle, rotation, size.
fn slope(min: Vec3, max: Vec3, axis: Axis, low_end: bool) -> (Vec3, Quat, Vec3) {
    let size = max - min;
    let side = if low_end { -1.0 } else { 1.0 };
    let run = match axis {
        Axis::X => size.x,
        Axis::Z => size.z,
    } * 0.5;
    let length = run.hypot(size.y) + 0.25;
    let tilt = size.y.atan2(run) * side;
    let middle = (min + max) * 0.5;
    match axis {
        Axis::X => (
            middle + Vec3::X * side * run * 0.5,
            Quat::from_rotation_z(-tilt),
            Vec3::new(length, 0.14, size.z),
        ),
        Axis::Z => (
            middle + Vec3::Z * side * run * 0.5,
            Quat::from_rotation_x(tilt),
            Vec3::new(size.x, 0.14, length),
        ),
    }
}

/// Splits a box into plates with crooked edges.
fn crack(part: &Part, at: Vec3, turn: Quat, size: Vec3, rng: &mut Rng, out: &mut Vec<Slab>) {
    let thin = if size.x <= size.y && size.x <= size.z {
        0
    } else if size.y <= size.z {
        1
    } else {
        2
    };
    // Right-handed: a x b points along the thin side.
    let (a, b) = ((thin + 1) % 3, (thin + 2) % 3);
    let hole = part.opening.map(|o| {
        let (wide, low, high) = match o {
            Opening::Door => (0.9, -0.5, 0.4),
            Opening::Window => (0.9, -0.1, 0.32),
        };
        let mut lo = Vec3::splat(-wide * 0.5);
        let mut hi = -lo;
        (lo.y, hi.y) = (low * size.y, high * size.y);
        (lo, hi)
    });
    let lines = |axis: usize| {
        let mut all = vec![-size[axis] * 0.5];
        if let Some((lo, hi)) = hole {
            all.extend([lo[axis], hi[axis]]);
        }
        all.push(size[axis] * 0.5);
        all.dedup_by(|x, y| (*x - *y).abs() < 0.05);
        let mut lines = vec![(all[0], true)];
        for pair in all.windows(2) {
            let n = ((pair[1] - pair[0]) / PIECE).round().max(1.0) as i32;
            for i in 1..=n {
                let k = i as f32 / n as f32;
                lines.push((pair[0] + (pair[1] - pair[0]) * k, i == n));
            }
        }
        lines
    };
    let (us, vs) = (lines(a), lines(b));
    let mut corners = Vec::new();
    for &(v, fixed_v) in &vs {
        for &(u, fixed_u) in &us {
            let shift = |fixed: bool, r: f32| if fixed { 0.0 } else { r * PIECE };
            corners.push((
                u + shift(fixed_u, rng.range(-0.25, 0.25)),
                v + shift(fixed_v, rng.range(-0.25, 0.25)),
            ));
        }
    }
    let half = size[thin] * 0.5;
    let point = |(u, v): (f32, f32), t: f32| {
        let mut p = Vec3::ZERO;
        (p[a], p[b], p[thin]) = (u, v, t);
        p
    };
    for j in 0..vs.len() - 1 {
        for i in 0..us.len() - 1 {
            let c = |x, y| corners[x + y * us.len()];
            let ring = [c(i, j), c(i + 1, j), c(i + 1, j + 1), c(i, j + 1)];
            let middle = ring.iter().fold(Vec3::ZERO, |m, p| m + point(*p, 0.0)) * 0.25;
            if hole.is_some_and(|(lo, hi)| {
                (lo[a]..hi[a]).contains(&middle[a]) && (lo[b]..hi[b]).contains(&middle[b])
            }) {
                continue;
            }
            // The four narrow sides show raw material, except on the outside of the part.
            let inside = [j > 0, i + 2 < us.len(), j + 2 < vs.len(), i > 0];
            let mut slab = Slab {
                vertices: Vec::new(),
                indices: Vec::new(),
                position: at + turn * middle,
                rotation: turn,
                material: material(&part.material),
                kind: kind(part.kind),
            };
            let mut face = |p: [Vec3; 4], edge: bool| {
                let base = slab.vertices.len() as u32;
                let normal = (p[1] - p[0]).cross(p[2] - p[0]).normalize_or_zero();
                slab.vertices.extend(p.map(|p| PieceVertex {
                    position: (p - middle).to_array(),
                    normal: normal.to_array(),
                    edge,
                }));
                slab.indices.extend([0, 1, 2, 0, 2, 3].map(|i| i + base));
            };
            face(ring.map(|p| point(p, half)), false);
            face([3, 2, 1, 0].map(|k: usize| point(ring[k], -half)), false);
            for (k, edge) in inside.into_iter().enumerate() {
                let (p, q) = (ring[k], ring[(k + 1) % 4]);
                let side = [(p, -half), (q, -half), (q, half), (p, half)];
                face(side.map(|(p, t)| point(p, t)), edge);
            }
            out.push(slab);
        }
    }
}

fn material(name: &str) -> PieceMaterial {
    match name {
        "brick" => PieceMaterial::Brick,
        "stone" => PieceMaterial::Stone,
        "concrete" => PieceMaterial::Concrete,
        "glass" => PieceMaterial::Glass,
        "metal" => PieceMaterial::Metal,
        "roof_tile" => PieceMaterial::RoofTile,
        _ => PieceMaterial::Wood,
    }
}

fn kind(kind: PartKind) -> PieceKind {
    match kind {
        PartKind::Footing => PieceKind::Footing,
        PartKind::Post => PieceKind::Post,
        PartKind::Floor => PieceKind::Floor,
        PartKind::Wall => PieceKind::Wall,
        PartKind::Roof => PieceKind::Roof,
        PartKind::Chimney => PieceKind::Chimney,
    }
}

/// The garden with a tunnel from the start to under the house.
pub fn soil(house: &House) -> Vec<(Vec<SoilVertex>, Vec<u32>)> {
    let half = house.ground.plot.map(|p| p * 0.5);
    let [x, z] = house.start;
    let path = [
        Vec3::new(x, 0.4, z),
        Vec3::new(x + 0.6, -1.5, z - 2.6),
        Vec3::new(-2.0, -1.9, 3.2),
        Vec3::new(-1.6, -1.3, 0.6),
        Vec3::new(1.5, -1.6, -0.8),
    ];
    let solid = |p: Vec3| {
        let dug = path.windows(2).fold(f32::MAX, |near, pair| {
            let (a, b) = (pair[0], pair[1]);
            let t = ((p - a).dot(b - a) / (b - a).length_squared()).clamp(0.0, 1.0);
            near.min((p - a.lerp(b, t)).length() - 0.95)
        });
        let claw = 0.07 * ((p.x * 5.1).sin() * (p.y * 4.7 + 1.0).sin() * (p.z * 5.6).sin());
        (dug + claw).min(-p.y)
    };
    let kind_at = |p: Vec3| {
        let p = p.with_y(p.y.min(-0.01)).to_array();
        match house.ground.soil_at(p) {
            Some("clay") => Soil::Clay,
            Some("sand") => Soil::Sand,
            Some("mud") => Soil::Mud,
            Some("gravel") => Soil::Gravel,
            Some("topsoil") => Soil::Topsoil,
            _ => Soil::Rock,
        }
    };
    let step = [half[0], half[1]].map(|h| h * 2.0 / CHUNKS as f32);
    let mut chunks = Vec::new();
    for j in 0..CHUNKS {
        for i in 0..CHUNKS {
            let min = Vec3::new(
                step[0] * i as f32 - half[0] - CELL,
                -4.0,
                step[1] * j as f32 - half[1] - CELL,
            );
            let max = Vec3::new(min.x + step[0] + CELL, 0.5, min.z + step[1] + CELL);
            let bare = Surface::new(palette::EYE_WHITE, Material::Grit);
            let mesh = carve(min, max, CELL, solid, |_| bare);
            let vertices = mesh
                .vertices
                .iter()
                .map(|v| SoilVertex {
                    position: v.position().to_array(),
                    normal: v.normal_vec().to_array(),
                    soil: kind_at(v.position()),
                })
                .collect();
            chunks.push((vertices, mesh.indices));
        }
    }
    chunks
}

/// Where a piece is `seconds` after the corner gives way.
pub fn fallen(slab: &Slab, number: usize, seconds: f32) -> (Vec3, Quat) {
    let delay = 0.35 * (slab.position.x + 3.0) + 0.12 * slab.position.y;
    let t = (seconds - delay).max(0.0);
    let floor = 0.12 + 0.3 * ((number * 29) % 7) as f32 / 7.0;
    if slab.position.y < floor {
        return (slab.position, slab.rotation);
    }
    let t = t.min(((slab.position.y - floor) / 5.5).sqrt());
    let n = number as f32;
    let spin = Vec3::new((n * 1.7).sin(), 0.3, (n * 2.3).cos()) * t * 1.6;
    let drift = slab.position.with_y(0.0) * 0.2 * t;
    (
        slab.position + drift - Vec3::Y * 5.5 * t * t,
        Quat::from_scaled_axis(spin) * slab.rotation,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_face_points_out_of_its_piece() {
        let campaign = mole_levels::campaign().unwrap();
        let slabs = slabs(&campaign.houses[0], &campaign.rules);
        assert!((60..400).contains(&slabs.len()), "{}", slabs.len());
        for slab in &slabs {
            for v in &slab.vertices {
                let out = Vec3::from(v.position).dot(Vec3::from(v.normal));
                assert!(out > 0.0, "{:?} {:?}", slab.position, v);
            }
        }
    }

    #[test]
    fn soil_changes_with_depth() {
        let campaign = mole_levels::campaign().unwrap();
        let chunks = soil(&campaign.houses[0]);
        let has = |s| chunks.iter().any(|(v, _)| v.iter().any(|v| v.soil == s));
        assert!(has(Soil::Topsoil) && has(Soil::Clay) && !has(Soil::Rock));
    }
}
