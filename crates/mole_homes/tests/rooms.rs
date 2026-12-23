//! Furniture in the houses with a room plan leaves doorways, stairs and windows free.

use glam::{Vec2, Vec3};
use mole_art::home::{Fitting, Home};
use mole_levels::{House, Opening, Part, PartKind, Room, Rules};

/// A person, and how fine to look for a way.
const RADIUS: f32 = 0.28;
const GRID: f32 = 0.1;
const FLOOR: f32 = 0.2;

#[derive(Clone, Copy)]
struct Box3 {
    lo: Vec3,
    hi: Vec3,
}

impl Box3 {
    fn overlap(&self, o: &Self) -> Vec3 {
        self.hi.min(o.hi) - self.lo.max(o.lo)
    }

    fn away(&self, p: Vec2) -> f32 {
        let d = (Vec2::new(self.lo.x, self.lo.z) - p).max(p - Vec2::new(self.hi.x, self.hi.z));
        d.max(Vec2::ZERO).length()
    }
}

fn planned() -> (Vec<(House, Home)>, Rules) {
    let campaign = mole_levels::campaign().expect("the levels load");
    let houses = campaign.houses.into_iter();
    let planned = houses.filter(|h| h.blocks.iter().all(|b| !b.plan.is_empty()));
    let all: Vec<_> = planned.map(|h| (h.clone(), mole_homes::home(&h))).collect();
    assert!(all.len() >= 2);
    (all, campaign.rules)
}

/// The rooms that people can be in. A chimney only counts as a room when a house breaks.
fn real_rooms(house: &House) -> Vec<Room> {
    let rooms = house.rooms().into_iter();
    rooms.filter(|r| !r.id.ends_with(".stack")).collect()
}

/// Furniture of a room, without the rail around the stairs and what belongs to the walls.
fn furniture(house: &House, home: &Home, room: &Room) -> Vec<Box3> {
    let (lo, hi) = (Vec3::from(room.min), Vec3::from(room.max));
    let rules = mole_levels::rules().expect("the rules load");
    let mut walls = house.parts(&rules);
    walls.retain(|p| p.kind == PartKind::Wall);
    let on_wall = |f: &&Fitting| {
        let held = walls.iter().any(|p| {
            f.hold.cmpge(Vec3::from(p.min) - 0.01).all()
                && f.hold.cmple(Vec3::from(p.max) + 0.01).all()
        });
        // Pictures and the like hang at this height and count as furniture.
        held && (f.hold.y - lo.y - FLOOR - 1.5).abs() > 0.001
    };
    let inside = home.fittings.iter().filter(|f| f.inside);
    inside
        .filter(|f| !on_wall(f))
        .filter(|f| f.hold.cmpge(lo - 0.15).all() && f.hold.cmple(hi + 0.15).all())
        .filter_map(|f| f.mesh.bounds())
        .map(|(lo, hi)| Box3 { lo, hi })
        .filter(|b| (b.lo + b.hi).cmpge(2.0 * lo).all() && (b.lo + b.hi).cmple(2.0 * hi).all())
        .collect()
}

fn holes(parts: &[Part], room: &Room, wanted: &[Opening]) -> Vec<Vec2> {
    let on_edge = |p: &&Part| {
        (0..3).all(|i| {
            let middle = f32::midpoint(p.min[i], p.max[i]);
            room.min[i] - 0.05 < middle && middle < room.max[i] + 0.05
        })
    };
    let some = parts.iter().filter(on_edge);
    some.filter(|p| p.opening.is_some_and(|o| wanted.contains(&o)))
        .map(|p| {
            Vec2::new(
                f32::midpoint(p.min[0], p.max[0]),
                f32::midpoint(p.min[2], p.max[2]),
            )
        })
        .collect()
}

#[test]
fn furniture_stands_apart_and_inside_its_room() {
    let (all, rules) = planned();
    let mut wrong = Vec::new();
    for (house, home) in &all {
        let parts = house.parts(&rules);
        for room in real_rooms(house) {
            let items = furniture(house, home, &room);
            assert!(items.len() >= 3, "{} is almost empty", room.id);
            for (i, a) in items.iter().enumerate() {
                for p in &parts {
                    let part = Box3 {
                        lo: p.min.into(),
                        hi: p.max.into(),
                    };
                    let solid = !matches!(p.kind, mole_levels::PartKind::Roof);
                    if solid && a.overlap(&part).min_element() > 0.04 {
                        wrong.push(format!("{}: {:?} is in {}", room.id, a.lo, p.id));
                    }
                }
                for b in &items[..i] {
                    let rug =
                        a.hi.y < room.min[1] + FLOOR + 0.12 || b.hi.y < room.min[1] + FLOOR + 0.12;
                    if !rug && a.overlap(b).min_element() > 0.05 {
                        wrong.push(format!("{}: {:?} is in {:?}", room.id, a.lo, b.lo));
                    }
                }
            }
        }
    }
    assert!(wrong.is_empty(), "\n{}", wrong.join("\n"));
}

#[test]
fn nothing_high_stands_in_front_of_a_window() {
    let (all, rules) = planned();
    let mut wrong = Vec::new();
    for (house, home) in &all {
        let parts = house.parts(&rules);
        for room in real_rooms(house) {
            for window in holes(&parts, &room, &[Opening::Window]) {
                for b in furniture(house, home, &room) {
                    let sill = room.min[1] + FLOOR + 0.85;
                    if b.hi.y > sill + 0.25 && b.lo.y < sill + 1.0 && b.away(window) < 0.4 {
                        wrong.push(format!("{}: {:?} at the window {window}", room.id, b.lo));
                    }
                }
            }
        }
    }
    assert!(wrong.is_empty(), "\n{}", wrong.join("\n"));
}

#[test]
fn a_person_gets_through_every_room_from_door_to_door() {
    let (all, rules) = planned();
    let mut wrong = Vec::new();
    for (house, home) in &all {
        let parts = house.parts(&rules);
        for room in real_rooms(house) {
            // Pictures and lamps on the ceiling are in nobody's way.
            let floor = room.min[1] + FLOOR;
            let mut blocks = furniture(house, home, &room);
            blocks.retain(|b| b.lo.y < floor + 1.0 && b.hi.y > floor + 0.12);
            let steps = parts.iter().filter(|p| p.id.contains(".step"));
            let steps = steps.filter(|p| p.min[1] < floor + 1.75 && p.max[1] > floor + 0.1);
            blocks.extend(steps.map(|p| Box3 {
                lo: p.min.into(),
                hi: p.max.into(),
            }));
            let doors = holes(&parts, &room, &[Opening::Door, Opening::Passage]);
            let free = |p: Vec2| {
                let in_room = p.x > room.min[0] + 0.1 + RADIUS
                    && p.x < room.max[0] - 0.1 - RADIUS
                    && p.y > room.min[2] + 0.1 + RADIUS
                    && p.y < room.max[2] - 0.1 - RADIUS;
                let door = doors
                    .iter()
                    .any(|d| (*d - p).abs().max_element() < 0.5 - 0.05);
                (in_room || door) && blocks.iter().all(|b| b.away(p) > RADIUS)
            };
            let cell = |p: Vec2| (p / GRID).round().as_ivec2();
            let mut open = vec![cell(doors[0])];
            let mut seen = std::collections::BTreeSet::new();
            while let Some(c) = open.pop() {
                if !free(c.as_vec2() * GRID) || !seen.insert((c.x, c.y)) {
                    continue;
                }
                open.extend([(1, 0), (-1, 0), (0, 1), (0, -1)].map(|d| c + glam::IVec2::from(d)));
            }
            let area = seen.len() as f32 * GRID * GRID;
            println!("{}: {area:.1} m2 free", room.id);
            if area < 2.0 {
                wrong.push(format!("{}: only {area:.1} m2 free", room.id));
            }
            for d in &doors[1..] {
                let c = cell(*d);
                if !seen.contains(&(c.x, c.y)) {
                    wrong.push(format!("{}: no way to the door at {d}", room.id));
                }
            }
        }
    }
    assert!(wrong.is_empty(), "\n{}", wrong.join("\n"));
}

#[test]
fn looks_with_rooms_stay_cheap() {
    let (all, _) = planned();
    for (house, home) in &all {
        let count = |inside| {
            let some = home.fittings.iter().filter(|f| f.inside == inside);
            some.map(|f| f.mesh.triangle_count()).sum::<usize>()
        };
        let garden: usize = home.things.iter().map(|t| t.mesh.triangle_count()).sum();
        let (shell, rooms) = (count(false), count(true));
        println!(
            "{:14} shell {shell} rooms {rooms} garden {garden}",
            house.id
        );
        // The whole screen has 150,000 triangles. In your own house every room can be near enough to
        // show in full. The house across the fence shows its simpler copies.
        assert!(shell + garden < 8_000, "{}", house.id);
        assert!(rooms < 40_000, "{}", house.id);
    }
}
