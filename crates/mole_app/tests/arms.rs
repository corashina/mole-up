//! The laser and the shields in a whole fight, with real houses. The neighbour waits nine seconds
//! before they do something, so all of this comes before.

use mole_app::{Fight, Intent};
use mole_levels::campaign;
use mole_sim::{Owner, STEP, Sim, Vector};
use mole_tools::{Event, Item, Kit, Moment, Readiness, Tool, Weapon, aim::aim};

const YOU: Owner = Owner::You;
const THEM: Owner = Owner::Neighbour;

fn fight(kits: [Kit; 2]) -> Fight {
    let campaign = campaign().expect("the levels load");
    let houses = campaign.pair(0);
    let sim = Sim::new(houses, &campaign.rules);
    Fight::new(sim, houses, &campaign.rules, kits, 1)
}

fn run(fight: &mut Fight, seconds: f32, intent: Intent) -> Vec<Event> {
    let mut events = Vec::new();
    for _ in 0..(seconds / STEP).round().max(1.0) as usize {
        fight.step(&intent);
        events.extend_from_slice(fight.tool_events());
    }
    events
}

/// Walks to a machine or shield of yours and takes hold of it.
fn take(fight: &mut Fight, item: Item) {
    let at = fight.tools().body(YOU, item).expect("it stands there").at;
    for _ in 0..600 {
        let way = at - fight.sim().person().feet;
        if way.length() < 1.5 {
            break;
        }
        // At yaw 0, forward is along -Z.
        let [right, forward] = [way.x, -way.z].map(|m| m.clamp(-1.0, 1.0));
        fight.step(&Intent {
            right,
            forward,
            ..Intent::default()
        });
    }
    let act = true;
    fight.step(&Intent {
        act,
        ..Intent::default()
    });
    assert_eq!(fight.tools().holds(YOU), Some(item));
}

/// Looks at a place, so that the weapon hits it.
fn at(fight: &Fight, weapon: Weapon, target: Vector) -> Intent {
    let aim = aim(weapon, fight.sim().person().eye(), target).expect("in reach");
    Intent {
        yaw: aim.yaw,
        pitch: aim.pitch,
        tool: Tool::Rocks,
        ..Intent::default()
    }
}

/// You burn a place with the laser and then go on by `sweep` metres each second. Returns whether a mirror sent the beam back, and the damage to
/// the neighbour's house.
fn burn(theirs: Kit, sweep: f32, target: impl Fn(&Fight) -> Vector) -> (bool, f32) {
    let mut fight = fight([Kit::new([Item::Laser]), theirs]);
    take(&mut fight, Item::Laser);
    let target = target(&fight);
    // Whoever holds it walks around it while they turn.
    for _ in 0..3 {
        let look = at(&fight, Weapon::Laser, target);
        run(&mut fight, 0.3, look);
    }
    let mut events = Vec::new();
    for second in 0..7 {
        let along = Vector::X * sweep * second as f32;
        let look = at(&fight, Weapon::Laser, target + along);
        events.extend(run(&mut fight, 1.0, Intent { fire: true, ..look }));
    }
    let returned = events.iter().any(|event| {
        matches!(
            event,
            Event::Used {
                item: Item::Mirror,
                moment: Moment::Stopped,
                ..
            }
        )
    });
    (returned, fight.damage(THEM))
}

#[test]
fn a_laser_cuts_the_house_and_a_mirror_sends_it_back() {
    let (returned, damage) = burn(Kit::default(), 0.8, |_| Vector::new(-4.0, 1.5, -8.0));
    assert!(!returned && damage > 0.01, "{damage}");
    let mirror = |fight: &Fight| {
        let body = fight.tools().body(THEM, Item::Mirror);
        body.expect("it stands there").at.with_y(1.0)
    };
    assert_eq!(burn(Kit::new([Item::Mirror]), 0.0, mirror), (true, 0.0));
}

#[test]
fn five_rocks_tear_the_mattress_and_none_gets_through() {
    let mut fight = fight([Kit::default(), Kit::new([Item::Mattress])]);
    let body = *fight.tools().body(THEM, Item::Mattress).expect("it stands");
    let middle = body.at.with_y(1.0);
    for hits in 1..=5 {
        let look = at(&fight, Weapon::Rocks, middle);
        run(&mut fight, 0.95, Intent { fire: true, ..look });
        run(&mut fight, 0.6, look);
        let left = fight.tools().body(THEM, Item::Mattress).expect("it stands");
        assert_eq!(left.health, body.health - hits);
    }
    let torn = fight.tools().readiness(THEM, Item::Mattress);
    assert_eq!(torn, Readiness::Broken);
    assert_eq!(fight.damage(THEM), 0.0);
}
