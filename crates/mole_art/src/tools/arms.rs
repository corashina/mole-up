//! The potato cannon, the laser, and the shields against them. Simple shapes for now.

use super::{cloth, shiny, v, wood};
use crate::mesh::{Grain, Material, Mesh, Surface};
use crate::palette;
use glam::{Quat, Vec3};

pub fn potato() -> Mesh {
    let mut m = Mesh::new();
    let skin = Surface::paint(palette::ROOT);
    m.ball(Vec3::ZERO, v(0.07, 0.06, 0.1), Quat::IDENTITY, 1, skin);
    m
}

/// Two wheels, an axle and a trail on the ground.
pub fn cannon() -> Mesh {
    let mut m = Mesh::new();
    let dark = wood(palette::WOOD_DARK, Grain::Z);
    for x in [-0.45, 0.45] {
        m.block(v(x, 0.4, 0.0), v(0.1, 0.8, 0.8), 0.12, dark);
        m.block(v(x * 0.6, 0.85, 0.0), v(0.08, 0.6, 0.3), 0.02, dark);
    }
    m.block(v(0.0, 0.4, 0.0), v(0.9, 0.12, 0.12), 0.02, dark);
    let (hub, end) = (v(0.0, 0.5, 0.0), v(0.0, 0.08, 1.0));
    m.beam(hub, end, (0.2, 0.12), 0.8, 0.02, dark);
    m
}

/// A drain pipe with a red ring at its mouth.
pub fn barrel() -> Mesh {
    let mut m = Mesh::new();
    let pipe = shiny(palette::METAL_DARK);
    m.tube(
        &[(v(0.0, 0.0, 0.6), 0.16), (v(0.0, 0.0, -0.7), 0.13)],
        10,
        pipe,
    );
    let ring = shiny(palette::DOOR_RED);
    m.tube(
        &[(v(0.0, 0.0, -0.65), 0.17), (v(0.0, 0.0, -0.8), 0.17)],
        10,
        ring,
    );
    m
}

/// Three legs.
pub fn laser() -> Mesh {
    let mut m = Mesh::new();
    let leg = shiny(palette::METAL_DARK);
    for foot in [v(-0.5, 0.0, -0.3), v(0.5, 0.0, -0.3), v(0.0, 0.0, 0.6)] {
        m.beam(foot, v(0.0, 1.1, 0.0), (0.09, 0.09), 0.8, 0.01, leg);
    }
    m
}

/// A box with a lens.
pub fn head() -> Mesh {
    let mut m = Mesh::new();
    let case = Surface::paint(palette::WALL_BUTTER);
    m.block(v(0.0, 0.0, 0.05), v(0.34, 0.3, 0.8), 0.03, case);
    let lens = Surface::new(palette::DOOR_RED, Material::Glow);
    m.tube(
        &[(v(0.0, 0.0, -0.3), 0.1), (v(0.0, 0.0, -0.55), 0.13)],
        10,
        lens,
    );
    m
}

/// Open at both ends, because rounded ones would grow when it is stretched.
pub fn beam(radius: f32) -> Mesh {
    let mut m = Mesh::new();
    let light = Surface::new(palette::DOOR_RED, Material::Glow);
    m.lathe(Vec3::ZERO, &[(radius, 0.0), (radius, 1.0)], 6, light);
    m
}

/// A torn one has sunk down.
pub fn mattress(torn: bool) -> Mesh {
    let mut m = Mesh::new();
    let (high, thick) = if torn { (0.5, 0.5) } else { (1.9, 0.24) };
    let middle = Vec3::Y * high * 0.5;
    m.block(
        middle,
        v(1.6, high, thick),
        0.06,
        cloth(palette::WALL_WHITE),
    );
    let stripe = cloth(palette::WALL_SKY);
    for x in [-0.5, 0.0, 0.5] {
        m.block(
            middle + Vec3::X * x,
            v(0.16, high - 0.1, thick + 0.02),
            0.01,
            stripe,
        );
    }
    m
}

/// A broken one is an empty frame.
pub fn mirror(broken: bool) -> Mesh {
    let mut m = Mesh::new();
    let gold = shiny(palette::PIPE_GAS);
    for x in [-0.56, 0.56] {
        m.block(v(x, 0.95, 0.0), v(0.1, 1.9, 0.08), 0.02, gold);
    }
    for y in [0.05, 1.85] {
        m.block(v(0.0, y, 0.0), v(1.1, 0.1, 0.08), 0.02, gold);
    }
    if !broken {
        let glass = shiny(palette::WINDOW_GLASS);
        m.block(v(0.0, 0.95, 0.0), v(1.04, 1.72, 0.03), 0.005, glass);
    }
    m
}
