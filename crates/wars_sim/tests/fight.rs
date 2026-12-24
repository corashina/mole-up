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

#[test]
fn you_walk_in_your_garden_and_not_over_the_fence() {
    let mut sim = fight();
    let start = sim.person().feet;
    let forward = Intent {
        forward: 1.0,
        ..Intent::default()
    };
    act(&mut sim, 1.0, forward);
    let way = start.z - sim.person().feet.z;
    assert!((3.0..4.6).contains(&way), "{way} m in a second");
    act(
        &mut sim,
        3.0,
        Intent {
            jump: true,
            ..forward
        },
    );
    let fence = sim.person().feet;
    assert!((0.1..0.6).contains(&fence.z), "{fence}");
    // Nor out of the plot.
    for (yaw, seconds) in [(1.57, 9.0), (-1.57, 9.0)] {
        act(&mut sim, seconds, Intent { yaw, ..forward });
        assert!(sim.soil().bounds().1.x > sim.person().feet.x.abs());
    }
}

#[test]
fn a_jump_goes_up_and_comes_down() {
    let mut sim = fight();
    let mut top = 0.0f32;
    for step in 0..60 {
        sim.step(&Intent {
            jump: step == 0,
            ..Intent::default()
        });
        top = top.max(sim.person().feet.y);
    }
    assert!((0.7..1.0).contains(&top), "{top}");
    assert!(sim.person().grounded && sim.person().feet.y.abs() < 0.02);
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
fn a_door_closes_again_but_not_on_somebody() {
    let mut sim = fight();
    let door = front_door(&sim);
    walk_to(&mut sim, Vector::new(door.x, 0.0, door.z - 1.2));
    let (number, open) = door_ahead(&sim, TO_HOUSE).expect("a door ahead");
    assert!(!open);
    use_door(&mut sim, TO_HOUSE);
    // In the frame, they keep the leaf from closing.
    walk_to(&mut sim, door.with_y(0.0));
    let before = sim.person().feet;
    sim.use_door(number);
    wait(&mut sim, 1.0);
    let moved = sim.person().feet.distance(before);
    assert!(moved < 0.2, "the leaf pushed them {moved} m");
    // Once they are out of the way it closes.
    walk_to(&mut sim, Vector::new(door.x, 0.0, door.z - 1.2));
    wait(&mut sim, 1.0);
    assert_eq!(door_ahead(&sim, TO_HOUSE), Some((number, false)));
    walk_to(&mut sim, Vector::new(door.x, 0.0, door.z + 1.5));
    assert!(sim.person().feet.z < door.z, "it is closed");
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
fn a_rock_breaks_glass_and_brick_at_once() {
    let mut sim = fight();
    let (glass, brick) = (front_wall(&sim, "glass"), front_wall(&sim, "brick"));
    assert_eq!(rocks_to_break(&mut sim, glass), 1);
    assert_eq!(rocks_to_break(&mut fight(), brick), 1);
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
fn many_rocks_win() {
    // Which part falls when is chance, and differs between machines. So five players throw a little
    // differently: all must win, and on average they need a while.
    let rocks: Vec<usize> = (0..5)
        .map(|i| rocks_to_win(15.5 + 0.004 * i as f32))
        .collect();
    let average = rocks.iter().sum::<usize>() / rocks.len();
    assert!(average > 40, "only {rocks:?} rocks");
}

/// How many rocks at this speed bring the neighbour's house down.
fn rocks_to_win(speed: f32) -> usize {
    let mut sim = fight();
    let mut thrown = 0;
    let mut tries = vec![0; sim.pieces().len()];
    let mut lobs = tries.clone();
    // Always at the lowest wall that still stands, as a person who wants to win does.
    while sim.damage_share(Owner::Neighbour) < 0.7 && thrown < 400 {
        let from = sim.person().eye();
        let low = |i: &usize| (sim.pieces()[*i].centre().y / 1.5).floor();
        let far = |i: &usize| sim.pieces()[*i].centre().distance(from);
        let next = |wanted: &dyn Fn(usize) -> bool| {
            (0..sim.pieces().len())
                .filter(|i| {
                    let piece = &sim.pieces()[*i];
                    let wall = piece.owner == Owner::Neighbour && piece.centre().y > 0.4;
                    wall && sim.piece_stands(*i) && wanted(*i)
                })
                .min_by(|a, b| low(a).total_cmp(&low(b)).then(far(a).total_cmp(&far(b))))
        };
        let (target, arc) = if let Some(seen) = next(&|i| tries[i] < 4 && sees(&sim, from, i)) {
            (seen, Arc::Flat)
        } else if let Some(hidden) = next(&|i| lobs[i] < 4) {
            // A heap of rubble can hide the rooms behind it. A high throw goes over it.
            (hidden, Arc::High)
        } else {
            break;
        };
        match arc {
            Arc::Flat => tries[target] += 1,
            Arc::High => lobs[target] += 1,
        }
        let target = sim.pieces()[target].centre();
        let velocity = aim(from, target, speed, arc);
        throw(&mut sim, MissileKind::Rock, from, velocity);
        wait(&mut sim, 1.2);
        thrown += 1;
    }
    let down = sim.damage_share(Owner::Neighbour);
    assert!(down >= 0.7, "{thrown} rocks: {down}");
    assert_eq!(sim.damage_share(Owner::You), 0.0);
    thrown
}

/// Whether a piece is the first thing on a straight line to it.
fn sees(sim: &Sim, from: Vector, piece: usize) -> bool {
    let centre = sim.pieces()[piece].centre();
    let way = centre - from;
    let aim = sim.look_at(from, way.normalize(), way.length() + 1.0);
    aim.is_some_and(|aim| aim.at.distance(centre) < 0.3)
}

/// Two throws at the same speed land on the same place.
#[derive(Clone, Copy)]
enum Arc {
    Flat,
    High,
}

/// The throw that lands on a target, or the farthest one if it is out of reach.
fn aim(from: Vector, target: Vector, speed: f32, arc: Arc) -> Vector {
    let g = wars_core::GRAVITY;
    let flat = Vector::new(target.x - from.x, 0.0, target.z - from.z);
    let (far, up) = (flat.length(), target.y - from.y);
    let square = speed * speed;
    let root = (square * square - g * (g * far * far + 2.0 * up * square))
        .max(0.0)
        .sqrt();
    let root = match arc {
        Arc::Flat => -root,
        Arc::High => root,
    };
    let angle = ((square + root) / (g * far)).atan();
    (flat / far * angle.cos() + Vector::Y * angle.sin()) * speed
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
fn someone_who_is_down_cannot_walk() {
    let mut sim = fight();
    let at = sim.person().feet;
    sim.launch(Missile {
        kind: MissileKind::Rock,
        owner: Owner::Neighbour,
        at: at + Vector::new(0.0, 1.0, -3.0),
        velocity: Vector::new(0.0, 0.5, 12.0),
    });
    wait(&mut sim, 0.4);
    assert!(sim.down(Owner::You) > 2.0);
    let forward = Intent {
        forward: 1.0,
        ..Intent::default()
    };
    act(&mut sim, 1.3, forward);
    let place = sim.person().feet;
    act(&mut sim, 1.2, forward);
    let spot = sim.landed(Owner::You).expect("they get up").0;
    assert!(spot.distance(place) < 0.3, "{place} {spot}");
    assert!(sim.person().eye().y < 1.0, "they lie");
    act(&mut sim, 1.0, forward);
    assert!(sim.person().feet.distance(spot) > 0.5);
}

#[test]
fn a_piano_breaks_more_than_a_rock() {
    let mut sim = fight();
    let roof = Vector::new(1.0, 20.0, -11.0);
    throw(&mut sim, MissileKind::Piano, roof, Vector::ZERO);
    wait(&mut sim, 8.0);
    let down = sim.damage_share(Owner::Neighbour);
    // The design allows a single rock at most 5%.
    assert!(down > 0.05, "{down}");
    assert!(sim.flying().is_empty(), "it is gone by now");
}

#[test]
fn a_look_finds_the_other_house_and_the_lawn() {
    let sim = fight();
    let eye = sim.person().eye();
    let wall = front_wall(&sim, "brick");
    let aim = sim
        .look_at(eye, (wall - eye).normalize(), 40.0)
        .expect("a wall");
    assert_eq!(aim.owner, Some(Owner::Neighbour));
    assert!(aim.at.distance(wall) < 0.4 && aim.normal.z > 0.9);
    let down = sim.look_at(eye, Vector::new(0.0, -1.0, -1.0).normalize(), 40.0);
    let down = down.expect("the lawn");
    assert!(down.owner.is_none() && down.at.y.abs() < 0.02 && down.normal.y > 0.9);
    assert_eq!(sim.look_at(eye, Vector::Y, 40.0), None);
}

#[test]
fn an_explosion_opens_the_lawn_and_knocks_you_over() {
    let mut sim = fight();
    let at = sim.person().feet + Vector::new(2.0, -0.3, 0.0);
    sim.explode(at, 1.2, 1.0);
    assert!(sim.soil().sample(at) > 0.0, "it waits for the next step");
    let events = wait(&mut sim, STEP);
    assert!(sim.soil().sample(at) < 0.0);
    assert!(events.iter().any(|e| matches!(e, Event::Exploded { .. })));
    assert!(sim.down(Owner::You) > 0.0);
}

#[test]
fn water_turns_soil_to_mud_and_goes() {
    let mut sim = fight();
    let at = Vector::new(0.0, -1.0, 3.0);
    sim.flood(at, 2.0, 5.0);
    wait(&mut sim, 3.0);
    assert!(sim.soil().wet_near(at + Vector::X * 1.5));
    assert!(!sim.soil().wet_near(at + Vector::X * 3.0));
    assert_eq!(sim.floods().len(), 1);
    wait(&mut sim, 3.0);
    assert!(sim.floods().is_empty() && sim.soil().wet_near(at));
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
fn no_look_slips_through_the_cracks_of_a_whole_roof() {
    let sim = fight();
    let eye = sim.person().eye();
    let meets = |x: f32, y: f32| {
        let way = Vector::new(x, y, -9.4) - eye;
        sim.look_at(eye, way.normalize(), 60.0).is_some()
    };
    let mut looks = 0;
    let mut slipped = Vec::new();
    for i in 0..160 {
        for k in 0..60 {
            let [x, y] = [i as f32 * 0.05 - 4.0, k as f32 * 0.04 + 5.4];
            // On the roof there is something to both sides and above. In the sky there is not.
            if meets(x - 0.2, y) && meets(x + 0.2, y) && meets(x, y + 0.2) && meets(x, y - 0.2) {
                looks += 1;
                if !meets(x, y) {
                    slipped.push([x, y]);
                }
            }
        }
    }
    assert!(looks > 1000, "{looks} looks at the roof");
    let count = slipped.len();
    assert!(count == 0, "{count} of {looks} slip: {slipped:?}");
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
