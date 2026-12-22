//! Prices and stats for every level of every piece of equipment.
//!
//! The numbers are data, owned by the level design. Entry 0 of each list is
//! level 1. Level 1 claws are what the mole starts with, so they must be free.

use crate::equipment::{Equipment, Loadout};
use crate::sonar::WAVE_SPEED_M_S;
use serde::{Deserialize, Serialize};
use std::fmt;

/// One level of claws.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ClawsLevel {
    /// Price in the shop.
    pub price: u32,
    /// How fast soil gives way, where 1.0 is the starting claws.
    pub dig_speed: f32,
    /// The hardest soil these claws can dig.
    pub max_hardness: u8,
    /// How wide a tunnel they dig, where 1.0 is the starting claws.
    pub tunnel_width: f32,
}

impl ClawsLevel {
    /// How fast the mole moves while it digs, where 1.0 is with the starting claws. `mole_sim`
    /// moves it by the same rule: at the full digging speed the best claws would be hard to steer.
    pub fn pace(&self) -> f32 {
        self.dig_speed.sqrt()
    }
}

/// One level of sonar.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SonarLevel {
    /// Price in the shop.
    pub price: u32,
    /// How far a ping reaches.
    pub range_m: f32,
    /// Wait between pings.
    pub cooldown_s: f32,
    /// How far away guards hear a ping.
    pub noise_radius_m: f32,
    /// Whether guards show up as well as pipes and foundations.
    pub shows_guards: bool,
}

/// One level of the map.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MapLevel {
    /// Price in the shop.
    pub price: u32,
    /// How close the mole must come to a weak point to mark it.
    pub weak_point_range_m: f32,
    /// Whether marks show how close each weak point is to giving way.
    pub shows_strain: bool,
}

/// One level of the vibration sensor.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct VibrationSensorLevel {
    /// Price in the shop.
    pub price: u32,
    /// How far away a heavy footstep is felt.
    pub range_m: f32,
    /// Whether it shows which way the footsteps are.
    pub shows_direction: bool,
    /// Whether it tells a dog from a person.
    pub shows_guard: bool,
}

/// One level of quiet paws.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct QuietPawsLevel {
    /// Price in the shop.
    pub price: u32,
    /// Digging and moving noise radius is multiplied by this, 0 to 1.
    pub noise_multiplier: f32,
}

/// One level of explosives.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ExplosivesLevel {
    /// Price in the shop.
    pub price: u32,
    /// Charges for each attempt at a house. They refill for free.
    pub charges: u8,
    /// Time from planting to the bang.
    pub fuse_s: f32,
    /// Size of the hole.
    pub blast_radius_m: f32,
    /// Push on nearby pieces, where 1.0 is the level 1 charge.
    pub power: f32,
    /// How far away guards hear the bang.
    pub noise_radius_m: f32,
}

/// Every price and stat of the equipment.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GearBalance {
    /// Levels of claws. Level 1 is free and owned from the start.
    pub claws: Vec<ClawsLevel>,
    /// Levels of sonar.
    pub sonar: Vec<SonarLevel>,
    /// Levels of the map.
    pub map: Vec<MapLevel>,
    /// Levels of the vibration sensor.
    pub vibration_sensor: Vec<VibrationSensorLevel>,
    /// Levels of quiet paws.
    pub quiet_paws: Vec<QuietPawsLevel>,
    /// Levels of explosives.
    pub explosives: Vec<ExplosivesLevel>,
}

/// Why a balance table can't be used.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BalanceError {
    /// The text isn't a balance table.
    Unreadable(String),
    /// A list is empty, or longer than a level number can count.
    LevelCount(Equipment),
    /// The starting claws must cost nothing.
    StartingClawsNotFree,
    /// Each level of claws must dig at least as hard soil as the one before.
    ClawsGetWeaker,
    /// A number is negative, infinite or otherwise out of range.
    OutOfRange {
        /// Which equipment.
        equipment: Equipment,
        /// Which level, counted from 1.
        level: usize,
        /// Which field.
        field: &'static str,
    },
}

impl fmt::Display for BalanceError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Unreadable(reason) => write!(f, "equipment table can't be read: {reason}"),
            Self::LevelCount(equipment) => {
                write!(f, "{equipment:?} needs between 1 and 255 levels")
            }
            Self::StartingClawsNotFree => write!(f, "level 1 claws must have a price of 0"),
            Self::ClawsGetWeaker => write!(f, "claws lose hardness at a higher level"),
            Self::OutOfRange {
                equipment,
                level,
                field,
            } => write!(f, "{equipment:?} level {level}: {field} is out of range"),
        }
    }
}

impl std::error::Error for BalanceError {}

impl GearBalance {
    /// Reads and checks a table written as JSON.
    pub fn from_json(text: &str) -> Result<Self, BalanceError> {
        let balance: Self =
            serde_json::from_str(text).map_err(|e| BalanceError::Unreadable(e.to_string()))?;
        balance.check()?;
        Ok(balance)
    }

    /// Placeholder numbers, for tests and previews until the real table exists.
    pub fn placeholder() -> Self {
        let claws = |price, dig_speed, max_hardness, tunnel_width| ClawsLevel {
            price,
            dig_speed,
            max_hardness,
            tunnel_width,
        };
        let sonar = |price, range_m, cooldown_s, noise_radius_m, shows_guards| SonarLevel {
            price,
            range_m,
            cooldown_s,
            noise_radius_m,
            shows_guards,
        };
        let map = |price, weak_point_range_m, shows_strain| MapLevel {
            price,
            weak_point_range_m,
            shows_strain,
        };
        let sensor = |price, range_m, shows_direction, shows_guard| VibrationSensorLevel {
            price,
            range_m,
            shows_direction,
            shows_guard,
        };
        let paws = |price, noise_multiplier| QuietPawsLevel {
            price,
            noise_multiplier,
        };
        let explosives = |price, charges, blast_radius_m, power| ExplosivesLevel {
            price,
            charges,
            fuse_s: 4.0,
            blast_radius_m,
            power,
            noise_radius_m: 40.0,
        };
        Self {
            claws: vec![
                claws(0, 1.0, 1, 1.0),
                claws(150, 1.35, 2, 1.1),
                claws(400, 1.75, 3, 1.2),
                claws(900, 2.25, 4, 1.3),
            ],
            sonar: vec![
                sonar(200, 8.0, 8.0, 14.0, false),
                sonar(450, 12.0, 6.0, 14.0, true),
                sonar(850, 18.0, 5.0, 11.0, true),
            ],
            map: vec![map(100, 4.0, false), map(350, 12.0, true)],
            vibration_sensor: vec![
                sensor(150, 8.0, false, false),
                sensor(350, 12.0, true, false),
                sensor(700, 16.0, true, true),
            ],
            quiet_paws: vec![paws(200, 0.8), paws(500, 0.6), paws(950, 0.45)],
            explosives: vec![
                explosives(300, 1, 1.5, 1.0),
                explosives(650, 2, 1.75, 1.25),
                explosives(1100, 3, 2.0, 1.6),
            ],
        }
    }

    /// Checks that every number makes sense.
    pub fn check(&self) -> Result<(), BalanceError> {
        for equipment in Equipment::ALL {
            if !(1..=255).contains(&self.level_count(equipment)) {
                return Err(BalanceError::LevelCount(equipment));
            }
        }
        if self.price(Equipment::Claws, 1) != Some(0) {
            return Err(BalanceError::StartingClawsNotFree);
        }
        for (i, l) in self.claws.iter().enumerate() {
            above_zero(Equipment::Claws, i, "dig_speed", l.dig_speed)?;
            above_zero(Equipment::Claws, i, "tunnel_width", l.tunnel_width)?;
        }
        if !self.claws.is_sorted_by_key(|l| l.max_hardness) {
            return Err(BalanceError::ClawsGetWeaker);
        }
        for (i, l) in self.sonar.iter().enumerate() {
            above_zero(Equipment::Sonar, i, "range_m", l.range_m)?;
            // A new ping ends the wave before it, so that one must be done.
            let done = l.cooldown_s.is_finite() && l.cooldown_s >= l.range_m / WAVE_SPEED_M_S;
            require(done, Equipment::Sonar, i, "cooldown_s")?;
            zero_or_more(Equipment::Sonar, i, "noise_radius_m", l.noise_radius_m)?;
        }
        for (i, l) in self.map.iter().enumerate() {
            let range = l.weak_point_range_m;
            zero_or_more(Equipment::Map, i, "weak_point_range_m", range)?;
        }
        for (i, l) in self.vibration_sensor.iter().enumerate() {
            above_zero(Equipment::VibrationSensor, i, "range_m", l.range_m)?;
        }
        for (i, l) in self.quiet_paws.iter().enumerate() {
            let ok = (0.0..=1.0).contains(&l.noise_multiplier);
            require(ok, Equipment::QuietPaws, i, "noise_multiplier")?;
        }
        for (i, l) in self.explosives.iter().enumerate() {
            let equipment = Equipment::Explosives;
            require(l.charges > 0, equipment, i, "charges")?;
            zero_or_more(equipment, i, "fuse_s", l.fuse_s)?;
            above_zero(equipment, i, "blast_radius_m", l.blast_radius_m)?;
            above_zero(equipment, i, "power", l.power)?;
            zero_or_more(equipment, i, "noise_radius_m", l.noise_radius_m)?;
        }
        Ok(())
    }

    /// How many levels a piece of equipment has.
    pub fn level_count(&self, equipment: Equipment) -> usize {
        match equipment {
            Equipment::Claws => self.claws.len(),
            Equipment::Sonar => self.sonar.len(),
            Equipment::Map => self.map.len(),
            Equipment::VibrationSensor => self.vibration_sensor.len(),
            Equipment::QuietPaws => self.quiet_paws.len(),
            Equipment::Explosives => self.explosives.len(),
        }
    }

    /// Price of one level, counted from 1. `None` if there is no such level.
    pub fn price(&self, equipment: Equipment, level: u8) -> Option<u32> {
        match equipment {
            Equipment::Claws => at_level(&self.claws, level).map(|l| l.price),
            Equipment::Sonar => at_level(&self.sonar, level).map(|l| l.price),
            Equipment::Map => at_level(&self.map, level).map(|l| l.price),
            Equipment::VibrationSensor => at_level(&self.vibration_sensor, level).map(|l| l.price),
            Equipment::QuietPaws => at_level(&self.quiet_paws, level).map(|l| l.price),
            Equipment::Explosives => at_level(&self.explosives, level).map(|l| l.price),
        }
    }

    /// Lowers any owned level that this table no longer has, for old saves.
    pub fn clamp(&self, loadout: &mut Loadout) {
        for equipment in Equipment::ALL {
            let highest = u8::try_from(self.level_count(equipment)).unwrap_or(u8::MAX);
            loadout.set_level(equipment, loadout.level(equipment).min(highest));
        }
    }
}

/// The stats of a level counted from 1, or `None` for level 0 or past the end.
pub(crate) fn at_level<T>(levels: &[T], level: u8) -> Option<&T> {
    levels.get(usize::from(level).checked_sub(1)?)
}

fn require(
    ok: bool,
    equipment: Equipment,
    index: usize,
    field: &'static str,
) -> Result<(), BalanceError> {
    if ok {
        return Ok(());
    }
    Err(BalanceError::OutOfRange {
        equipment,
        level: index + 1,
        field,
    })
}

fn above_zero(
    equipment: Equipment,
    index: usize,
    field: &'static str,
    value: f32,
) -> Result<(), BalanceError> {
    require(value.is_finite() && value > 0.0, equipment, index, field)
}

fn zero_or_more(
    equipment: Equipment,
    index: usize,
    field: &'static str,
    value: f32,
) -> Result<(), BalanceError> {
    require(value.is_finite() && value >= 0.0, equipment, index, field)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn placeholder_passes_its_own_check() {
        assert_eq!(GearBalance::placeholder().check(), Ok(()));
    }

    #[test]
    fn table_survives_json() {
        let table = GearBalance::placeholder();
        let text = serde_json::to_string(&table).unwrap();
        assert_eq!(GearBalance::from_json(&text), Ok(table));
    }

    #[test]
    fn misspelt_field_is_refused() {
        let text = serde_json::to_string(&GearBalance::placeholder()).unwrap();
        let text = text.replacen("dig_speed", "dig_sped", 1);
        assert!(matches!(
            GearBalance::from_json(&text),
            Err(BalanceError::Unreadable(_))
        ));
    }

    #[test]
    fn starting_claws_must_be_free() {
        let mut table = GearBalance::placeholder();
        table.claws[0].price = 5;
        assert_eq!(table.check(), Err(BalanceError::StartingClawsNotFree));
    }

    #[test]
    fn paws_that_add_noise_are_refused() {
        let mut table = GearBalance::placeholder();
        table.quiet_paws[1].noise_multiplier = 1.5;
        assert_eq!(
            table.check(),
            Err(BalanceError::OutOfRange {
                equipment: Equipment::QuietPaws,
                level: 2,
                field: "noise_multiplier"
            })
        );
    }

    #[test]
    fn clamp_lowers_levels_that_no_longer_exist() {
        let mut loadout = Loadout::default();
        loadout.set_level(Equipment::Map, 9);
        GearBalance::placeholder().clamp(&mut loadout);
        assert_eq!(loadout.level(Equipment::Map), 2);
    }
}
