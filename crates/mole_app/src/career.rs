//! The player's way through the ten houses: which are open, what they warn about and what they pay.

use mole_gear::map::Plot;
use mole_gear::progress::HouseResult;
use mole_gear::{Equipment, Progress};
use mole_levels::{Campaign, GuardKind, House};
use mole_ui::screens::HouseCard;

/// The houses as cards to pick from. Each one opens once the house before it is down.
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
    let claws = usize::from(progress.loadout.level(Equipment::Claws));
    if !open {
        "Sink the one before it first".to_owned()
    } else if claws < house.claws_needed {
        format!("Too hard for you. Needs level {} claws", house.claws_needed)
    } else {
        guards(house)
    }
}

fn guards(house: &House) -> String {
    let name = |kind| match kind {
        GuardKind::Homeowner => "owner",
        GuardKind::Dog => "dog",
        GuardKind::Gardener => "gardener",
        GuardKind::PestController => "pest controller",
    };
    let mut names: Vec<_> = house.guards.iter().map(|guard| name(guard.kind)).collect();
    names.dedup();
    if names.is_empty() {
        "Nobody guards it".to_owned()
    } else {
        format!("Watch out for: {}", names.join(", "))
    }
}

/// Ends an attempt and returns the money it paid. Only a win pays.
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
        // The screen rounds to whole percents, so a win can be a hair below the exact share.
        let share = collapsed.max(campaign.rules.win_share);
        campaign.rules.payout(house, share, best)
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

/// The garden, for the map.
#[must_use]
pub fn plot(house: &House) -> Plot {
    let [x, z] = house.ground.plot.map(|side| side / 2.0);
    Plot {
        min: [-x, -z],
        max: [x, z],
    }
}

/// Corners of the box around the house as `[x, z]`, for the map.
#[must_use]
pub fn outline(house: &House) -> [[f32; 2]; 4] {
    let edge = |axis: usize, side: f32| {
        let edges = house
            .blocks
            .iter()
            .map(|block| side * block.at[axis] + block.size[axis] / 2.0);
        side * edges.fold(f32::NEG_INFINITY, f32::max)
    };
    let (west, east) = (edge(0, -1.0), edge(0, 1.0));
    let (north, south) = (edge(1, -1.0), edge(1, 1.0));
    [[west, north], [east, north], [east, south], [west, south]]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn campaign() -> Campaign {
        mole_levels::campaign().unwrap()
    }

    #[test]
    fn a_new_player_can_only_start_the_shed() {
        let cards = house_cards(&campaign(), &Progress::default());
        let open: Vec<_> = cards.iter().filter(|card| !card.locked).collect();
        assert_eq!(cards.len(), 10);
        assert_eq!((open.len(), open[0].id.as_str()), (1, "garden_shed"));
    }

    #[test]
    fn winning_pays_and_opens_the_next_house() {
        let campaign = campaign();
        let shed = &campaign.houses[0];
        let mut progress = Progress::default();
        let paid = finish(&campaign, &mut progress, shed, 0.7, true);
        assert_eq!((paid, progress.money), (shed.payout, shed.payout));
        assert!(!house_cards(&campaign, &progress)[1].locked);
    }

    #[test]
    fn being_caught_pays_nothing_and_opens_nothing() {
        let campaign = campaign();
        let mut progress = Progress::default();
        let paid = finish(&campaign, &mut progress, &campaign.houses[0], 0.9, false);
        assert_eq!((paid, progress.money), (0, 0));
        assert!(house_cards(&campaign, &progress)[1].locked);
    }

    #[test]
    fn winning_again_pays_a_quarter() {
        let campaign = campaign();
        let shed = &campaign.houses[0];
        let mut progress = Progress::default();
        finish(&campaign, &mut progress, shed, 0.8, true);
        let again = finish(&campaign, &mut progress, shed, 0.8, true);
        assert_eq!(again, shed.payout / 4);
    }

    #[test]
    fn weak_claws_are_warned_about_before_the_start() {
        let campaign = campaign();
        let mut progress = Progress::default();
        for house in &campaign.houses {
            finish(&campaign, &mut progress, house, 1.0, true);
        }
        let warned = |progress: &Progress| -> Vec<_> {
            let cards = house_cards(&campaign, progress);
            cards.iter().map(|c| c.remark.contains("claws")).collect()
        };
        let needed: Vec<_> = campaign.houses.iter().map(|h| h.claws_needed > 1).collect();
        assert_eq!(warned(&progress), needed);
        progress.loadout.set_level(Equipment::Claws, 4);
        assert!(!warned(&progress).contains(&true));
    }

    #[test]
    fn every_house_stands_inside_its_garden() {
        for house in &campaign().houses {
            let garden = plot(house);
            let [[west, north], _, [east, south], _] = outline(house);
            assert!(garden.min[0] < west && west < east && east < garden.max[0]);
            assert!(garden.min[1] < north && north < south && south < garden.max[1]);
        }
    }
}
