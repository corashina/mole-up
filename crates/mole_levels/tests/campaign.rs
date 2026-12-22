use mole_levels::{Campaign, House, Support, campaign, house_problems, plan, problems};

fn load() -> Campaign {
    campaign().expect("the built-in data loads")
}

/// Money after winning the first `count` houses once with the same result.
fn earned(campaign: &Campaign, count: usize, share: f32) -> u32 {
    campaign.houses[..count]
        .iter()
        .map(|h| campaign.rules.payout(h, share, None))
        .sum()
}

fn claw_cost(campaign: &Campaign, level: usize) -> u32 {
    campaign.shop.claws[..level].iter().map(|c| c.price).sum()
}

#[test]
fn every_level_is_sound_and_winnable() {
    assert_eq!(problems(&load()), Vec::<String>::new());
}

#[test]
fn mistakes_in_the_data_are_reported() {
    let expect = |index: usize, change: fn(&mut House), text: &str| {
        let mut campaign = load();
        change(&mut campaign.houses[index]);
        let found = house_problems(&campaign, &campaign.houses[index]);
        assert!(
            found.iter().any(|p| p.contains(text)),
            "expected {text:?} in {found:?}"
        );
    };
    expect(
        0,
        |h| h.ground.layers[0].soil = "jelly".into(),
        "unknown soil jelly",
    );
    expect(
        0,
        |h| h.blocks[0].walls = "jelly".into(),
        "unknown material jelly",
    );
    expect(3, |h| h.blocks[1].at[0] -= 1.0, "overlap");
    expect(3, |h| h.blocks[1].at[0] += 0.5, "too narrow for guards");
    expect(1, |h| h.guards[0].spawn = [0.0, 0.0], "against an obstacle");
    expect(
        1,
        |h| h.guards[0].patrol = vec![[-6.0, 0.0], [6.0, 0.0]],
        "goes through an obstacle",
    );
    expect(2, |h| h.utilities[0].path[0][1] = 1.0, "leaves the soil");
    expect(
        2,
        |h| h.utilities[0].path = vec![[0.0, -0.3, -9.0], [0.0, -0.3, 9.0]],
        "foundation",
    );
    expect(
        1,
        |h| h.soft_spots[0].part = "cabin.nothing".into(),
        "missing part",
    );
    expect(
        4,
        |h| (h.blocks[0].bays, h.blocks[0].inner_walls) = (4, vec![4.2]),
        "out of every guard's reach",
    );
    expect(
        9,
        |h| h.ground.pockets[1].min[0] = -18.0,
        "rock blocks the straight way",
    );
    expect(6, |h| h.claws_needed = 1, "needs claws level 3");
    expect(
        0,
        |h| h.ground.layers[0].soil = "rock".into(),
        "needs claws level 4",
    );
}

#[test]
fn two_houses_cannot_share_a_saved_game_id() {
    let mut campaign = load();
    campaign.houses.truncate(2);
    campaign.houses[1].id = campaign.houses[0].id.clone();
    assert_eq!(problems(&campaign), ["two houses share an id"]);
}

/// The house must still stand after one footing goes, so there is something to plan.
/// The shed is the lesson that shows a collapse at once.
#[test]
fn no_single_footing_wins_a_house() {
    let campaign = load();
    for house in &campaign.houses {
        let support = Support::new(house, &campaign.rules);
        let best = support.weak_points()[0].share;
        assert!(
            best < campaign.rules.win_share,
            "{}: one footing brings down {best}",
            house.id
        );
        assert!(best > 0.05, "{}: no footing is worth looking for", house.id);
    }
}

/// Digging is fast, so a large house lasts longer only if more of it must be undermined.
#[test]
fn large_houses_take_more_work() {
    let campaign = load();
    let work = |house: &House| {
        let claws = &campaign.shop.claws[house.claws_needed - 1];
        plan(house, &campaign.rules, claws.max_hardness, claws.dig_speed)
            .unwrap()
            .footings
            .len()
    };
    let small = campaign.houses[..3].iter().map(work).max().unwrap();
    for house in &campaign.houses[6..] {
        assert!(
            work(house) >= small * 2,
            "{}: {} footings, small houses need up to {small}",
            house.id,
            work(house)
        );
    }
}

/// Even someone who only just wins each house, and spends half the money on other
/// things, can buy the claws a house needs before reaching it.
#[test]
fn needed_claws_are_affordable_in_time() {
    let campaign = load();
    for (index, house) in campaign.houses.iter().enumerate() {
        let (money, cost) = (
            earned(&campaign, index, campaign.rules.win_share),
            claw_cost(&campaign, house.claws_needed),
        );
        assert!(
            cost * 2 <= money,
            "{}: claws cost {cost}, earned {money}",
            house.id
        );
    }
}

#[test]
fn prices_leave_choices_until_the_end() {
    let campaign = load();
    let last = campaign.houses.len() - 1;
    let everything: u32 = campaign.shop.prices().sum();
    let cheapest = campaign.shop.prices().filter(|p| *p > 0).min().unwrap();
    assert!(
        cheapest <= earned(&campaign, 1, 0.7),
        "the first win buys nothing"
    );
    assert!(
        earned(&campaign, last, 0.85) < everything,
        "a typical player owns everything before the last house"
    );
    assert!(
        earned(&campaign, last, 1.0) >= everything,
        "a perfect player cannot own everything for the last house"
    );
}

#[test]
fn payouts_reward_more_destruction_and_replays_never_pay_nothing() {
    let campaign = load();
    let house = &campaign.houses[2];
    let pay = |share, best| campaign.rules.payout(house, share, best);
    assert_eq!(pay(0.69, None), 0);
    assert_eq!(pay(0.7, None), 240);
    assert_eq!(pay(1.0, None), 360);
    assert_eq!(pay(1.0, Some(0.7)), 120);
    assert_eq!(pay(1.0, Some(1.0)), 60);
    assert_eq!(pay(0.7, Some(1.0)), 60);
}
