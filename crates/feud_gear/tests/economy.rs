//! Walks through the ten fights with the real shop and the real pay, to see that the coins leave
//! the player a choice after each one.

use feud_gear::progress::HouseResult;
use feud_gear::shop::OfferState;
use feud_gear::{Progress, Shop};
use feud_levels::{Campaign, GoodsKind};

/// Coins for the damage to a whole house, and for one plane, as the fight has them.
const WHOLE_HOUSE: f32 = 700.0;
const PLANE: u32 = 100;

/// The tools that were built when these prices were made. The shop hides the others.
const FIRST_TOOLS: fn(&str) -> bool = |id| ["catapult", "plane"].contains(&id);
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
        let campaign = feud_levels::campaign().expect("the data loads");
        Self {
            shop: Shop::new(&campaign, known),
            campaign,
            progress: Progress::default(),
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

    /// Whether they can pay for each of two things or more, but not for all of them.
    fn has_to_choose(&self) -> bool {
        let found = self.affordable();
        let all: u32 = found.iter().map(|(price, _)| price).sum();
        found.len() > 1 && all > self.progress.money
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

/// Coins for everything in the shop.
fn everything(campaign: &Campaign) -> u32 {
    let goods = campaign.stock.goods.iter();
    goods
        .map(|one| one.price + one.improvements.iter().map(|i| i.price).sum::<u32>())
        .sum()
}

#[test]
fn a_lost_first_fight_pays_for_a_new_tool() {
    // In simulated fights without a plane, 37 of 38 lost ones paid 60 coins, and 28 paid 150.
    for (known, share) in [(ALL_TOOLS, 0.1), (FIRST_TOOLS, 0.22)] {
        let mut player = Player::new(known, 0);
        player.fight(0, share);
        let found = player.affordable();
        let new = |id: &String| !player.shop.tools(&player.progress).any(|t| t.id == *id);
        assert!(found.iter().any(|(_, id)| new(id)), "{found:?}");
    }
}

#[test]
fn a_first_win_is_a_choice() {
    for known in [ALL_TOOLS, FIRST_TOOLS] {
        // The last hit often breaks a little more than it has to.
        for share in [0.7, 0.75] {
            let mut player = Player::new(known, 0);
            player.fight(0, share);
            assert!(player.has_to_choose(), "{:?}", player.affordable());
        }
    }
}

#[test]
fn each_fight_leaves_a_choice() {
    for (calls, on_the_most_expensive) in [(1, false), (1, true), (3, false), (3, true)] {
        let mut player = Player::new(ALL_TOOLS, calls);
        for number in 0..10 {
            player.fight(number, 0.7);
            let found = player.affordable();
            assert!(player.has_to_choose(), "fight {number}: {found:?}");
            player.spend_all(on_the_most_expensive);
        }
    }
}

#[test]
fn the_first_tools_alone_last_for_three_fights() {
    for (calls, on_the_most_expensive) in [(1, false), (1, true), (3, false), (3, true)] {
        let mut player = Player::new(FIRST_TOOLS, calls);
        for number in 0..3 {
            player.fight(number, 0.7);
            assert!(!player.affordable().is_empty(), "fight {number}");
            player.spend_all(on_the_most_expensive);
        }
        let mut offers = player.shop.offers(&player.progress);
        assert!(offers.any(|offer| offer.state != OfferState::Finished));
    }
}

#[test]
fn ten_wins_pay_for_most_of_the_shop_but_not_for_all() {
    for calls in [1, 3] {
        let mut player = Player::new(ALL_TOOLS, calls);
        let mut earned = 0;
        for number in 0..10 {
            earned += player.fight(number, 0.7);
            player.spend_all(false);
        }
        let share = earned as f32 / everything(&player.campaign) as f32;
        assert!((0.6..=0.75).contains(&share), "{calls} calls: {share}");
    }
}

#[test]
fn who_loses_each_fight_once_also_pays_for_most_but_not_for_all() {
    for calls in [1, 3] {
        let mut player = Player::new(ALL_TOOLS, calls);
        let mut earned = 0;
        for number in 0..10 {
            for share in [0.3, 0.7] {
                earned += player.fight(number, share);
                player.spend_all(true);
            }
        }
        let share = earned as f32 / everything(&player.campaign) as f32;
        assert!((0.6..0.85).contains(&share), "{calls} calls: {share}");
    }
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
fn each_win_brings_something_new_whatever_the_neighbours_like() {
    let mut campaign = feud_levels::campaign().expect("the data loads");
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
        assert!((1..=3).contains(&news), "win {number}: {news} new things");
    }
}

#[test]
fn improvements_suit_the_tool_and_leave_the_other_side_time() {
    let campaign = feud_levels::campaign().expect("the data loads");
    for goods in &campaign.stock.goods {
        assert!(!goods.improvements.is_empty(), "{}", goods.id);
        for better in &goods.improvements {
            let (id, kind) = (&goods.id, goods.kind);
            // A catapult then still loads for almost 5 seconds. Closing a hole takes 2.
            assert!(better.wait >= 0.6, "{id} is too fast");
            // A call has to stay a choice between a hit now and coins for the shop.
            assert!(better.call_price >= 0.7, "{id} is too cheap");
            let breaks = matches!(kind, GoodsKind::Machine | GoodsKind::Shield);
            assert!(better.health == 0 || breaks, "nobody breaks {id}");
            let costs = kind == GoodsKind::Call;
            assert!(better.call_price == 1.0 || costs, "{id} costs nothing");
            let waits = kind != GoodsKind::Shield;
            assert!(better.wait == 1.0 || waits, "{id} has no wait");
        }
    }
}
