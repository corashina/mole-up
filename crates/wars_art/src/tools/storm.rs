//! Storms to order. A tornado is a flat dark cloud with rings that turn inside each other, a
//! thundercloud a high dark heap with a bolt, and a hail cloud a pale one with icicles. The cyclone
//! is in [`super::cyclone`]. Each is one model with joints, so each storm needs one draw call.
//!
//! The origin is the lawn below the middle of the cloud.

use super::calls::slab;
use super::cyclone;
use super::v;
use crate::mesh::{Mesh, Surface};
use crate::palette::{self as p, Rgb};
use crate::shader::MAX_JOINTS;
use glam::{Mat4, Quat, Vec2, Vec3};
use std::f32::consts::TAU;
use wars_core::StormKind;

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

/// The look of a heaped cloud.
struct Look {
    /// Size of all of it as a share of [`HEAPS`]. The lower side stays where it is.
    size: Vec3,
    light: Rgb,
    dark: Rgb,
    /// How far up a heap its shade goes, from -1 at its lower end to 1 at its top.
    shade: f32,
    /// How many of [`PUFFS`] each heap has.
    puffs: [usize; 6],
}

impl Look {
    fn of(kind: StormKind) -> Self {
        match kind {
            StormKind::Tornado | StormKind::Cyclone => Self {
                size: v(1.0, 0.55, 1.0),
                light: p::METAL.mix(p::WALL_SKY, 0.25),
                dark: p::ROOF_SLATE.mix(p::METAL_DARK, 0.5).shade(0.8),
                shade: 0.35,
                puffs: [0, 1, 1, 0, 0, 0],
            },
            StormKind::Thunder => Self {
                size: v(1.05, 0.95, 1.0),
                light: p::WALL_NAVY.mix(p::METAL_DARK, 0.35),
                dark: p::WALL_NAVY.mix(p::EYE_DARK, 0.75).shade(0.85),
                shade: 0.45,
                puffs: [3, 2, 2, 2, 1, 2],
            },
            StormKind::Hail => Self {
                size: v(0.95, 0.9, 0.95),
                light: p::EYE_WHITE.mix(p::WATER_LIGHT, 0.55),
                dark: p::WATER_LIGHT.mix(p::PIPE_WATER, 0.65),
                shade: -0.05,
                puffs: [2, 2, 2, 2, 0, 1],
            },
        }
    }
}

/// Puffs on each heap, so that its outline is a cloud and not a ball: the way from its middle as a
/// share of its size, and their own size.
const PUFFS: [(Vec3, f32); 3] = [
    (v(0.62, 0.42, 0.30), 0.55),
    (v(-0.55, 0.35, 0.50), 0.58),
    (v(0.05, 0.62, -0.45), 0.60),
];

const BOLT: u8 = 6;
/// The first ring of the tornado, at its foot. The others follow.
const RING: u8 = 7;
const RINGS: usize = 9;
const DUST: u8 = 16;
const BITS: u8 = 17;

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

/// Radius of the tornado at a height, both in metres. It opens up to the edge of its cloud: a
/// stem with a cap would look like the smoke of a blast.
fn wide(y: f32) -> f32 {
    0.34 + 3.5 * (y / BASE).max(0.0).powf(1.5)
}

/// Height of the lower edge of a ring. The higher ones are taller.
fn edge(ring: usize) -> f32 {
    BASE * (ring as f32 / RINGS as f32).powf(1.1)
}

pub fn build(kind: StormKind) -> Mesh {
    let mut m = Mesh::new();
    match kind {
        StormKind::Tornado => {
            heaps(&mut m, kind);
            for i in 0..RINGS {
                ring(&mut m, i);
            }
            foot(&mut m);
        }
        StormKind::Thunder => {
            heaps(&mut m, kind);
            bolt(&mut m);
        }
        StormKind::Hail => {
            heaps(&mut m, kind);
            icicles(&mut m);
        }
        StormKind::Cyclone => cyclone::build(&mut m),
    }
    m
}

/// The upper side of the cloud alone, for a shadow that falls straight down. It has no details.
pub fn shade(kind: StormKind) -> Mesh {
    /// Size of the smallest parts in metres.
    const CELL: f32 = 1.4;
    let last = match kind {
        StormKind::Cyclone => cyclone::LAST_OF_CLOUD,
        _ => BOLT - 1,
    };
    let mut m = build(kind);
    let all = std::mem::take(&mut m.indices);
    m.indices = all
        .chunks_exact(3)
        .filter(|t| {
            let [a, b, c] = [t[0], t[1], t[2]].map(|i| m.vertices[i as usize]);
            let up = (b.position() - a.position()).cross(c.position() - a.position());
            up.y > 0.0 && a.info[1] <= last && a.info[0] != crate::Material::Shiny as u8
        })
        .flatten()
        .copied()
        .collect();
    crate::coarse::shadow(&m, CELL, |_, _| true)
}

fn heaps(m: &mut Mesh, kind: StormKind) {
    let look = Look::of(kind);
    for (i, (_, half, corners, _)) in HEAPS.into_iter().enumerate() {
        let start = m.vertices.len();
        let half = half * look.size;
        let turn = Quat::from_rotation_y(i as f32 * 1.3);
        let s = Surface::paint(look.light).joint(i as u8);
        m.ball(Vec3::ZERO, half, turn, corners, s);
        for (way, size) in PUFFS.into_iter().take(look.puffs[i]) {
            let at = turn * way * half;
            m.ball(at, half * size, turn, 4, s);
        }
        // Flat and dark below, as if cut off.
        m.bend_from(start, |at| {
            let below = (-at.y / half.y - 0.35).max(0.0);
            at + Vec3::Y * below * half.y * 0.75
        });
        m.tint_from(start, |at, c| {
            let up = (at.y / half.y - look.shade) * 1.1 + 0.55;
            look.dark.mix(c, up.clamp(0.0, 1.0))
        });
    }
}

/// Ice that hangs from the lower side: the heap that it is fixed to, aside, and its length.
const ICE: [(usize, Vec2, f32); 11] = [
    (1, Vec2::new(-1.3, 0.5), 1.5),
    (1, Vec2::new(0.1, 1.4), 2.1),
    (4, Vec2::new(-0.7, 0.7), 1.7),
    (4, Vec2::new(0.5, 0.9), 2.4),
    (3, Vec2::new(-0.7, 1.0), 1.6),
    (3, Vec2::new(0.6, 0.8), 2.3),
    (3, Vec2::new(1.5, 0.2), 1.4),
    (2, Vec2::new(0.4, 1.2), 1.9),
    (2, Vec2::new(1.6, 0.3), 1.5),
    (5, Vec2::new(-1.2, -0.6), 2.0),
    (5, Vec2::new(1.1, -0.8), 1.7),
];

fn icicles(m: &mut Mesh) {
    let size = Look::of(StormKind::Hail).size;
    let (tip, root) = (p::EYE_WHITE.mix(p::WATER_LIGHT, 0.5), p::WATER_LIGHT);
    for (heap, aside, long) in ICE {
        let start = m.vertices.len();
        let s = Surface::new(tip, crate::Material::Shiny).joint(heap as u8);
        let top = -HEAPS[heap].1.y * size.y * 0.45;
        let r = 0.14 + long * 0.09;
        let profile = [(0.0, -long), (r * 0.55, -long * 0.45), (r, 0.0)];
        m.lathe(v(aside.x, top, aside.y), &profile, 5, s);
        m.tint_from(start, |at, c| c.mix(root, (at.y - top) / long + 1.0));
    }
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
    let (a, b) = (wide(low) * 0.72, wide(high) * 1.12);
    let start = m.vertices.len();
    let profile = [
        (a, -tall * 0.22),
        (a + (b - a) * 0.35, tall * 0.42),
        (b, tall * 0.86),
        (b * 0.74, tall * 1.02),
    ];
    let pale = p::EYE_WHITE.mix(p::WALL_SKY, 0.5);
    let dark = p::WALL_NAVY.mix(p::METAL_DARK, 0.4);
    m.lathe(
        Vec3::ZERO,
        &profile,
        // The low ones are small, and houses hide them.
        if i < 4 { 8 } else { 10 },
        Surface::paint(pale).joint(RING + i as u8),
    );
    m.tint_from(start, |at, c| {
        // It grows into the cloud above.
        let c = c.mix(dark, (i as f32 / RINGS as f32 - 0.6).max(0.0) * 0.6);
        // Dark in the gap above the ring below, light at the lip, and never the same all around.
        let up = ((at.y / tall + 0.1) / 1.1).clamp(0.0, 1.0);
        let wave = 0.12 * (2.0 * at.z.atan2(at.x) + i as f32).sin();
        dark.mix(c, ((up + wave) * 1.5 - 0.2).clamp(0.0, 1.0).powf(1.5))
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
    let (frost, ice) = (p::EYE_WHITE, p::WATER_LIGHT.mix(p::PIPE_WATER, 0.55));
    let shiny = Surface::new(frost, crate::Material::Shiny);
    m.ball(Vec3::ZERO, Vec3::splat(0.17), Quat::IDENTITY, 5, shiny);
    // Lumps, so that one sees it turn. The hollows between them are clear and blue.
    let lump = |at: Vec3| {
        let way = at.normalize_or_zero() * 5.5;
        way.x.sin() * (way.z + 1.0).cos() * (way.y + 0.6).cos()
    };
    m.tint_from(0, |at, c| c.mix(ice, 0.4 - 1.1 * lump(at)));
    m.bend_from(0, |at| at * (1.0 + 0.16 * lump(at)));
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
    /// The foot of the tornado or the eye of the cyclone, and how much of it there is, from 0 to 1.
    pub wind: Option<(Vec3, f32)>,
}

pub(super) fn ease(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// `clock` is in seconds and moves everything that turns.
pub fn pose(kind: StormKind, storm: &Moment, clock: f32) -> [Mat4; MAX_JOINTS] {
    let mut out = [Mat4::from_scale(Vec3::ZERO); MAX_JOINTS];
    if storm.cloud <= 0.0 {
        return out;
    }
    if kind == StormKind::Cyclone {
        cyclone::pose(storm, clock, &mut out);
        return out;
    }
    let wide = Look::of(kind).size;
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
        // The lower side stays where it is.
        let middle = Vec3::Y * BASE + (middle - Vec3::Y * BASE) * wide;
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
    if let Some((foot, there)) = storm.wind.filter(|(_, there)| *there > 0.0) {
        // The funnel comes down from the cloud.
        let there = ease(there);
        let lift = 1.0 - there;
        let line = |y: f32| {
            let k = (y / BASE).clamp(0.0, 1.0);
            let sway = v(
                (clock * 2.1 - y * 0.55).sin(),
                0.0,
                (clock * 1.7 - y * 0.48).cos(),
            );
            let bend = (storm.at - foot).with_y(0.0) * k * k * 0.75;
            let up = v(0.0, BASE * lift + y * there, 0.0);
            foot.with_y(0.0) + bend + up + sway * 1.8 * k * (1.15 - k)
        };
        for i in 0..RINGS {
            let (low, high) = (line(edge(i)), line(edge(i + 1)));
            let lean = Quat::from_rotation_arc(Vec3::Y, (high - low).normalize_or(Vec3::Y));
            // The narrow ones turn faster.
            let turn = clock * (9.0 - 0.7 * i as f32) + i as f32 * 1.1;
            // Longer where the funnel leans, so that there are no gaps.
            let long = low.distance(high) / (edge(i + 1) - edge(i));
            let size = Vec3::new(0.35 + 0.65 * there, long.max(0.05), 0.35 + 0.65 * there);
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
        wind: Some((v(-5.0, 0.0, -11.0), 1.0)),
    };

    /// Every corner on the plot, with its joint.
    fn corners(kind: StormKind, storm: &Moment, clock: f32) -> Vec<(u8, Vec3)> {
        let joints = pose(kind, storm, clock);
        let place = |v: &crate::Vertex| {
            let joint = v.info[1];
            (joint, joints[joint as usize].transform_point3(v.position()))
        };
        build(kind).vertices.iter().map(place).collect()
    }

    #[test]
    fn everything_stays_in_its_ball_above_the_lawn() {
        for (kind, step) in StormKind::ALL.iter().flat_map(|k| (0..40).map(|i| (*k, i))) {
            let k = step as f32 / 39.0;
            let storm = Moment {
                cloud: k,
                wind: Some(match kind {
                    // Its eye is always below the hole in its cloud.
                    StormKind::Cyclone => (STORM.at, k),
                    _ => (v(-6.0 + 12.0 * k, 0.0, -12.0), k),
                }),
                ..STORM
            };
            for (joint, at) in corners(kind, &storm, step as f32 * 0.7) {
                let away = at.distance(storm.at + Vec3::Y * MIDDLE);
                // What still comes from afar may leave the ball.
                assert!(away < RADIUS || k < 0.99, "{kind:?} {joint}: {at}");
                assert!(at.y > -0.8, "{kind:?} {joint}: {at}");
            }
        }
    }

    #[test]
    fn a_bolt_goes_from_the_cloud_to_where_it_strikes() {
        let all = corners(StormKind::Thunder, &STORM, 0.0);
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
        let joints = pose(StormKind::Tornado, &STORM, 3.0);
        let at = |i: usize| joints[RING as usize + i].w_axis.truncate();
        assert!(at(0).distance(v(-5.0, 0.0, -11.0)) < 0.1, "{}", at(0));
        for i in 1..RINGS {
            let apart = at(i).distance(at(i - 1));
            assert!(apart < (edge(i) - edge(i - 1)) * 1.6, "{i}: {apart}");
        }
    }
}
