//! Small solid shapes shared by the house and garden models. They cost fewer
//! triangles than `Mesh::hexa` because hidden faces are left out.

use crate::mesh::{Mesh, Surface};
use glam::Vec3;

/// Repeatable noise from 0 to 1. Neighbouring pieces use it to agree on a
/// ragged shared edge without talking to each other.
#[inline(never)]
pub fn noise(seed: u32, a: i32, b: i32) -> f32 {
    let mut h = seed ^ (a as u32).wrapping_mul(0x9E37_79B1) ^ (b as u32).wrapping_mul(0x85EB_CA77);
    h = (h ^ (h >> 15)).wrapping_mul(0x2C1B_3C6D);
    h = (h ^ (h >> 12)).wrapping_mul(0x297A_2D39);
    ((h ^ (h >> 15)) >> 8) as f32 / 16_777_216.0
}

fn toward(a: Vec3, b: Vec3, by: f32) -> Vec3 {
    let d = b - a;
    d.normalize_or_zero() * by.min(d.length() * 0.45)
}

/// Soft-edged block without a back (18 triangles): boards, tiles, stones and
/// bricks that sit on something. `front` is counter-clockwise from outside and
/// `back` holds the matching rear corners.
#[inline(never)]
pub fn lid(m: &mut Mesh, front: [Vec3; 4], back: [Vec3; 4], bevel: f32, s: Surface) {
    lid_sides(m, front, back, bevel, s, 4);
}

/// Like [`lid`], with only the first `sides` of its bottom, right, top and left
/// edges. Rotate the corners to choose which one to leave out.
#[inline(never)]
pub fn lid_sides(
    m: &mut Mesh,
    front: [Vec3; 4],
    back: [Vec3; 4],
    bevel: f32,
    s: Surface,
    sides: usize,
) {
    let n = (front[2] - front[0]).cross(front[3] - front[1]);
    let f: [u32; 4] = std::array::from_fn(|k| {
        let (p, a, b) = (front[k], front[(k + 1) % 4], front[(k + 3) % 4]);
        m.vertex(p + toward(p, a, bevel) + toward(p, b, bevel), n, s)
    });
    // Long pieces get a middle, so that dark corners do not spread along them.
    let long = (front[1] - front[0]).length() > 1.0;
    let mid = |m: &mut Mesh, a: u32, b: u32| {
        let (p, q) = (m.vertices[a as usize], m.vertices[b as usize]);
        m.vertex(
            (p.position() + q.position()) * 0.5,
            p.normal_vec() + q.normal_vec(),
            s,
        )
    };
    let (low, high) = if long {
        (mid(m, f[0], f[1]), mid(m, f[3], f[2]))
    } else {
        (0, 0)
    };
    if long {
        m.quad(f[0], low, high, f[3]);
        m.quad(low, f[1], f[2], high);
    } else {
        m.quad(f[0], f[1], f[2], f[3]);
    }
    for k in 0..sides {
        let j = (k + 1) % 4;
        let side = (back[k] - front[k]).cross(back[j] - front[k]);
        let a = m.vertex(front[k] + toward(front[k], back[k], bevel), side, s);
        let b = m.vertex(front[j] + toward(front[j], back[j], bevel), side, s);
        let (c, d) = (m.vertex(back[k], side, s), m.vertex(back[j], side, s));
        if long && k % 2 == 0 {
            let (e, inner) = (mid(m, a, b), if k == 0 { low } else { high });
            m.quad(f[k], a, e, inner);
            m.quad(inner, e, b, f[j]);
        } else {
            m.quad(f[k], a, b, f[j]);
        }
        m.quad(a, c, d, b);
    }
}

/// Sharp closed slab (12 triangles) with its own front, back and edge surface.
#[inline(never)]
pub fn slab(
    m: &mut Mesh,
    front: [Vec3; 4],
    back: [Vec3; 4],
    sf: Surface,
    sb: Surface,
    edge: Surface,
) {
    m.panel(front, sf);
    m.panel([back[1], back[0], back[3], back[2]], sb);
    for k in 0..4 {
        let j = (k + 1) % 4;
        m.panel([front[k], back[k], back[j], front[j]], edge);
    }
}

/// Soft-edged timber along a path: beams, planks, trim and (closed) rings.
/// `depth` is the direction in which the `size.1` side points. Costs 16
/// triangles per step plus 12 for the two ends, and bends well.
#[allow(clippy::needless_range_loop)] // the index also picks neighbours
#[inline(never)]
pub fn rail(
    m: &mut Mesh,
    path: &[Vec3],
    depth: Vec3,
    size: (f32, f32),
    bevel: f32,
    closed: bool,
    s: Surface,
) {
    let n = path.len();
    if n < 2 {
        return;
    }
    let (w, d, b) = (
        size.0 * 0.5,
        size.1 * 0.5,
        bevel.min(size.0 * 0.45).min(size.1 * 0.45),
    );
    // Section corners and normals as (width, depth) pairs.
    let ring = [
        ((w, b - d), (1.0, 0.0)),
        ((w, d - b), (1.0, 0.0)),
        ((w - b, d), (0.0, 1.0)),
        ((b - w, d), (0.0, 1.0)),
        ((-w, d - b), (-1.0, 0.0)),
        ((-w, b - d), (-1.0, 0.0)),
        ((b - w, -d), (0.0, -1.0)),
        ((w - b, -d), (0.0, -1.0)),
    ];
    let base = m.vertices.len() as u32;
    let step = |i: usize| (path[(i + 1) % n] - path[i]).normalize_or(Vec3::Y);
    let mut ends = [(Vec3::ZERO, Vec3::X, Vec3::Z); 2];
    for i in 0..n {
        let before = if i > 0 {
            step(i - 1)
        } else if closed {
            step(n - 1)
        } else {
            step(0)
        };
        let after = if i + 1 < n || closed { step(i) } else { before };
        let along = (before + after).normalize_or(after);
        let across = along.cross(depth).normalize_or(Vec3::X);
        let out = across.cross(along);
        let miter = 1.0 / along.dot(after).max(0.5);
        for ((x, z), (nx, nz)) in ring {
            m.vertex(
                path[i] + across * (x * miter) + out * z,
                across * nx + out * nz,
                s,
            );
        }
        if i == 0 {
            ends[0] = (-along, across, out);
        }
        ends[1] = (along, across, out);
    }
    for i in 0..if closed { n } else { n - 1 } {
        let (lo, hi) = (base + i as u32 * 8, base + ((i + 1) % n) as u32 * 8);
        for q in 0..8 {
            let r = (q + 1) % 8;
            m.quad(lo + q, hi + q, hi + r, lo + r);
        }
    }
    if !closed {
        for (end, p) in [(0, path[0]), (1, path[n - 1])] {
            let (along, across, out) = ends[end];
            let c = ring.map(|((x, z), _)| m.vertex(p + across * x + out * z, along, s));
            for k in 1..7 {
                if end == 0 {
                    m.tri(c[0], c[k], c[k + 1])
                } else {
                    m.tri(c[0], c[k + 1], c[k])
                }
            }
        }
    }
}

/// Straight timber between two points in `steps` pieces.
#[inline(never)]
pub fn timber(
    m: &mut Mesh,
    a: Vec3,
    b: Vec3,
    depth: Vec3,
    size: (f32, f32),
    steps: usize,
    s: Surface,
) {
    let path: Vec<Vec3> = (0..=steps)
        .map(|i| a.lerp(b, i as f32 / steps as f32))
        .collect();
    rail(m, &path, depth, size, 0.025, false, s);
}

/// Points of an upright circle or many-sided loop facing +Z.
pub fn loop_path(center: Vec3, radii: (f32, f32), sides: usize) -> Vec<Vec3> {
    (0..sides)
        .map(|i| {
            let (s, c) = (std::f32::consts::TAU * (i as f32 + 0.5) / sides as f32).sin_cos();
            center + Vec3::new(c * radii.0, s * radii.1, 0.0)
        })
        .collect()
}

/// What is left of `a..b` after taking out `holes`.
pub fn cut(a: f32, b: f32, mut holes: Vec<(f32, f32)>) -> Vec<(f32, f32)> {
    holes.sort_by(|p, q| p.0.total_cmp(&q.0));
    let (mut at, mut out) = (a, vec![]);
    for (lo, hi) in holes {
        if lo > at {
            out.push((at, lo.min(b)));
        }
        at = at.max(hi);
    }
    if at < b {
        out.push((at, b));
    }
    out.retain(|(p, q)| q - p > 0.03);
    out
}

/// Flower with five petals facing `up`; `s` colours the petals.
#[inline(never)]
pub fn blossom(m: &mut Mesh, at: Vec3, up: Vec3, r: f32, s: Surface, heart: Surface) {
    let (x, y, z) = crate::mesh::frame(up);
    let point = |i: usize, k: f32, h: f32| {
        let (sn, cs) = (std::f32::consts::TAU * i as f32 / 10.0).sin_cos();
        at + (x * cs + z * sn) * (r * k) + y * (r * h)
    };
    let hub = m.vertex(at, y, s);
    let rim: Vec<u32> = (0..10)
        .map(|i| m.vertex(point(i, if i % 2 == 0 { 1.0 } else { 0.62 }, 0.35), y, s))
        .collect();
    let under = m.vertex(at - y * (r * 0.3), -y, s);
    // Seen from the side as often as from below, so it is lit from the side.
    let low: Vec<u32> = (0..10)
        .map(|i| {
            m.vertex(
                point(i, if i % 2 == 0 { 1.0 } else { 0.62 }, 0.35),
                (point(i, 1.0, 0.0) - at) / r - y * 0.25,
                s,
            )
        })
        .collect();
    for i in 0..10 {
        let j = (i + 1) % 10;
        m.tri(hub, rim[j], rim[i]);
        m.tri(under, low[i], low[j]);
    }
    let top = m.vertex(at + y * (r * 0.5), y, heart);
    let ring: Vec<u32> = (0..5)
        .map(|i| {
            m.vertex(
                point(i * 2, 0.36, 0.08),
                y + (point(i * 2, 1.0, 0.0) - at) / r,
                heart,
            )
        })
        .collect();
    for i in 0..5 {
        m.tri(top, ring[(i + 1) % 5], ring[i]);
    }
}
