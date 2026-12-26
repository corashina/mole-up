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
