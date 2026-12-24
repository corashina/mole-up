//! Free play: every tool, as good as it gets, for nothing. It never touches the progress.
//!
//! Only the machines in the garden have to be chosen. Use [`Shop::for_free_play`] with this.

use crate::progress::Progress;
use crate::save::SaveDocument;
use crate::shop::Shop;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::BTreeSet;

/// What the browser remembers of free play.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct FreePlay {
    /// Ids of the machines that come along. `None` until the player has chosen.
    pub along: Option<BTreeSet<String>>,
}

impl FreePlay {
    /// A player who has everything in the shop. The first machines on the shelves come along until
    /// the player has chosen others.
    #[must_use]
    pub fn player(&self, shop: &Shop) -> Progress {
        let mut player = Progress {
            tools: shop.best().collect(),
            ..Progress::default()
        };
        let ids: Vec<String> = shop.tools(&player).map(|one| one.id.clone()).collect();
        // What stays has to be at home, or it would move up as soon as another tool goes.
        let stays = ids.into_iter().enumerate().filter(|(place, id)| {
            let comes = self.along.as_ref().map(|along| along.contains(id));
            !comes.unwrap_or(*place < shop.places())
        });
        player.at_home = stays.map(|(_, id)| id).collect();
        player
    }

    /// Remembers what this player takes along.
    pub fn remember(&mut self, shop: &Shop, player: &Progress) {
        self.along = Some(shop.packed(player).map(|one| one.id.clone()).collect());
    }
}

impl SaveDocument for FreePlay {
    const KEY: &'static str = "neighbor-wars.free-play";
    const OLD_KEYS: &'static [&'static str] = &["fence-feud.free-play"];
    const VERSION: u64 = 2;

    /// Version 1 held any five tools. As a choice of machines, that would leave the garden half
    /// empty.
    fn migrate(_: u64, _: Value) -> Option<Value> {
        Some(json!({}))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shop::OfferState;

    fn shop() -> Shop {
        let campaign = wars_levels::campaign().expect("the data loads");
        Shop::new(&campaign, |_| true).for_free_play()
    }

    fn packed(shop: &Shop, player: &Progress) -> Vec<String> {
        shop.packed(player).map(|one| one.id.clone()).collect()
    }

    #[test]
    fn everything_is_there_and_cannot_get_better() {
        let shop = shop();
        let player = FreePlay::default().player(&shop);
        for offer in shop.offers(&player) {
            assert_eq!(offer.state, OfferState::Finished, "{}", offer.goods.id);
        }
        assert_eq!(packed(&shop, &player).len(), shop.places());
    }

    #[test]
    fn the_choice_of_tools_comes_back() {
        let shop = shop();
        let mut free = FreePlay::default();
        let mut player = free.player(&shop);
        shop.pack(&mut player, "catapult").expect("it stays");
        assert!(!packed(&shop, &player).contains(&"catapult".to_owned()));
        assert_eq!(packed(&shop, &player).len(), shop.places() - 1);
        shop.pack(&mut player, "magnet").expect("there is room");
        free.remember(&shop, &player);
        assert_eq!(free.player(&shop), player);
    }

    #[test]
    fn an_older_choice_makes_room_for_five_machines() {
        let old = json!({ "along": ["plane", "crane", "catapult"] });
        let new = FreePlay::migrate(1, old).expect("it converts");
        let free: FreePlay = serde_json::from_value(new).expect("it loads");
        assert_eq!(free, FreePlay::default());
    }

    #[test]
    fn a_player_can_leave_everything_at_home() {
        let shop = shop();
        let free = FreePlay {
            along: Some(BTreeSet::new()),
        };
        assert!(packed(&shop, &free.player(&shop)).is_empty());
    }
}
