//! The cyclone: a flat spiral of cloud with a hole in its middle, and wind that turns around it.
//! The wind keeps to the ring that hurts, so one sees where the calm middle is.
//!
//! The origin is the lawn below the hole. Seen from above, everything turns against the clock.

use super::calls::slab;
use super::storm::{Moment, ease};
use super::v;
use crate::mesh::{Mesh, Surface};
use crate::palette::{self as p, Rgb};
use glam::{Affine3A, EulerRot, Mat4, Quat, Vec3};
use std::f32::consts::{PI, TAU};
use wars_core::StormKind;

/// Where the wind begins, in metres from the middle.
const CALM: f32 = StormKind::RING[0];

/// Height of the cloud's middle above the lawn, and where its outer end is, in metres.
const HIGH: f32 = 11.7;
const RIM: f32 = 8.2;

/// The wall of cloud around the hole.
const WALL: u8 = 0;
const ARM: u8 = 1;
const ARMS: usize = 5;
/// The joints up to this one are cloud.
pub(super) const LAST_OF_CLOUD: u8 = 5;
/// Bands of wind.
const BAND: u8 = 6;
/// Planks and leaves.
const BITS: [u8; 2] = [9, 10];

/// Bands of wind above the roof: radius, height and turn in metres and radians, how far they reach
/// around, and how high they are in the middle. They lead down from the hole like a funnel. Below
/// them, `wars_art::weather` draws the wind.
const BANDS: [(f32, f32, f32, f32, f32); 3] = [
    (5.0, 7.0, 1.1, 2.2, 0.34),
    (4.4, 8.0, 3.2, 2.5, 0.36),
    (3.8, 9.0, 5.3, 2.7, 0.36),
];

fn around(turn: f32, far: f32, y: f32) -> Vec3 {
    v(turn.cos() * far, y, turn.sin() * far)
}

pub fn build(m: &mut Mesh) {
    wall(m);
    for i in 0..ARMS {
        arm(m, ARM + i as u8);
    }
    for (i, band) in BANDS.into_iter().enumerate() {
        ribbon(m, BAND + i as u8, band);
    }
    bits(m);
}

fn dark() -> Rgb {
    p::WALL_NAVY.mix(p::PIPE_WATER, 0.3)
}

fn light() -> Rgb {
    p::EYE_WHITE.mix(p::WALL_SKY, 0.35)
}

/// A thick lip around the hole.
fn wall(m: &mut Mesh) {
    let start = m.vertices.len();
    let r = CALM;
    // Around the hole from inside below to inside above.
    let profile = [
        (r + 0.10, 0.10),
        (r + 0.55, -0.62),
        (r + 1.35, -0.40),
        (r + 1.60, 0.30),
        (r + 0.95, 1.00),
        (r + 0.25, 0.75),
        (r + 0.10, 0.10),
    ];
    m.lathe(
        Vec3::ZERO,
        &profile,
        16,
        Surface::paint(light()).joint(WALL),
    );
    m.tint_from(start, |at, c| {
        let far = at.with_y(0.0).length() - r;
        let lip = 1.0 - ((far - 0.1) * 1.6).clamp(0.0, 1.0);
        dark().mix(c, (0.35 + at.y * 0.8).max(lip * 0.9).clamp(0.0, 1.0))
    });
}

/// One arm of the spiral. At the hole they touch each other, and at the rim one sees the sky
/// between them.
fn arm(m: &mut Mesh, joint: u8) {
    const ALONG: u32 = 11;
    /// How far it reaches around, in radians.
    const WINDS: f32 = 1.6;
    /// Across the arm from -1 to 1, and up and down: the lower side first, because one looks at it.
    const ROUND: [(f32, f32); 7] = [
        (-1.0, 0.0),
        (-0.55, -0.80),
        (0.05, -1.0),
        (0.62, -0.75),
        (1.0, 0.0),
        (0.1, 1.0),
        (-1.0, 0.0),
    ];
    let s = Surface::paint(light()).joint(joint);
    let start = m.vertices.len();
    let inner = CALM + 0.7;
    for i in 0..=ALONG {
        // The rows are closer at the rim, where the arm ends.
        let k = 1.0 - (1.0 - i as f32 / ALONG as f32).powf(1.3);
        let far = inner + (RIM - inner) * k;
        // The rim stays behind when the spiral turns.
        let turn = WINDS * k;
        // Round at the end, and heaped up at the back like any cloud.
        let heap = [1.07, 0.95][i as usize % 2];
        let end = (1.0 - k.powi(5)).max(0.0).sqrt();
        let half = PI / ARMS as f32 * (1.08 - 0.30 * k) * end;
        let tall = (0.85 - 0.30 * k) * end;
        for (across, up) in ROUND {
            let across = across * if across > 0.0 { heap } else { 1.0 };
            let at = around(turn + across * half, far, up * tall - 0.4 * k * k);
            let id = m.vertex(at, Vec3::Y, s) as usize;
            // Dark at the front and light at the back, so that the spiral shows from below too.
            let pale = (0.45 + 0.85 * across + 0.4 * up.max(0.0)).clamp(0.0, 1.0);
            let c = dark().mix(light(), pale * pale * (3.0 - 2.0 * pale));
            m.vertices[id].color[..3].copy_from_slice(&[c.0, c.1, c.2]);
        }
    }
    let w = ROUND.len() as u32;
    let faces = m.indices.len();
    for i in 0..ALONG {
        for q in 0..w - 1 {
            let (a, b) = (start as u32 + i * w + q, start as u32 + (i + 1) * w + q);
            m.quad(b, b + 1, a + 1, a);
        }
    }
    // Each corner looks where the faces around it look together.
    let mut looks = vec![Vec3::ZERO; m.vertices.len() - start];
    for t in m.indices[faces..].chunks_exact(3) {
        let t = [t[0], t[1], t[2]].map(|i| i as usize);
        let [a, b, c] = t.map(|i| m.vertices[i].position());
        for i in t {
            looks[i - start] += (b - a).cross(c - a).normalize_or_zero();
        }
    }
    // The last row is a single point.
    let tip = looks.len() - ROUND.len();
    let ahead = looks[tip..].iter().sum();
    looks[tip..].fill(ahead);
    for (v, look) in m.vertices[start..].iter_mut().zip(looks) {
        v.set_normal(look);
    }
}

/// A thin crescent, seen from both sides.
fn ribbon(m: &mut Mesh, joint: u8, (far, _, turn, long, tall): (f32, f32, f32, f32, f32)) {
    const ALONG: u32 = 8;
    let s = Surface::paint(p::EYE_WHITE.mix(p::WATER_LIGHT, 0.35)).joint(joint);
    for side in [1.0f32, -1.0] {
        let base = m.vertices.len() as u32;
        for i in 0..=ALONG {
            let k = i as f32 / ALONG as f32;
            // Thick at the front, and a long tail.
            let half = tall * 0.5 * (k * (1.0 - k).powf(1.6) * 3.1).max(0.0).sqrt() + 0.004;
            let at = around(turn + long * k, far, 0.35 * k);
            let out = around(turn + long * k, side, 0.25 * side);
            m.vertex(at - Vec3::Y * half, out, s);
            m.vertex(at + Vec3::Y * half, out, s);
        }
        for i in 0..ALONG {
            let [a, b] = [base + i * 2, base + i * 2 + 2];
            if side > 0.0 {
                m.quad(a, a + 1, b + 1, b);
            } else {
                m.quad(a, b, b + 1, a + 1);
            }
        }
    }
}

/// What the wind has taken along.
fn bits(m: &mut Mesh) {
    let plank = v(0.16, 0.10, 0.95);
    let leaf = v(0.26, 0.04, 0.32);
    let bits: [(f32, f32, f32, Vec3, Rgb); 13] = [
        (0.2, 5.2, 2.1, plank, p::WOOD_LIGHT),
        (2.4, 4.6, 5.6, plank, p::WOOD_DARK),
        (4.5, 5.6, 3.7, plank, p::WOOD_LIGHT),
        (3.5, 5.4, 0.9, v(0.4, 0.08, 0.34), p::ROOF_BRICK),
        (1.0, 5.6, 1.2, leaf, p::GRASS),
        (1.5, 5.0, 4.1, leaf, p::GRASS_TIP),
        (2.9, 5.7, 2.5, leaf, p::HEDGE),
        (3.9, 4.4, 6.6, leaf, p::GRASS_TIP),
        (5.1, 5.3, 1.7, leaf, p::GRASS),
        (5.7, 4.2, 7.4, leaf, p::HAY),
        (0.6, 3.5, 8.6, leaf, p::GRASS_TIP),
        (2.0, 5.8, 3.2, leaf, p::HAY),
        (4.9, 5.7, 4.8, leaf, p::GRASS),
    ];
    for (i, (turn, far, y, size, c)) in bits.into_iter().enumerate() {
        let start = m.vertices.len();
        let s = Surface::paint(c).joint(BITS[i % 2]);
        slab(m, Vec3::ZERO, size, s);
        let tilt = Quat::from_euler(EulerRot::YXZ, -turn, turn.sin() * 0.7, turn * 1.7);
        let to = Affine3A::from_rotation_translation(tilt, around(turn, far, y));
        m.transform_from(start, to);
    }
}

pub fn pose(storm: &Moment, clock: f32, out: &mut [Mat4]) {
    let turned = |speed: f32| Quat::from_rotation_y((clock * speed) % TAU);
    let high = storm.at + Vec3::Y * (HIGH + 0.15 * (clock * 0.7).sin());
    // The whole disc sways a little.
    let sway = Quat::from_euler(
        EulerRot::XYZ,
        0.05 * (clock * 0.5).sin(),
        0.0,
        0.05 * (clock * 0.4).cos(),
    );
    let come = |from: f32| ease((storm.cloud - from) / (1.0 - from));
    let slow = turned(0.45);
    // First the arms fly together, and then the wall closes around the hole.
    let size = come(0.35);
    out[WALL as usize] =
        Mat4::from_scale_rotation_translation(Vec3::splat(size), sway * slow, high);
    for i in 0..ARMS {
        let come = come(i as f32 * 0.08);
        // They wind up while they come.
        let own = i as f32 * TAU / ARMS as f32 + (1.0 - come) * 2.2;
        out[ARM as usize + i] = Mat4::from_scale_rotation_translation(
            Vec3::new(come, 0.3 + 0.7 * come, come) * f32::from(u8::from(come > 0.0)),
            sway * slow * Quat::from_rotation_y(own),
            high,
        );
    }
    let Some((eye, there)) = storm.wind.filter(|(_, there)| *there > 0.0) else {
        return;
    };
    // The wind comes down from the cloud.
    let there = ease(there);
    for (i, (far, y, ..)) in BANDS.into_iter().enumerate() {
        let speed = 11.0 / far;
        let beat = clock * 1.3 + i as f32 * 2.1;
        let up = HIGH + (y - HIGH) * there + 0.25 * beat.sin();
        let size = (0.35 + 0.65 * there) * (1.0 - 0.03 * (beat * 0.7).cos().abs());
        out[BAND as usize + i] = Mat4::from_scale_rotation_translation(
            Vec3::new(size, there, size),
            turned(speed),
            eye + Vec3::Y * up,
        );
    }
    let touch = ease(there * 3.0 - 2.0);
    for (joint, speed, bob) in [(BITS[0], 2.0, 0.35), (BITS[1], 1.6, 0.5)] {
        let up = Vec3::Y * bob * (clock * 1.9 + speed).sin() * 0.8;
        out[joint as usize] =
            Mat4::from_scale_rotation_translation(Vec3::splat(touch), turned(speed), eye + up);
    }
}
