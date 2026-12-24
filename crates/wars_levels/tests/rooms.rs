//! The two houses of the first fight: equal in size, and a person can walk through all of it.

use wars_levels::{House, Opening, Part, PartKind, Room, Rules, campaign};

const RADIUS: f32 = 0.28;
const HEIGHT: f32 = 1.75;
const STEP_UP: f32 = 0.45;
const GRID: f32 = 0.1;

fn planned() -> (Vec<House>, Rules) {
    let campaign = campaign().expect("the built-in data loads");
    let mut houses = campaign.houses;
    houses.retain(|h| h.blocks.iter().all(|b| !b.plan.is_empty()));
    assert!(houses.len() >= 2);
    (houses, campaign.rules)
}

/// The boxes that a person bumps into. Doors stand open.
fn solid(parts: &[Part]) -> Vec<([f32; 3], [f32; 3])> {
    let mut all = Vec::new();
    for p in parts.iter().filter(|p| p.kind != PartKind::Roof) {
        if !matches!(p.opening, Some(Opening::Door | Opening::Passage)) {
            all.push((p.min, p.max));
            continue;
        }
        // The hole that `wars_sim` cuts: 1 m wide and 2 m high in the middle.
        let along = if p.max[0] - p.min[0] > p.max[2] - p.min[2] {
            0
        } else {
            2
        };
        let middle = f32::midpoint(p.min[along], p.max[along]);
        let (mut left, mut right, mut above) = (p.max, p.min, p.min);
        left[along] = middle - 0.5;
        right[along] = middle + 0.5;
        above[1] = p.min[1] + 2.0;
        all.extend([(p.min, left), (right, p.max), (above, p.max)]);
    }
    all
}

/// Everywhere a person can get to from the lawn, as feet positions.
fn walk(parts: &[Part]) -> Vec<[f32; 3]> {
    let solid = solid(parts);
    let ground = |x: f32, z: f32, feet: f32| -> Option<f32> {
        let near: Vec<_> = solid
            .iter()
            .filter(|(lo, hi)| {
                let dx = (lo[0] - x).max(x - hi[0]).max(0.0);
                let dz = (lo[2] - z).max(z - hi[2]).max(0.0);
                dx.hypot(dz) < RADIUS
            })
            .collect();
        let low = near
            .iter()
            .map(|(_, hi)| hi[1])
            .filter(|top| *top <= feet + STEP_UP);
        let floor = low.fold(0.0, f32::max);
        let free = near
            .iter()
            .all(|(lo, hi)| hi[1] <= floor + 0.001 || lo[1] >= floor + HEIGHT);
        // Nobody needs to jump off anything.
        (free && floor > feet - STEP_UP).then_some(floor)
    };
    let mut seen = std::collections::BTreeSet::new();
    let mut open = vec![(0i32, 70i32, 0.0f32)];
    let mut all = Vec::new();
    while let Some((i, k, feet)) = open.pop() {
        let (x, z) = (i as f32 * GRID, k as f32 * GRID);
        if x.abs() > 7.5 || z.abs() > 7.5 {
            continue;
        }
        let Some(floor) = ground(x, z, feet) else {
            continue;
        };
        if !seen.insert((i, k, (floor * 20.0) as i32)) {
            continue;
        }
        all.push([x, floor, z]);
        open.extend([(1, 0), (-1, 0), (0, 1), (0, -1)].map(|(a, b)| (i + a, k + b, floor)));
    }
    all
}

/// The rooms that people can be in. A chimney only counts as a room when a house breaks.
fn real_rooms(house: &House) -> Vec<Room> {
    let rooms = house.rooms().into_iter();
    rooms.filter(|r| !r.id.ends_with(".stack")).collect()
}

fn holds(room: &Room, p: [f32; 3]) -> bool {
    (0..3).all(|i| room.min[i] + 0.1 < p[i] && p[i] < room.max[i] - 0.1)
}

#[test]
fn a_person_can_walk_from_the_lawn_into_every_room() {
    let (houses, rules) = planned();
    for house in houses {
        let places = walk(&house.parts(&rules));
        for room in real_rooms(&house) {
            let area = places.iter().filter(|p| holds(&room, **p)).count() as f32 * GRID * GRID;
            println!("{} {}: {area:.1} m2 to walk in", house.id, room.id);
            assert!(area > 4.0, "{}: only {area:.1} m2 of {}", house.id, room.id);
        }
    }
}

#[test]
fn every_part_of_the_house_is_in_a_room() {
    let (houses, rules) = planned();
    for house in houses {
        let rooms = house.rooms();
        for p in house.parts(&rules) {
            if matches!(p.kind, PartKind::Wall | PartKind::Floor) {
                let middle: [f32; 3] = std::array::from_fn(|i| f32::midpoint(p.min[i], p.max[i]));
                let inside =
                    |r: &Room| (0..3).all(|i| r.min[i] <= middle[i] && middle[i] <= r.max[i]);
                assert!(rooms.iter().any(inside), "{}", p.id);
            }
        }
    }
}
