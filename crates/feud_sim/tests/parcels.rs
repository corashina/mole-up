//! Furniture that somebody takes out of a house, carries and throws.

use feud_sim::{Event, Furniture, Intent, Missile, MissileKind, Owner, STEP, Sim, Vector};

/// A fridge in your garden, in front of your house.
fn fight() -> Sim {
    let campaign = feud_levels::campaign().expect("levels load");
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
        sim.hold_furniture(0, hands);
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
    sim.hold_furniture(0, Vector::new(2.0, 2.5, 4.0));
    wait(&mut sim, 0.5);
    sim.drop_furniture(0);
    wait(&mut sim, 3.0);
    let at = place(&sim);
    assert!(at.y > 0.2 && at.y < 1.1, "{at}");
}
