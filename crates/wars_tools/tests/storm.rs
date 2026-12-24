//! A storm by phone, on two real houses.

mod common;

use common::{Fight, THEM, YOU};
use wars_tools::{Event, Item, Moment, Order, Readiness, Refusal, STEP, Storm, Tool, Vec3};

const KIT: [Item; 2] = [Item::Storm, Item::LeafBlower];

fn over_the_house() -> Vec3 {
    Vec3::new(1.0, 7.0, -10.5)
}

/// Runs a step at a time and hands over what is there after each.
fn watch(fight: &mut Fight, seconds: f32, mut seen: impl FnMut(&Fight, Option<Storm>)) {
    for _ in 0..(seconds / STEP) as u32 {
        fight.run(STEP);
        let storm = fight.tools.storms().next();
        seen(fight, storm);
    }
}

#[test]
fn a_storm_gathers_rains_strikes_and_walks_through_the_house() {
    let mut fight = Fight::new(&KIT);
    fight.call(YOU, Item::Storm, over_the_house());
    let mut warned = 0.0_f32;
    let mut most = (0.0_f32, 0.0_f32, 0.0_f32);
    let mut way = Vec::new();
    let mut harmed_early = false;
    watch(&mut fight, 45.0, |fight, storm| {
        let threat = fight.tools.threats(THEM).next();
        warned = warned.max(threat.map_or(0.0, |t| t.left));
        let Some(storm) = storm else { return };
        most.0 = most.0.max(storm.cloud);
        most.1 = most.1.max(storm.rain);
        if let Some((at, there)) = storm.tornado {
            most.2 = most.2.max(there);
            way.push(at);
        }
        harmed_early |= storm.rain == 0.0 && fight.sim.damage_share(THEM) > 0.0 && way.is_empty();
    });
    assert!(warned > 5.0, "{warned}");
    assert_eq!(most, (1.0, 1.0, 1.0));
    assert!(!harmed_early, "a cloud alone breaks nothing");
    assert_eq!(fight.when(Moment::Fires).len(), 3);
    assert_eq!(fight.when(Moment::Works).len(), 1);
    assert_eq!(fight.when(Moment::Ends).len(), 1);
    // From one side of the house to the other.
    let across = way.first().expect("a tornado").x - way.last().expect("a tornado").x;
    assert!(across.abs() > 12.0, "{across}");
    assert!(fight.sim.damage_share(THEM) > 0.05);
    assert_eq!(fight.sim.damage_share(YOU), 0.0);
    assert!(!fight.is_out(YOU, Item::Storm));
}

#[test]
fn a_tornado_never_comes_near_the_fence() {
    for z in [-0.6, -3.0, -20.0] {
        let mut fight = Fight::new(&KIT);
        fight.call(YOU, Item::Storm, Vec3::new(4.0, 0.0, z));
        watch(&mut fight, 32.0, |_, storm| {
            if let Some((at, _)) = storm.and_then(|storm| storm.tornado) {
                assert!(at.z <= -4.0 && at.z >= -19.0, "marked {z}, now {at}");
                assert!(at.x.abs() <= 10.0, "{at}");
            }
        });
    }
}

#[test]
fn nothing_flies_over_the_fence() {
    let mut fight = Fight::at(0, &KIT);
    fight.call(YOU, Item::Storm, Vec3::new(0.0, 1.0, -7.9));
    watch(&mut fight, 40.0, |_, _| {});
    assert_eq!(fight.sim.damage_share(YOU), 0.0);
}

#[test]
fn a_leaf_blower_blows_the_tornado_away() {
    let mut fight = Fight::new(&KIT);
    fight.call(YOU, Item::Storm, Vec3::new(0.0, 0.0, -6.0));
    fight.people[1].intent.tool = Tool::Item(Item::LeafBlower);
    let started = |fight: &Fight| !fight.when(Moment::Works).is_empty();
    while !started(&fight) {
        fight.run(STEP);
    }
    // Close to it, but not in it.
    for _ in 0..(5.0 / STEP) as u32 {
        let Some((foot, _)) = fight.tools.storms().next().and_then(|s| s.tornado) else {
            break;
        };
        fight.people[1].eye = foot + Vec3::new(0.0, 1.6, 4.0);
        fight.look(THEM, foot + Vec3::Y * 0.8);
        fight.people[1].intent.fire = true;
        fight.run(STEP);
    }
    fight.people[1].intent.fire = false;
    fight.run(15.0);
    assert_eq!(fight.when(Moment::Stopped).len(), 1, "{:?}", fight.log);
    // The leaf blower ends as well.
    let ends = |one: &&(f32, Item, Moment)| one.1 == Item::Storm && one.2 == Moment::Ends;
    assert_eq!(fight.log.iter().filter(ends).count(), 0);
    assert!(!fight.is_out(YOU, Item::Storm));
}

#[test]
fn whoever_stands_in_a_tornado_falls_over() {
    let mut fight = Fight::new(&KIT);
    fight.call(YOU, Item::Storm, Vec3::new(0.0, 0.0, -6.0));
    fight.run(16.0);
    assert_eq!(fight.knocked, 0);
    let mut knocked_at = None;
    watch(&mut fight, 12.0, |fight, _| {
        if fight.knocked > 0 && knocked_at.is_none() {
            knocked_at = Some(fight.seconds);
        }
    });
    assert_eq!(knocked_at, None, "far away nothing happens");

    let mut fight = Fight::new(&KIT);
    fight.people[1].eye = Vec3::new(0.0, 1.6, -6.0);
    fight.call(YOU, Item::Storm, Vec3::new(0.0, 0.0, -6.0));
    fight.run(28.0);
    assert!(fight.knocked > 0);
}

#[test]
fn one_storm_at_a_time() {
    let mut fight = Fight::new(&KIT);
    fight.call(YOU, Item::Storm, over_the_house());
    fight.run(20.0);
    fight.call(YOU, Item::Storm, over_the_house());
    assert_eq!(fight.refused, [Refusal::LineBusy]);
    let waits = fight.tools.readiness(YOU, Item::Storm);
    assert!(matches!(waits, Readiness::Waiting(_)), "{waits:?}");
    // The other side may order one as well.
    fight.call(THEM, Item::Storm, Vec3::new(0.0, 7.0, 10.5));
    assert_eq!(fight.tools.storms().count(), 2);
}

/// What a tool asks for depends on nothing but the seed and the people.
#[test]
fn the_same_call_brings_the_same_storm() {
    let run = || {
        let mut fight = Fight::new(&KIT);
        fight.call(YOU, Item::Storm, over_the_house());
        let mut all = Vec::new();
        watch(&mut fight, 28.0, |fight, _| {
            all.extend(
                fight
                    .tools
                    .orders()
                    .iter()
                    .filter_map(|order| match *order {
                        Order::Hit { at, energy, .. } => Some((at, energy)),
                        _ => None,
                    }),
            );
            all.extend(
                fight
                    .tools
                    .events()
                    .iter()
                    .filter_map(|event| match *event {
                        Event::Used { at, .. } => Some((at, 0.0)),
                        _ => None,
                    }),
            );
        });
        all
    };
    assert_eq!(run(), run());
}
