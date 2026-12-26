//! Stopping attacks at the right moment, and paint that shows the others where to attack.

use crate::common;

use common::{Fight, THEM, YOU};
use wars_sim::{Missile, MissileKind};
use wars_tools::{Item, STEP, Tool, Vec3, Weapon, aim::aim};

/// Lets something fall on the front of your house while you stand before it with the trampoline, and
/// clicks this long before the hit.
fn falls(load: MissileKind, click: f32) -> (Fight, Vec3) {
    let mut fight = Fight::new(&[Item::Trampoline]);
    fight.people[0].eye = Vec3::new(0.0, 1.6, 6.5);
    fight.people[0].intent.tool = Tool::Item(Item::Trampoline);
    fight.sim.launch(Missile {
        kind: load,
        owner: THEM,
        at: Vec3::new(1.0, 19.0, 9.5),
        velocity: Vec3::ZERO,
    });
    fight.run(STEP * 2.0);
    let lands = fight.tools.attacks(YOU)[0].lands;
    while fight.tools.attacks(YOU)[0].left > click {
        fight.run(STEP);
    }
    fight.fire(YOU, STEP);
    fight.run(6.0);
    let hit = fight.landed.first().copied().expect("it landed");
    assert!(lands.z > 8.0, "the house is there: {lands}");
    (fight, hit)
}

#[test]
fn a_trampoline_sends_a_piano_back_at_the_right_moment() {
    let (fight, hit) = falls(MissileKind::Piano, 0.3);
    assert!(hit.z < -7.0, "{hit}");
    assert_eq!(fight.sim.damage_share(YOU), 0.0);
    assert!(fight.sim.damage_share(THEM) > 0.0);
    assert_eq!(fight.tools.block_coins(YOU), 25);

    let (fight, hit) = falls(MissileKind::Piano, 0.8);
    assert!((2.0..6.5).contains(&hit.z), "{hit}");
    assert_eq!(fight.sim.damage_share(YOU), 0.0);
    assert_eq!(fight.tools.block_coins(YOU), 12);

    let (fight, _) = falls(MissileKind::Piano, 1.3);
    assert!(fight.sim.damage_share(YOU) > 0.0);
    assert_eq!(fight.tools.block_coins(YOU), 0);
}

#[test]
fn little_gnomes_go_back_together() {
    let (fight, _) = falls(MissileKind::Gnome, 0.3);
    let back = fight.landed.iter().filter(|at| at.z < -5.0).count();
    assert!(back >= 5, "{:?}", fight.landed);
    assert!(fight.tools.block_coins(YOU) > 0);
}

#[test]
fn the_next_stone_goes_for_the_paint() {
    let mut fight = Fight::new(&[Item::PaintBalloon, Item::Catapult]);
    fight.people[0].eye = Vec3::new(0.0, 1.6, 2.0);
    fight.people[0].intent.tool = Tool::Item(Item::PaintBalloon);
    let wall = Vec3::new(1.5, 1.4, -8.0);
    let throw = aim(Weapon::PaintBalloon, fight.people[0].eye, wall).expect("near enough");
    let intent = &mut fight.people[0].intent;
    (intent.yaw, intent.pitch) = (throw.yaw, throw.pitch);
    fight.fire(YOU, throw.hold);
    fight.run(2.0);
    let paint = fight.tools.paint(YOU).expect("it is on the wall").clone();
    assert!(paint.at.distance(wall) < 1.0, "{}", paint.at);
    assert_eq!(fight.sim.damage_share(THEM), 0.0);

    fight.tools.make_ready(YOU, Item::Catapult);
    fight.landed.clear();
    while fight.landed.is_empty() {
        fight.run(STEP);
    }
    let far = (fight.landed[0] - paint.at).with_y(0.0).length();
    assert!(far < 3.0, "{} is far from {}", fight.landed[0], paint.at);
}

#[test]
fn paint_in_the_face_keeps_the_hands_busy() {
    let mut fight = Fight::new(&[]);
    fight.sim.launch(Missile {
        kind: MissileKind::Balloon,
        owner: YOU,
        at: Vec3::new(-9.0, 1.5, -1.0),
        velocity: Vec3::new(0.0, 1.0, -12.0),
    });
    fight.run(0.5);
    assert_eq!(fight.sim.down(THEM), 0.0, "nobody falls over");
    assert!(fight.tools.tied(THEM));
    fight.run(2.0);
    assert!(!fight.tools.tied(THEM));
}

/// You stand on your lawn and look over the fence, with this tool in the hand.
fn guard(item: Item, others: &[Item]) -> Fight {
    let mut items = vec![item];
    items.extend(others);
    let mut fight = Fight::new(&items);
    fight.people[0].eye = Vec3::new(0.0, 1.6, 5.4);
    fight.people[0].intent.tool = Tool::Item(item);
    fight
}

/// Waits until a click is perfect.
fn wait_for_the_sign(fight: &mut Fight) {
    while !fight.tools.cue(YOU).is_some_and(|cue| cue.perfect) {
        fight.run(STEP);
        assert!(fight.seconds < 20.0, "it never came");
    }
}

fn rock_at_you(fight: &mut Fight) {
    let from = Vec3::new(0.0, 1.8, -6.5);
    let throw = aim(Weapon::Rocks, from, fight.people[0].eye).expect("near enough");
    let look = wars_tools::Intent {
        yaw: throw.yaw,
        pitch: throw.pitch,
        ..Default::default()
    };
    fight.sim.launch(Missile {
        kind: MissileKind::Rock,
        owner: THEM,
        at: from,
        velocity: look.look() * 15.5,
    });
}

#[test]
fn a_net_catches_a_rock_and_throws_it_back() {
    let mut fight = guard(Item::ButterflyNet, &[]);
    rock_at_you(&mut fight);
    wait_for_the_sign(&mut fight);
    fight.fire(YOU, STEP);
    fight.run(1.0);
    assert_eq!(fight.tools.caught(YOU), 1);
    assert!(fight.sim.flying().is_empty() && fight.landed.is_empty());
    assert_eq!(fight.tools.block_coins(YOU), 2);
    fight.fire(YOU, 1.0);
    fight.run(3.0);
    assert_eq!(fight.tools.caught(YOU), 0);
    assert!(fight.landed[0].z < 0.0, "{:?}", fight.landed);
}

#[test]
fn a_net_takes_the_bees_and_lets_them_go_at_the_neighbour() {
    let mut fight = guard(Item::ButterflyNet, &[Item::Bees]);
    fight.call(THEM, Item::Bees, Vec3::new(0.0, 2.0, 8.6));
    fight.people[0].intent.tool = Tool::Item(Item::ButterflyNet);
    wait_for_the_sign(&mut fight);
    fight.fire(YOU, STEP);
    fight.run(1.0);
    assert_eq!(fight.tools.caught(YOU), 1);
    assert!(fight.tools.animals().is_empty());
    fight.people[1].eye = Vec3::new(0.0, 1.6, -4.0);
    fight.fire(YOU, STEP);
    fight.run(6.0);
    assert!(fight.tools.tied(THEM));
}

/// Rolls the rug out, lets their mower come and pulls once the sign says so.
fn mower_on_the_rug(late: bool) -> Fight {
    let mut fight = guard(Item::Rug, &[Item::Lawnmower]);
    let mower = fight
        .tools
        .body(THEM, Item::Lawnmower)
        .expect("it is there");
    let home = mower.at;
    // The mower drives straight at the place that it goes for.
    let goal = Vec3::new(0.0, 0.8, 8.6);
    fight.tools.fix_target(YOU, Some(goal));
    fight.people[0].eye = home.lerp(goal, 0.75).with_y(1.6);
    fight.look(YOU, home);
    fight.people[0].intent.pitch = 0.0;
    fight.fire(YOU, STEP);
    assert!(fight.tools.lies(YOU, Item::Rug).is_some());
    fight.tools.make_ready(THEM, Item::Lawnmower);
    wait_for_the_sign(&mut fight);
    if late {
        while fight.tools.cue(YOU).is_some_and(|cue| cue.perfect) {
            fight.run(STEP);
        }
    }
    fight.fire(YOU, STEP);
    fight
}

#[test]
fn a_rug_sends_a_mower_back_against_its_owner() {
    let mut fight = mower_on_the_rug(false);
    fight.run(12.0);
    assert_eq!(fight.sim.damage_share(YOU), 0.0);
    assert!(fight.sim.damage_share(THEM) > 0.0);
    assert_eq!(fight.tools.block_coins(YOU), 10);

    let mut fight = mower_on_the_rug(true);
    fight.run(12.0);
    assert_eq!(fight.sim.damage_share(YOU), 0.0);
    assert_eq!(fight.sim.damage_share(THEM), 0.0);
    assert_eq!(fight.tools.block_coins(YOU), 5);
}

#[test]
fn a_bowling_ball_flies_back_from_the_rug() {
    let mut fight = guard(Item::Rug, &[]);
    fight.fire(YOU, STEP);
    let rug = fight.tools.lies(YOU, Item::Rug).expect("it lies there");
    fight.sim.launch(Missile {
        kind: MissileKind::BowlingBall,
        owner: THEM,
        at: Vec3::new(0.0, 1.5, -2.0),
        velocity: Vec3::new(0.0, 2.0, 5.0),
    });
    wait_for_the_sign(&mut fight);
    fight.fire(YOU, STEP);
    fight.run(4.0);
    assert!(
        fight.landed.iter().all(|at| at.z < rug.z),
        "{:?}",
        fight.landed
    );
    assert_eq!(fight.tools.block_coins(YOU), 10);
}

#[test]
fn a_dog_on_the_rug_leaves_what_it_has() {
    let mut fight = guard(Item::Rug, &[Item::Dog]);
    let pile = fight.tools.pile(YOU);
    fight.call(THEM, Item::Dog, pile + Vec3::Y * 0.3);
    while fight.tools.has_pile(YOU) {
        fight.run(STEP);
    }
    // It runs home over the rug.
    fight.people[0].eye = Vec3::new(pile.x, 1.6, pile.z);
    fight.fire(YOU, STEP);
    wait_for_the_sign(&mut fight);
    fight.fire(YOU, STEP);
    fight.run(1.0);
    assert!(fight.tools.has_pile(YOU));
    fight.run(6.0);
    assert!(fight.tools.animals().is_empty());
}

#[test]
fn a_cardboard_house_draws_shots_and_falls_apart() {
    let mut fight = guard(Item::CardboardHouse, &[Item::Cannon]);
    fight.people[0].eye.z = 7.2;
    fight.fire(YOU, STEP);
    assert!(fight.tools.decoy(YOU).is_none(), "too close to the house");
    fight.people[0].eye.z = 4.4;
    fight.fire(YOU, STEP);
    let front = fight.tools.decoy(YOU).expect("it stands");
    fight.people[0].eye.x = 6.0;
    // Potatoes take one of its six points each.
    while fight.tools.decoy(YOU).is_some() && fight.seconds < 600.0 {
        fight.tools.make_ready(THEM, Item::Cannon);
        fight.run(5.0);
    }
    assert!(fight.tools.decoy(YOU).is_none(), "{front} still stands");
    assert_eq!(fight.tools.block_coins(YOU), 6);
}
