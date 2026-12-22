//! Turns a "how far into the soil am I" function into a smooth surface, to
//! preview dug tunnels. The game's own digging code replaces this.

use glam::{IVec3, Vec3};
use mole_art::Mesh;
use mole_art::mesh::Surface;

/// Naive surface nets over a box. `solid` is positive inside soil.
pub fn carve(
    min: Vec3,
    max: Vec3,
    cell: f32,
    solid: impl Fn(Vec3) -> f32,
    look: impl Fn(Vec3) -> Surface,
) -> Mesh {
    let n = ((max - min) / cell).ceil().as_ivec3() + IVec3::ONE;
    let at = |c: IVec3| (c.x + n.x * (c.y + n.y * c.z)) as usize;
    let pos = |c: IVec3| min + c.as_vec3() * cell;
    let mut field = vec![0.0f32; (n.x * n.y * n.z) as usize];
    for z in 0..n.z {
        for y in 0..n.y {
            for x in 0..n.x {
                let c = IVec3::new(x, y, z);
                field[at(c)] = solid(pos(c));
            }
        }
    }
    let mut mesh = Mesh::new();
    let mut ids = vec![u32::MAX; field.len()];
    let corner = |i: i32| IVec3::new(i & 1, (i >> 1) & 1, (i >> 2) & 1);
    for z in 0..n.z - 1 {
        for y in 0..n.y - 1 {
            for x in 0..n.x - 1 {
                let c = IVec3::new(x, y, z);
                let f: [f32; 8] = std::array::from_fn(|i| field[at(c + corner(i as i32))]);
                let (mut sum, mut count) = (Vec3::ZERO, 0.0);
                for a in 0..8 {
                    for axis in 0..3 {
                        let b = a | (1 << axis);
                        if b != a && (f[a] > 0.0) != (f[b] > 0.0) {
                            let t = f[a] / (f[a] - f[b]);
                            sum += corner(a as i32)
                                .as_vec3()
                                .lerp(corner(b as i32).as_vec3(), t);
                            count += 1.0;
                        }
                    }
                }
                if count > 0.0 {
                    let p = pos(c) + sum / count * cell;
                    let e = cell * 0.7;
                    let g = |d: Vec3| solid(p + d * e) - solid(p - d * e);
                    let normal = -Vec3::new(g(Vec3::X), g(Vec3::Y), g(Vec3::Z));
                    ids[at(c)] = mesh.vertex(p, normal, look(p));
                }
            }
        }
    }
    for z in 1..n.z - 1 {
        for y in 1..n.y - 1 {
            for x in 1..n.x - 1 {
                let c = IVec3::new(x, y, z);
                for (axis, u, v) in [
                    (IVec3::X, IVec3::Y, IVec3::Z),
                    (IVec3::Y, IVec3::Z, IVec3::X),
                    (IVec3::Z, IVec3::X, IVec3::Y),
                ] {
                    let (a, b) = (field[at(c)] > 0.0, field[at(c + axis)] > 0.0);
                    if a != b {
                        let q = [c - u - v, c - v, c, c - u].map(|c| ids[at(c)]);
                        if a {
                            mesh.quad(q[0], q[1], q[2], q[3]);
                        } else {
                            mesh.quad(q[3], q[2], q[1], q[0]);
                        }
                    }
                }
            }
        }
    }
    mesh
}

#[cfg(test)]
mod tests {
    use super::*;
    use mole_art::palette;

    #[test]
    fn hollow_faces_the_mole() {
        let look = |_| Surface::paint(palette::SOIL_TOPSOIL);
        let m = carve(
            Vec3::splat(-2.0),
            Vec3::splat(2.0),
            0.25,
            |p| p.length() - 1.0,
            look,
        );
        assert!(m.triangle_count() > 200);
        for t in m.indices.chunks_exact(3) {
            let [a, b, c] = [0, 1, 2].map(|i| m.vertices[t[i] as usize].position());
            assert!(
                (b - a).cross(c - a).dot(a) < 1e-6,
                "must face the hollow's centre"
            );
        }
    }
}
