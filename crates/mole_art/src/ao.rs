//! Soft contact shading worked out once at load and stored in the vertices, so
//! corners, eaves and tunnel ends look grounded at no cost per frame.

use crate::mesh::Mesh;
use glam::{IVec3, Vec3};

/// Writes occlusion into every vertex of `mesh`. `cell` is the grid size in
/// metres and `reach` how far to look; about 0.2 and 1.2 suit a house.
/// `strength` is 0 to 1.
pub fn bake(mesh: &mut Mesh, cell: f32, reach: f32, strength: f32) {
    let Some((lo, hi)) = mesh.bounds() else {
        return;
    };
    let lo = lo - Vec3::splat(cell * 1.5);
    let dim = ((hi - lo) / cell).ceil().as_ivec3() + IVec3::splat(2);
    let index = |c: IVec3| ((c.y * dim.z + c.z) * dim.x + c.x) as usize;
    let inside = |c: IVec3| c.cmpge(IVec3::ZERO).all() && c.cmplt(dim).all();
    let mut full = vec![false; (dim.x * dim.y * dim.z) as usize];
    for t in mesh.indices.chunks_exact(3) {
        let [a, b, c] = [0, 1, 2].map(|i| mesh.vertices[t[i] as usize].position());
        let longest = (b - a).length().max((c - a).length()).max((c - b).length());
        let n = (longest / (cell * 0.7)).ceil().max(1.0) as u32;
        for i in 0..=n {
            for j in 0..=(n - i) {
                let (u, v) = (i as f32 / n as f32, j as f32 / n as f32);
                let p = a + (b - a) * u + (c - a) * v;
                full[index(((p - lo) / cell).as_ivec3())] = true;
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
    let steps = (reach / cell).ceil() as u32;
    for v in &mut mesh.vertices {
        let n = v.normal_vec();
        let start = v.position() + n * cell * 1.3;
        let (mut open, mut total) = (0.0, 0.0);
        for d in dirs {
            let w = d.dot(n);
            if w <= 0.05 {
                continue;
            }
            total += w;
            let hit = (0..steps).find(|k| {
                let c = ((start + d * (cell * *k as f32) - lo) / cell)
                    .floor()
                    .as_ivec3();
                inside(c) && full[index(c)]
            });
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
