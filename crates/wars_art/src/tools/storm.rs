//! A storm to order: a heap of dark cloud, a bolt, and a tornado of rings that turn inside each
//! other. It is one model with joints, so each storm needs one draw call.
//!
//! The origin is the lawn below the middle of the cloud.

use super::calls::slab;
use super::v;
use crate::mesh::{Mesh, Surface};
use crate::palette::{self as p, Rgb};
use crate::shader::MAX_JOINTS;
use glam::{Mat4, Quat, Vec2, Vec3};
use std::f32::consts::TAU;

/// Metres from the lawn to the lower side of the cloud. The tornado hangs from there.
pub const BASE: f32 = 12.4;
/// Everything is within this distance of the middle, [`MIDDLE`] metres above the lawn.
pub const RADIUS: f32 = 13.0;
pub const MIDDLE: f32 = 8.0;

/// Heaps of the cloud: middle, half size, corners, and the way from which each comes.
const HEAPS: [(Vec3, Vec3, u32, Vec2); 6] = [
    (
        v(0.4, 15.2, -0.2),
        v(3.7, 3.0, 3.3),
        6,
        Vec2::new(0.2, -1.0),
    ),
    (
        v(-3.6, 14.0, 0.2),
        v(3.0, 2.1, 2.8),
        5,
        Vec2::new(-1.0, -0.2),
    ),
    (
        v(3.9, 14.3, -0.2),
        v(3.0, 2.3, 2.8),
        5,
        Vec2::new(1.0, -0.3),
    ),
    (v(1.8, 13.5, 2.2), v(2.7, 1.8, 2.2), 5, Vec2::new(0.6, 0.6)),
    (
        v(-1.6, 13.3, 1.9),
        v(2.1, 1.5, 1.8),
        5,
        Vec2::new(-0.7, 0.5),
    ),
    (
        v(-0.8, 13.6, -2.4),
        v(3.2, 1.9, 2.3),
        5,
        Vec2::new(-0.2, -1.0),
    ),
];
/// Metres that they come from, and their size at the start.
const FROM: f32 = 13.0;
const SMALL: f32 = 0.25;

const BOLT: u8 = 6;
/// The first ring of the tornado, at its foot. The others follow.
const RING: u8 = 7;
const RINGS: usize = 7;
const DUST: u8 = 14;
const BITS: u8 = 15;

/// Corners of the bolt from the cloud down: aside in metres, and the share of the way.
const ZIGZAG: [(f32, f32, f32); 7] = [
    (0.0, 1.0, 0.62),
    (1.15, 0.72, 0.56),
    (0.25, 0.70, 0.52),
    (1.0, 0.42, 0.44),
    (-0.15, 0.40, 0.38),
    (0.55, 0.17, 0.28),
    (0.0, 0.0, 0.06),
];
/// Seconds for which a bolt shows.
const SHOWS: f32 = 0.3;

/// Radius of the tornado at a height, both in metres.
fn wide(y: f32) -> f32 {
    0.36 + 1.9 * (y / BASE).max(0.0).powf(1.5)
}

/// Height of the lower edge of a ring. The higher ones are taller.
fn edge(ring: usize) -> f32 {
    BASE * (ring as f32 / RINGS as f32).powf(1.1)
}

pub fn build() -> Mesh {
    let mut m = Mesh::new();
    let dark = p::METAL_DARK.mix(p::MOLE_FUR_LIGHT, 0.4).shade(0.95);
    let light = p::METAL.mix(p::CLOUD, 0.55);
    for (i, (_, half, corners, _)) in HEAPS.into_iter().enumerate() {
        let start = m.vertices.len();
        let turn = Quat::from_rotation_y(i as f32 * 1.3);
        m.ball(
            Vec3::ZERO,
            half,
            turn,
            corners,
            Surface::paint(light).joint(i as u8),
        );
        // Flat and dark below, as if cut off.
        m.bend_from(start, |at| {
            let below = (-at.y / half.y - 0.35).max(0.0);
            at + Vec3::Y * below * half.y * 0.75
        });
        m.tint_from(start, |at, c| {
            dark.mix(c, ((at.y / half.y + 0.5) * 1.1).clamp(0.0, 1.0))
        });
    }
    bolt(&mut m);
    for i in 0..RINGS {
        ring(&mut m, i);
    }
    foot(&mut m);
    m
}

/// From the point that it strikes, at the origin, one unit up. [`pose`] stretches it.
fn bolt(m: &mut Mesh) {
    let s = Surface::new(p::MONEY.mix(p::EYE_WHITE, 0.55), crate::Material::Glow).joint(BOLT);
    for w in ZIGZAG.windows(2) {
        let [(x0, y0, r0), (x1, y1, r1)] = [w[0], w[1]];
        // Seen from the side it is as wide as from the front, and zigzags too.
        let corner = |x: f32, y: f32, k: f32, r: f32| {
            let (a, b) = [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)][k as usize];
            v(x + a * r * 0.5, y, x * 0.6 + b * r * 0.5)
        };
        for k in 0..4 {
            let (k, n) = (k as f32, ((k + 1) % 4) as f32);
            let face = [
                corner(x1, y1, k, r1),
                corner(x0, y0, k, r0),
                corner(x0, y0, n, r0),
                corner(x1, y1, n, r1),
            ];
            m.panel(face, s);
        }
    }
}

/// A cup with a rolled lip.
fn ring(m: &mut Mesh, i: usize) {
    let (low, high) = (edge(i), edge(i + 1));
    let tall = high - low;
    let (a, b) = (wide(low) * 0.84, wide(high) * 1.14);
    let start = m.vertices.len();
    let profile = [
        (a, -tall * 0.12),
        (a + (b - a) * 0.35, tall * 0.42),
        (b, tall * 0.86),
        (b * 0.74, tall * 1.02),
    ];
    let pale = p::CLOUD.mix(p::DUST, 0.45);
    let dark = p::METAL_DARK.mix(p::DUST, 0.25);
    m.lathe(
        Vec3::ZERO,
        &profile,
        9,
        Surface::paint(pale).joint(RING + i as u8),
    );
    m.tint_from(start, |at, c| {
        // Dark in the gap above the ring below, light at the lip, with two streaks around it.
        let up = (at.y / tall + 0.12).clamp(0.0, 1.0);
        let streak = 0.5 + 0.5 * (2.0 * at.z.atan2(at.x) + 3.0 * up).sin();
        dark.mix(
            c,
            (up * 1.5 - 0.40 - 0.35 * streak * streak).clamp(0.0, 1.0),
        )
    });
    // Not quite round, so that it seems to wobble while it turns.
    m.bend_from(start, |at| {
        let turn = at.z.atan2(at.x);
        let k = 1.0 + 0.08 * (2.0 * turn).cos();
        at * Vec3::new(k, 1.0, k)
    });
}

/// Puffs of dust around the foot, and what the wind has taken along.
fn foot(m: &mut Mesh) {
    let around = |turn: f32, far: f32, y: f32| v(turn.cos() * far, y, turn.sin() * far);
    let puffs = [
        (0.0, 1.15, 0.62),
        (1.4, 1.35, 0.45),
        (2.7, 1.1, 0.68),
        (4.3, 1.4, 0.5),
    ];
    for (turn, far, r) in puffs {
        let c = p::DUST.shade(0.86 + 0.2 * r);
        let at = around(turn, far, r * 0.55);
        m.ball(
            at,
            v(r, r * 0.8, r),
            Quat::from_rotation_y(turn),
            3,
            Surface::paint(c).joint(DUST),
        );
    }
    let bits: [(f32, f32, f32, Vec3, Rgb); 6] = [
        (0.4, 1.7, 1.0, v(0.75, 0.10, 0.20), p::WOOD_LIGHT),
        (1.7, 2.1, 2.3, v(0.34, 0.08, 0.40), p::ROOF_BRICK),
        (2.6, 1.6, 1.7, v(0.28, 0.05, 0.22), p::GRASS),
        (3.6, 2.4, 3.4, v(0.90, 0.10, 0.18), p::WOOD_DARK),
        (4.6, 1.9, 0.6, v(0.30, 0.30, 0.30), p::BRICK),
        (5.5, 2.3, 4.2, v(0.26, 0.05, 0.30), p::GRASS_TIP),
    ];
    for (turn, far, y, size, c) in bits {
        let start = m.vertices.len();
        slab(m, Vec3::ZERO, size, Surface::paint(c).joint(BITS));
        let tilt = Quat::from_euler(glam::EulerRot::YXZ, -turn, turn * 2.3, turn * 1.7);
        m.transform_from(
            start,
            glam::Affine3A::from_rotation_translation(tilt, around(turn, far, y)),
        );
    }
}

/// A lump of ice, for a hail cloud. The origin is the middle.
pub fn hailstone() -> Mesh {
    let mut m = Mesh::new();
    let ice = p::CLOUD.mix(p::PIPE_WATER, 0.25);
    let start = m.vertices.len();
    let shiny = Surface::new(ice, crate::Material::Shiny);
    m.ball(Vec3::ZERO, Vec3::splat(0.17), Quat::IDENTITY, 4, shiny);
    // Lumps, so that one sees it turn.
    m.bend_from(start, |at| {
        let k = 1.0
            + 0.14 * (at.x * 31.0).sin() * (at.z * 27.0 + 1.0).cos()
            + 0.08 * (at.y * 40.0).sin();
        at * k
    });
    m
}

/// One moment of a storm. All places are on the plot.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Moment {
    /// The lawn below the middle of the cloud.
    pub at: Vec3,
    /// How far the cloud has gathered, from 0 to 1.
    pub cloud: f32,
    /// Where a bolt struck, and the seconds since then.
    pub bolt: Option<(Vec3, f32)>,
    /// The foot of the tornado, and how much of it there is, from 0 to 1.
    pub tornado: Option<(Vec3, f32)>,
}

fn ease(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// `clock` is in seconds and moves everything that turns.
pub fn pose(storm: &Moment, clock: f32) -> [Mat4; MAX_JOINTS] {
    let mut out = [Mat4::from_scale(Vec3::ZERO); MAX_JOINTS];
    if storm.cloud <= 0.0 {
        return out;
    }
    // The bolt lights the cloud from within: it swells for a moment.
    let struck = storm
        .bolt
        .map_or(0.0, |(_, since)| 1.0 - since / SHOWS)
        .clamp(0.0, 1.0);
    for (i, (middle, _, _, from)) in HEAPS.into_iter().enumerate() {
        // One heap after the other.
        let come = ease(storm.cloud * 1.6 - i as f32 * 0.12);
        let beat = clock * 0.8 + i as f32 * 1.9;
        let away = from.normalize() * FROM * (1.0 - come);
        let at =
            storm.at + middle + v(away.x + 0.2 * beat.sin(), 0.12 * (beat * 1.3).sin(), away.y);
        let size = SMALL + (1.0 - SMALL) * come;
        let puff = 1.0 + 0.03 * (beat * 1.7).sin() + 0.05 * struck;
        // Nothing shows before it has begun to come.
        let size = if come > 0.0 { size * puff } else { 0.0 };
        out[i] = Mat4::from_scale_rotation_translation(Vec3::splat(size), Quat::IDENTITY, at);
    }
    if let Some((at, since)) = storm.bolt.filter(|(_, since)| *since < SHOWS) {
        let top = storm.at + Vec3::Y * (BASE + 0.8);
        // Thick at once, then thinner. It does not flicker.
        let thick = (1.0 - since / SHOWS).max(0.0).sqrt();
        let across = Vec3::new(thick, 1.0, thick);
        out[BOLT as usize] = Mat4::from_cols(
            (Vec3::X * across.x).extend(0.0),
            (top - at).extend(0.0),
            (Vec3::Z * across.z).extend(0.0),
            at.extend(1.0),
        );
    }
    if let Some((foot, there)) = storm.tornado.filter(|(_, there)| *there > 0.0) {
        // The funnel comes down from the cloud.
        let there = ease(there);
        let lift = 1.0 - there;
        let line = |y: f32| {
            let k = (y / BASE).clamp(0.0, 1.0);
            let sway = v(
                (clock * 2.1 - y * 0.42).sin(),
                0.0,
                (clock * 1.7 - y * 0.37).cos(),
            );
            let bend = (storm.at - foot).with_y(0.0) * k * k * 0.75;
            let up = v(0.0, BASE * lift + y * there, 0.0);
            foot.with_y(0.0) + bend + up + sway * 0.75 * k * (1.5 - k)
        };
        for i in 0..RINGS {
            let (low, high) = (line(edge(i)), line(edge(i + 1)));
            let lean = Quat::from_rotation_arc(Vec3::Y, (high - low).normalize_or(Vec3::Y));
            // The narrow ones turn faster.
            let turn = clock * (9.0 - 0.9 * i as f32) + i as f32 * 1.1;
            let size = Vec3::new(0.35 + 0.65 * there, there.max(0.05), 0.35 + 0.65 * there);
            out[RING as usize + i] = Mat4::from_translation(low)
                * Mat4::from_quat(lean)
                * Mat4::from_scale(size)
                * Mat4::from_rotation_y(turn % TAU);
        }
        // Dust rises when it touches the ground.
        let touch = ease(there * 4.0 - 3.0);
        for (joint, speed, bob) in [(DUST, 3.2, 0.10), (BITS, 4.6, 0.35)] {
            let up = Vec3::Y * bob * (clock * 2.6).sin();
            out[joint as usize] = Mat4::from_scale_rotation_translation(
                Vec3::splat(touch),
                Quat::from_rotation_y(clock * speed % TAU),
                foot + up * if joint == BITS { 1.0 } else { 0.5 },
            );
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const STORM: Moment = Moment {
        at: v(1.0, 0.0, -12.0),
        cloud: 1.0,
        bolt: Some((v(2.0, 6.0, -11.0), 0.05)),
        tornado: Some((v(-5.0, 0.0, -11.0), 1.0)),
    };

    /// Every corner on the plot, with its joint.
    fn corners(storm: &Moment, clock: f32) -> Vec<(u8, Vec3)> {
        let joints = pose(storm, clock);
        let place = |v: &crate::Vertex| {
            let joint = v.info[1];
            (joint, joints[joint as usize].transform_point3(v.position()))
        };
        build().vertices.iter().map(place).collect()
    }

    #[test]
    fn everything_stays_in_its_ball_above_the_lawn() {
        for step in 0..40 {
            let k = step as f32 / 39.0;
            let storm = Moment {
                cloud: k,
                tornado: Some((v(-6.0 + 12.0 * k, 0.0, -12.0), k)),
                ..STORM
            };
            for (joint, at) in corners(&storm, step as f32 * 0.7) {
                let away = at.distance(storm.at + Vec3::Y * MIDDLE);
                // What still comes from afar may leave the ball.
                assert!(away < RADIUS || k < 0.99, "{joint}: {at}");
                assert!(at.y > -0.8, "{joint}: {at}");
            }
        }
    }

    #[test]
    fn a_bolt_goes_from_the_cloud_to_where_it_strikes() {
        let all = corners(&STORM, 0.0);
        let bolt: Vec<Vec3> = all.iter().filter(|c| c.0 == BOLT).map(|c| c.1).collect();
        let (to, _) = STORM.bolt.unwrap();
        let low = bolt
            .iter()
            .copied()
            .min_by(|a, b| a.y.total_cmp(&b.y))
            .unwrap();
        assert!(low.distance(to) < 0.1, "{low}");
        assert!(bolt.iter().any(|at| at.y > BASE));
    }

    #[test]
    fn the_rings_hang_together_and_touch_the_ground() {
        let joints = pose(&STORM, 3.0);
        let at = |i: usize| joints[RING as usize + i].w_axis.truncate();
        assert!(at(0).distance(v(-5.0, 0.0, -11.0)) < 0.1, "{}", at(0));
        for i in 1..RINGS {
            let apart = at(i).distance(at(i - 1));
            assert!(apart < (edge(i) - edge(i - 1)) * 1.6, "{i}: {apart}");
        }
    }
}
