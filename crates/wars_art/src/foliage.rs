//! Loose leaves on trees and hedges near the eye, which break up their smooth outlines.

use crate::mesh::{Grow, Material, Mesh, Rng, Surface};
use crate::palette::Rgb;
use glam::Vec3;

/// Leaves stand out in full up to the first distance and are gone at the second, in metres.
pub const REACH: [f32; 2] = [9.0, 15.0];
/// On each square metre.
const COUNT: f32 = 46.0;
/// Length in metres.
const LONG: [f32; 2] = [0.09, 0.17];

/// Leaves for everything green in `mesh`. Each gets the number of the thing that it grows on, and
/// thing 0, the land beyond the fence, gets none.
pub fn leaves(mesh: &Mesh) -> Mesh {
    let mut out = Mesh::new();
    let mut rng = Rng::new(613);
    let mut due = 0.0;
    for t in mesh.indices.chunks_exact(3) {
        let corners = [0, 1, 2].map(|i| &mesh.vertices[t[i] as usize]);
        let info = corners[0].info;
        if info[0] != Material::Leaves as u8 || (info[1], info[3]) == (0, 0) {
            continue;
        }
        let [a, b, c] = corners.map(|v| v.position());
        due += (b - a).cross(c - a).length() * 0.5 * COUNT;
        while due >= 1.0 {
            due -= 1.0;
            let (mut s, mut r) = (rng.unit(), rng.unit());
            if s + r > 1.0 {
                (s, r) = (1.0 - s, 1.0 - r);
            }
            let share = [1.0 - s - r, s, r];
            let mix = |of: &dyn Fn(usize) -> Vec3| (0..3).map(|i| of(i) * share[i]).sum::<Vec3>();
            let at = mix(&|i| corners[i].position());
            let n = mix(&|i| corners[i].normal_vec()).normalize_or(Vec3::Y);
            let color = mix(&|i| Vec3::from_slice(&corners[i].color.map(f32::from)));
            let open = mix(&|i| Vec3::splat(f32::from(corners[i].color[3])));
            let first = out.vertices.len();
            leaf(&mut out, at, n, color, &mut rng);
            for v in &mut out.vertices[first..] {
                (v.info[1], v.info[3]) = (info[1], info[3]);
                v.color[3] = open.x as u8;
            }
        }
    }
    out
}

/// A folded leaf of two triangles that leans away from the surface. One sees it from both sides.
fn leaf(m: &mut Mesh, at: Vec3, n: Vec3, color: Vec3, rng: &mut Rng) {
    let flat = rng
        .jitter(1.0)
        .cross(n)
        .normalize_or(n.any_orthonormal_vector());
    let long = rng.range(LONG[0], LONG[1]);
    let (lean, wide) = (rng.range(0.25, 0.8), long * rng.range(0.26, 0.36));
    let way = (flat + n * lean).normalize();
    let side = way.cross(n).normalize_or(flat);
    let up = side.cross(way) * (wide * 0.45);
    let tone = rng.range(0.84, 1.26);
    let [r, g, b] = (color * tone).to_array().map(|c| c.min(255.0) as u8);
    let look = Surface::new(Rgb(r, g, b), Material::Leaves);
    let light = (n + flat * 0.35).normalize();
    let mut put = |p: Vec3, high: f32| {
        let i = m.vertex(at + p, light, look);
        m.vertices[i as usize].grow(Grow::Out, high + 0.02);
        i
    };
    let rise = way.dot(n).max(0.0) * long;
    let [foot, left, right, tip] = [
        put(Vec3::ZERO, 0.0),
        put(way * (long * 0.45) - side * wide + up, rise * 0.5 + 0.02),
        put(way * (long * 0.45) + side * wide + up, rise * 0.5 + 0.02),
        put(way * long, rise),
    ];
    m.tri(foot, tip, left);
    m.tri(foot, right, tip);
}
