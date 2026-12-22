//! The six pieces of equipment and which levels of them the player owns.

use serde::{Deserialize, Serialize};

/// A piece of equipment sold in the shop.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Equipment {
    /// Dig faster and through harder soil.
    Claws,
    /// Shows pipes, foundations and guards, but makes noise.
    Sonar,
    /// Fills in as the mole digs and marks weak points of the house.
    Map,
    /// Warns of footsteps above.
    VibrationSensor,
    /// Makes digging and moving quieter.
    QuietPaws,
    /// Few and very loud, for stubborn foundations.
    Explosives,
}

impl Equipment {
    /// Every piece of equipment, in shop order.
    pub const ALL: [Self; 6] = [
        Self::Claws,
        Self::Sonar,
        Self::Map,
        Self::VibrationSensor,
        Self::QuietPaws,
        Self::Explosives,
    ];
}

/// The level owned of each piece of equipment. 0 means not owned.
///
/// The mole is born with level 1 claws, so claws never read 0.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Loadout {
    claws: u8,
    sonar: u8,
    map: u8,
    vibration_sensor: u8,
    quiet_paws: u8,
    explosives: u8,
}

impl Default for Loadout {
    fn default() -> Self {
        Self {
            claws: 1,
            sonar: 0,
            map: 0,
            vibration_sensor: 0,
            quiet_paws: 0,
            explosives: 0,
        }
    }
}

impl Loadout {
    /// The owned level, where 0 means not owned.
    pub fn level(&self, equipment: Equipment) -> u8 {
        match equipment {
            Equipment::Claws => self.claws.max(1),
            Equipment::Sonar => self.sonar,
            Equipment::Map => self.map,
            Equipment::VibrationSensor => self.vibration_sensor,
            Equipment::QuietPaws => self.quiet_paws,
            Equipment::Explosives => self.explosives,
        }
    }

    /// Sets the owned level. The shop is the normal way to raise one.
    pub fn set_level(&mut self, equipment: Equipment, level: u8) {
        let slot = match equipment {
            Equipment::Claws => &mut self.claws,
            Equipment::Sonar => &mut self.sonar,
            Equipment::Map => &mut self.map,
            Equipment::VibrationSensor => &mut self.vibration_sensor,
            Equipment::QuietPaws => &mut self.quiet_paws,
            Equipment::Explosives => &mut self.explosives,
        };
        *slot = level;
    }
}
