//! Cuts the boxes of a house into flat pieces with irregular, straight edges.

use mole_levels::{Axis, Opening, Part, PartKind};
use rapier3d::math::{Pose, Rotation, Vector};

use crate::random::random;

const ROOF_THICKNESS: f32 = 0.15;
const PANE_THICKNESS: f32 = 0.04;
/// Width of the box that stands in for a piece, against a box of the same area.
const SNUG: f32 = 0.9;
pub const DOOR_THICKNESS: f32 = 0.06;

/// A flat plate with a convex outline, lying in the local XY plane of `pose`.
#[derive(Clone, Debug)]
pub struct Slab {
    pub pose: Pose,
    /// Corners, anticlockwise seen from local +Z.
    pub outline: Vec<[f32; 2]>,
    pub thickness: f32,
    pub material: String,
    /// Slabs with the same number tend to stay together when a chunk breaks.
    pub cluster: u32,
}

impl Slab {
    pub fn area(&self) -> f32 {
        area_and_centre(&self.outline).0
    }

    pub fn volume(&self) -> f32 {
        self.area() * self.thickness
    }

    /// Distance from `point` to the slab, or 0 inside it. Exact enough near the faces.
    pub fn distance(&self, point: Vector) -> f32 {
        self.faces()
            .distance_below(f32::INFINITY, point)
            .unwrap_or(f32::INFINITY)
    }

    /// The planes around the slab, for measuring many distances to it.
    pub(crate) fn faces(&self) -> Faces {
        let next = self.outline.iter().cycle().skip(1);
        Faces {
            pose: self.pose,
            half: self.thickness / 2.0,
            sides: self
                .outline
                .iter()
                .zip(next)
                .map(|(&corner, b)| {
                    let edge = [b[0] - corner[0], b[1] - corner[1]];
                    let length = libm::hypotf(edge[0], edge[1]).max(1e-6);
                    Side {
                        corner,
                        edge,
                        length,
                    }
                })
                .collect(),
        }
    }

    /// Triangles for drawing, three corners each, anticlockwise from outside. Place them with
    /// the pose of the piece.
    pub fn mesh(&self) -> Vec<Corner> {
        let half = self.thickness / 2.0;
        let at = |p: [f32; 2], z: f32| Vector::new(p[0], p[1], z);
        let n = self.outline.len();
        let mut corners = Vec::with_capacity((n - 2) * 6 + n * 6);
        let mut push = |positions: &[Vector], normal: Vector, edge: bool| {
            corners.extend(positions.iter().map(|&position| Corner {
                position,
                normal,
                edge,
            }));
        };
        for i in 1..n - 1 {
            let (a, b, c) = (self.outline[0], self.outline[i], self.outline[i + 1]);
            push(&[at(a, half), at(b, half), at(c, half)], Vector::Z, false);
            push(
                &[at(a, -half), at(c, -half), at(b, -half)],
                -Vector::Z,
                false,
            );
        }
        for (i, &a) in self.outline.iter().enumerate() {
            let b = self.outline[(i + 1) % n];
            let normal = Vector::new(b[1] - a[1], a[0] - b[0], 0.0).normalize_or_zero();
            let (p, q, r, s) = (at(a, -half), at(b, -half), at(b, half), at(a, half));
            push(&[p, q, r, p, r, s], normal, true);
        }
        corners
    }

    /// Half sizes of the box that stands in for the slab in the physics.
    pub fn half_size(&self) -> Vector {
        let mut half = [0.0f32; 2];
        for p in &self.outline {
            half = [half[0].max(p[0].abs()), half[1].max(p[1].abs())];
        }
        // Shrink the bounding box to below the true area, so that neighbours hardly overlap.
        // Boxes that start inside each other push each other away when they come loose.
        let shrink = (self.area() / (4.0 * half[0] * half[1])).sqrt().min(1.0) * SNUG;
        Vector::new(half[0] * shrink, half[1] * shrink, self.thickness / 2.0)
    }
}

/// One corner of a triangle, in the local space of the slab.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Corner {
    pub position: Vector,
    pub normal: Vector,
    /// On the narrow side of the slab, where broken material shows.
    pub edge: bool,
}

/// A box of one material, before it is cut into pieces.
struct Block {
    min: Vector,
    max: Vector,
    material: String,
}

/// Cuts one part of a house into pieces about `size` metres across.
pub fn cut(index: usize, parts: &[Part], size: f32) -> Vec<Slab> {
    let part = &parts[index];
    let mut slabs = Vec::new();
    if let (PartKind::Roof, Some(axis)) = (part.kind, part.gable) {
        for plate in gable_roof(part, axis, parts) {
            shatter(&plate, size, index, &mut slabs);
        }
        return slabs;
    }
    for block in with_opening(part) {
        shatter(&plate(&block), size, index, &mut slabs);
    }
    slabs
}

/// Splits a wall round its door or window, and fills the hole with a door or a pane.
fn with_opening(part: &Part) -> Vec<Block> {
    let (min, max) = (Vector::from(part.min), Vector::from(part.max));
    let whole = Block {
        min,
        max,
        material: part.material.clone(),
    };
    let Some(opening) = part.opening else {
        return vec![whole];
    };
    let size = max - min;
    let (along, across) = if size.x > size.z { (0, 2) } else { (2, 0) };
    if size[along] < 1.4 {
        return vec![whole];
    }
    let middle = f32::midpoint(min[along], max[along]);
    let (half, low, high, thickness, material) = match opening {
        Opening::Door | Opening::Passage => (
            0.5,
            min.y,
            (min.y + 2.0).min(max.y - 0.2),
            DOOR_THICKNESS,
            "wood",
        ),
        Opening::Window => {
            let half = (size[along] * 0.22).min(0.8);
            (
                half,
                min.y + size.y * 0.33,
                min.y + size.y * 0.78,
                PANE_THICKNESS,
                "glass",
            )
        }
    };
    let mut blocks = Vec::new();
    let mut push = |a: [f32; 2], y: [f32; 2]| {
        if a[1] - a[0] > 0.02 && y[1] - y[0] > 0.02 {
            let (mut lo, mut hi) = (min, max);
            (lo[along], hi[along], lo.y, hi.y) = (a[0], a[1], y[0], y[1]);
            blocks.push(Block {
                min: lo,
                max: hi,
                material: part.material.clone(),
            });
        }
    };
    push([min[along], middle - half], [min.y, max.y]);
    push([middle + half, max[along]], [min.y, max.y]);
    push([middle - half, middle + half], [min.y, low]);
    push([middle - half, middle + half], [high, max.y]);
    if opening == Opening::Passage {
        return blocks;
    }
    let (mut lo, mut hi) = (min, max);
    let centre = f32::midpoint(min[across], max[across]);
    (lo[along], hi[along], lo.y, hi.y) = (middle - half, middle + half, low, high);
    (lo[across], hi[across]) = (centre - thickness / 2.0, centre + thickness / 2.0);
    blocks.push(Block {
        min: lo,
        max: hi,
        material: material.into(),
    });
    blocks
}

/// Lays a box flat: its thinnest side becomes the thickness of the slab.
fn plate(block: &Block) -> Slab {
    let size = block.max - block.min;
    let thin = (0..3)
        .min_by(|a, b| size[*a].total_cmp(&size[*b]))
        .expect("three axes");
    let axis = |i: usize| {
        let mut v = Vector::ZERO;
        v[i % 3] = 1.0;
        v
    };
    let (u, v, n) = (axis(thin + 1), axis(thin + 2), axis(thin));
    let half = [size.dot(u) / 2.0, size.dot(v) / 2.0];
    Slab {
        pose: frame((block.min + block.max) / 2.0, u, v, n),
        outline: vec![
            [-half[0], -half[1]],
            [half[0], -half[1]],
            [half[0], half[1]],
            [-half[0], half[1]],
        ],
        thickness: size[thin],
        material: block.material.clone(),
        cluster: 0,
    }
}

fn frame(centre: Vector, u: Vector, v: Vector, n: Vector) -> Pose {
    Pose::from_parts(
        centre,
        Rotation::from_mat3(&rapier3d::math::Matrix::from_cols(u, v, n)),
    )
}

/// Two sloping plates, and a triangle of wall where the roof ends.
fn gable_roof(part: &Part, axis: Axis, parts: &[Part]) -> Vec<Slab> {
    let (min, max) = (Vector::from(part.min), Vector::from(part.max));
    let (slope, along) = match axis {
        Axis::X => (0, 2),
        Axis::Z => (2, 0),
    };
    let middle = f32::midpoint(min[slope], max[slope]);
    let length = max[along] - min[along];
    let point = |s: f32, y: f32| {
        let mut p = Vector::ZERO;
        (p[slope], p.y, p[along]) = (s, y, f32::midpoint(min[along], max[along]));
        p
    };
    let mut plates = Vec::new();
    for eave in [min[slope], max[slope]] {
        let (low, high) = (point(eave, min.y), point(middle, max.y));
        let up = high - low;
        let u = up.normalize();
        let mut w = Vector::ZERO;
        w[along] = 1.0;
        let n = u.cross(w);
        let half = [up.length() / 2.0, length / 2.0];
        plates.push(Slab {
            pose: frame((low + high) / 2.0, u, w, n),
            outline: vec![
                [-half[0], -half[1]],
                [half[0], -half[1]],
                [half[0], half[1]],
                [-half[0], half[1]],
            ],
            thickness: ROOF_THICKNESS,
            material: part.material.clone(),
            cluster: 0,
        });
    }
    let touches = |other: &Part, end: f32| {
        other.kind == PartKind::Roof
            && other.min[slope] < max[slope]
            && other.max[slope] > min[slope]
            && (other.min[1] - min.y).abs() < 0.05
            && ((other.min[along] - end).abs() < 0.02 || (other.max[along] - end).abs() < 0.02)
    };
    let wall = parts.iter().find(|p| {
        p.kind == PartKind::Wall
            && (p.max[1] - min.y).abs() < 0.05
            && (0..3).all(|i| p.min[i] < max[i] + 0.05 && p.max[i] > min[i] - 0.05)
    });
    let Some(wall) = wall else { return plates };
    let thickness = (wall.max[0] - wall.min[0]).min(wall.max[2] - wall.min[2]);
    for (end, inward) in [(min[along], 1.0), (max[along], -1.0)] {
        if parts
            .iter()
            .filter(|p| !std::ptr::eq(*p, part))
            .any(|p| touches(p, end))
        {
            continue;
        }
        let mut centre = point(middle, min.y);
        centre[along] = end + inward * thickness / 2.0;
        let (mut u, mut n) = (Vector::ZERO, Vector::ZERO);
        u[slope] = 1.0;
        n[along] = 1.0;
        let v = Vector::Y;
        if u.cross(v).dot(n) < 0.0 {
            n = -n;
        }
        let half = (max[slope] - min[slope]) / 2.0;
        plates.push(Slab {
            pose: frame(centre, u, v, n),
            outline: vec![[-half, 0.0], [half, 0.0], [0.0, max.y - min.y]],
            thickness,
            material: wall.material.clone(),
            cluster: 0,
        });
    }
    plates
}

/// Cuts a plate into cells around scattered points.
fn shatter(plate: &Slab, size: f32, seed: usize, out: &mut Vec<Slab>) {
    let bound = |i: usize| {
        let values = plate.outline.iter().map(|p| p[i]);
        (
            values.clone().fold(f32::INFINITY, f32::min),
            values.fold(f32::NEG_INFINITY, f32::max),
        )
    };
    let (lo, hi): (Vec<f32>, Vec<f32>) = (0..2).map(bound).unzip();
    let count = [0, 1].map(|i| ((hi[i] - lo[i]) / size).round().max(1.0));
    let salt = out.len() as i32 * 31 + seed as i32 * 977;
    let mut seeds = Vec::new();
    for row in 0..count[1] as i32 {
        for column in 0..count[0] as i32 {
            // Every other row is shifted, like bricks, so cracks do not run straight through.
            let shift = if row % 2 == 0 { -0.12 } else { 0.12 };
            let jitter = |axis| (random(column + salt, row, axis) - 0.5) * 0.55;
            seeds.push((
                [
                    lo[0] + (column as f32 + 0.5 + shift + jitter(1)) / count[0] * (hi[0] - lo[0]),
                    lo[1] + (row as f32 + 0.5 + jitter(2)) / count[1] * (hi[1] - lo[1]),
                ],
                (salt + (row / 2) * 64 + (column + row / 2 % 2) / 2).cast_unsigned(),
            ));
        }
    }
    for (i, (seed, cluster)) in seeds.iter().enumerate() {
        let mut outline = plate.outline.clone();
        for (j, (other, _)) in seeds.iter().enumerate() {
            if i != j && !outline.is_empty() {
                outline = nearer_side(&outline, *seed, *other);
            }
        }
        if outline.len() < 3 {
            continue;
        }
        let (area, centre) = area_and_centre(&outline);
        if area < 1e-3 {
            continue;
        }
        for p in &mut outline {
            *p = [p[0] - centre[0], p[1] - centre[1]];
        }
        let middle = plate
            .pose
            .transform_point(Vector::new(centre[0], centre[1], 0.0));
        out.push(Slab {
            pose: Pose::from_parts(middle, plate.pose.rotation),
            outline,
            cluster: *cluster,
            ..plate.clone()
        });
    }
}

/// The part of a convex outline that is nearer to `a` than to `b`.
fn nearer_side(outline: &[[f32; 2]], a: [f32; 2], b: [f32; 2]) -> Vec<[f32; 2]> {
    let side = |p: [f32; 2]| {
        (p[0] - f32::midpoint(a[0], b[0])) * (a[0] - b[0])
            + (p[1] - f32::midpoint(a[1], b[1])) * (a[1] - b[1])
    };
    let mut kept = Vec::with_capacity(outline.len() + 1);
    for (i, &p) in outline.iter().enumerate() {
        let q = outline[(i + 1) % outline.len()];
        let (sp, sq) = (side(p), side(q));
        if sp >= 0.0 {
            kept.push(p);
        }
        if (sp >= 0.0) != (sq >= 0.0) {
            let t = sp / (sp - sq);
            kept.push([p[0] + (q[0] - p[0]) * t, p[1] + (q[1] - p[1]) * t]);
        }
    }
    kept
}

fn area_and_centre(outline: &[[f32; 2]]) -> (f32, [f32; 2]) {
    let (mut twice, mut x, mut y) = (0.0, 0.0, 0.0);
    for (i, a) in outline.iter().enumerate() {
        let b = outline[(i + 1) % outline.len()];
        let cross = a[0] * b[1] - b[0] * a[1];
        twice += cross;
        x += (a[0] + b[0]) * cross;
        y += (a[1] + b[1]) * cross;
    }
    let scale = 1.0 / (3.0 * twice).max(1e-9);
    (twice / 2.0, [x * scale, y * scale])
}

/// The planes around a [`Slab`].
pub(crate) struct Faces {
    pose: Pose,
    half: f32,
    sides: Vec<Side>,
}

struct Side {
    corner: [f32; 2],
    edge: [f32; 2],
    length: f32,
}

impl Faces {
    /// Distance from `point` to the slab, or 0 inside it. Exact enough near the faces. None if it
    /// is `limit` or more, which most points turn out to be after one or two planes.
    pub fn distance_below(&self, limit: f32, point: Vector) -> Option<f32> {
        let p = self.pose.inverse_transform_point(point);
        let mut out = (p.z.abs() - self.half).max(0.0);
        if out >= limit {
            return None;
        }
        for Side {
            corner,
            edge,
            length,
        } in &self.sides
        {
            // Positive on the right of an anticlockwise edge, which is outside.
            let side = (edge[1] * (p.x - corner[0]) - edge[0] * (p.y - corner[1])) / length;
            if side >= limit {
                return None;
            }
            out = out.max(side);
        }
        Some(out)
    }

    pub fn contains(&self, point: Vector) -> bool {
        self.distance_below(f32::INFINITY, point) == Some(0.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn plain(min: [f32; 3], max: [f32; 3], opening: Option<Opening>) -> Part {
        Part {
            id: "test".into(),
            kind: PartKind::Wall,
            material: "wood".into(),
            min,
            max,
            opening,
            gable: None,
            on_soil: false,
        }
    }

    #[test]
    fn pieces_fill_the_whole_wall() {
        for max in [[4.0, 2.4, 0.1], [0.1, 2.4, 4.0], [4.0, 0.2, 3.0]] {
            let pieces = cut(0, &[plain([0.0; 3], max, None)], 0.6);
            let volume: f32 = pieces.iter().map(Slab::volume).sum();
            assert!(pieces.len() > 10);
            assert!(
                (volume - max.iter().product::<f32>()).abs() < 1e-3,
                "{volume}"
            );
        }
    }

    #[test]
    fn window_gets_a_glass_pane_and_no_wall_behind_it() {
        let pieces = cut(
            0,
            &[plain([0.0; 3], [4.0, 2.4, 0.1], Some(Opening::Window))],
            0.6,
        );
        let middle = Vector::new(2.0, 1.3, 0.05);
        let hit: Vec<_> = pieces
            .iter()
            .filter(|s| s.faces().contains(middle))
            .collect();
        assert!(!hit.is_empty() && hit.iter().all(|s| s.material == "glass"));
    }

    #[test]
    fn mesh_encloses_the_volume_of_the_slab() {
        for slab in cut(0, &[plain([1.0, 0.0, 2.0], [5.0, 2.4, 2.1], None)], 0.6) {
            let mesh = slab.mesh();
            let volume: f32 = mesh
                .chunks(3)
                .map(|t| t[0].position.dot(t[1].position.cross(t[2].position)) / 6.0)
                .sum();
            assert!((volume - slab.volume()).abs() < 1e-4, "{volume}");
            for t in mesh.chunks(3) {
                let face = (t[1].position - t[0].position).cross(t[2].position - t[0].position);
                assert!(face.dot(t[0].normal) >= 0.0);
            }
        }
    }

    #[test]
    fn distance_is_zero_inside_and_grows_outside() {
        let pieces = cut(0, &[plain([0.0; 3], [1.0, 1.0, 0.2], None)], 2.0);
        assert_eq!(pieces.len(), 1);
        let faces = pieces[0].faces();
        let distance = |x, y, z| faces.distance_below(0.4, Vector::new(x, y, z));
        assert_eq!(distance(0.5, 0.5, 0.1), Some(0.0));
        assert!((distance(0.5, 1.3, 0.1).unwrap() - 0.3).abs() < 1e-4);
        assert!((distance(0.5, 0.5, 0.5).unwrap() - 0.3).abs() < 1e-4);
        assert_eq!(distance(0.5, 1.5, 0.1), None, "beyond the limit");
        assert!((pieces[0].distance(Vector::new(0.5, 1.5, 0.1)) - 0.5).abs() < 1e-4);
    }
}
