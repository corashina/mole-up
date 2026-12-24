//! The tennis ball machine, the vacuum cleaner, the washing machine and the magnet, on two real
//! houses.

mod common;

use common::{Fight, Owner, THEM, YOU};
use wars_sim::{Missile, MissileKind, RoomStatus};
use wars_tools::{
    Item, Model, Moment, Person, Readiness, Refusal, STEP, Tool, Vec3, Weapon, aim::aim,
};

/// The walls that face the fence are 8 m from it.
const WALL: f32 = 8.0;

/// Seconds in which the neighbour sits on the lawn, while you do nothing.
fn sits(fight: &mut Fight, seconds: f32, mut walk: impl FnMut(f32) -> f32) -> f32 {
    let mut down = 0.0;
    for n in 0..(seconds / STEP) as u32 {
        let person = &mut fight.people[THEM.index()];
        if person.down {
            down += STEP;
        } else {
            person.eye.x = walk(n as f32 * STEP);
        }
        fight.run(STEP);
    }
    down
}

#[test]
fn the_tennis_machine_keeps_people_on_the_ground_and_houses_whole() {
    let mut fight = Fight::new(&[Item::TennisMachine]);
    fight.people[THEM.index()].eye = Vec3::new(-3.0, 1.6, -5.0);
    fight.press_key(YOU, Item::TennisMachine);
    let warned = fight.tools.threats(THEM).next().expect("it warns").left;
    assert!(warned > 1.5, "{warned}");
    // It goes on by itself.
    fight.people[YOU.index()].eye = Vec3::new(9.0, 1.6, 7.0);
    let down = sits(&mut fight, 15.0, |_| -3.0);
    assert!(down > 5.0, "{down} s on the ground");
    assert_eq!(fight.launched, 30);
    assert!(fight.sim.damage_share(THEM) < 0.01);
    assert!(matches!(
        fight.tools.readiness(YOU, Item::TennisMachine),
        Readiness::Waiting(_)
    ));
    // After a while it begins again.
    let warnings = fight.when(Moment::Warns).len();
    fight.run(60.0);
    assert!(fight.when(Moment::Warns).len() > warnings);
}

#[test]
fn whoever_hides_from_the_tennis_machine_stays_on_their_feet() {
    let mut fight = Fight::new(&[Item::TennisMachine]);
    fight.people[THEM.index()].eye = Vec3::new(0.0, 1.6, -18.0);
    fight.press_key(YOU, Item::TennisMachine);
    let down = sits(&mut fight, 15.0, |_| 0.0);
    assert_eq!(down, 0.0);
}

/// Sucks the fridge out of the own house.
fn suck(fight: &mut Fight, who: Owner) {
    let side = who.sign();
    let fridge = Vec3::new(3.0, 0.95, 9.2 * side);
    fight.people[who.index()].eye = Vec3::new(3.0, Person::EYES, 5.5 * side);
    fight.people[who.index()].intent.tool = Tool::Item(Item::Vacuum);
    fight.look(who, fridge);
    fight.fire(who, STEP);
    fight.run(1.2);
    assert_eq!(fight.when(Moment::Works).len(), 1, "it sticks");
}

#[test]
fn the_vacuum_cleaner_shoots_a_fridge_through_the_other_house() {
    for (who, foe, object) in [(YOU, THEM, 0), (THEM, YOU, 1)] {
        let mut fight = Fight::new(&[Item::Vacuum]);
        suck(&mut fight, who);
        let target = Vec3::new(1.0, 6.5, -WALL * who.sign());
        fight.look(who, target);
        fight.fire(who, 1.0);
        let threat = fight.tools.threats(foe).next().expect("it warns");
        assert!(threat.left > 2.0, "{threat:?}");
        fight.run(8.0);
        let damage = fight.sim.damage_share(foe);
        assert!(damage > 0.004, "{damage}");
        assert_eq!(fight.sim.damage_share(who), 0.0);
        let rests = fight.sim.furniture_pose(object).translation;
        assert_eq!(Owner::of_side(rests.z), foe, "{rests}");
        assert_eq!(fight.tools.threats(foe).count(), 0);
    }
}

#[test]
fn whoever_falls_over_drops_the_furniture() {
    let mut fight = Fight::new(&[Item::Vacuum]);
    suck(&mut fight, YOU);
    fight.sim.knock_over(YOU);
    fight.run(3.5);
    let at = fight.sim.furniture_pose(0).translation;
    assert!(at.y < 1.2 && at.z < WALL && at.z > 1.0, "{at}");
    // It can be picked up again from the lawn.
    fight.look(YOU, at);
    fight.fire(YOU, STEP);
    fight.run(1.2);
    assert_eq!(fight.when(Moment::Works).len(), 2);
}

#[test]
fn the_slingshot_shoots_furniture_from_the_lawn() {
    let mut fight = Fight::new(&[Item::Vacuum, Item::Slingshot]);
    suck(&mut fight, YOU);
    // Taking something else in the hand drops it.
    fight.people[YOU.index()].intent.tool = Tool::Rocks;
    fight.run(2.0);
    let at = fight.sim.furniture_pose(0).translation;
    fight.people[YOU.index()].eye = at.with_y(Person::EYES) - Vec3::Z * 1.5;
    fight.people[YOU.index()].intent.lifts = true;
    fight.look(YOU, at);
    // Takes it, and puts it into the slingshot.
    for full in [true, false] {
        fight.people[YOU.index()].intent.act = true;
        fight.run(STEP);
        fight.people[YOU.index()].intent.act = false;
        fight.run(STEP);
        assert_eq!(fight.tools.hauls(YOU).is_some(), full);
        let slingshot = fight.tools.body(YOU, Item::Slingshot).expect("is there");
        fight.people[YOU.index()].eye = slingshot.at + Vec3::new(0.0, Person::EYES, 1.5);
        fight.run(STEP);
    }
    assert_eq!(fight.tools.waiting(YOU, Item::Slingshot).count(), 1);
    fight.people[YOU.index()].intent.lifts = false;
    fight.hold(YOU, Item::Slingshot);
    let eye = fight.people[YOU.index()].eye;
    let aimed = aim(Weapon::Slingshot, eye, Vec3::new(0.0, 4.0, -WALL)).expect("in reach");
    let intent = &mut fight.people[YOU.index()].intent;
    (intent.yaw, intent.pitch) = (aimed.yaw, aimed.pitch + 0.1);
    fight.fire(YOU, 1.4);
    fight.run(7.0);
    let rests = fight.sim.furniture_pose(0).translation;
    assert_eq!(Owner::of_side(rests.z), THEM, "{rests}");
    let damage = fight.sim.damage_share(THEM);
    assert!(damage > 0.004, "{damage}");
}

#[test]
fn nobody_sucks_from_the_other_side() {
    let mut fight = Fight::new(&[Item::Vacuum]);
    let person = &mut fight.people[0];
    person.eye = Vec3::new(3.0, 1.6, 0.6);
    person.intent.tool = Tool::Item(Item::Vacuum);
    fight.look(YOU, Vec3::new(3.0, 1.0, -9.0));
    fight.fire(YOU, STEP);
    assert_eq!(fight.refused, [Refusal::NothingToSuck]);
}

#[test]
fn the_washing_machine_hops_over_and_shakes_the_wall() {
    for (who, foe) in [(YOU, THEM), (THEM, YOU)] {
        let mut fight = Fight::new(&[Item::Washer]);
        fight.people[foe.index()].eye = Vec3::new(9.0, 1.6, -6.0 * who.sign());
        let wall = Vec3::new(-4.0 * who.sign(), 1.0, -WALL * who.sign());
        fight.tools.fix_target(foe, Some(wall));
        fight.press_key(who, Item::Washer);
        fight.run(STEP);
        let warned = fight.tools.threats(foe).next().expect("it warns").left;
        assert!(warned > 3.0, "{warned}");
        fight.run(warned + 6.0);
        let damage = fight.sim.damage_share(foe);
        println!("the washing machine of {who:?}: {damage:.3}");
        assert!(damage > 0.01, "{damage}");
        // It comes home, dries, and goes again.
        fight.run(80.0);
        assert!(fight.when(Moment::Fires).len() >= 2);
    }
}

#[test]
fn rocks_stop_the_washing_machine() {
    let mut fight = Fight::new(&[Item::Washer]);
    let wall = Vec3::new(-4.0, 1.0, -WALL);
    fight.tools.fix_target(THEM, Some(wall));
    fight.press_key(YOU, Item::Washer);
    while fight.when(Moment::Warns).is_empty() {
        fight.run(STEP);
        assert!(fight.seconds < 15.0, "it never arrives");
    }
    let at = fight.part(Model::Washer).at + Vec3::Y * 0.5;
    for n in 0..4 {
        fight.sim.launch(Missile {
            kind: MissileKind::Rock,
            owner: THEM,
            at: at + Vec3::Z * (3.0 + n as f32),
            velocity: Vec3::new(0.0, 1.5, -14.0),
        });
    }
    fight.run(1.0);
    assert_eq!(fight.tools.readiness(YOU, Item::Washer), Readiness::Broken);
}

#[test]
fn the_magnet_borrows_a_machine() {
    let mut fight = Fight::new(&[Item::TennisMachine, Item::Magnet]);
    let machine = |fight: &Fight| {
        *fight
            .tools
            .body(THEM, Item::TennisMachine)
            .expect("is there")
    };
    let home = machine(&fight).at;
    fight.tools.fix_target(THEM, Some(home));
    fight.press_key(YOU, Item::Magnet);
    fight.run(STEP);
    let warned = fight.tools.threats(THEM).next().expect("it warns").left;
    assert!(warned > 2.0, "{warned}");
    fight.run(5.0);
    let there = machine(&fight);
    assert!(there.away && there.at.z > 0.0, "{there:?}");
    fight.run(14.0);
    let back = machine(&fight);
    assert_eq!((back.at, back.away), (home, false));
}

#[test]
fn without_machines_the_magnet_pulls_furniture_through_the_wall() {
    let mut fight = Fight::new(&[Item::Magnet]);
    fight.people[THEM.index()].eye = Vec3::new(-9.0, 1.6, -5.0);
    let wall = Vec3::new(3.0, 1.0, -WALL);
    fight.tools.fix_target(THEM, Some(wall));
    fight.press_key(YOU, Item::Magnet);
    fight.run(STEP);
    fight.run(6.0);
    let at = fight.sim.furniture_pose(1).translation;
    assert_eq!(Owner::of_side(at.z), YOU, "{at}");
    let damage = fight.sim.damage_share(THEM);
    println!("the magnet: {damage:.3}");
    assert!(damage > 0.002, "{damage}");
}

#[test]
fn a_broken_magnet_lets_go() {
    let mut fight = Fight::new(&[Item::Magnet]);
    let wall = Vec3::new(3.0, 1.0, -WALL);
    fight.tools.fix_target(THEM, Some(wall));
    fight.press_key(YOU, Item::Magnet);
    fight.run(STEP);
    let at = fight
        .tools
        .body(YOU, Item::Magnet)
        .expect("is there")
        .middle();
    fight.tools.hit(wars_tools::Load::Stone, at);
    fight.run(6.0);
    let fridge = fight.sim.furniture_pose(1).translation;
    assert_eq!(Owner::of_side(fridge.z), THEM);
    assert_eq!(fight.tools.readiness(YOU, Item::Magnet), Readiness::Broken);
}

/// Prints what the washing machine, the vacuum cleaner and the magnet do to each house:
/// `cargo test --release -p wars_tools --test house balance -- --ignored --nocapture`
#[test]
#[ignore = "prints the balance"]
fn balance() {
    std::thread::scope(|scope| {
        for (who, foe) in [(YOU, THEM), (THEM, YOU)] {
            for item in [Item::Washer, Item::Vacuum, Item::Magnet] {
                scope.spawn(move || {
                    let over = who.sign();
                    for x in [-4.0, -2.0, 0.0, 2.0, 3.0, 4.0] {
                        let mut fight = Fight::new(&[item]);
                        let wall = Vec3::new(x, 1.2, -WALL * over);
                        if item == Item::Vacuum {
                            suck(&mut fight, who);
                            fight.look(who, wall + Vec3::Y * 4.0);
                            fight.fire(who, 1.0);
                        } else {
                            fight.tools.fix_target(foe, Some(wall));
                            fight.tools.make_ready(who, item);
                        }
                        fight.run(25.0);
                        let rooms = fight.sim.rooms().iter();
                        let fallen = rooms.filter(|r| r.status == RoomStatus::Fallen).count();
                        let share = fight.sim.damage_share(foe);
                        println!("{item:?} on {foe:?} at x {x}: {share:.3}, {fallen} rooms");
                    }
                });
            }
        }
    });
}
