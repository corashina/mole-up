//! Everything the mole carries during one attempt at a house.

use crate::balance::{ClawsLevel, GearBalance, at_level};
use crate::equipment::{Equipment, Loadout};
use crate::explosives::{Blast, Explosives};
use crate::geometry::{Position, is_real};
use crate::map::{Plot, TunnelMap, WeakPoint};
use crate::noise::{Noise, NoiseKind};
use crate::sonar::{Sonar, SonarTarget};
use crate::vibration::{Footstep, VibrationSensor};
use std::fmt;

/// Longest step the equipment takes at once, for a tab that was in the background.
const MAX_STEP_S: f32 = 0.25;

/// Something the rest of the game must react to.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum GearEvent {
    /// Tell the guards.
    Noise(Noise),
    /// Carve the soil and push the house.
    Blast(Blast),
}

/// How the claws cope with a kind of soil.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum DigRate {
    /// Dig at this multiple of the starting speed.
    Speed(f32),
    /// Better claws are needed. Holds the claws level that would do, if any.
    TooHard {
        /// Lowest claws level that can dig this.
        needed_level: Option<u8>,
    },
}

/// Why a device did nothing.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum UseError {
    /// The player hasn't bought it.
    NotOwned,
    /// The position isn't a real one. Nothing was used up.
    BadPosition,
    /// Ready again after this many seconds.
    CoolingDown(f32),
    /// No charges left for this attempt.
    NoCharges,
}

impl fmt::Display for UseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotOwned => write!(f, "not owned"),
            Self::BadPosition => write!(f, "the position is not a real one"),
            Self::CoolingDown(seconds) => write!(f, "ready in {seconds:.1} s"),
            Self::NoCharges => write!(f, "no charges left"),
        }
    }
}

impl std::error::Error for UseError {}

/// The world around the mole for one step.
#[derive(Debug, Clone, Copy)]
pub struct Surroundings<'a> {
    /// Where the mole is.
    pub mole: Position,
    /// Everything sonar could find. Only read while a ping is spreading.
    pub sonar_targets: &'a [SonarTarget],
    /// Every spot the house still depends on, near or far. A spot missing from
    /// this list counts as collapsed and leaves the map.
    pub weak_points: &'a [WeakPoint],
}

/// The mole's equipment during one attempt. Make a new one for each attempt.
#[derive(Debug, Clone)]
pub struct Kit {
    claws: ClawsLevel,
    claw_hardness: Vec<u8>,
    paw_noise: f32,
    sonar: Option<Sonar>,
    map: Option<TunnelMap>,
    vibration_sensor: Option<VibrationSensor>,
    explosives: Option<Explosives>,
    events: Vec<GearEvent>,
}

impl Kit {
    /// Packs the owned equipment for a house on the given plot.
    pub fn new(balance: &GearBalance, loadout: &Loadout, plot: Plot) -> Self {
        let mut owned = loadout.clone();
        balance.clamp(&mut owned);
        let level = |equipment| owned.level(equipment);
        Self {
            claws: at_level(&balance.claws, level(Equipment::Claws))
                .cloned()
                .unwrap_or(ClawsLevel {
                    price: 0,
                    dig_speed: 1.0,
                    max_hardness: 1,
                    tunnel_width: 1.0,
                }),
            claw_hardness: balance.claws.iter().map(|l| l.max_hardness).collect(),
            paw_noise: at_level(&balance.quiet_paws, level(Equipment::QuietPaws))
                .map_or(1.0, |l| l.noise_multiplier),
            sonar: at_level(&balance.sonar, level(Equipment::Sonar))
                .cloned()
                .map(Sonar::new),
            map: at_level(&balance.map, level(Equipment::Map))
                .cloned()
                .map(|l| TunnelMap::new(l, plot)),
            vibration_sensor: at_level(
                &balance.vibration_sensor,
                level(Equipment::VibrationSensor),
            )
            .cloned()
            .map(VibrationSensor::new),
            explosives: at_level(&balance.explosives, level(Equipment::Explosives))
                .cloned()
                .map(Explosives::new),
            events: Vec::new(),
        }
    }

    /// The claws on the mole's paws.
    pub fn claws(&self) -> &ClawsLevel {
        &self.claws
    }

    /// How far the noise of the paws carries, where 1 is without quiet paws.
    pub fn paw_noise(&self) -> f32 {
        self.paw_noise
    }

    /// The sonar, if owned.
    pub fn sonar(&self) -> Option<&Sonar> {
        self.sonar.as_ref()
    }

    /// The map, if owned.
    pub fn map(&self) -> Option<&TunnelMap> {
        self.map.as_ref()
    }

    /// The vibration sensor, if owned.
    pub fn vibration_sensor(&self) -> Option<&VibrationSensor> {
        self.vibration_sensor.as_ref()
    }

    /// The explosives, if owned.
    pub fn explosives(&self) -> Option<&Explosives> {
        self.explosives.as_ref()
    }

    /// How fast the claws dig soil of this hardness.
    pub fn dig_rate(&self, hardness: u8) -> DigRate {
        if hardness <= self.claws.max_hardness {
            return DigRate::Speed(self.claws.dig_speed);
        }
        let better = self.claw_hardness.iter().position(|&max| hardness <= max);
        DigRate::TooHard {
            needed_level: better.and_then(|i| u8::try_from(i + 1).ok()),
        }
    }

    /// Records a ball of soil the mole just dug out.
    pub fn dug(&mut self, center: Position, radius_m: f32) {
        if let Some(map) = &mut self.map
            && is_real(center)
            && radius_m.is_finite()
        {
            map.dig(center, radius_m);
        }
    }

    /// Reports a noise the mole made. Quiet paws shrink the ones made by paws.
    /// Pings and charges report their own, so don't add those here.
    pub fn make_noise(&mut self, kind: NoiseKind, position: Position, radius_m: f32) {
        let factor = if kind.is_made_by_paws() {
            self.paw_noise
        } else {
            1.0
        };
        self.push_noise(kind, position, radius_m * factor);
    }

    /// Sends out a sonar ping.
    pub fn ping(&mut self, position: Position) -> Result<(), UseError> {
        let sonar = self.sonar.as_mut().ok_or(UseError::NotOwned)?;
        if !is_real(position) {
            return Err(UseError::BadPosition);
        }
        if !sonar.ping(position) {
            return Err(UseError::CoolingDown(sonar.cooldown_left_s()));
        }
        let radius_m = sonar.level().noise_radius_m;
        self.push_noise(NoiseKind::Sonar, position, radius_m);
        Ok(())
    }

    /// Plants a charge and lights the fuse.
    pub fn plant_charge(&mut self, position: Position) -> Result<(), UseError> {
        let explosives = self.explosives.as_mut().ok_or(UseError::NotOwned)?;
        if !is_real(position) {
            return Err(UseError::BadPosition);
        }
        if explosives.plant(position) {
            Ok(())
        } else {
            Err(UseError::NoCharges)
        }
    }

    /// Lets the vibration sensor feel a guard's footstep.
    pub fn feel_footstep(&mut self, mole: Position, step: Footstep) {
        if let Some(sensor) = &mut self.vibration_sensor
            && is_real(mole)
            && is_real(step.position)
        {
            sensor.feel(mole, step);
        }
    }

    /// Moves time forward.
    pub fn update(&mut self, dt: f32, around: Surroundings<'_>) {
        let dt = if dt.is_nan() {
            0.0
        } else {
            dt.clamp(0.0, MAX_STEP_S)
        };
        if let Some(sonar) = &mut self.sonar {
            sonar.update(dt, around.sonar_targets);
        }
        if let Some(map) = &mut self.map {
            map.look(around.mole, around.weak_points);
        }
        if let Some(sensor) = &mut self.vibration_sensor {
            sensor.update(dt);
        }
        if let Some(explosives) = &mut self.explosives {
            let noise_radius_m = explosives.level().noise_radius_m;
            let events = &mut self.events;
            explosives.update(dt, |blast| {
                events.push(GearEvent::Blast(blast));
                if noise_radius_m > 0.0 {
                    events.push(GearEvent::Noise(Noise {
                        position: blast.position,
                        radius_m: noise_radius_m,
                        kind: NoiseKind::Explosion,
                    }));
                }
            });
        }
    }

    /// Takes everything that happened since the last call.
    pub fn drain_events(&mut self) -> std::vec::Drain<'_, GearEvent> {
        self.events.drain(..)
    }

    fn push_noise(&mut self, kind: NoiseKind, position: Position, radius_m: f32) {
        if is_real(position) && radius_m.is_finite() && radius_m > 0.0 {
            self.events.push(GearEvent::Noise(Noise {
                position,
                radius_m,
                kind,
            }));
        }
    }
}
