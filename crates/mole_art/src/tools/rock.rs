//! Rocks for the hand and the large stone for the catapult.

use crate::house::kit::noise;
use crate::mesh::{Material, Mesh, Surface};
use crate::palette;
use glam::{Quat, Vec3};

/// Radius of a rock for the hand, in metres.
pub const ROCK: f32 = 0.10;
/// Radius of the catapult's stone.
pub const BOULDER: f32 = 0.24;

/// Fits a hand. Each seed gives another shape.
pub fn build(seed: u32) -> Mesh {
    lump(ROCK, 6, seed)
}

/// The catapult's stone.
pub fn boulder() -> Mesh {
    lump(BOULDER, 9, 11)
}

/// A ball with a few flat sides, as if it broke off something larger.
#[inline(never)]
fn lump(r: f32, detail: u32, seed: u32) -> Mesh {
    let grey = palette::CONCRETE.mix(palette::PATH_STONE, 0.5 * noise(seed, 0, 1));
    let mut m = Mesh::new();
    let size = Vec3::new(1.0, 0.82, 0.92) * r;
    let stone = Surface::new(grey, Material::Grit);
    m.ball(Vec3::ZERO, size, Quat::IDENTITY, detail, stone);
    let cuts: Vec<(Vec3, f32)> = (0..7)
        .map(|i| {
            let side = |k| noise(seed, i, k) * 2.0 - 1.0;
            let out = Vec3::new(side(2), side(3), side(4)).normalize_or(Vec3::Y);
            (out, 0.66 + 0.18 * noise(seed, i, 5))
        })
        .collect();
    m.bend_from(0, |p| {
        cuts.iter().fold(p, |p, (out, far)| {
            let over = p.dot(*out) - far * r;
            // Leaves a little of the curve, so that the edges stay soft.
            p - *out * (over.max(0.0) * 0.85)
        })
    });
    m.tint_from(0, |p, c| c.shade(0.94 + 0.16 * (p.y / r)));
    m
}
