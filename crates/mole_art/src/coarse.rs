//! A cheap copy of a model, for shadows and for people far away.

use std::collections::HashMap;

use glam::Vec3;

use crate::characters::Character;
use crate::mesh::{Mesh, Vertex};

/// Cubes for people: too coarse to look at from nearby. Faces need finer ones.
const FAR_CELL: f32 = 0.12;
const FACE_CELL: f32 = 0.08;

/// A person for the distance.
pub fn far(person: &Character) -> Mesh {
    coarse_by(&person.mesh, |v| {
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
    coarse_by(mesh, |_| cell)
}

/// The size of the cubes may differ from joint to joint.
#[inline(never)]
fn coarse_by(mesh: &Mesh, cell: impl Fn(&Vertex) -> f32) -> Mesh {
    let mut out = Mesh::new();
    // The sum of places, the sum of normals and the count for each new corner.
    let mut sums: Vec<(Vec3, Vec3, f32)> = Vec::new();
    let mut found = HashMap::new();
    let number: Vec<u32> = mesh
        .vertices
        .iter()
        .map(|v| {
            let cube = (v.position() / cell(v)).floor().as_ivec3();
            let [r, g, b] = [0, 1, 2].map(|c| v.color[c] >> 6);
            let i = *found.entry((cube, v.info, [r, g, b])).or_insert_with(|| {
                out.vertices.push(*v);
                sums.push((Vec3::ZERO, Vec3::ZERO, 0.0));
                sums.len() - 1
            });
            sums[i].0 += v.position();
            sums[i].1 += v.normal_vec();
            sums[i].2 += 1.0;
            i as u32
        })
        .collect();
    for (v, (place, normal, n)) in out.vertices.iter_mut().zip(sums) {
        v.pos = (place / n).to_array();
        let n = normal.normalize_or(Vec3::Y) * 127.0;
        v.normal = [n.x as i8, n.y as i8, n.z as i8, 0];
    }
    for t in mesh.indices.chunks_exact(3) {
        let [a, b, c] = [t[0], t[1], t[2]].map(|i| number[i as usize]);
        if a != b && b != c && c != a {
            out.tri(a, b, c);
        }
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
