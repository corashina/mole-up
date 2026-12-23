use feud_levels::{Campaign, House, Owner, Plot, campaign, house_problems, problems};

fn load() -> Campaign {
    campaign().expect("the built-in data loads")
}

#[test]
fn every_house_is_sound() {
    assert_eq!(problems(&load()), Vec::<String>::new());
}

#[test]
fn mistakes_in_the_data_are_reported() {
    let expect = |id: &str, change: fn(&mut House), text: &str| {
        let campaign = load();
        let mut house = campaign.houses.iter().find(|h| h.id == id).unwrap().clone();
        change(&mut house);
        let found = house_problems(&campaign.rules, &house);
        assert!(
            found.iter().any(|p| p.contains(text)),
            "expected {text:?} in {found:?}"
        );
    };
    expect(
        "garden_shed",
        |h| h.blocks[0].walls = "jelly".into(),
        "unknown material jelly",
    );
    expect(
        "glass_villa",
        |h| h.blocks[0].plan[0].rooms[3].walls = Some("jelly".into()),
        "unknown material jelly",
    );
    expect(
        "bungalow",
        |h| {
            let mut second = h.blocks[0].clone();
            second.id = "second".into();
            second.at[0] += 9.0;
            h.blocks.push(second);
        },
        "overlap",
    );
    expect(
        "holiday_cabin",
        |h| h.soft_spots[0].part = "cabin.nothing".into(),
        "missing part",
    );
}

#[test]
fn two_houses_cannot_share_a_saved_game_id() {
    let mut campaign = load();
    campaign.houses.truncate(2);
    campaign.houses[1].id = campaign.houses[0].id.clone();
    assert_eq!(problems(&campaign), ["two houses share an id"]);
}

#[test]
fn both_houses_are_equal_and_face_each_other_across_the_fence() {
    let Campaign { rules, houses, .. } = load();
    for house in &houses {
        let plot = Plot::new([house, house], &rules);
        let [yours, theirs] = Owner::BOTH.map(|owner| plot.parts(owner, house, &rules));
        for (a, b) in yours.iter().zip(&theirs) {
            for axis in [0, 2] {
                assert!((a.min[axis] + b.max[axis]).abs() < 1e-3, "{}", a.id);
            }
            assert_eq!((a.min[1], a.max[1], &a.id), (b.min[1], b.max[1], &b.id));
        }
        // Footings and posts may stand out a little.
        let front = yours.iter().map(|p| p.min[2]).fold(f32::MAX, f32::min);
        assert!((front - plot.garden).abs() < 0.2, "{}: {front}", house.id);
        for part in &yours {
            assert!(part.max[0] < plot.half[0] - 3.0, "{}", part.id);
            assert!(part.max[2] < plot.half[1] - 3.0, "{}", part.id);
        }
    }
}

#[test]
fn different_houses_have_their_fronts_as_far_from_the_fence() {
    let Campaign { rules, houses, .. } = load();
    let plot = Plot::new([&houses[0], &houses[3]], &rules);
    for (owner, house) in Owner::BOTH.into_iter().zip([&houses[0], &houses[3]]) {
        let [_, _, _, front] = house.outline();
        let [_, _, z] = plot.place(owner, [0.0, 0.0, front]);
        assert!((z - owner.sign() * plot.garden).abs() < 1e-4);
    }
}

#[test]
fn a_person_starts_on_the_lawn_of_their_own_side() {
    let Campaign { rules, houses, .. } = load();
    let plot = Plot::new([&houses[0]; 2], &rules);
    for owner in Owner::BOTH {
        let [x, z] = plot.start(owner);
        assert_eq!(Owner::of_side(z), owner);
        assert!(x.abs() < plot.half[0] && z.abs() < plot.garden - 2.0);
    }
}

#[test]
fn prizes_reward_more_destruction_and_a_second_win_never_pays_nothing() {
    let campaign = load();
    let house = campaign.houses.iter().find(|h| h.id == "brick_cottage");
    let house = house.expect("there is a cottage");
    let pay = |share, best| campaign.rules.payout(house, share, best);
    assert_eq!(pay(0.69, None), 0);
    assert_eq!(pay(0.7, None), 240);
    assert_eq!(pay(1.0, None), 360);
    assert_eq!(pay(1.0, Some(0.7)), 120);
    assert_eq!(pay(1.0, Some(1.0)), 60);
    assert_eq!(pay(0.7, Some(1.0)), 60);
}

#[test]
fn mistakes_in_the_shop_are_reported() {
    let expect = |change: fn(&mut Campaign), text: &str| {
        let mut campaign = load();
        change(&mut campaign);
        let found = problems(&campaign);
        assert!(
            found.iter().any(|p| p.contains(text)),
            "expected {text:?} in {found:?}"
        );
    };
    expect(
        |c| c.stock.goods[1].id = c.stock.goods[0].id.clone(),
        "is in the shop twice",
    );
    expect(|c| c.stock.goods[3].price = 0, "free");
    expect(
        |c| c.stock.goods[0].improvements.reverse(),
        "has an improvement that is none",
    );
    expect(
        |c| c.neighbours[0].house = "moon".into(),
        "0 neighbours live there",
    );
}

#[test]
fn coins_go_home_after_a_loss_and_a_win() {
    let Campaign { rules, houses, .. } = load();
    let house = &houses[0];
    let lost = rules.pay(house, false, 0.4, 90, None);
    assert_eq!((lost.kept, lost.prize), (90, 0));
    let won = rules.pay(house, true, 0.7, 200, None);
    assert_eq!((won.kept, won.prize), (200, house.payout));
    let again = rules.pay(house, true, 0.7, 200, Some(0.7));
    assert_eq!((again.kept, again.prize), (50, house.payout / 4));
    assert_eq!(again.total(), 50 + house.payout / 4);
}
