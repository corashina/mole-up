//! Water in the ground. It turns soil to mud, which holds a house less well.

use rapier3d::math::Vector;

use crate::{STEP, Soil};

/// Water comes out in a ball of this size, and spreads this fast, in metres and seconds.
const FIRST_SPLASH: f32 = 0.5;
const SPREAD: f32 = 1.0;
/// Steps between two looks at which soil got wet. Each look redraws soil.
const SOAK_STEPS: u32 = 10;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Flood {
    pub at: Vector,
    /// How far the water has spread by now, in metres.
    pub radius: f32,
    /// How far it will spread.
    pub full_radius: f32,
    /// Seconds until the water is gone. The mud stays.
    pub left: f32,
}

#[derive(Default)]
pub struct Floods {
    pub all: Vec<Flood>,
    steps: u32,
}

impl Floods {
    pub fn start(&mut self, at: Vector, radius: f32, seconds: f32) {
        self.all.push(Flood {
            at,
            radius: FIRST_SPLASH.min(radius),
            full_radius: radius,
            left: seconds,
        });
    }

    /// Lets water spread and time pass. Returns whether soil turned to mud.
    pub fn step(&mut self, soil: &mut Soil) -> bool {
        self.steps = self.steps.wrapping_add(1);
        let look = self.steps.is_multiple_of(SOAK_STEPS);
        let mut softened = false;
        for flood in &mut self.all {
            flood.radius = (flood.radius + SPREAD * STEP).min(flood.full_radius);
            flood.left -= STEP;
            if look {
                softened |= soil.soak(flood.at, flood.radius);
            }
        }
        self.all.retain(|flood| flood.left > 0.0);
        softened
    }
}
