//! Soft contact shading worked out once at load and stored in the vertices, so
//! corners, eaves and tunnel ends look grounded at no cost per frame.

use crate::mesh::Mesh;
use glam::{UVec3, Vec3};

/// Writes occlusion into every vertex of `mesh`. `cell` is the grid size in
/// metres and `reach` how far to look; about 0.2 and 1.2 suit a house.
/// `strength` is 0 to 1.
pub fn bake(mesh: &mut Mesh, cell: f32, reach: f32, strength: f32) {
    let Some((lo, hi)) = mesh.bounds() else {
        return;
    };
    let steps = (reach / cell).ceil() as usize;
    // The empty edge is as wide as a ray is long, so that no ray leaves the grid.
    let edge = steps as f32 + 2.5;
    let dim = ((hi - lo) / cell).ceil().as_uvec3() + UVec3::splat(2 * steps as u32 + 6);
    let (up, back) = ((dim.x * dim.z) as usize, dim.x as usize);
    let in_grid = |p: Vec3| (p - lo) / cell + Vec3::splat(edge);
    let index = |p: Vec3| p.y as usize * up + p.z as usize * back + p.x as usize;
    let mut full = vec![false; up * dim.y as usize];
    for t in mesh.indices.chunks_exact(3) {
        let [a, b, c] = [0, 1, 2].map(|i| in_grid(mesh.vertices[t[i] as usize].position()));
        let (ab, ac) = (b - a, c - a);
        let longest = ab.length().max(ac.length()).max((c - b).length());
        let n = (longest / 0.7).ceil().max(1.0) as u32;
        let part = 1.0 / n as f32;
        for i in 0..=n {
            for j in 0..=(n - i) {
                full[index(a + ab * (i as f32 * part) + ac * (j as f32 * part))] = true;
            }
        }
    }
    const RAYS: usize = 20;
    let dirs: [Vec3; RAYS] = std::array::from_fn(|i| {
        let y = 1.0 - (2 * i + 1) as f32 / RAYS as f32;
        let (s, c) = (i as f32 * 2.399_963).sin_cos();
        let r = (1.0 - y * y).sqrt();
        Vec3::new(r * c, y, r * s)
    });
    for v in &mut mesh.vertices {
        let n = v.normal_vec();
        let start = in_grid(v.position()) + n * 1.3;
        let (mut open, mut total) = (0.0, 0.0);
        for d in dirs {
            let w = d.dot(n);
            if w <= 0.05 {
                continue;
            }
            total += w;
            let hit = (0..steps).find(|k| full[index(start + d * *k as f32)]);
            open += w * hit.map_or(1.0, |k| k as f32 / steps as f32 * 0.8);
        }
        let ao = 1.0 - strength * (1.0 - open / total.max(1e-3));
        v.color[3] = (ao.clamp(0.0, 1.0) * 255.0) as u8;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mesh::Surface;
    use crate::palette;

    #[test]
    fn ground_under_a_block_is_darker() {
        let s = Surface::paint(palette::GRASS);
        let mut m = Mesh::new();
        for (x, n) in [(0.0, Vec3::Y), (8.0, Vec3::Y)] {
            m.vertex(Vec3::new(x, 0.0, 0.0), n, s);
        }
        m.block(Vec3::new(0.0, 0.9, 0.0), Vec3::new(3.0, 0.4, 3.0), 0.05, s);
        bake(&mut m, 0.2, 1.2, 1.0);
        let [under, open] = [0, 1].map(|i| m.vertices[i].color[3]);
        assert!(under < 160 && open == 255, "{under} {open}");
    }
}
