//! The low fence between the two gardens. Everybody can see and throw over it, but not climb it.

use super::{nail, v, wood};
use crate::house::kit::noise;
use crate::mesh::{Grain, Mesh, Surface};
use crate::palette::{self, Rgb};
use glam::Vec3;

/// Height of the tallest pickets in metres.
pub const HEIGHT: f32 = 1.2;
const POSTS: f32 = 2.0;

/// Runs along X, with its middle at the origin. The pickets are on the +Z side of the rails.
#[inline(never)]
pub fn build(length: f32) -> Mesh {
    let mut m = Mesh::new();
    let spans = (length / POSTS).round().max(1.0) as i32;
    let step = length / spans as f32;
    let old = palette::TRIM_CREAM;
    for i in 0..=spans {
        let x = -length * 0.5 + i as f32 * step;
        let n = |k| noise(41, i, k) - 0.5;
        let top = v(x + 0.05 * n(1), HEIGHT * 0.95, 0.05 * n(2));
        let post = wood(old.shade(0.93), Grain::Y);
        m.beam(v(x, -0.1, 0.0), top, (0.12, 0.12), 0.9, 0.015, post);
        m.ball(
            top + Vec3::Y * 0.05,
            v(0.075, 0.07, 0.075),
            glam::Quat::IDENTITY,
            4,
            post,
        );
        if i == spans {
            break;
        }
        let next = -length * 0.5 + (i + 1) as f32 * step;
        for (y, k) in [(0.32, 3), (0.86, 5)] {
            let a = v(x, y + 0.05 * n(k), 0.045);
            let b = v(next, y + 0.05 * n(k + 1), 0.045);
            m.beam(
                a,
                b,
                (0.085, 0.035),
                1.0,
                0.008,
                wood(old.shade(0.88), Grain::X),
            );
        }
        const PICKETS: i32 = 7;
        for q in 0..PICKETS {
            let own = |k: u32| noise(43 + k, i, q) - 0.5;
            let at = x + step * (q as f32 + 1.0) / (PICKETS + 1) as f32;
            // Here and there one hangs from a single nail.
            let loose = own(9) > 0.44;
            let lean = if loose { 0.32 } else { 0.07 * own(1) };
            let tall = HEIGHT * (0.86 + 0.13 * own(2));
            let tone = old
                .shade(1.0 + 0.10 * own(3))
                .mix(palette::WOOD_LIGHT, 0.18 + 0.2 * own(4));
            picket(
                &mut m,
                v(at, 0.07, 0.075),
                v(lean, 1.0, 0.0),
                0.105,
                tall,
                tone,
            );
            let up = v(lean, 1.0, 0.0).normalize();
            nail(&mut m, v(at, 0.0, 0.092) + up * 0.83, Vec3::Z);
        }
    }
    m
}

/// A flat board with a pointed top. It costs 18 triangles, because a fence has hundreds.
fn picket(m: &mut Mesh, foot: Vec3, up: Vec3, w: f32, tall: f32, tone: Rgb) {
    let s: Surface = wood(tone, Grain::Y);
    let up = up.normalize();
    let side = up.cross(Vec3::Z).normalize() * (w * 0.5);
    let deep = Vec3::Z * 0.013;
    let shoulder = up * (tall - 0.09);
    let outline = [
        foot - side,
        foot + side,
        foot + side + shoulder,
        foot + up * tall,
        foot - side + shoulder,
    ];
    let front = outline.map(|p| p + deep);
    let back = outline.map(|p| p - deep);
    m.panel([front[0], front[1], front[2], front[4]], s);
    m.panel([front[4], front[2], front[3], front[3]], s);
    m.panel([back[1], back[0], back[4], back[2]], s);
    m.panel([back[2], back[4], back[3], back[3]], s);
    for k in 0..5 {
        let q = (k + 1) % 5;
        m.panel([back[k], back[q], front[q], front[k]], s);
    }
}
