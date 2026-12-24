//! A potato cannon and a laser against a real house, and shields in their way.

use wars_sim::{Board, Event, Intent, Missile, MissileKind, Owner, STEP, Sim, Vector};

fn fight() -> Sim {
    let campaign = wars_levels::campaign().expect("levels load");
    let house = campaign.houses.iter().find(|h| h.id == "brick_cottage");
    Sim::new([house.expect("there is a cottage"); 2], &campaign.rules)
}

fn wait(sim: &mut Sim, seconds: f32) -> Vec<Event> {
    let mut events = Vec::new();
    for _ in 0..(seconds / STEP).round() as usize {
        sim.step(&Intent::default());
        events.extend_from_slice(sim.events());
    }
    events
}

fn send(sim: &mut Sim, kind: MissileKind, at: Vector, velocity: Vector) {
    sim.launch(Missile {
        kind,
        owner: Owner::You,
        at,
        velocity,
    });
}

/// In your garden, across from the neighbour's front wall and away from people.
const FROM: Vector = Vector::new(3.0, 1.2, 5.0);

fn board(id: u32, owner: Owner, z: f32) -> Board {
    Board {
        id,
        owner,
        at: Vector::new(3.0, 1.0, z),
        yaw: 0.0,
        half: Vector::new(0.8, 1.0, 0.12),
    }
}

fn hits_house(events: &[Event]) -> bool {
    let wall = |e: &Event| {
        matches!(
            e,
            Event::Hit {
                material: Some(_),
                ..
            }
        )
    };
    events.iter().any(wall)
}

#[test]
fn a_shield_stops_the_other_side_only() {
    let potato = |boards: &[Board]| {
        let mut sim = fight();
        sim.set_boards(boards.iter().copied());
        send(
            &mut sim,
            MissileKind::Potato,
            FROM,
            Vector::new(0.0, 1.0, -30.0),
        );
        wait(&mut sim, 1.5)
    };
    assert!(hits_house(&potato(&[])));
    assert!(hits_house(&potato(&[board(1, Owner::You, 3.0)])));
    let events = potato(&[board(1, Owner::You, 3.0), board(2, Owner::Neighbour, -4.0)]);
    assert!(!hits_house(&events));
    let stopped: Vec<&Event> = events
        .iter()
        .filter(|e| matches!(e, Event::Stopped { .. }))
        .collect();
    assert!(
        matches!(
            stopped[..],
            [Event::Stopped {
                board: 2,
                kind: MissileKind::Potato,
                ..
            }]
        ),
        "{stopped:?}"
    );
}

#[test]
fn a_piano_ploughs_through_a_shield() {
    let mut sim = fight();
    sim.set_boards([board(2, Owner::Neighbour, -4.0)]);
    let fast = Vector::new(0.0, 4.0, -20.0);
    send(&mut sim, MissileKind::Piano, FROM, fast);
    let events = wait(&mut sim, 2.0);
    let stops = events
        .iter()
        .filter(|e| matches!(e, Event::Stopped { .. }))
        .count();
    assert_eq!(stops, 1);
    let first = events.iter().find_map(|e| match e {
        Event::Hit { at, .. } => Some(at.z),
        _ => None,
    });
    assert!(first.expect("it lands") < -5.0, "{first:?}");
}

#[test]
fn a_potato_makes_a_hole_like_a_rock() {
    let mut sim = fight();
    for shot in 0..3 {
        let from = FROM + Vector::X * (shot as f32 * 0.8 - 0.8);
        send(
            &mut sim,
            MissileKind::Potato,
            from,
            Vector::new(0.0, 1.5, -30.0),
        );
    }
    wait(&mut sim, 6.0);
    let damage = sim.damage_share(Owner::Neighbour);
    assert!((0.001..0.05).contains(&damage), "{damage}");
}

#[test]
fn a_beam_cuts_a_line_and_the_wall_falls_out_of_it() {
    let mut sim = fight();
    let mut fell = 0;
    for step in 0..(4.0 / STEP) as usize {
        let aim = Vector::new(4.6 - step as f32 * STEP, 1.2, -8.3) - FROM;
        // It can shine through the whole house after a while.
        if let Some(seen) = sim.look_at(FROM, aim.normalize(), 40.0) {
            sim.burn(FROM, seen.at);
        }
        sim.step(&Intent::default());
        let falls = |e: &&Event| matches!(e, Event::Fell { .. });
        fell += sim.events().iter().filter(falls).count();
    }
    let events = wait(&mut sim, 5.0);
    assert!(fell >= 4, "only {fell} pieces fell");
    assert!(sim.damage_share(Owner::Neighbour) > 0.01);
    assert_eq!(sim.damage_share(Owner::You), 0.0);
    assert!(
        !events
            .iter()
            .any(|e| matches!(e, Event::KnockedOver { .. }))
    );
}

#[test]
fn a_beam_makes_people_sit_down() {
    let mut sim = fight();
    let belt = sim.person().feet + Vector::Y;
    sim.burn(belt - Vector::Z * 4.0, belt + Vector::Z * 2.0);
    wait(&mut sim, STEP);
    assert!(sim.down(Owner::You) > 0.0);
    sim.stand_at(Owner::Neighbour, Some(-Vector::Z * 4.0), 0.0);
    let over = Vector::new(0.0, 2.2, 0.0);
    sim.burn(over, over - Vector::Z * 8.0);
    wait(&mut sim, STEP);
    assert_eq!(sim.down(Owner::Neighbour), 0.0);
}
