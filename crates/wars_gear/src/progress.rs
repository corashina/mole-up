//! What the player keeps between fights, and between visits.

use crate::save::SaveDocument;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use std::collections::{BTreeMap, BTreeSet};

/// The player's best result against one house.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct HouseRecord {
    /// Whether the player has ever won against it.
    pub completed: bool,
    /// The most of it ever collapsed, 0 to 100.
    pub best_collapse_percent: u8,
}

/// How one fight ended.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HouseResult<'a> {
    /// The house's permanent id.
    pub house_id: &'a str,
    /// Whether the player won.
    pub completed: bool,
    /// How much of it collapsed, 0 to 1.
    pub collapsed: f32,
    /// Coins earned in the fight.
    pub payout: u32,
}

/// Coins, tools and results. Losing a fight never takes any of it away.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Progress {
    /// The coins the player has.
    pub money: u32,
    /// Best result for each house played, by house id.
    pub houses: BTreeMap<String, HouseRecord>,
    /// Level of each tool that was bought, by its id: 1 for a new one, and 1 more for each
    /// improvement.
    pub tools: BTreeMap<String, u8>,
    /// Tools that the player has and leaves at home, by id.
    pub at_home: BTreeSet<String>,
}

impl Progress {
    /// Somebody who has never played, with coins for their first tools.
    #[must_use]
    pub fn new(start_coins: u32) -> Self {
        Self {
            money: start_coins,
            ..Self::default()
        }
    }

    /// Adds the payout and keeps the better of the old and new result. Call it
    /// once for each fight.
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
    const KEY: &'static str = "neighbor-wars.progress";
    const OLD_KEYS: &'static [&'static str] = &["fence-feud.progress"];
    const VERSION: u64 = 4;

    fn migrate(from: u64, data: Value) -> Option<Value> {
        match from {
            // Version 2 added the tools. Without them the player has the first ones.
            1 => Some(data),
            // Since version 3 a new player has only rocks. Nobody loses the catapult that they had.
            2 => {
                let mut data = data;
                let tools = data.as_object_mut()?.entry("tools");
                let tools = tools.or_insert_with(|| Value::Object(Map::new()));
                tools.as_object_mut()?.entry("catapult").or_insert(1.into());
                Some(data)
            }
            // Since version 4 the shields need places like every tool. They stay at home if they
            // would push out something that the player has chosen.
            3 => Some(shields_at_home(data)),
            _ => None,
        }
    }

    fn repair(mut self) -> Self {
        for record in self.houses.values_mut() {
            record.best_collapse_percent = record.best_collapse_percent.min(100);
        }
        self
    }
}

/// Leaves those shields at home for which a player of version 3 has no place.
fn shields_at_home(mut data: Value) -> Value {
    const PLACES: usize = 10;
    const SHIELDS: [&str; 2] = ["mattress", "mirror"];
    const FAMILY: [&str; 2] = ["grandpa", "son"];
    let owned = |id: &str| data["tools"].get(id).is_some();
    let mut home: BTreeSet<String> = data["at_home"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|id| Some(id.as_str()?.to_owned()))
        .collect();
    let tools = data["tools"].as_object().into_iter().flatten();
    let mut along = tools
        .filter(|(id, _)| !home.contains(*id))
        .filter(|(id, _)| !SHIELDS.contains(&id.as_str()) && !FAMILY.contains(&id.as_str()))
        .count();
    for shield in SHIELDS.into_iter().filter(|id| owned(id)) {
        if along < PLACES {
            along += 1;
        } else {
            home.insert(shield.to_owned());
        }
    }
    if let Some(data) = data.as_object_mut() {
        data.insert("at_home".to_owned(), home.into_iter().collect());
    }
    data
}

#[cfg(test)]
mod tests {
    use super::*;

    fn result(completed: bool, collapsed: f32, payout: u32) -> HouseResult<'static> {
        HouseResult {
            house_id: "brick_cottage",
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
            progress.house("brick_cottage"),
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
}
