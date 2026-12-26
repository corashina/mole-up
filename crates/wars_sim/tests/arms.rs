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
                id: 0,
                board: 2,
                kind: MissileKind::Potato,
                ..
            }]
        ),
        "{stopped:?}"
    );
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
