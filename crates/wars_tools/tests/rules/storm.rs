//! Bad weather by phone, on two real houses.

use crate::common;

use common::{Fight, THEM, YOU};
use wars_tools::{Event, Item, Moment, Order, Readiness, Refusal, STEP, Storm, Tool, Vec3};

const ALL: [Item; 4] = [Item::Storm, Item::Thundercloud, Item::Hail, Item::Cyclone];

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
fn each_cloud_gathers_warns_breaks_the_house_and_goes() {
    for (item, begins, ends, fires) in [
        (Item::Storm, 13.0, 25.0, 0),
        (Item::Thundercloud, 9.0, 20.5, 6),
        (Item::Hail, 9.0, 21.0, 0),
        (Item::Cyclone, 14.0, 28.0, 2),
    ] {
        let mut fight = Fight::new(&[item]);
        fight.call(YOU, item, over_the_house());
        let mut warned = 0.0_f32;
        watch(&mut fight, 40.0, |fight, storm| {
            let threat = fight.tools.threats(THEM).next();
            warned = warned.max(threat.map_or(0.0, |t| t.left));
            let Some(storm) = storm else { return };
            assert_eq!(Some(storm.kind), item.storm());
            let early = fight.seconds < begins - 0.5;
            assert!(
                !early || fight.sim.damage_share(THEM) == 0.0,
                "{item:?}: a cloud alone breaks nothing"
            );
        });
        assert!(warned > 7.0, "{item:?}: {warned}");
        assert_eq!(fight.when(Moment::Fires).len(), fires, "{item:?}");
        let end = fight.when(Moment::Ends);
        assert_eq!(end.len(), 1, "{item:?}");
        assert!((end[0] - ends).abs() < 0.5, "{item:?} ends at {}", end[0]);
        assert!(fight.sim.damage_share(THEM) > 0.02, "{item:?}");
        assert_eq!(fight.sim.damage_share(YOU), 0.0, "{item:?}");
        assert!(!fight.is_out(YOU, item));
    }
}

#[test]
fn a_tornado_walks_past_the_whole_house_and_never_comes_near_the_fence() {
    for z in [-0.6, -3.0, -20.0] {
        let mut fight = Fight::new(&[Item::Storm]);
        fight.call(YOU, Item::Storm, Vec3::new(4.0, 0.0, z));
        let mut way = Vec::new();
        watch(&mut fight, 28.0, |_, storm| {
            way.extend(storm.and_then(|storm| storm.wind).map(|(at, _)| at));
        });
        for at in &way {
            assert!(at.z <= -4.0 && at.z >= -19.0, "marked {z}, now {at}");
            assert!(at.x.abs() <= 10.0, "{at}");
        }
        let across = way[0].x - way[way.len() - 1].x;
        assert!(across.abs() > 12.0, "{across}");
    }
}

/// Somebody in the other garden, `beside` the storm, with a leaf blower that points at `up`.
#[test]
fn a_leaf_blower_blows_every_cloud_away() {
    for (item, beside, up) in [
        (Item::Storm, 4.0, 0.8),
        (Item::Thundercloud, 4.0, 6.0),
        (Item::Hail, 4.0, 6.0),
        // Between the front wall and the ring, where it is calm.
        (Item::Cyclone, 1.6, 1.4),
    ] {
        let mut fight = Fight::new(&[item, Item::LeafBlower]);
        fight.call(YOU, item, Vec3::new(0.0, 0.0, -7.5));
        fight.people[1].intent.tool = Tool::Item(Item::LeafBlower);
        while !matches!(fight.tools.readiness(YOU, item), Readiness::Waiting(_)) {
            fight.run(STEP);
        }
        for _ in 0..(5.0 / STEP) as u32 {
            let Some(storm) = fight.tools.storms().next() else {
                break;
            };
            let at = storm.wind.map_or(storm.at, |(at, _)| at);
            // They stay in the garden.
            let z = (at.z + beside).max(-7.0);
            fight.people[1].eye = Vec3::new(at.x, 1.6, z);
            let to = if item == Item::Cyclone {
                at + Vec3::Z * 6.0
            } else {
                at
            };
            fight.look(THEM, to + Vec3::Y * up);
            fight.people[1].intent.fire = true;
            fight.run(STEP);
        }
        fight.people[1].intent.fire = false;
        fight.run(15.0);
        assert_eq!(fight.when(Moment::Stopped).len(), 1, "{:?}", fight.log);
        // The leaf blower ends as well.
        let ends = |one: &&(f32, Item, Moment)| one.1 == item && one.2 == Moment::Ends;
        assert_eq!(fight.log.iter().filter(ends).count(), 0);
        assert!(!fight.is_out(YOU, item));
    }
}

#[test]
fn wind_throws_people_over_but_not_in_the_calm_middle_or_under_a_roof() {
    let mark = Vec3::new(0.0, 0.0, -7.5);
    let knocked = |item: Item, at: Vec3| {
        let mut fight = Fight::new(&[item]);
        fight.people[1].eye = at + Vec3::Y * 1.6;
        fight.call(YOU, item, mark);
        fight.run(29.0);
        fight.knocked
    };
    assert!(knocked(Item::Storm, mark) > 0);
    assert_eq!(knocked(Item::Storm, Vec3::new(-9.0, 0.0, -4.0)), 0);
    assert_eq!(knocked(Item::Cyclone, mark), 0, "it is calm at the door");
    let ring = Vec3::new(3.5, 0.0, -5.5);
    assert_eq!(knocked(Item::Cyclone, ring), 2, "once with each gust");
}

#[test]
fn lightning_likes_metal() {
    let mut fight = Fight::new(&[Item::Thundercloud, Item::Magnet]);
    let machine = fight
        .tools
        .body(THEM, Item::Magnet)
        .expect("it stands there");
    fight.call(YOU, Item::Thundercloud, machine.at + Vec3::Z * -3.0);
    fight.run(22.0);
    let machine = fight
        .tools
        .body(THEM, Item::Magnet)
        .expect("it stands there");
    assert!(machine.broken(), "{machine:?}");
}

#[test]
fn only_one_cloud_fits_over_a_house() {
    let mut fight = Fight::new(&ALL);
    fight.call(YOU, Item::Hail, over_the_house());
    fight.run(1.0);
    assert!(matches!(
        fight.tools.readiness(YOU, Item::Cyclone),
        Readiness::Waiting(_)
    ));
    fight.call(YOU, Item::Cyclone, over_the_house());
    fight.run(STEP);
    assert_eq!(fight.tools.storms().count(), 1);
    assert_eq!(fight.refused, [Refusal::LineBusy]);
}

/// What a tool asks for depends on nothing but the seed and the people.
#[test]
fn the_same_call_brings_the_same_storm() {
    for item in ALL {
        let run = || {
            let mut fight = Fight::new(&[item]);
            fight.call(YOU, item, over_the_house());
            let mut all = Vec::new();
            watch(&mut fight, 28.0, |fight, _| {
                let orders = fight.tools.orders().iter();
                all.extend(orders.filter_map(|order| match *order {
                    Order::Hit { at, energy, .. } => Some((at, energy)),
                    Order::Launch { at, velocity, .. } => Some((at, velocity.x)),
                    _ => None,
                }));
                let events = fight.tools.events().iter();
                all.extend(events.filter_map(|event| match *event {
                    Event::Used { at, .. } => Some((at, 0.0)),
                    _ => None,
                }));
            });
            all
        };
        assert_eq!(run(), run());
    }
}
