//! The player's way through the ten neighbours: which are open and what they pay.

use mole_gear::Progress;
use mole_gear::progress::HouseResult;
use mole_levels::{Campaign, House};
use mole_tools::Kit;
use mole_ui::screens::HouseCard;

/// The houses as cards to pick from. Each one opens once the one before it is down.
#[must_use]
pub fn house_cards(campaign: &Campaign, progress: &Progress) -> Vec<HouseCard> {
    let mut open = true;
    (1..)
        .zip(&campaign.houses)
        .map(|(size, house)| {
            let card = HouseCard {
                id: house.id.clone(),
                name: house.name.clone(),
                remark: remark(house, progress, open),
                size,
                locked: !open,
            };
            open = progress.house(&house.id).is_some_and(|past| past.completed);
            card
        })
        .collect()
}

fn remark(house: &House, progress: &Progress, open: bool) -> String {
    match progress.house(&house.id) {
        _ if !open => "Beat the neighbour before it first".to_owned(),
        Some(past) if past.completed => format!("Won, {}% down", past.best_collapse_percent),
        Some(past) => format!("Not won yet, {}% down", past.best_collapse_percent),
        None => "A new neighbour".to_owned(),
    }
}

/// What you and the neighbour of this house bring into the fight.
#[must_use]
pub fn kits(_progress: &Progress, _house: &House) -> [Kit; 2] {
    [Kit::default(); 2]
}

/// Ends a fight and returns the coins it paid. Only a win pays. `collapsed` is the share of the
/// neighbour's house that came down.
pub fn finish(
    campaign: &Campaign,
    progress: &mut Progress,
    house: &House,
    collapsed: f32,
    won: bool,
) -> u32 {
    let past = progress.house(&house.id).filter(|past| past.completed);
    let best = past.map(|past| f32::from(past.best_collapse_percent) / 100.0);
    let payout = if won {
        campaign.rules.payout(house, collapsed, best)
    } else {
        0
    };
    progress.finish_house(HouseResult {
        house_id: &house.id,
        completed: won,
        collapsed,
        payout,
    });
    payout
}

#[cfg(test)]
mod tests {
    use super::*;

    fn campaign() -> Campaign {
        mole_levels::campaign().expect("the levels load")
    }

    #[test]
    fn a_new_player_can_only_fight_the_first_neighbour() {
        let campaign = campaign();
        let cards = house_cards(&campaign, &Progress::default());
        let open: Vec<_> = cards.iter().filter(|card| !card.locked).collect();
        assert_eq!(cards.len(), 10);
        assert_eq!((open.len(), &open[0].id), (1, &campaign.houses[0].id));
    }

    #[test]
    fn winning_pays_and_opens_the_next_house() {
        let campaign = campaign();
        let first = &campaign.houses[0];
        let mut progress = Progress::default();
        let paid = finish(&campaign, &mut progress, first, 0.7, true);
        assert_eq!((paid, progress.money), (first.payout, first.payout));
        assert!(!house_cards(&campaign, &progress)[1].locked);
    }

    #[test]
    fn losing_pays_nothing_and_opens_nothing() {
        let campaign = campaign();
        let mut progress = Progress::default();
        let paid = finish(&campaign, &mut progress, &campaign.houses[0], 0.9, false);
        assert_eq!((paid, progress.money), (0, 0));
        assert!(house_cards(&campaign, &progress)[1].locked);
    }

    #[test]
    fn winning_again_pays_a_quarter() {
        let campaign = campaign();
        let first = &campaign.houses[0];
        let mut progress = Progress::default();
        finish(&campaign, &mut progress, first, 0.8, true);
        let again = finish(&campaign, &mut progress, first, 0.8, true);
        assert_eq!(again, first.payout / 4);
    }
}
