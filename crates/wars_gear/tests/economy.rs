//! Walks through the ten fights with the real shop and the real pay, to see that the coins leave
//! the player a choice after each one.

use wars_gear::progress::HouseResult;
use wars_gear::shop::OfferState;
use wars_gear::{Progress, Shop};
use wars_levels::{Campaign, Goods};

/// Coins for the damage to a whole house, and for one plane, as the fight has them.
const WHOLE_HOUSE: f32 = 700.0;
const PLANE: u32 = 100;

const ALL_TOOLS: fn(&str) -> bool = |_| true;

/// Someone who plays the campaign.
struct Player {
    campaign: Campaign,
    shop: Shop,
    progress: Progress,
    /// Planes that they phone for in each fight, if they have the phone number.
    calls: u32,
}

impl Player {
    fn new(known: fn(&str) -> bool, calls: u32) -> Self {
        let campaign = wars_levels::campaign().expect("the data loads");
        Self {
            shop: Shop::new(&campaign, known),
            progress: Progress::new(campaign.stock.start_coins),
            campaign,
            calls,
        }
    }

    /// Ends a fight that brought down `share` of the house, and returns the coins it paid.
    fn fight(&mut self, number: usize, share: f32) -> u32 {
        let rules = &self.campaign.rules;
        let house = &self.campaign.houses[number];
        let won = share >= rules.win_share;
        let past = self.progress.house(&house.id).filter(|past| past.completed);
        let best = past.map(|past| f32::from(past.best_collapse_percent) / 100.0);
        let phones = self.progress.tools.contains_key("plane");
        let spent = if phones { self.calls * PLANE } else { 0 };
        let left = ((share * WHOLE_HOUSE).round() as u32).saturating_sub(spent);
        let payout = rules.pay(house, won, share, left, best).total();
        self.progress.finish_house(HouseResult {
            house_id: &house.id,
            completed: won,
            collapsed: share,
            payout,
        });
        payout
    }

    /// Prices of what the player can pay for now, from the cheapest, with the ids.
    fn affordable(&self) -> Vec<(u32, String)> {
        let offers = self.shop.offers(&self.progress);
        let mut found: Vec<_> = offers
            .filter_map(|offer| match offer.state {
                OfferState::ForSale { price } => Some((price, offer.goods.id.clone())),
                _ => None,
            })
            .collect();
        found.sort();
        found
    }

    /// Buys the most expensive thing again and again, or the cheapest.
    fn spend_all(&mut self, on_the_most_expensive: bool) {
        loop {
            let mut found = self.affordable();
            if on_the_most_expensive {
                found.reverse();
            }
            let Some((_, id)) = found.first() else {
                return;
            };
            self.shop.buy(&mut self.progress, id).expect("for sale");
        }
    }
}

#[test]
fn a_new_player_chooses_between_first_tools() {
    let mut player = Player::new(ALL_TOOLS, 0);
    assert!(player.shop.first_choice(&player.progress));
    let found = player.affordable();
    let all: u32 = found.iter().map(|(price, _)| price).sum();
    assert!(found.len() >= 6, "{found:?}");
    assert!(all > 2 * player.progress.money, "nobody gets everything");
    player.spend_all(false);
    assert!(player.progress.tools.len() >= 2, "more than one tool");
    assert!(!player.shop.first_choice(&player.progress));
}

#[test]
fn a_player_without_coins_can_earn_their_way_on() {
    for stuck_at in 1..10 {
        let mut player = Player::new(ALL_TOOLS, 0);
        for number in 0..stuck_at {
            player.fight(number, 0.7);
        }
        player.spend_all(true);
        player.progress.money = 0;
        // They can't win the next fight, so they beat the first neighbour again.
        let fights = (1..).find(|_| {
            player.fight(0, 0.7);
            !player.affordable().is_empty()
        });
        assert!(fights <= Some(4), "stuck at {stuck_at}: {fights:?} fights");
    }
}

#[test]
fn ten_wins_pay_for_about_two_thirds_of_the_shop() {
    let mut player = Player::new(ALL_TOOLS, 1);
    let goods = &player.campaign.stock.goods;
    let price =
        |one: &Goods| one.price + one.improvements.iter().map(|more| more.price).sum::<u32>();
    let all: u32 = goods.iter().map(price).sum();
    player.progress.tools.insert("plane".to_owned(), 1);
    for number in 0..10 {
        player.fight(number, 0.7);
    }
    let share = player.progress.money as f32 / all as f32;
    assert!((0.6..0.75).contains(&share), "{share}");
}

#[test]
fn each_win_brings_something_new_whatever_the_neighbours_like() {
    let mut campaign = wars_levels::campaign().expect("the data loads");
    for neighbour in &mut campaign.neighbours {
        neighbour.favourite = "rocks".to_owned();
    }
    let mut player = Player::new(ALL_TOOLS, 0);
    player.shop = Shop::new(&campaign, ALL_TOOLS);
    // Nothing is left to use after the last one.
    for number in 0..9 {
        let before = player.progress.clone();
        player.fight(number, 0.7);
        let news = player.shop.news(&before, &player.progress).count();
        assert!((1..=4).contains(&news), "win {number}: {news} new things");
    }
}
