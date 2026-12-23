//! The two houses of the first fight: equal in size, and a person can walk through all of it.

use feud_levels::{House, Opening, Part, PartKind, Room, Rules, campaign};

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
        // The hole that `feud_sim` cuts: 1 m wide and 2 m high in the middle.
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
fn both_doors_lead_through_the_house() {
    let (houses, rules) = planned();
    for house in houses {
        // Without the way around the house, only the hall leads to the back garden.
        let mut parts = house.parts(&rules);
        let mut fence = parts[0].clone();
        (fence.min, fence.max) = ([-20.0, 0.0, 0.0], [-5.0, 3.0, 0.2]);
        parts.push(fence.clone());
        (fence.min, fence.max) = ([5.0, 0.0, 0.0], [20.0, 3.0, 0.2]);
        parts.push(fence);
        let back = walk(&parts).iter().any(|p| p[2] < -6.0 && p[1] == 0.0);
        assert!(back, "{}", house.id);
    }
}

#[test]
fn houses_are_equally_large_and_have_equal_rooms() {
    let (houses, _) = planned();
    let first = real_rooms(&houses[0]);
    for house in &houses {
        let block = &house.blocks[0];
        assert_eq!(
            (block.size, block.storeys),
            ([10.0, 8.0], 2),
            "{}",
            house.id
        );
        assert_eq!(block.storey_height, houses[0].blocks[0].storey_height);
        let rooms = real_rooms(house);
        assert_eq!(rooms.len(), first.len(), "{}", house.id);
        let area = |r: &Room| (r.max[0] - r.min[0]) * (r.max[2] - r.min[2]);
        for room in &rooms {
            assert!(
                area(room) < 80.0 / 3.0,
                "{} is too large a part of a floor",
                room.id
            );
        }
        let floor = |y: f32| {
            rooms
                .iter()
                .filter(|r| r.min[1] == y)
                .map(area)
                .sum::<f32>()
        };
        assert!((floor(0.0) - 80.0).abs() < 0.01 && (floor(2.7) - 80.0).abs() < 0.01);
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

#[test]
fn no_wall_shows_its_end_in_the_next_room() {
    let (houses, rules) = planned();
    for house in houses {
        let parts = house.parts(&rules);
        let walls: Vec<_> = parts.iter().filter(|p| p.kind == PartKind::Wall).collect();
        for p in &walls {
            let along = if p.max[0] - p.min[0] > p.max[2] - p.min[2] {
                0
            } else {
                2
            };
            let half = house.blocks[0].size[along / 2] / 2.0;
            for (end, out) in [(p.min[along], -0.02), (p.max[along], 0.02)] {
                let mut probe: [f32; 3] =
                    std::array::from_fn(|i| f32::midpoint(p.min[i], p.max[i]));
                probe[along] = end + out;
                let inside =
                    |q: &&&Part| (0..3).all(|i| q.min[i] <= probe[i] && probe[i] <= q.max[i]);
                let hidden = end.abs() > half - 0.01 || walls.iter().any(|q| inside(&q));
                assert!(hidden, "{} ends in the open", p.id);
            }
        }
    }
}

#[test]
fn a_plan_with_a_mistake_is_reported() {
    let (houses, rules) = planned();
    let expect = |change: fn(&mut feud_levels::Block), text: &str| {
        let mut house = houses[0].clone();
        change(&mut house.blocks[0]);
        let found = feud_levels::house_problems(&rules, &house);
        assert!(
            found.iter().any(|p| p.contains(text)),
            "expected {text:?} in {found:?}"
        );
    };
    expect(|b| b.plan[0].rooms[0].area[0] = -4.0, "do not fill");
    expect(|b| b.plan[0].rooms[0].area[2] = 0.0, "overlap");
    expect(|b| b.plan[0].doors[2].at = -2.0, "in no wall");
    expect(|b| b.plan[0].doors[2].at = 3.8, "in a corner");
    expect(
        |b| b.plan[1].doors[0].side = feud_levels::Side::West,
        "into the air",
    );
    expect(|b| b.plan[0].stairs = None, "no stairs");
    expect(|b| b.plan.truncate(1), "for each storey");
    expect(|b| b.plan[0].doors.clear(), "door to the south");
}

#[test]
fn you_live_in_your_own_house_and_the_first_neighbour_in_another() {
    let campaign = feud_levels::campaign().expect("the levels load");
    let [yours, theirs] = campaign.pair(0);
    assert_ne!(yours.id, theirs.id);
    assert_eq!(yours.blocks[0].size, theirs.blocks[0].size);
    assert!(!yours.blocks[0].plan.is_empty() && !theirs.blocks[0].plan.is_empty());
}
