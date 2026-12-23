//! A cheap copy of a model, for shadows and for people far away.

use std::collections::{HashMap, HashSet};

use std::ops::Range;

use glam::Vec3;

use crate::characters::Character;
use crate::mesh::{Mesh, Vertex};

/// Cubes for people: too coarse to look at from nearby. Faces need finer ones.
const FAR_CELL: f32 = 0.12;
const FACE_CELL: f32 = 0.08;

/// What corners must share before they become one: material, joint and grain, and then the first bits
/// of a colour.
type Key = fn(&Vertex) -> [u8; 7];
const LOOK: Key = |v| {
    let ([a, b, c, d], [red, green, blue, _]) = (v.info, v.color);
    [a, b, c, d, red >> 6, green >> 6, blue >> 6]
};
/// A shadow has no colour, so only the joint counts.
const DARK: Key = |v| [0, v.info[1], 0, v.info[3], 0, 0, 0];

/// A person for the distance.
pub fn far(person: &Character) -> Mesh {
    let mesh = &person.mesh;
    coarse_by(&mesh.vertices, &mesh.indices, LOOK, |v| {
        if person.in_head(v.info[1]) {
            FACE_CELL
        } else {
            FAR_CELL
        }
    })
}

/// Joins corners that lie in the same cube of `cell` metres and belong to the same joint and
/// about the same colour. Triangles that lose their area go away.
pub fn coarse(mesh: &Mesh, cell: f32) -> Mesh {
    coarse_by(&mesh.vertices, &mesh.indices, LOOK, |_| cell)
}

/// Throws nearly the same shadow as the triangles that `keep` wants, judged by their middle and
/// their highest corner. It has the wrong colours.
pub fn shadow(mesh: &Mesh, cell: f32, keep: impl Fn(Vec3, f32) -> bool) -> Mesh {
    let kept: Vec<u32> = mesh
        .indices
        .chunks_exact(3)
        .filter(|t| {
            let [a, b, c] = [t[0], t[1], t[2]].map(|i| mesh.vertices[i as usize].position());
            keep((a + b + c) / 3.0, a.y.max(b.y).max(c.y))
        })
        .flatten()
        .copied()
        .collect();
    let mut out = coarse_by(&mesh.vertices, &kept, DARK, |_| cell);
    // Parts that lay on top of each other often end up as the same triangle.
    let mut seen = HashSet::new();
    let all = std::mem::take(&mut out.indices);
    for t in all.chunks_exact(3) {
        let mut corners = [t[0], t[1], t[2]];
        corners.sort_unstable();
        if seen.insert(corners) {
            out.indices.extend(t);
        }
    }
    out
}

/// Adds a cheap copy of some triangles to the end of their own mesh. `part` counts indices.
pub fn add(mesh: &mut Mesh, part: Range<usize>, cell: f32) {
    let copy = coarse_by(&mesh.vertices, &mesh.indices[part], LOOK, |_| cell);
    mesh.append(&copy);
}

/// The size of the cubes may differ from joint to joint.
#[inline(never)]
fn coarse_by(
    vertices: &[Vertex],
    indices: &[u32],
    key: Key,
    cell: impl Fn(&Vertex) -> f32,
) -> Mesh {
    let mut out = Mesh::new();
    // The sum of places, the sum of normals and the count for each new corner.
    let mut sums: Vec<(Vec3, Vec3, f32)> = Vec::new();
    let mut found = HashMap::new();
    let mut number: HashMap<u32, u32> = HashMap::new();
    let mut corner = |i: u32| {
        *number.entry(i).or_insert_with(|| {
            let v = &vertices[i as usize];
            let cube = (v.position() / cell(v)).floor().as_ivec3();
            let i = *found.entry((cube, key(v))).or_insert_with(|| {
                out.vertices.push(*v);
                sums.push((Vec3::ZERO, Vec3::ZERO, 0.0));
                sums.len() - 1
            });
            sums[i].0 += v.position();
            sums[i].1 += v.normal_vec();
            sums[i].2 += 1.0;
            i as u32
        })
    };
    for t in indices.chunks_exact(3) {
        let [a, b, c] = [t[0], t[1], t[2]].map(&mut corner);
        if a != b && b != c && c != a {
            out.indices.extend([a, b, c]);
        }
    }
    for (v, (place, normal, n)) in out.vertices.iter_mut().zip(sums) {
        v.pos = (place / n).to_array();
        let n = normal.normalize_or(Vec3::Y) * 127.0;
        v.normal = [n.x as i8, n.y as i8, n.z as i8, 0];
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::characters::{Kind, build};

    #[test]
    fn people_get_much_cheaper_but_keep_their_size() {
        for kind in [
            Kind::Homeowner,
            Kind::Dog,
            Kind::Gardener,
            Kind::PestController,
            Kind::ResidentTall,
            Kind::ResidentSmall,
        ] {
            let person = build(kind);
            let (full, less) = (&person.mesh, far(&person));
            println!(
                "{kind:?}: {} of {}",
                less.triangle_count(),
                full.triangle_count()
            );
            let shadow = coarse(full, 0.15).triangle_count();
            println!("shadow {shadow}");
            assert!(
                less.triangle_count() * 5 / 2 < full.triangle_count(),
                "{kind:?}"
            );
            let (a, b) = (full.bounds().unwrap(), less.bounds().unwrap());
            assert!(a.0.distance(b.0) < 0.08 && a.1.distance(b.1) < 0.08);
        }
    }
}
