//! Noises that guards can hear.

use crate::geometry::Position;

/// What made a noise. Guards may react differently to each.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NoiseKind {
    /// The mole walking or crawling.
    Footstep,
    /// Digging soft ground.
    Dig,
    /// Digging clay, gravel or stone.
    HardDig,
    /// A sonar ping.
    Sonar,
    /// A charge going off.
    Explosion,
}

impl NoiseKind {
    /// Whether quiet paws make this noise smaller.
    pub fn is_made_by_paws(self) -> bool {
        matches!(self, Self::Footstep | Self::Dig | Self::HardDig)
    }
}

/// One noise, ready to hand to the guards.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Noise {
    /// Where it was made.
    pub position: Position,
    /// Distance in metres at which an average listener would just hear it.
    pub radius_m: f32,
    /// What made it.
    pub kind: NoiseKind,
}
