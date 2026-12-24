//! Furniture that somebody takes out of a house, carries and throws.

use wars_sim::{Event, Furniture, Intent, Missile, MissileKind, Owner, STEP, Sim, Vector};

/// A fridge in your garden, in front of your house.
fn fight() -> Sim {
    let campaign = wars_levels::campaign().expect("levels load");
    let house = campaign.houses.iter().find(|h| h.id == "brick_cottage");
    let mut sim = Sim::new([house.expect("there is a cottage"); 2], &campaign.rules);
    sim.furnish(&[Furniture::new(
        [2.0, 0.9, 6.0],
        0.0,
        [0.35, 0.9, 0.35],
        90.0,
    )]);
    sim
}

fn wait(sim: &mut Sim, seconds: f32) -> Vec<Event> {
    let mut events = Vec::new();
    for _ in 0..(seconds / STEP).round() as usize {
        sim.step(&Intent::default());
        events.extend_from_slice(sim.events());
    }
    events
}

fn place(sim: &Sim) -> Vector {
    sim.furniture_pose(0).translation
}

#[test]
fn a_thrown_fridge_makes_a_hole_and_stays_where_it_falls() {
    let mut sim = fight();
    let hands = Vector::new(2.0, 1.4, 3.0);
    assert_eq!(sim.furniture_near(hands, 4.0), Some(0));
    assert_eq!(sim.furniture_near(hands, 2.0), None);
    for _ in 0..30 {
        sim.hold_furniture(0, hands, 0.0);
        sim.step(&Intent::default());
    }
    assert!(place(&sim).distance(hands) < 0.01);
    assert_eq!(sim.furniture_near(hands, 4.0), None, "it is taken");

    let (parcel, at) = sim.parcel(0).expect("it is there");
    sim.launch(Missile {
        kind: MissileKind::Furniture(parcel),
        owner: Owner::You,
        at,
        velocity: Vector::new(0.0, 4.0, -14.0),
    });
    let events = wait(&mut sim, 3.0);
    let wall = |e: &Event| {
        matches!(
            e,
            Event::Hit {
                material: Some(_),
                ..
            }
        )
    };
    assert!(events.iter().any(wall));
    assert!(sim.damage_share(Owner::Neighbour) > 0.003);
    assert!(sim.flying().is_empty());
    wait(&mut sim, 5.0);
    let rests = place(&sim);
    assert!(rests.z < -4.0 && rests.y > 0.0 && rests.y < 7.0, "{rests}");
    let before = rests;
    wait(&mut sim, 1.0);
    assert!(place(&sim).distance(before) < 0.2);
}

#[test]
fn whoever_lets_go_drops_it() {
    let mut sim = fight();
    sim.hold_furniture(0, Vector::new(2.0, 2.5, 4.0), 0.0);
    wait(&mut sim, 0.5);
    sim.drop_furniture(0);
    wait(&mut sim, 3.0);
    let at = place(&sim);
    assert!(at.y > 0.2 && at.y < 1.1, "{at}");
}

/// How often a blow of a catapult's stone right at the fridge, with this share of its energy, leaves
/// it whole.
fn stands(sim: &mut Sim, share: f32) -> usize {
    let stone = 50.0 * 15.0_f32.powi(2) / 2.0;
    (0..100)
        .take_while(|_| {
            let side = place(sim) + Vector::new(0.0, 0.0, 0.4);
            sim.swing(side, -Vector::Z, stone * share);
            sim.step(&Intent::default());
            !sim.furniture_broken(0)
        })
        .count()
}

/// A fridge inside your front wall, where blows find the house.
fn at_the_wall() -> Sim {
    let mut sim = fight();
    let house = sim.pieces().iter().filter(|p| p.owner == Owner::You);
    let front = house.map(|p| p.centre().z).fold(f32::MAX, f32::min);
    sim.hold_furniture(0, Vector::new(3.0, 1.2, front + 0.9), 0.0);
    sim.drop_furniture(0);
    wait(&mut sim, 1.0);
    sim
}

#[test]
fn a_fridge_stands_one_stone_and_not_many() {
    let stones = stands(&mut at_the_wall(), 1.0);
    assert!((1..=4).contains(&stones), "{stones}");
    let rocks = stands(&mut at_the_wall(), 0.06);
    assert!(rocks > 15, "{rocks}");
}

#[test]
fn nobody_can_use_a_broken_thing() {
    let mut sim = at_the_wall();
    let eye = place(&sim) + Vector::new(1.5, 0.3, 0.0);
    let look = (place(&sim) - eye).normalize();
    assert_eq!(sim.furniture_ahead(eye, look, 2.4), Some(0));
    assert_eq!(sim.furniture_ahead(eye, -look, 2.4), None);
    assert_eq!(sim.furniture_ahead(eye, look, 0.5), None);
    stands(&mut sim, 1.0);
    let mut events = wait(&mut sim, 1.0);
    events.retain(|e| matches!(e, Event::Crumbled { .. }));
    assert!(sim.furniture_size(0) < 0.5);
    assert_eq!(sim.furniture_near(place(&sim), 4.0), None);
    assert_eq!(sim.furniture_ahead(eye, look, 2.4), None);
    assert_eq!(sim.parcel(0), None);
    assert!(!sim.furniture_usable(0));
}

#[test]
fn walls_hide_things() {
    let mut sim = at_the_wall();
    sim.step(&Intent::default());
    let from = place(&sim) - Vector::Z * 2.0;
    assert_eq!(sim.furniture_ahead(from, Vector::Z, 3.0), None);
}

#[test]
fn tall_things_lie_across_the_arms() {
    for half in [[0.35, 0.9, 0.35], [0.3, 1.0, 0.6], [0.75, 0.6, 0.3]] {
        let thing = Furniture::new([0.0; 3], 0.0, half, 90.0);
        let turned = (thing.in_arms() * thing.half).abs();
        let longest = thing.half.max_element();
        assert!((turned.x - longest).abs() < 1e-3, "{half:?}: {turned}");
        assert!((thing.flat() - thing.half.min_element()).abs() < 1e-3);
    }
    let bed = Furniture::new([0.0; 3], 0.0, [0.8, 0.3, 1.0], 70.0);
    assert!((bed.flat() - 0.3).abs() < 1e-3, "low things stay upright");
}
