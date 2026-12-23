//! How soil and the things in it look.
//!
//! The simulation owns the shape of the ground. Call [`surface`] for each vertex of it;
//! everything else here is ready-made props.

use crate::mesh::{Grain, Material, Mesh, Rng, Surface};
use crate::palette::{self, Rgb};
use glam::{Affine3A, Quat, Vec3};
use std::f32::consts::TAU;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Soil {
    Topsoil,
    /// Soil that water ran into.
    Mud,
}

impl Soil {
    pub const ALL: [Soil; 2] = [Soil::Topsoil, Soil::Mud];

    pub const fn color(self) -> Rgb {
        match self {
            Soil::Topsoil => palette::SOIL_TOPSOIL,
            Soil::Mud => palette::SOIL_MUD,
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

/// Mound of fresh dirt where a mole comes up, about `radius` wide each way.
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
