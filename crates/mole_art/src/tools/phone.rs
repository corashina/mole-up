//! The mobile phone that calls the plane.

use super::{shiny, v};
use crate::mesh::{Material, Mesh, Surface};
use crate::palette;
use glam::{Mat4, Quat, Vec3, Vec4};

/// Chunky phone with an aerial. The origin is the middle of the back, where the palm is. The
/// screen looks along +Z, and the top is +Y.
#[inline(never)]
pub fn build() -> Mesh {
    let mut m = Mesh::new();
    let case = Surface::paint(palette::WALL_CORAL);
    m.block(v(0.0, 0.0, 0.016), v(0.086, 0.190, 0.032), 0.012, case);
    m.block(
        v(0.0, 0.0, 0.031),
        v(0.074, 0.176, 0.008),
        0.003,
        Surface::paint(palette::INK),
    );
    m.block(
        v(0.0, 0.043, 0.036),
        v(0.060, 0.070, 0.004),
        0.001,
        Surface::new(palette::WINDOW_GLASS, Material::Glow),
    );
    // A small plane on the screen.
    let ink = Surface::new(palette::DOOR_RED, Material::Glow);
    m.block(v(0.0, 0.043, 0.039), v(0.008, 0.040, 0.002), 0.0005, ink);
    m.block(v(0.0, 0.048, 0.039), v(0.044, 0.009, 0.002), 0.0005, ink);
    m.block(v(0.0, 0.027, 0.039), v(0.020, 0.006, 0.002), 0.0005, ink);
    for row in 0..4 {
        for column in 0..3 {
            let at = v(
                (column as f32 - 1.0) * 0.021,
                -0.012 - row as f32 * 0.018,
                0.036,
            );
            let c = match (row, column) {
                (3, 0) => palette::GRASS,
                (3, 2) => palette::DOOR_RED,
                _ => palette::TRIM_CREAM,
            };
            m.ball(
                at,
                v(0.0085, 0.0062, 0.0035),
                Quat::IDENTITY,
                3,
                Surface::paint(c),
            );
        }
    }
    m.tube(
        &[
            (v(0.030, 0.090, 0.014), 0.0075),
            (v(0.031, 0.135, 0.013), 0.0055),
            (v(0.031, 0.140, 0.013), 0.0085),
        ],
        6,
        shiny(palette::METAL_DARK),
    );
    m
}

/// Turns the phone so that it lies in the left hand of [`super::hands::held`], with the screen away
/// from the palm.
pub const IN_HAND: Mat4 = Mat4::from_cols(
    Vec4::new(0.0, -1.0, 0.0, 0.0),
    Vec4::new(0.0, 0.0, -1.0, 0.0),
    Vec4::new(1.0, 0.0, 0.0, 0.0),
    Vec4::new(0.0, 0.0, 0.0, 1.0),
);

/// Where a finger types the number.
pub const KEYS: Vec3 = v(0.0, -0.035, 0.04);
