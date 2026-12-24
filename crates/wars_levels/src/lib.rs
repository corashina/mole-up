//! The houses of the game as plain data, independent of any engine.
//!
//! The numbers live in `data/`. [`campaign`] loads them, [`House::parts`] turns a house into boxes to
//! build, [`Plot`] puts two of them on one plot, and [`problems`] explains what is wrong.

mod check;
mod model;
mod parts;
mod plan;
mod plot;
mod rooms;
mod shed;
mod shop;
mod support;

pub use wars_core::Owner;

pub use check::{house_problems, problems};
pub use model::*;
pub use parts::{Opening, Part, PartKind};
pub use plot::Plot;
pub use rooms::Room;
pub use shed::Shed;
pub use shop::{Goods, GoodsKind, Improvement, Neighbour, Stock};
pub use support::Support;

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

/// Everything the game needs to know about its fights.
#[derive(Clone, Debug)]
pub struct Campaign {
    pub rules: Rules,
    /// In the order the neighbours are fought.
    pub houses: Vec<House>,
    pub neighbours: Vec<Neighbour>,
    pub stock: Stock,
}

impl Campaign {
    /// The houses of a fight: your own, which is the brick cottage every time, and the neighbour's.
    #[must_use]
    pub fn pair(&self, number: usize) -> [&House; 2] {
        let theirs = &self.houses[number];
        let own = self.houses.iter().find(|h| h.id == "brick_cottage");
        [own.unwrap_or(theirs), theirs]
    }

    /// Who lives in this house.
    #[must_use]
    pub fn neighbour(&self, house_id: &str) -> Option<&Neighbour> {
        self.neighbours.iter().find(|n| n.house == house_id)
    }
}

/// Loads the rules alone.
///
/// # Errors
/// If the data file does not match the format. The tests load it.
pub fn rules() -> Result<Rules, serde_json::Error> {
    serde_json::from_str(include_str!("../data/rules.json"))
}

/// Loads the built-in houses, neighbours and the shop.
///
/// # Errors
/// If a data file does not match the format. The tests load every file.
pub fn campaign() -> Result<Campaign, serde_json::Error> {
    Ok(Campaign {
        rules: rules()?,
        houses: HOUSES
            .iter()
            .map(|text| serde_json::from_str(text))
            .collect::<Result<_, _>>()?,
        neighbours: serde_json::from_str(include_str!("../data/neighbours.json"))?,
        stock: serde_json::from_str(include_str!("../data/shop.json"))?,
    })
}

/// The coins that a player takes home from a fight.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Pay {
    /// What is left of the coins from the damage.
    pub kept: u32,
    /// For the win.
    pub prize: u32,
}

impl Pay {
    #[must_use]
    pub fn total(self) -> u32 {
        self.kept + self.prize
    }
}

impl Rules {
    /// Coins for a fight that brought down `share` of the house, with `left` coins in the purse at
    /// the end. `best` is the best share from earlier wins of the same house, which then pays only
    /// a part.
    #[must_use]
    pub fn pay(&self, house: &House, won: bool, share: f32, left: u32, best: Option<f32>) -> Pay {
        let kept = match best {
            None => left,
            Some(_) => (left as f32 * self.repeat_share).round() as u32,
        };
        let prize = if won {
            self.payout(house, share, best)
        } else {
            0
        };
        Pay { kept, prize }
    }

    /// Coins for a win that brought down `share` of the house.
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
