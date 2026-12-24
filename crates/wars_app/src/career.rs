//! The player's way through the ten neighbours: which are open, what they pay, and the tools for
//! the next fight.

use wars_core::Relative;
use wars_gear::progress::HouseResult;
use wars_gear::{Progress, Shop};
use wars_levels::{Campaign, House, Improvement, Pay};
use wars_tools::{Item, Kit, Tuning};
use wars_ui::screens::{HouseCard, Mode};

use crate::Helper;

/// The shop with the tools and the people that the game has.
#[must_use]
pub fn shop(campaign: &Campaign) -> Shop {
    Shop::new(campaign, |id| {
        Item::from_id(id).is_some() || Relative::from_id(id).is_some()
    })
}

/// The houses as cards to pick from. Each one opens once the one before it is down.
#[must_use]
pub fn house_cards(campaign: &Campaign, progress: &Progress) -> Vec<HouseCard> {
    let mut open = true;
    (1..)
        .zip(&campaign.houses)
        .map(|(size, house)| {
            let neighbour = campaign.neighbour(&house.id).cloned();
            let (who, hint, favourite) =
                neighbour.map_or_else(Default::default, |n| (n.who, n.hint, n.favourite));
            let goods = campaign.stock.goods.iter().find(|one| one.id == favourite);
            let share = campaign.rules.win_share;
            let card = HouseCard {
                id: house.id.clone(),
                name: house.name.clone(),
                who,
                hint,
                favourite: goods.map(|one| (one.id.clone(), one.name.clone())),
                prize: pay(campaign, progress, house, share, 0, true).prize,
                size,
                locked: !open,
            };
            open = progress.house(&house.id).is_some_and(|past| past.completed);
            card
        })
        .collect()
}

/// The same cards for free play, where all of them are open.
#[must_use]
pub fn free_cards(campaign: &Campaign) -> Vec<HouseCard> {
    let mut cards = house_cards(campaign, &Progress::default());
    for card in &mut cards {
        card.locked = false;
    }
    cards
}

/// What you and the neighbour of this house bring into the fight. In free play your calls cost
/// nothing, because the fight starts without coins, and only machines need a place.
#[must_use]
pub fn kits(
    campaign: &Campaign,
    shop: &Shop,
    progress: &Progress,
    house: &House,
    mode: Mode,
) -> [Kit; 2] {
    let goods = shop.packed(progress).chain(shop.always(progress));
    let yours = goods.filter_map(|one| {
        let mut tuning = tuning(shop.improvement(progress, &one.id));
        if mode == Mode::Free {
            tuning.price = 0.0;
        }
        Some((Item::from_id(&one.id)?, tuning))
    });
    let neighbour = campaign.neighbour(&house.id);
    let brings = neighbour.into_iter().flat_map(|one| &one.brings);
    // The data names tools that are still to come.
    let theirs = brings.filter_map(|id| Item::from_id(id));
    let yours = match mode {
        Mode::Street => Kit::tuned(yours),
        Mode::Free => Kit::everything(yours),
    };
    [yours, Kit::new(theirs)]
}

/// Who of the family comes along to a fight: everybody whose help the player has bought.
#[must_use]
pub fn family(shop: &Shop, progress: &Progress) -> Vec<Helper> {
    let bought = shop.always(progress).filter_map(|one| {
        Some(Helper {
            who: Relative::from_id(&one.id)?,
            rest: shop.improvement(progress, &one.id).wait,
        })
    });
    bought.collect()
}

fn tuning(better: Improvement) -> Tuning {
    Tuning {
        wait: better.wait,
        health: better.health,
        price: better.call_price,
        amount: better.amount,
    }
}

fn pay(
    campaign: &Campaign,
    progress: &Progress,
    house: &House,
    collapsed: f32,
    left: u32,
    won: bool,
) -> Pay {
    let past = progress.house(&house.id).filter(|past| past.completed);
    let best = past.map(|past| f32::from(past.best_collapse_percent) / 100.0);
    campaign.rules.pay(house, won, collapsed, left, best)
}

/// Ends a fight and returns the coins that go home with the player. `collapsed` is the share of the
/// neighbour's house that came down, and `left` is what the player has in the purse.
pub fn finish(
    campaign: &Campaign,
    progress: &mut Progress,
    house: &House,
    collapsed: f32,
    left: u32,
    won: bool,
) -> Pay {
    let pay = pay(campaign, progress, house, collapsed, left, won);
    progress.finish_house(HouseResult {
        house_id: &house.id,
        completed: won,
        collapsed,
        payout: pay.total(),
    });
    pay
}

/// Whether the player has won against every neighbour of the street.
#[must_use]
pub fn beat_everybody(campaign: &Campaign, progress: &Progress) -> bool {
    let mut houses = campaign.houses.iter();
    houses.all(|house| progress.house(&house.id).is_some_and(|past| past.completed))
}

#[cfg(test)]
mod tests {
    use wars_gear::FreePlay;

    use super::*;

    fn campaign() -> Campaign {
        wars_levels::campaign().expect("the levels load")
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
        let paid = finish(&campaign, &mut progress, first, 0.7, 390, true);
        assert_eq!((paid.kept, paid.prize), (390, first.payout));
        assert_eq!(progress.money, 390 + first.payout);
        assert!(!house_cards(&campaign, &progress)[1].locked);
    }

    #[test]
    fn the_tenth_win_beats_the_whole_street() {
        let campaign = campaign();
        let mut progress = Progress::default();
        let (last, others) = campaign.houses.split_last().expect("there are houses");
        for house in others {
            finish(&campaign, &mut progress, house, 0.7, 0, true);
        }
        finish(&campaign, &mut progress, last, 0.6, 0, false);
        assert!(!beat_everybody(&campaign, &progress));
        finish(&campaign, &mut progress, last, 0.7, 0, true);
        assert!(beat_everybody(&campaign, &progress));
    }

    #[test]
    fn losing_keeps_the_coins_and_opens_nothing() {
        let campaign = campaign();
        let mut progress = Progress::default();
        let paid = finish(
            &campaign,
            &mut progress,
            &campaign.houses[0],
            0.4,
            120,
            false,
        );
        assert_eq!((paid.total(), progress.money), (120, 120));
        assert!(house_cards(&campaign, &progress)[1].locked);
    }

    #[test]
    fn winning_again_pays_a_quarter() {
        let campaign = campaign();
        let first = &campaign.houses[0];
        let mut progress = Progress::default();
        finish(&campaign, &mut progress, first, 0.8, 400, true);
        let card = &house_cards(&campaign, &progress)[0];
        assert_eq!(card.prize, first.payout / 4);
        let again = finish(&campaign, &mut progress, first, 0.8, 400, true);
        assert_eq!((again.kept, again.prize), (100, first.payout / 4));
    }

    #[test]
    fn the_shop_fills_the_kit() {
        let campaign = campaign();
        let shop = shop(&campaign);
        let first = &campaign.houses[0];
        let mut progress = Progress::default();
        let yours = |progress: &Progress| kits(&campaign, &shop, progress, first, Mode::Street)[0];
        assert_eq!(yours(&progress), Kit::new([Item::Catapult]));

        progress.money = 10_000;
        for id in ["plane", "catapult"] {
            shop.buy(&mut progress, id).expect("for sale");
        }
        let kit = yours(&progress);
        assert!(kit.has(Item::Plane));
        assert!(kit.tuning(Item::Catapult).wait < 1.0);
        shop.pack(&mut progress, "catapult").expect("packed");
        assert!(!yours(&progress).has(Item::Catapult));
    }

    #[test]
    fn free_play_opens_every_house_and_brings_every_tool() {
        let campaign = campaign();
        let shop = shop(&campaign).for_free_play();
        assert!(free_cards(&campaign).iter().all(|card| !card.locked));
        for house in &campaign.houses {
            for item in Item::ALL {
                let free = FreePlay {
                    along: Some([item.id().to_owned()].into()),
                };
                let player = free.player(&shop);
                let [yours, theirs] = kits(&campaign, &shop, &player, house, Mode::Free);
                assert!(yours.has(*item), "{}", item.name());
                assert!(yours.has(Item::Bees) && yours.has(Item::Plane));
                assert_eq!(yours.tuning(*item).price(*item), 0);
                let [_, usual] = kits(&campaign, &shop, &player, house, Mode::Street);
                assert_eq!(theirs, usual, "the neighbour gets no help");
            }
        }
    }

    #[test]
    fn the_shop_sells_every_tool_of_the_game() {
        let campaign = campaign();
        let shop = shop(&campaign);
        for item in Item::ALL {
            let goods = shop.goods(item.id());
            let goods = goods.unwrap_or_else(|| panic!("{} has no price", item.id()));
            assert_eq!(goods.name, item.name(), "one tool has two names");
        }
        assert_eq!(shop.places(), wars_tools::PLACES);
        assert_eq!(shop.for_free_play().places(), wars_tools::MACHINES);
    }
}
