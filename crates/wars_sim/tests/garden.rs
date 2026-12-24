//! Things from the garden: gnomes that shatter, balls that roll, wet walls and wind.

use wars_sim::{Event, Intent, Missile, MissileKind, Owner, STEP, Sim, Strike, Vector};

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

fn throw(sim: &mut Sim, kind: MissileKind, at: Vector, velocity: Vector) {
    let owner = Owner::You;
    sim.launch(Missile {
        kind,
        owner,
        at,
        velocity,
    });
}

/// Middle of the neighbour's wall towards you, at this place along it.
fn wall(sim: &Sim, x: f32, y: f32) -> Vector {
    let from = Vector::new(x, y, -1.0);
    let seen = sim.look_at(from, -Vector::Z, 20.0).expect("a wall");
    assert_eq!(seen.owner, Some(Owner::Neighbour));
    seen.at
}

fn hits(events: &[Event], wanted: MissileKind) -> usize {
    let hit =
        |e: &&Event| matches!(e, Event::Hit { kind, material: Some(_), .. } if *kind == wanted);
    events.iter().filter(hit).count()
}

fn lost(sim: &Sim) -> usize {
    (0..sim.pieces().len())
        .filter(|&i| !sim.piece_stands(i))
        .count()
}

/// Along the front wall, beside door and windows, so that one odd joint does not decide.
const PLACES: [f32; 8] = [-4.2, -3.6, -3.0, -2.4, 1.7, 2.9, 3.4, 3.8];

/// Pieces lost by one throw at each of several places.
fn harm(kind: MissileKind, velocity: Vector, wet: bool) -> f32 {
    let places = PLACES;
    let sum: usize = places
        .into_iter()
        .map(|x| {
            let mut sim = fight();
            let at = wall(&sim, x, 1.4);
            if wet {
                sim.soak(at, 1.2, 12.0);
            }
            throw(&mut sim, kind, at + Vector::Z * 2.0, velocity);
            wait(&mut sim, 3.0);
            lost(&sim)
        })
        .sum();
    sum as f32 / places.len() as f32
}

#[test]
fn a_gnome_breaks_into_many_small_hits() {
    let mut sim = fight();
    let at = wall(&sim, 2.5, 1.4);
    let from = at + Vector::Z * 4.0;
    throw(
        &mut sim,
        MissileKind::Gnome,
        from,
        Vector::new(0.0, 2.0, -12.0),
    );
    let events = wait(&mut sim, 2.0);
    assert_eq!(hits(&events, MissileKind::Gnome), 1);
    let shards = hits(&events, MissileKind::Shard);
    assert!(shards >= 4, "{shards} shards hit the house");
    assert!(sim.flying().len() <= 6, "the gnome itself is gone");
}

#[test]
fn a_gnome_on_the_lawn_breaks_too() {
    let mut sim = fight();
    let from = Vector::new(9.0, 1.6, -2.0);
    throw(
        &mut sim,
        MissileKind::Gnome,
        from,
        Vector::new(0.0, 2.0, -6.0),
    );
    wait(&mut sim, 1.2);
    assert!(
        sim.flying()
            .iter()
            .all(|one| one.missile.kind == MissileKind::Shard)
    );
    assert!(sim.flying().len() >= 4);
    wait(&mut sim, 5.0);
    assert!(sim.flying().is_empty());
}

#[test]
fn a_bowling_ball_rolls_over_the_lawn_and_into_the_house() {
    let mut inside = 0;
    for x in PLACES {
        let mut sim = fight();
        let from = Vector::new(x, 0.8, -1.0);
        let ball = Vector::new(0.0, 0.0, -10.0);
        throw(&mut sim, MissileKind::BowlingBall, from, ball);
        let mut first = None;
        let mut deepest = 0.0_f32;
        for _ in 0..180 {
            sim.step(&Intent::default());
            first = first.or(sim.events().iter().find_map(|e| match e {
                Event::Hit {
                    at,
                    material: Some(_),
                    ..
                } => Some(*at),
                _ => None,
            }));
            let ball = sim.flying().first();
            deepest = deepest.min(ball.map_or(0.0, |ball| ball.missile.at.z));
        }
        let first = first.expect("it reaches the wall");
        assert!(first.y < 0.9, "low, where it holds up the house: {first}");
        inside += usize::from(deepest < -8.6);
    }
    println!("{inside} of {} balls roll on inside", PLACES.len());
    assert!(inside >= PLACES.len() / 2, "{inside}");
}

#[test]
fn a_bowling_ball_smashes_the_front_door_and_rolls_on() {
    let mut sim = fight();
    let doors = sim.pieces().iter();
    let door = doors
        .filter(|p| p.owner == Owner::Neighbour && p.door)
        .map(|p| p.centre())
        .max_by(|a, b| a.z.total_cmp(&b.z))
        .expect("a front door");
    let from = Vector::new(door.x, 0.6, door.z + 5.0);
    throw(
        &mut sim,
        MissileKind::BowlingBall,
        from,
        Vector::new(0.0, 0.0, -9.0),
    );
    let mut deepest = f32::INFINITY;
    for _ in 0..180 {
        sim.step(&Intent::default());
        if let Some(ball) = sim.flying().first() {
            deepest = deepest.min(ball.missile.at.z);
        }
    }
    assert!(
        deepest < door.z - 1.0,
        "{deepest}, the door is at {}",
        door.z
    );
}

#[test]
fn a_ball_on_the_lawn_comes_to_rest() {
    let mut sim = fight();
    let from = Vector::new(10.5, 0.5, 8.0);
    throw(
        &mut sim,
        MissileKind::BowlingBall,
        from,
        Vector::new(0.0, 0.0, -5.0),
    );
    wait(&mut sim, 5.0);
    let at = sim.flying().first().map(|one| one.missile.at);
    assert!(at.is_none_or(|at| (at.y - 0.12).abs() < 0.05), "{at:?}");
    wait(&mut sim, 5.0);
    assert!(sim.flying().is_empty());
}

#[test]
fn wet_walls_break_more() {
    let rock = Vector::new(0.0, 1.0, -14.0);
    let (dry, wet) = (
        harm(MissileKind::Rock, rock, false),
        harm(MissileKind::Rock, rock, true),
    );
    println!("dry {dry}, wet {wet}");
    assert!(wet > dry * 1.4, "dry {dry}, wet {wet}");
}

#[test]
fn walls_dry_again() {
    let mut sim = fight();
    let at = wall(&sim, 2.5, 1.4);
    sim.soak(at, 1.0, 2.0);
    let wet = |sim: &Sim| {
        (0..sim.pieces().len())
            .filter(|&i| sim.piece_wet(i) > 0.0)
            .count()
    };
    assert!(wet(&sim) > 0);
    wait(&mut sim, 2.2);
    assert_eq!(wet(&sim), 0);
}

#[test]
fn wind_sends_a_rock_back_but_not_a_stone() {
    for (kind, turns) in [(MissileKind::Rock, true), (MissileKind::Stone, false)] {
        let mut sim = fight();
        let eye = sim.person().eye();
        sim.launch(Missile {
            kind,
            owner: Owner::Neighbour,
            at: eye - Vector::Z * 7.0,
            velocity: Vector::new(0.0, 2.0, 12.0),
        });
        let mut blown = 0;
        for _ in 0..60 {
            sim.blow(Owner::You, eye, -Vector::Z, 6.0);
            sim.step(&Intent::default());
            blown += sim
                .events()
                .iter()
                .filter(|e| matches!(e, Event::BlownBack { .. }))
                .count();
        }
        assert_eq!(blown, usize::from(turns), "{kind:?}");
        assert_eq!(sim.down(Owner::You) > 0.0, !turns, "{kind:?}");
    }
}

#[test]
fn a_strike_breaks_the_wall_it_touches_and_reports_it() {
    let mut sim = fight();
    let at = wall(&sim, 2.5, 0.4);
    sim.strike(Strike {
        kind: MissileKind::Mower,
        owner: Owner::You,
        at,
        velocity: Vector::new(0.0, 0.0, -6.0),
    });
    let events = wait(&mut sim, 2.0);
    assert_eq!(hits(&events, MissileKind::Mower), 1);
    assert!(lost(&sim) > 0);
}

#[test]
fn nothing_from_the_hand_takes_more_than_a_twentieth_of_the_house() {
    let rock = Vector::new(0.0, 1.0, -14.0);
    let kinds = [
        (MissileKind::Rock, rock),
        (MissileKind::Gnome, rock),
        (MissileKind::BowlingBall, Vector::new(0.0, 0.0, -10.0)),
        (MissileKind::FlowerPot, Vector::new(0.0, 1.0, -19.0)),
    ];
    for (kind, velocity) in kinds {
        let mut shares = Vec::new();
        for x in PLACES {
            let mut sim = fight();
            let at = wall(&sim, x, 1.4);
            throw(&mut sim, kind, at + Vector::Z * 2.0, velocity);
            wait(&mut sim, 6.0);
            shares.push(sim.damage_share(Owner::Neighbour));
        }
        let mean = shares.iter().sum::<f32>() / shares.len() as f32;
        println!("{kind:?}: {mean:.4} of {shares:.4?}");
        assert!(mean > 0.0005 && mean < 0.05, "{kind:?}: {shares:?}");
    }
}
