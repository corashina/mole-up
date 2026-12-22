//! The vibration sensor: feels footsteps on the ground above.

use crate::balance::VibrationSensorLevel;
use crate::geometry::{Position, bearing, distance};

/// How long a footstep stays on the display.
pub const TREMOR_LIFETIME_S: f32 = 1.5;
/// Footsteps remembered at once. The oldest makes room for a new one.
const MAX_TREMORS: usize = 12;

/// Who made a footstep.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GuardKind {
    /// Stomps and digs with a shovel.
    Homeowner,
    /// Sniffs and digs down.
    Dog,
    /// Hoses tunnels and sets traps.
    Gardener,
    /// Scans the ground and pumps smoke.
    PestController,
}

/// One footstep of a guard.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Footstep {
    /// Where the foot landed.
    pub position: Position,
    /// How heavy it was, 0 to 1.
    pub strength: f32,
    /// Whose foot it was.
    pub guard: GuardKind,
}

#[derive(Debug, Clone, Copy)]
struct Felt {
    step: Footstep,
    intensity: f32,
    age_s: f32,
}

/// A footstep as the display may show it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Tremor {
    /// How strongly to show it, 0 to 1. Fades with time.
    pub intensity: f32,
    /// Direction in radians relative to where the mole looks, 0 ahead and
    /// positive to the right. `None` if the owned sensor can't tell.
    pub bearing: Option<f32>,
    /// Who it is. `None` if the owned sensor can't tell.
    pub guard: Option<GuardKind>,
}

/// The vibration sensor during one attempt at a house.
#[derive(Debug, Clone)]
pub struct VibrationSensor {
    level: VibrationSensorLevel,
    felt: Vec<Felt>,
}

impl VibrationSensor {
    pub(crate) fn new(level: VibrationSensorLevel) -> Self {
        Self {
            level,
            felt: Vec::with_capacity(MAX_TREMORS),
        }
    }

    /// Everything felt recently, turned to match the mole's current view.
    pub fn tremors(&self, mole: Position, heading: f32) -> impl Iterator<Item = Tremor> + '_ {
        self.felt.iter().map(move |felt| Tremor {
            intensity: felt.intensity * (1.0 - felt.age_s / TREMOR_LIFETIME_S).clamp(0.0, 1.0),
            bearing: self
                .level
                .shows_direction
                .then(|| bearing(mole, heading, felt.step.position)),
            guard: self.level.shows_guard.then_some(felt.step.guard),
        })
    }

    pub(crate) fn feel(&mut self, mole: Position, step: Footstep) {
        let nearness = 1.0 - distance(mole, step.position) / self.level.range_m;
        let intensity = nearness * step.strength.clamp(0.0, 1.0);
        if intensity.is_nan() || intensity <= 0.0 {
            return;
        }
        if self.felt.len() == MAX_TREMORS {
            self.felt.remove(0);
        }
        self.felt.push(Felt {
            step,
            intensity,
            age_s: 0.0,
        });
    }

    pub(crate) fn update(&mut self, dt: f32) {
        for felt in &mut self.felt {
            felt.age_s += dt;
        }
        self.felt.retain(|felt| felt.age_s < TREMOR_LIFETIME_S);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::balance::GearBalance;

    fn sensor(level: usize) -> VibrationSensor {
        VibrationSensor::new(GearBalance::placeholder().vibration_sensor[level - 1].clone())
    }

    fn step(x: f32) -> Footstep {
        Footstep {
            position: [x, 0.0, 0.0],
            strength: 1.0,
            guard: GuardKind::Dog,
        }
    }

    fn first(sensor: &VibrationSensor) -> Option<Tremor> {
        sensor.tremors([0.0; 3], 0.0).next()
    }

    #[test]
    fn closer_steps_feel_stronger() {
        let mut sensor = sensor(1);
        sensor.feel([0.0; 3], step(2.0));
        sensor.feel([0.0; 3], step(6.0));
        let felt: Vec<_> = sensor.tremors([0.0; 3], 0.0).collect();
        assert!(felt[0].intensity > felt[1].intensity);
    }

    #[test]
    fn steps_out_of_range_are_not_felt() {
        let mut sensor = sensor(1);
        sensor.feel([0.0; 3], step(8.5));
        assert_eq!(first(&sensor), None);
    }

    #[test]
    fn each_level_tells_more() {
        let told = [1, 2, 3].map(|level| {
            let mut sensor = sensor(level);
            sensor.feel([0.0; 3], step(2.0));
            let tremor = first(&sensor).unwrap();
            (tremor.bearing.is_some(), tremor.guard)
        });
        assert_eq!(
            told,
            [(false, None), (true, None), (true, Some(GuardKind::Dog))]
        );
    }

    #[test]
    fn steps_fade_away() {
        let mut sensor = sensor(1);
        sensor.feel([0.0; 3], step(2.0));
        sensor.update(TREMOR_LIFETIME_S);
        assert_eq!(first(&sensor), None);
    }
}
