//! What the player keeps between houses, and between visits.

use crate::equipment::Loadout;
use crate::save::SaveDocument;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;

/// The player's best result on one house.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct HouseRecord {
    /// Whether the house has ever been brought down.
    pub completed: bool,
    /// The most of it ever collapsed, 0 to 100.
    pub best_collapse_percent: u8,
}

/// How one attempt at a house ended.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HouseResult<'a> {
    /// The house's permanent id.
    pub house_id: &'a str,
    /// Whether enough of it collapsed to win.
    pub completed: bool,
    /// How much of it collapsed, 0 to 1.
    pub collapsed: f32,
    /// Money earned, worked out by the level rules.
    pub payout: u32,
}

/// Money, equipment and results. Being caught never takes any of it away.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Progress {
    /// Money to spend in the shop.
    pub money: u32,
    /// Equipment owned.
    pub loadout: Loadout,
    /// Best result for each house played, by house id.
    pub houses: BTreeMap<String, HouseRecord>,
}

impl Progress {
    /// Adds the payout and keeps the better of the old and new result. Call it
    /// once for each attempt.
    pub fn finish_house(&mut self, result: HouseResult<'_>) {
        self.money = self.money.saturating_add(result.payout);
        let record = self.houses.entry(result.house_id.to_owned()).or_default();
        record.completed |= result.completed;
        let collapsed = if result.collapsed.is_finite() {
            result.collapsed.clamp(0.0, 1.0)
        } else {
            0.0
        };
        // Rounding down never shows a win too early.
        let percent = (collapsed * 100.0 + 1e-3) as u8;
        record.best_collapse_percent = record.best_collapse_percent.max(percent);
    }

    /// The best result on a house, if it has been played.
    pub fn house(&self, house_id: &str) -> Option<&HouseRecord> {
        self.houses.get(house_id)
    }
}

impl SaveDocument for Progress {
    const KEY: &'static str = "mole-up.progress";
    const VERSION: u64 = 1;

    fn migrate(_from: u64, _data: Value) -> Option<Value> {
        None
    }

    fn repair(mut self) -> Self {
        for record in self.houses.values_mut() {
            record.best_collapse_percent = record.best_collapse_percent.min(100);
        }
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn result(completed: bool, collapsed: f32, payout: u32) -> HouseResult<'static> {
        HouseResult {
            house_id: "garden_shed",
            completed,
            collapsed,
            payout,
        }
    }

    #[test]
    fn worse_replay_keeps_the_best_result() {
        let mut progress = Progress::default();
        progress.finish_house(result(true, 0.92, 100));
        progress.finish_house(result(false, 0.30, 10));
        assert_eq!(
            progress.house("garden_shed"),
            Some(&HouseRecord {
                completed: true,
                best_collapse_percent: 92
            })
        );
    }

    #[test]
    fn payouts_add_up() {
        let mut progress = Progress::default();
        progress.finish_house(result(true, 0.8, 100));
        progress.finish_house(result(true, 0.8, 40));
        assert_eq!(progress.money, 140);
    }

    #[test]
    fn money_stops_at_the_limit() {
        let mut progress = Progress {
            money: u32::MAX - 1,
            ..Progress::default()
        };
        progress.finish_house(result(true, 0.8, 100));
        assert_eq!(progress.money, u32::MAX);
    }

    #[test]
    fn just_short_of_the_target_is_not_rounded_up() {
        let mut progress = Progress::default();
        progress.finish_house(result(false, 0.699, 0));
        assert_eq!(progress.houses["garden_shed"].best_collapse_percent, 69);
    }
}
