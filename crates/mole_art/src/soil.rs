//! How soil, buried props and breakable services look.
//!
//! The digging code owns the terrain shape. It should call [`surface`] for each
//! vertex it makes; everything else here is ready-made props.

use crate::mesh::{Grain, Material, Mesh, Rng, Surface, frame};
use crate::palette::{self, Rgb};
use glam::{Affine3A, Quat, Vec3};
use std::f32::consts::TAU;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Soil {
    Topsoil,
    Clay,
    Sand,
    Mud,
    Gravel,
    Rock,
}

impl Soil {
    pub const ALL: [Soil; 6] = [
        Soil::Topsoil,
        Soil::Clay,
        Soil::Sand,
        Soil::Mud,
        Soil::Gravel,
        Soil::Rock,
    ];

    pub const fn color(self) -> Rgb {
        match self {
            Soil::Topsoil => palette::SOIL_TOPSOIL,
            Soil::Clay => palette::SOIL_CLAY,
            Soil::Sand => palette::SOIL_SAND,
            Soil::Mud => palette::SOIL_MUD,
            Soil::Gravel => palette::SOIL_GRAVEL,
            Soil::Rock => palette::SOIL_ROCK,
        }
    }
}

/// Look of a dug surface at `p`, with gentle bands so tunnels show depth and
/// direction. Neighbouring vertices of different soils blend by themselves.
pub fn surface(soil: Soil, p: Vec3) -> Surface {
    let band = (p.y * 5.0 + (p.x * 0.9).sin() * 0.6 + (p.z * 0.7).cos() * 0.6).sin();
    let shade = 1.0 + 0.10 * band + 0.05 * (p.x * 2.3 + p.z * 1.7).sin();
    let material = if soil == Soil::Mud {
        Material::Shiny
    } else {
        Material::Grit
    };
    Surface::new(soil.color().shade(shade), material)
}

/// A faceted stone or boulder.
pub fn rock(radius: f32, seed: u32) -> Mesh {
    let mut r = Rng::new(seed);
    let mut m = Mesh::new();
    let s = Surface::new(palette::SOIL_ROCK.shade(r.range(0.9, 1.2)), Material::Grit);
    let mut c = crate::mesh::box_corners(Vec3::splat(-radius), Vec3::splat(radius));
    for p in &mut c {
        *p = *p * Vec3::new(1.0, 0.75, 0.9) * r.range(0.62, 1.0) + r.jitter(radius * 0.15);
    }
    m.hexa(c, radius * 0.38, s);
    m
}

/// Wriggly tapering root, growing from `a` towards `b`, with side shoots.
pub fn root(a: Vec3, b: Vec3, thickness: f32, seed: u32) -> Mesh {
    let mut r = Rng::new(seed);
    let mut m = Mesh::new();
    let s = Surface::wood(palette::ROOT, Grain::Y);
    let len = (b - a).length();
    let path: Vec<_> = (0..7)
        .map(|i| {
            let t = i as f32 / 6.0;
            (
                a.lerp(b, t) + r.jitter(len * 0.05),
                thickness * (1.0 - 0.8 * t),
            )
        })
        .collect();
    m.tube(&path, 7, s);
    for i in [2, 3, 4] {
        let (p, w) = path[i];
        let end = p + (b - a) * 0.22 + r.jitter(len * 0.25);
        let mid = p.lerp(end, 0.5) + r.jitter(len * 0.04);
        m.tube(
            &[(p, w * 0.6), (mid, w * 0.4), (end, w * 0.12)],
            5,
            s.color(palette::ROOT.shade(0.9)),
        );
    }
    m
}

/// A plump, friendly worm about 30 cm long, lying along X.
pub fn worm(phase: f32) -> Mesh {
    let mut m = Mesh::new();
    let s = Surface::paint(palette::WORM);
    let at = |i: f32| {
        Vec3::new(
            i * 0.05 - 0.15,
            0.03 + 0.02 * (i * 1.4 + phase).sin().abs(),
            0.05 * (i * 1.1 + phase).sin(),
        )
    };
    let path: Vec<_> = (0..8)
        .map(|i| (at(i as f32), if i == 0 { 0.014 } else { 0.022 }))
        .collect();
    m.tube(&path, 8, s);
    let band = [(at(4.0), 0.028), (at(4.7), 0.028)];
    m.tube(&band, 8, s.color(palette::WORM.shade(0.85)));
    let head = at(7.0);
    for z in [-0.012, 0.012] {
        m.ball(
            head + Vec3::new(0.016, 0.016, z),
            Vec3::splat(0.008),
            Quat::IDENTITY,
            4,
            Surface::new(palette::EYE_DARK, Material::Shiny),
        );
    }
    m
}

/// Cartoon bone lying along X.
pub fn bone(length: f32) -> Mesh {
    let mut m = Mesh::new();
    let s = Surface::paint(palette::BONE);
    let (h, r) = (length * 0.5, length * 0.09);
    m.tube(
        &[(Vec3::X * -h, r), (Vec3::ZERO, r * 0.75), (Vec3::X * h, r)],
        8,
        s,
    );
    for x in [-h, h] {
        for z in [-1.0, 1.0] {
            m.ball(
                Vec3::new(x * 1.08, 0.0, z * r * 1.0),
                Vec3::splat(r * 1.45),
                Quat::IDENTITY,
                6,
                s,
            );
        }
    }
    m
}

/// Spiral shell for sandy soil.
pub fn shell(size: f32) -> Mesh {
    let mut m = Mesh::new();
    for i in 0..14 {
        let t = i as f32 / 13.0;
        let (s, c) = (t * TAU * 2.2).sin_cos();
        let r = size * 0.55 * (1.0 - t * 0.85);
        let tint = palette::BONE.mix(palette::BLOSSOM, if i % 2 == 0 { 0.15 } else { 0.55 });
        let p = Vec3::new(c * r * 0.6, t * size * 0.9, s * r * 0.6);
        m.ball(
            p,
            Vec3::splat(r * 0.75),
            Quat::IDENTITY,
            5,
            Surface::paint(tint),
        );
    }
    m
}

/// Cluster of glowing crystals for deep rock.
pub fn crystals(size: f32, seed: u32) -> Mesh {
    let mut r = Rng::new(seed);
    let mut m = Mesh::new();
    for i in 0..5 {
        let a = i as f32 * TAU / 5.0 + r.range(-0.3, 0.3);
        let lean = if i == 0 { 0.1 } else { r.range(0.35, 0.7) };
        let d = Vec3::new(a.cos() * lean, 1.0, a.sin() * lean).normalize();
        let h = size * if i == 0 { 1.0 } else { r.range(0.45, 0.75) };
        let s = Surface::new(
            palette::WALL_LILAC.mix(palette::SONAR, r.range(0.0, 0.45)),
            Material::Shiny,
        );
        m.beam(
            Vec3::ZERO,
            d * h * 0.75,
            (h * 0.24, h * 0.24),
            1.1,
            h * 0.03,
            s,
        );
        m.beam(
            d * h * 0.75,
            d * h,
            (h * 0.264, h * 0.264),
            0.1,
            h * 0.02,
            s,
        );
    }
    m
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Service {
    Water,
    Gas,
    Copper,
    PowerCable,
}

impl Service {
    /// In metres, without the collars.
    pub fn radius(self) -> f32 {
        match self {
            Self::Water => 0.11,
            Self::Gas => 0.08,
            Self::Copper => 0.05,
            Self::PowerCable => 0.04,
        }
    }
}

/// Pipe or cable through `points`, with collars at the joints. When `cut` is
/// set the far end is open, bent and jagged.
pub fn service(kind: Service, points: &[Vec3], cut: bool) -> Mesh {
    let mut m = Mesh::new();
    let r = kind.radius();
    let color = match kind {
        Service::Water => palette::PIPE_WATER,
        Service::Gas => palette::PIPE_GAS,
        Service::Copper => palette::PIPE_COPPER,
        Service::PowerCable => palette::CABLE_BLACK,
    };
    let s = Surface::new(
        color,
        if kind == Service::PowerCable {
            Material::Paint
        } else {
            Material::Shiny
        },
    );
    let path: Vec<_> = points.iter().map(|p| (*p, r)).collect();
    m.tube(&path, 10, s);
    // A raised ring from one height to another along the pipe.
    let mut ring = |at: Vec3, d: Vec3, ends: [f32; 2], wide: f32, color: Rgb| {
        let start = m.vertices.len();
        let profile = [
            (r * 0.9, ends[0]),
            (r * wide, ends[0]),
            (r * wide, ends[1]),
            (r * 0.9, ends[1]),
        ];
        m.lathe(Vec3::ZERO, &profile, 10, s.color(color));
        let turn = Quat::from_rotation_arc(Vec3::Y, d);
        m.transform_from(start, Affine3A::from_rotation_translation(turn, at));
    };
    for w in points.windows(2) {
        let d = (w[1] - w[0]).normalize_or(Vec3::X);
        let len = (w[1] - w[0]).length();
        if kind == Service::PowerCable {
            // Red stripes warn that this one bites.
            for i in 1..(len / 0.45) as u32 {
                let at = w[0] + d * (i as f32 * 0.45);
                ring(at, d, [0.0, 0.08], 1.25, palette::CABLE_RED);
            }
        } else {
            for at in [w[0] + d * r, w[1] - d * r] {
                ring(at, d, [-0.07, 0.07], 1.35, color.shade(0.78));
            }
        }
    }
    if let (true, Some(&(end, _))) = (cut, path.last()) {
        let d = (end - points[points.len() - 2]).normalize_or(Vec3::X);
        let (x, _, z) = frame(d);
        for i in 0..7 {
            let (sn, cs) = (i as f32 * TAU / 7.0).sin_cos();
            let o = x * cs + z * sn;
            let tip = end + d * (0.10 + 0.05 * (i % 3) as f32) + o * r * 1.7;
            let strand = if kind == Service::PowerCable {
                palette::PIPE_COPPER
            } else {
                color.shade(1.1)
            };
            m.beam(
                end + o * r * 0.8,
                tip,
                (r * 0.6, r * 0.18),
                0.35,
                r * 0.05,
                s.color(strand),
            );
        }
    }
    m
}

/// Mound of fresh dirt where the mole comes up, about `radius` wide each way.
pub fn molehill(radius: f32, seed: u32) -> Mesh {
    let mut r = Rng::new(seed);
    let mut m = Mesh::new();
    let s = Surface::new(palette::SOIL_TOPSOIL, Material::Grit);
    let profile = [
        (1.0, -0.05),
        (0.92, 0.08),
        (0.74, 0.28),
        (0.52, 0.46),
        (0.36, 0.52),
        (0.27, 0.45),
        (0.22, 0.2),
        (0.0, 0.1),
    ]
    .map(|(a, b)| (a * radius, b * radius));
    m.lathe(Vec3::ZERO, &profile, 18, s);
    m.bend_from(0, |p| {
        let a = p.z.atan2(p.x);
        p * (1.0 + 0.07 * (a * 3.0).sin() + 0.05 * (a * 5.0 + 1.0).sin())
    });
    m.tint_from(0, |p, c| {
        if Vec3::new(p.x, 0.0, p.z).length() < radius * 0.26 {
            c.shade(0.4)
        } else {
            c
        }
    });
    for _ in 0..16 {
        let (sn, cs) = r.range(0.0, TAU).sin_cos();
        let d = radius * r.range(0.55, 1.35);
        let h = (1.0 - d / radius).max(0.0) * radius * 0.8;
        let k = radius * r.range(0.05, 0.12);
        m.block(
            Vec3::new(cs * d, h + k * 0.3, sn * d),
            Vec3::splat(k * 2.0) * (Vec3::ONE + r.jitter(0.3)),
            k * 0.5,
            s.color(palette::SOIL_TOPSOIL.shade(r.range(0.85, 1.25))),
        );
    }
    m
}
