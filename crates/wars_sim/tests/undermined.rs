//! Moles and the water truck always bring a room down: the closest one, and what lies above it.

use std::sync::atomic::{AtomicUsize, Ordering};

use wars_sim::{Event, Intent, Owner, RoomStatus, STEP, Sim, Vector};

const THEM: Owner = Owner::Neighbour;
const HOUSES: usize = 10;
/// As in the tools: how far the moles dig, how far the mud reaches, and in how many parts.
const DUG: f32 = 4.0;
const MUD: f32 = 4.8;
const PARTS: usize = 12;
/// Seconds until everything has fallen.
const FALLS: f32 = 12.0;

/// The same houses as in the game: yours changes with the level too.
fn fight(level: usize) -> Sim {
    let campaign = wars_levels::campaign().expect("levels load");
    Sim::new(campaign.pair(level), &campaign.rules)
}

/// What happened, and which rooms creaked and fell, in that order.
#[derive(Default)]
struct Seen {
    creaked: Vec<usize>,
    fell: Vec<usize>,
}

fn wait(sim: &mut Sim, seconds: f32, seen: &mut Seen) {
    for _ in 0..(seconds / STEP).round() as usize {
        sim.step(&Intent::default());
        for event in sim.events() {
            match *event {
                Event::Cracking { room, .. } => seen.creaked.push(room),
                Event::RoomFell { room, .. } => {
                    assert!(seen.creaked.contains(&room), "it creaks before it falls");
                    seen.fell.push(room);
                }
                _ => {}
            }
        }
    }
}

fn pour(sim: &mut Sim, at: Vector, seen: &mut Seen) {
    for part in 1..=PARTS {
        sim.turn_to_mud(at, MUD * part as f32 / PARTS as f32);
        wait(sim, 0.5, seen);
    }
}

fn dig(sim: &mut Sim, corner: Vector, seen: &mut Seen) {
    let share = |part: usize| DUG * part as f32 / PARTS as f32;
    for part in 0..PARTS {
        sim.undermine(THEM, corner, share(part), share(part + 1));
        wait(sim, 8.0 / PARTS as f32, seen);
    }
}

/// How far a room is from a place, seen from above.
fn far(sim: &Sim, room: usize, at: Vector) -> f32 {
    let room = &sim.rooms()[room];
    let nearest = at.clamp(room.min, room.max);
    (nearest - at).with_y(0.0).length()
}

/// The room on the ground floor of the neighbour's house that is closest to a place.
fn closest(sim: &Sim, at: Vector) -> usize {
    let low = |r: &usize| {
        let room = &sim.rooms()[*r];
        room.owner == THEM && room.min.y < 0.5 && !room.id.ends_with(".stack")
    };
    (0..sim.rooms().len())
        .filter(low)
        .min_by(|a, b| far(sim, *a, at).total_cmp(&far(sim, *b, at)))
        .expect("rooms")
}

/// Runs a check for every house and place on all processors.
fn everywhere(places: &[(f32, f32)], check: impl Fn(usize, Vector) + Sync) {
    let next = AtomicUsize::new(0);
    let workers = std::thread::available_parallelism().map_or(1, usize::from);
    std::thread::scope(|scope| {
        for _ in 0..workers {
            scope.spawn(|| {
                loop {
                    let job = next.fetch_add(1, Ordering::Relaxed);
                    let Some((x, z)) = places.get(job % places.len()) else {
                        return;
                    };
                    if job / places.len() >= HOUSES {
                        return;
                    }
                    check(job / places.len(), Vector::new(*x, 0.0, *z));
                }
            });
        }
    });
}

/// The closest room fell, with one above it at the most and maybe a chimney.
fn assert_fell(sim: &Sim, seen: &Seen, room: usize, what: &str) {
    let name = |r: &usize| sim.rooms()[*r].id.as_str();
    let fell: Vec<&str> = seen.fell.iter().map(name).collect();
    assert_eq!(sim.rooms()[room].status, RoomStatus::Fallen, "{what}");
    let low = |r: &&usize| {
        let room = &sim.rooms()[**r];
        room.min.y < 0.5 && !room.id.ends_with(".stack")
    };
    assert_eq!(seen.fell.iter().filter(low).count(), 1, "{what}: {fell:?}");
    let damage = sim.damage_share(THEM);
    assert!((0.05..0.37).contains(&damage), "{what}: {damage}, {fell:?}");
    assert_eq!(sim.damage_share(Owner::You), 0.0, "{what}");
}

const CORNERS: [(f32, f32); 4] = [(-5.0, -8.0), (5.0, -8.0), (-5.0, -16.0), (5.0, -16.0)];

#[test]
fn moles_bring_down_the_room_at_every_corner() {
    everywhere(&CORNERS, |house, near| {
        let (mut sim, mut seen) = (fight(house), Seen::default());
        let corner = sim.corner(THEM, near).expect("a corner");
        let room = closest(&sim, corner);
        dig(&mut sim, corner, &mut seen);
        wait(&mut sim, FALLS, &mut seen);
        assert_fell(&sim, &seen, room, &format!("house {house} at {near}"));
    });
}

#[test]
fn mud_brings_down_the_closest_room_all_around_every_house() {
    let places = [
        (-4.8, -7.8),
        (-3.5, -7.9),
        (0.3, -7.9),
        (3.5, -7.9),
        (4.8, -7.8),
        (-5.1, -10.5),
        (5.1, -10.5),
        (-5.1, -14.5),
        (5.1, -14.5),
        (-3.0, -16.1),
        (0.3, -16.1),
        (3.0, -16.1),
        // On the lawn in front of the house.
        (2.6, -5.0),
    ];
    everywhere(&places, |house, at| {
        let (mut sim, mut seen) = (fight(house), Seen::default());
        let room = closest(&sim, at);
        pour(&mut sim, at, &mut seen);
        wait(&mut sim, FALLS, &mut seen);
        assert_fell(&sim, &seen, room, &format!("house {house} at {at}"));
    });
}

/// The rooms next door don't follow later either. A chimney above the hole may still tip over.
#[test]
fn nothing_more_falls_after_a_while() {
    let places = [(-2.5, -7.9), (4.5, -7.9), (3.5, -16.1), (-5.1, -14.5)];
    everywhere(&places, |house, at| {
        let (mut sim, mut seen) = (fight(house), Seen::default());
        pour(&mut sim, at, &mut seen);
        wait(&mut sim, FALLS, &mut seen);
        seen.fell.clear();
        wait(&mut sim, 25.0, &mut seen);
        let name = |r: &usize| sim.rooms()[*r].id.as_str();
        let mut late = seen.fell.iter().map(name);
        let room = late.find(|id| !id.ends_with(".stack"));
        assert_eq!(room, None, "house {house} at {at}");
        // Loose parts of a wall may still come down.
        let damage = sim.damage_share(THEM);
        assert!(damage < 0.37, "house {house} at {at}: {damage}");
    });
}

#[test]
fn a_post_saves_the_undermined_room_and_the_one_above_it() {
    everywhere(&CORNERS[..2], |house, near| {
        for tool in [dig, pour] {
            let (mut sim, mut seen) = (fight(house), Seen::default());
            let corner = sim.corner(THEM, near).expect("a corner");
            let room = closest(&sim, corner);
            let post = (sim.rooms()[room].min + sim.rooms()[room].max) / 2.0;
            assert!(sim.prop(room, post), "house {house} at {near}");
            tool(&mut sim, corner, &mut seen);
            wait(&mut sim, FALLS, &mut seen);
            let status = sim.rooms()[room].status;
            assert_eq!(status, RoomStatus::Standing, "house {house} at {near}");
            assert!(seen.fell.is_empty(), "house {house} at {near}");
        }
    });
}

/// Whoever hears it creak has time to put a post there, also into the mud.
#[test]
fn a_post_in_the_mud_saves_a_creaking_room() {
    everywhere(&CORNERS[..2], |house, at| {
        let (mut sim, mut seen) = (fight(house), Seen::default());
        let room = closest(&sim, at);
        pour(&mut sim, at, &mut seen);
        assert!(seen.creaked.contains(&room), "house {house} at {at}");
        let post = (sim.rooms()[room].min + sim.rooms()[room].max) / 2.0;
        assert!(sim.prop(room, post), "house {house} at {at}");
        wait(&mut sim, FALLS, &mut seen);
        assert!(seen.fell.is_empty(), "house {house} at {at}");
    });
}

#[test]
fn a_small_puddle_does_not_undermine_a_room() {
    everywhere(&CORNERS, |house, at| {
        for flood in [false, true] {
            let (mut sim, mut seen) = (fight(house), Seen::default());
            if flood {
                sim.flood(at, 2.0, 5.0);
            } else {
                sim.turn_to_mud(at, 2.0);
            }
            wait(&mut sim, 8.0, &mut seen);
            assert!(seen.creaked.is_empty(), "house {house} at {at}");
        }
    });
}

#[test]
fn moles_that_leave_early_bring_nothing_down() {
    everywhere(&CORNERS, |house, near| {
        let (mut sim, mut seen) = (fight(house), Seen::default());
        let corner = sim.corner(THEM, near).expect("a corner");
        sim.undermine(THEM, corner, 0.0, DUG / PARTS as f32 * 4.0);
        wait(&mut sim, 8.0, &mut seen);
        assert!(seen.creaked.is_empty(), "house {house} at {near}");
    });
}

#[test]
fn the_second_truck_at_the_same_place_takes_the_next_room() {
    everywhere(&[(3.5, -7.9)], |house, at| {
        let (mut sim, mut seen) = (fight(house), Seen::default());
        for truck in 1..=2 {
            pour(&mut sim, at, &mut seen);
            wait(&mut sim, FALLS, &mut seen);
            let low = |r: &&usize| {
                let room = &sim.rooms()[**r];
                room.min.y < 0.5 && !room.id.ends_with(".stack")
            };
            let fell = seen.fell.iter().filter(low).count();
            assert!(fell >= truck, "house {house}: {fell} after {truck}");
        }
    });
}
