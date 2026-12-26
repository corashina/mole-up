//! How the neighbour cooks, drives and plays music, and dances to somebody else's.

use crate::{
    behaviour::{Garden, ME},
    common::{self, Plot},
};

use wars_core::Owner;
use wars_rival::Character;
use wars_tools::{Item, Kit, STEP, Tool, Vec3};

/// Somebody with one tool that they like, and the player on the other lawn.
fn with(item: Item, likes: &'static [(&'static str, f32)], timing: f32, seed: u64) -> Garden {
    let who = Character {
        likes,
        likes_rocks: 0.0,
        timing: (timing, 0.0),
        ..Character::average()
    };
    let mut garden = Garden::with(who, seed);
    garden.tools = common::tools_with(1, Kit::new([item, Item::Catapult]));
    garden.foe.at = Vec3::new(1.0, 0.0, 4.0);
    garden.player.eye = Vec3::new(1.0, 1.6, 4.0);
    garden
}

#[test]
fn whoever_has_good_timing_eats_golden_sausages() {
    for (timing, golden) in [(1.0, true), (0.0, false)] {
        let mut garden = with(Item::Barbecue, &[("barbecue", 1.0)], timing, 3);
        let quick = garden.count(60.0, |g| g.tools.fed(ME) > 0.0);
        assert_eq!(quick > 0, golden);
        let mut garden = with(Item::Barbecue, &[("barbecue", 1.0)], timing, 3);
        let smoke = garden.count(60.0, |g| !g.tools.clouds().is_empty());
        assert_eq!(smoke == 0, golden);
    }
}

#[test]
fn the_car_comes_home_with_your_stones() {
    let mut home = 0;
    for seed in 0..5 {
        let mut garden = with(Item::RemoteCar, &[("remote_car", 1.0)], 0.5, seed);
        // Nobody comes home in every step in which the car is out.
        let mut before = 0;
        garden.count(90.0, |g| {
            let cargo = g.tools.out(ME, Item::RemoteCar).map_or(0, |car| car.cargo);
            home += u32::from(before > 0 && cargo == 0);
            before = cargo;
            false
        });
    }
    assert!(home >= 8, "{home} trips of 5 fights brought something");
}

#[test]
fn whoever_keeps_the_beat_makes_the_player_dance() {
    let dances = |timing| {
        let mut garden = with(Item::PartySpeaker, &[("party_speaker", 1.0)], timing, 3);
        garden.count(40.0, |g| g.tools.dances(Owner::You)) as f32 * STEP
    };
    let (good, bad) = (dances(1.0), dances(0.0));
    assert!((7.0..9.0).contains(&good), "{good}");
    assert!((1.0..3.5).contains(&bad), "{bad}");
}

#[test]
fn a_neighbour_who_has_to_dance_goes_behind_the_house() {
    let mut garden = with(Item::PartySpeaker, &[], 0.5, 3);
    garden.player.intent.tool = Tool::Item(Item::PartySpeaker);
    garden.run(1.0);
    garden.player.intent.fire = true;
    garden.run(STEP);
    let mut danced = 0;
    for _ in 0..480 {
        let now = garden.tools.cue(Owner::You).is_some_and(|cue| cue.perfect);
        garden.player.intent.fire = now && !garden.player.intent.fire;
        garden.step(&Plot);
        danced += u32::from(garden.tools.dances(ME));
    }
    let seconds = danced as f32 * STEP;
    assert!((2.0..7.0).contains(&seconds), "danced for {seconds}");
    assert!(!garden.tools.dances(ME));
}
