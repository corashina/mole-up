//! Soft contact shading worked out once at load and stored in the vertices, so
//! corners, eaves and tunnel ends look grounded at no cost per frame.

use crate::mesh::Mesh;
use glam::{IVec3, UVec3, Vec3, Vec3A};

/// Writes occlusion into every vertex of `mesh`. `cell` is the grid size in
/// metres and `reach` how far to look; about 0.2 and 1.2 suit a house.
/// `strength` is 0 to 1.
pub fn bake(mesh: &mut Mesh, cell: f32, reach: f32, strength: f32) {
    Baker::new(mesh, cell, reach, strength).bake(mesh, usize::MAX);
}

const RAYS: usize = 20;
/// Places in the grid are counted in parts of a cell: this many bits of them. Turning a fraction
/// into a cell for each step of a ray would take longer than all the rest.
const ONE_BITS: i32 = 16;
const ONE: f32 = (1 << ONE_BITS) as f32;

/// Does the same as [`bake`] in parts, for a large mesh.
pub struct Baker {
    /// Lowest corner of the mesh, and its place in the grid along each axis.
    lo: Vec3,
    edge: f32,
    cell: f32,
    strength: f32,
    /// Distances to the next cell along z and along y.
    back: usize,
    up: usize,
    /// Cells with a surface in them.
    full: Vec<bool>,
    dirs: [Vec3; RAYS],
    /// Where each ray is after each step.
    steps: usize,
    places: Vec<IVec3>,
    /// The next vertex.
    next: usize,
}

impl Baker {
    /// Takes the same values as [`bake`].
    pub fn new(mesh: &Mesh, cell: f32, reach: f32, strength: f32) -> Self {
        let (lo, hi) = mesh.bounds().unwrap_or_default();
        let steps = (reach / cell).ceil() as usize;
        let dim = ((hi - lo) / cell).ceil().as_uvec3() + UVec3::splat(2 * steps as u32 + 6);
        let dirs = std::array::from_fn(|i| {
            let y = 1.0 - (2 * i + 1) as f32 / RAYS as f32;
            let (s, c) = (i as f32 * 2.399_963).sin_cos();
            let r = (1.0 - y * y).sqrt();
            Vec3::new(r * c, y, r * s)
        });
        let ray = |d: Vec3| (0..steps).map(move |k| fixed(d * k as f32));
        let mut new = Self {
            lo,
            // The empty edge is as wide as a ray is long, so that no ray leaves the grid.
            edge: steps as f32 + 2.5,
            cell,
            strength,
            back: dim.x as usize,
            up: (dim.x * dim.z) as usize,
            full: vec![false; (dim.x * dim.y * dim.z) as usize],
            dirs,
            steps,
            places: dirs.into_iter().flat_map(ray).collect(),
            next: 0,
        };
        new.fill(mesh);
        new
    }

    fn in_grid(&self, p: Vec3) -> Vec3 {
        (p - self.lo) / self.cell + Vec3::splat(self.edge)
    }

    fn index(&self, p: IVec3) -> usize {
        let p = p >> ONE_BITS;
        p.y as usize * self.up + p.z as usize * self.back + p.x as usize
    }

    fn fill(&mut self, mesh: &Mesh) {
        // Large triangles have many points. Whole numbers in a float make one step of this sum.
        let steps = Vec3A::new(1.0, self.up as f32, self.back as f32);
        for t in mesh.indices.chunks_exact(3) {
            let at = |i: u32| Vec3A::from(self.in_grid(mesh.vertices[i as usize].position()));
            let [a, b, c] = [at(t[0]), at(t[1]), at(t[2])];
            let (ab, ac) = (b - a, c - a);
            let longest = ab.length().max(ac.length()).max((c - b).length());
            let n = (longest / 0.7).ceil().max(1.0) as u32;
            let part = 1.0 / n as f32;
            for i in 0..=n {
                for j in 0..=(n - i) {
                    let p = a + ab * (i as f32 * part) + ac * (j as f32 * part);
                    self.full[p.floor().dot(steps) as usize] = true;
                }
            }
        }
    }

    /// Shades the next `count` vertices. The mesh must be the one from the start. Returns whether
    /// any are left.
    pub fn bake(&mut self, mesh: &mut Mesh, count: usize) -> bool {
        // The rays that leave a surface, with their weight. Corners of one face follow each other.
        let mut rays: Vec<(&[IVec3], f32)> = Vec::with_capacity(RAYS);
        let mut total = 0.0;
        let mut last = None;
        let end = self.next.saturating_add(count).min(mesh.vertices.len());
        for v in &mut mesh.vertices[self.next..end] {
            let n = v.normal_vec();
            if last != Some(v.normal) {
                last = Some(v.normal);
                let weights = self.dirs.iter().map(|d| d.dot(n));
                rays.clear();
                rays.extend(self.places.chunks(self.steps).zip(weights));
                rays.retain(|(_, w)| *w > 0.05);
                total = rays.iter().map(|(_, w)| w).sum();
            }
            let start = fixed(self.in_grid(v.position()) + n * 1.3);
            let mut open = 0.0;
            for (places, w) in &rays {
                let hit = places
                    .iter()
                    .position(|&p| self.full[self.index(start + p)]);
                open += w * hit.map_or(1.0, |k| k as f32 / self.steps as f32 * 0.8);
            }
            let ao = 1.0 - self.strength * (1.0 - open / f32::max(total, 1e-3));
            v.color[3] = (ao.clamp(0.0, 1.0) * 255.0) as u8;
        }
        self.next = end;
        end < mesh.vertices.len()
    }
}

fn fixed(p: Vec3) -> IVec3 {
    (p * ONE).as_ivec3()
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

        let mut parts = m.clone();
        let mut baker = Baker::new(&parts, 0.2, 1.2, 1.0);
        while baker.bake(&mut parts, 7) {}
        assert!(parts == m, "in parts it comes out the same");
    }
}
