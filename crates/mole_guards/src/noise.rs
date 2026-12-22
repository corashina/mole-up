//! What the mole's work sounds like, and how strongly a guard notices it.
//!
//! Every noise travels two ways: through the air, which soil muffles, and through the ground as
//! vibration. A guard notices whichever arrives stronger.

use crate::Vec3;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NoiseKind {
    Footstep,
    /// Digging soft soil.
    Dig,
    /// Scraping clay, gravel or stone.
    HardDig,
    Sonar,
    CableSnap,
    PipeBurst,
    Explosion,
    /// Part of the house coming down.
    Collapse,
}

/// How a kind of noise behaves.
struct NoiseShape {
    /// Metres at which an average listener just hears it, when the game gives no radius.
    radius: f32,
    /// Share of the radius it covers through open air.
    air: f32,
    /// Share of the radius it covers through the ground.
    ground: f32,
    /// Suspicion added by hearing it at full strength.
    impact: f32,
}

impl NoiseKind {
    fn shape(self) -> NoiseShape {
        let (radius, air, ground, impact) = match self {
            Self::Footstep => (3.0, 1.0, 0.7, 0.02),
            Self::Dig => (9.0, 0.45, 1.0, 0.05),
            Self::HardDig => (14.0, 0.5, 1.0, 0.09),
            Self::Sonar => (16.0, 0.2, 1.0, 0.15),
            Self::CableSnap => (10.0, 1.0, 0.6, 0.30),
            Self::PipeBurst => (14.0, 0.85, 1.0, 0.50),
            Self::Explosion => (40.0, 1.0, 1.0, 0.80),
            Self::Collapse => (60.0, 1.0, 1.0, 0.40),
        };
        NoiseShape {
            radius,
            air,
            ground,
            impact,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Noise {
    pub at: Vec3,
    pub kind: NoiseKind,
    /// Metres at which an average listener would just hear it.
    pub radius: f32,
}

impl Noise {
    /// A noise with the usual radius for its kind.
    pub fn new(kind: NoiseKind, at: Vec3) -> Self {
        Self {
            at,
            kind,
            radius: kind.shape().radius,
        }
    }

    pub fn with_radius(mut self, radius: f32) -> Self {
        self.radius = radius;
        self
    }

    /// How strongly a listener notices this, from 0 (not at all) to 1 (right on top of it).
    /// `ears` and `feet` scale how well they pick up air and ground noise.
    pub(crate) fn strength_at(&self, listener: Vec3, ears: f32, feet: f32) -> f32 {
        let shape = self.kind.shape();
        let distance = self.at.distance(listener);
        let muffling = 1.0 + 1.5 * self.at.depth();
        let through = |share: f32| {
            let reach = self.radius * share;
            if reach > 0.0 {
                (1.0 - distance / reach).max(0.0)
            } else {
                0.0
            }
        };
        through(shape.air * ears / muffling).max(through(shape.ground * feet))
    }

    pub(crate) fn impact(&self) -> f32 {
        self.kind.shape().impact
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn heard(noise: Noise, metres_away: f32) -> f32 {
        noise.strength_at(Vec3::new(metres_away, 0.0, 0.0), 1.0, 1.0)
    }

    #[test]
    fn noise_fades_with_distance_and_then_stops() {
        let dig = Noise::new(NoiseKind::Dig, Vec3::new(0.0, -1.0, 0.0));
        assert!(heard(dig, 1.0) > heard(dig, 5.0));
        assert!(heard(dig, 5.0) > 0.0);
        assert_eq!(heard(dig, 20.0), 0.0);
    }

    #[test]
    fn quiet_paws_carry_less_far() {
        let dig = Noise::new(NoiseKind::Dig, Vec3::new(0.0, -1.0, 0.0));
        assert!(heard(dig, 6.0) > 0.0);
        assert_eq!(heard(dig.with_radius(4.5), 6.0), 0.0);
        assert_eq!(heard(dig.with_radius(0.0), 0.5), 0.0);
    }

    #[test]
    fn soil_muffles_air_but_carries_vibration() {
        let snap = |y| Noise::new(NoiseKind::CableSnap, Vec3::new(0.0, y, 0.0));
        assert!(heard(snap(0.0), 5.0) > heard(snap(-2.0), 5.0));
        let sonar = Noise::new(NoiseKind::Sonar, Vec3::new(0.0, -2.0, 0.0));
        assert!(heard(sonar, 10.0) > 0.0);
    }
}
