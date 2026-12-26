//! You walk in your garden, things fly, and houses break where they are hit.

use wars_sim::{Event, Intent, Missile, MissileKind, Owner, PERSON_HEIGHT, STEP, Sim, Vector, Who};

const COTTAGE: &str = "brick_cottage";

fn fight() -> Sim {
    let campaign = wars_levels::campaign().expect("levels load");
    let house = campaign.houses.iter().find(|h| h.id == COTTAGE);
    Sim::new([house.expect("there is a cottage"); 2], &campaign.rules)
}

fn wait(sim: &mut Sim, seconds: f32) -> Vec<Event> {
    act(sim, seconds, Intent::default())
}

fn act(sim: &mut Sim, seconds: f32, intent: Intent) -> Vec<Event> {
    let mut events = Vec::new();
    for _ in 0..(seconds / STEP).round() as usize {
        sim.step(&intent);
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

/// Middle of a wall piece on the front of the neighbour's house, beside the door, that no other wall
/// is in front of.
fn front_wall(sim: &Sim, material: &str) -> Vector {
    let names: Vec<&str> = sim.materials().collect();
    let front = sim
        .pieces()
        .iter()
        .filter(|p| p.owner == Owner::Neighbour && names[p.material] == material)
        .map(|p| p.centre())
        // Beside the door, and below the wall above it.
        .filter(|c| (1.0..2.1).contains(&c.y) && c.z > -8.3 && c.x.abs() > 1.2)
        .min_by(|a, b| a.x.abs().total_cmp(&b.x.abs()));
    front.expect("a wall")
}

/// Rocks at one place, from straight in front of it, until something falls.
fn rocks_to_break(sim: &mut Sim, at: Vector) -> usize {
    (1..=10)
        .find(|_| {
            throw(
                sim,
                MissileKind::Rock,
                at + Vector::Z * 4.0,
                Vector::new(0.0, 2.0, -15.0),
            );
            let events = wait(sim, 0.5);
            assert!(events.iter().any(|e| matches!(
                e,
                Event::Hit {
                    material: Some(_),
                    ..
                }
            )));
            events.iter().any(|e| matches!(e, Event::Fell { .. }))
        })
        .expect("ten rocks break any wall")
}

/// The middle of a part of your front door. You come from smaller z.
fn front_door(sim: &Sim) -> Vector {
    let doors = sim.pieces().iter();
    doors
        .filter(|p| p.owner == Owner::You && p.door)
        .map(|p| p.centre())
        .min_by(|a, b| a.z.total_cmp(&b.z))
        .expect("a front door")
}

/// The door that you look at, and whether it is open.
fn door_ahead(sim: &Sim, yaw: f32) -> Option<(usize, bool)> {
    let look = Intent {
        yaw,
        ..Intent::default()
    };
    sim.door_ahead(look.look())
}

/// Presses the use key once in front of a door, and waits until it has turned.
fn use_door(sim: &mut Sim, yaw: f32) {
    let (door, _) = door_ahead(sim, yaw).expect("a door ahead");
    sim.use_door(door);
    wait(sim, 0.6);
}

const TO_HOUSE: f32 = std::f32::consts::PI;

#[test]
fn a_door_is_closed_until_you_open_it() {
    let mut sim = fight();
    let door = front_door(&sim);
    walk_to(&mut sim, Vector::new(door.x, 0.0, door.z - 1.2));
    walk_to(&mut sim, Vector::new(door.x, 0.0, door.z + 1.5));
    let feet = sim.person().feet;
    assert!(feet.z < door.z, "the door holds: {feet}, {door}");

    use_door(&mut sim, TO_HOUSE);
    walk_to(&mut sim, Vector::new(door.x, 0.0, door.z + 1.5));
    let feet = sim.person().feet;
    assert!(feet.z > door.z + 1.0, "{feet}, the door is at {door}");
    assert!(sim.damage_share(Owner::You) == 0.0, "the door is whole");
}

#[test]
fn you_walk_into_your_house_but_not_through_walls() {
    let mut sim = fight();
    let door = front_door(&sim);
    walk_to(&mut sim, Vector::new(door.x, 0.0, door.z - 1.2));
    use_door(&mut sim, TO_HOUSE);
    walk_to(&mut sim, Vector::new(door.x, 0.0, door.z + 1.5));
    let inside = sim.person().feet;
    assert!(inside.z > door.z + 1.0, "{inside}, the door is at {door}");
    assert!(inside.y > 0.05, "they stand on the floor: {inside}");
    assert!(inside.y + PERSON_HEIGHT < 3.0);

    let mut sim = fight();
    let wall = front_wall(&sim, "brick");
    let wall = Vector::new(-wall.x, 0.0, -wall.z);
    walk_to(&mut sim, wall - Vector::Z * 2.0);
    act(
        &mut sim,
        2.0,
        Intent {
            forward: 1.0,
            yaw: TO_HOUSE,
            ..Intent::default()
        },
    );
    assert!(sim.person().feet.z < wall.z, "the wall holds");
}

fn walk_to(sim: &mut Sim, to: Vector) {
    for _ in 0..60 * 8 {
        let way = to - sim.person().feet;
        let far = way.x.hypot(way.z);
        if far < 0.15 {
            return;
        }
        sim.step(&Intent {
            forward: (far * 2.0).min(1.0),
            yaw: way.x.atan2(-way.z),
            ..Intent::default()
        });
    }
}

#[test]
fn nobody_gets_stuck_in_a_hole() {
    let mut sim = fight();
    let start = sim.person().feet;
    sim.dig_at(start - Vector::Y * 0.5, 1.7);
    wait(&mut sim, 1.0);
    assert!(sim.person().feet.y < -1.0, "{}", sim.person().feet);
    act(
        &mut sim,
        1.5,
        Intent {
            forward: 1.0,
            ..Intent::default()
        },
    );
    assert!(sim.person().feet.y.abs() < 0.05, "{}", sim.person().feet);
}

#[test]
fn a_full_throw_reaches_the_other_house_and_a_short_one_does_not() {
    let landing = |speed: f32| {
        let mut sim = fight();
        // Beside the houses, so that nothing is in the way.
        let from = Vector::new(9.0, 1.6, 4.0);
        let up = std::f32::consts::FRAC_PI_4;
        let way = Vector::new(0.0, up.sin(), -up.cos());
        throw(&mut sim, MissileKind::Rock, from, way * speed);
        let events = wait(&mut sim, 4.0);
        let at = events.iter().find_map(|e| match e {
            Event::Hit { at, .. } => Some(*at),
            _ => None,
        });
        from.z - at.expect("it lands").z
    };
    let (short, full) = (landing(6.0), landing(15.5));
    assert!((3.0..6.0).contains(&short), "{short}");
    assert!((21.0..25.0).contains(&full), "{full}");
}

#[test]
fn a_rock_makes_a_small_hole_and_only_in_the_house_it_hits() {
    let mut sim = fight();
    let brick = front_wall(&sim, "brick");
    rocks_to_break(&mut sim, brick);
    wait(&mut sim, 6.0);
    let down = sim.damage_share(Owner::Neighbour);
    assert!(down > 0.0 && down < 0.05, "{down}");
    assert_eq!(sim.damage_share(Owner::You), 0.0);
}

#[test]
fn a_rock_knocks_a_person_over_for_a_moment_and_then_they_are_safe() {
    let mut sim = fight();
    let feet = Vector::new(0.0, 0.0, -4.0);
    sim.stand_at(Owner::Neighbour, Some(feet), 0.0);
    let rock = |sim: &mut Sim| {
        let from = feet + Vector::new(0.0, 1.2, 3.0);
        throw(sim, MissileKind::Rock, from, Vector::new(0.0, 0.5, -12.0));
    };
    let falls = |events: &[Event]| {
        let over = |e: &&Event| {
            matches!(
                e,
                Event::KnockedOver {
                    who: Who::Neighbour,
                    ..
                }
            )
        };
        events.iter().filter(over).count()
    };
    rock(&mut sim);
    assert_eq!(falls(&wait(&mut sim, 0.5)), 1);
    assert!((2.4..3.0).contains(&sim.down(Owner::Neighbour)));
    assert_eq!(sim.down(Owner::You), 0.0);
    rock(&mut sim);
    assert_eq!(falls(&wait(&mut sim, 3.5)), 0);
    assert_eq!(sim.down(Owner::Neighbour), 0.0);
    sim.stand_at(Owner::Neighbour, Some(feet), 0.0);
    rock(&mut sim);
    assert_eq!(falls(&wait(&mut sim, 3.0)), 0, "still safe");
    rock(&mut sim);
    assert_eq!(falls(&wait(&mut sim, 0.5)), 1);
}

#[test]
fn the_same_throws_give_the_same_result() {
    let play = || {
        let mut sim = fight();
        let mut events = Vec::new();
        for i in 0..12 {
            let way = Vector::new(i as f32 * 0.3 - 1.5, 3.0, -14.0);
            let from = sim.person().eye();
            throw(&mut sim, MissileKind::Stone, from, way);
            events.extend(wait(&mut sim, 0.7));
        }
        let count = sim.pieces().len();
        let places: Vec<Vector> = (0..count).map(|i| sim.piece_pose(i).translation).collect();
        (events, places)
    };
    assert!(play() == play());
}

#[test]
fn every_fence_stops_you() {
    let mut sim = fight();
    let (low, high) = sim.soil().bounds();
    for right in [1.0, -1.0] {
        sim.go_home();
        let walk = Intent {
            right,
            ..Intent::default()
        };
        act(&mut sim, 6.0, walk);
        let x = sim.person().feet.x;
        // The fence stands 0.35 m from the edge.
        let left = (x - low.x).min(high.x - x);
        assert!(left > 0.6 && left < 1.0, "{left} m from the edge");
    }
}
