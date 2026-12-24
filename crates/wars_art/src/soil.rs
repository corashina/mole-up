//! How soil looks. The simulation owns the shape of the ground. Call [`surface`] for each vertex of it.

use crate::mesh::{Material, Surface};
use crate::palette::{self, Rgb};
use glam::Vec3;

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
