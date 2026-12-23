//! The levels of the game as plain data, independent of any engine.
//!
//! The numbers live in `data/`. [`campaign`] loads them, [`House::parts`] turns a
//! house into boxes to build, and [`problems`] explains what is wrong with a level.

mod check;
mod model;
mod parts;
mod plan;
mod rooms;
mod support;

pub use check::{house_problems, problems};
pub use model::*;
pub use parts::{Opening, Part, PartKind};
pub use plan::{Plan, plan};
pub use rooms::Room;
pub use support::{Support, WeakPoint};

const HOUSES: [&str; 10] = [
    include_str!("../data/houses/01_garden_shed.json"),
    include_str!("../data/houses/02_holiday_cabin.json"),
    include_str!("../data/houses/03_brick_cottage.json"),
    include_str!("../data/houses/04_bungalow.json"),
    include_str!("../data/houses/05_beach_house.json"),
    include_str!("../data/houses/06_garden_villa.json"),
    include_str!("../data/houses/07_town_house.json"),
    include_str!("../data/houses/08_farmhouse.json"),
    include_str!("../data/houses/09_glass_villa.json"),
    include_str!("../data/houses/10_grand_mansion.json"),
];

/// Prices and stats of all equipment, for the equipment crate to read.
pub const EQUIPMENT_JSON: &str = include_str!("../data/equipment.json");

/// Everything the game needs to know about its levels.
#[derive(Clone, Debug)]
pub struct Campaign {
    pub rules: Rules,
    pub shop: Shop,
    /// In the order they are played.
    pub houses: Vec<House>,
}

/// Loads the built-in levels.
///
/// # Errors
/// If a data file does not match the format. The tests load every file.
pub fn campaign() -> Result<Campaign, serde_json::Error> {
    Ok(Campaign {
        rules: serde_json::from_str(include_str!("../data/rules.json"))?,
        shop: serde_json::from_str(EQUIPMENT_JSON)?,
        houses: HOUSES
            .iter()
            .map(|text| serde_json::from_str(text))
            .collect::<Result<_, _>>()?,
    })
}

impl Ground {
    /// Name of the soil at a point, or `None` above the lawn and in the bedrock.
    #[must_use]
    pub fn soil_at(&self, [x, y, z]: [f32; 3]) -> Option<&str> {
        let depth = -y;
        if depth < 0.0 {
            return None;
        }
        let layer = self.layers.iter().find(|l| depth < l.to)?;
        let inside =
            |p: &&Pocket| (0..3).all(|i| p.min[i] <= [x, y, z][i] && [x, y, z][i] < p.max[i]);
        Some(
            self.pockets
                .iter()
                .rev()
                .find(inside)
                .map_or(&layer.soil, |p| &p.soil),
        )
    }
}

impl Shop {
    /// Prices of everything that can be bought, starting claws included at 0.
    pub fn prices(&self) -> impl Iterator<Item = u32> + '_ {
        let others = [
            &self.sonar,
            &self.map,
            &self.vibration_sensor,
            &self.quiet_paws,
            &self.explosives,
        ];
        self.claws
            .iter()
            .map(|c| c.price)
            .chain(others.into_iter().flatten().map(|p| p.price))
    }
}

impl Rules {
    /// Money for a win that brought down `share` of the house.
    ///
    /// `best` is the best share from earlier wins of the same house. A replay pays
    /// for the improvement, or a small repeat fee if that is more, so a player who
    /// spent badly can always earn their way forward.
    #[must_use]
    pub fn payout(&self, house: &House, share: f32, best: Option<f32>) -> u32 {
        if share < self.win_share {
            return 0;
        }
        let full = |share: f32| {
            let extra = (share.min(1.0) - self.win_share) / (1.0 - self.win_share);
            house.payout as f32 * (1.0 + extra * (self.full_collapse_bonus - 1.0))
        };
        let earned = match best {
            None => full(share),
            Some(best) => (full(share) - full(best.max(self.win_share)))
                .max(house.payout as f32 * self.repeat_share),
        };
        earned.round() as u32
    }
}
