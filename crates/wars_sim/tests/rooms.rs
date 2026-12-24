//! A house breaks room by room: only a room without support falls, and it warns first.

use wars_sim::{Event, Furniture, Intent, Owner, Pose, RoomStatus, STEP, Sim, Vector};

const THEM: Owner = Owner::Neighbour;
/// All ten houses.
const HOUSES: [&str; 10] = [
    "garden_shed",
    "holiday_cabin",
    "brick_cottage",
    "bungalow",
    "beach_house",
    "garden_villa",
    "town_house",
    "farmhouse",
    "glass_villa",
    "grand_mansion",
];
/// The houses where one corner falls alone. The chimney of the garden villa holds its corner up,
/// and in the town house the room beside the landing goes with it.
const CORNERS: [&str; 8] = [
    "garden_shed",
    "holiday_cabin",
    "brick_cottage",
    "bungalow",
    "beach_house",
    "farmhouse",
    "glass_villa",
    "grand_mansion",
];

fn fight(id: &str) -> Sim {
    let campaign = wars_levels::campaign().expect("levels load");
    let house = campaign.houses.iter().find(|h| h.id == id);
    Sim::new([house.expect("a house with this id"); 2], &campaign.rules)
}

fn wait(sim: &mut Sim, seconds: f32) -> Vec<(f32, Event)> {
    let mut events = Vec::new();
    for step in 0..(seconds / STEP) as usize {
        sim.step(&Intent::default());
        events.extend(sim.events().iter().map(|e| (step as f32 * STEP, *e)));
    }
    events
}

/// A room on the ground floor at a corner of the neighbour's house, and the one above it.
fn corner(sim: &Sim) -> (usize, usize) {
    let west = |r: usize| sim.rooms()[r].min.x + sim.rooms()[r].min.z;
    let theirs = (0..sim.rooms().len()).filter(|&r| {
        let room = &sim.rooms()[r];
        room.owner == THEM && !room.id.ends_with(".stack") && room.min.y < 0.5
    });
    let low = theirs
        .min_by(|a, b| west(*a).total_cmp(&west(*b)))
        .expect("rooms");
    let middle = (sim.rooms()[low].min + sim.rooms()[low].max) / 2.0;
    let above = sim.room_at(middle + Vector::Y * 2.7).expect("a room above");
    (low, above)
}

/// Digs away the ground below the outer walls of a room at a corner.
fn undermine(sim: &mut Sim, room: usize) {
    let (min, max) = (sim.rooms()[room].min, sim.rooms()[room].max);
    // The inner walls stay, with a bit of the outer ones next to them.
    let feet: Vec<Vector> = sim
        .footings(THEM)
        .filter(|f| f.x < max.x - 0.5 && f.z < max.z - 0.5)
        .filter(|f| f.x < min.x + 0.6 || f.z < min.z + 0.6)
        .collect();
    assert!(!feet.is_empty());
    for foot in feet {
        sim.dig_at(foot - Vector::Y * 0.7, 1.0);
    }
}

#[test]
fn every_house_offers_its_four_corners_to_the_moles() {
    for house in HOUSES {
        let sim = fight(house);
        for (x, z) in [(-5.0, -8.0), (5.0, -8.0), (-5.0, -16.0), (5.0, -16.0)] {
            let corner = Vector::new(x, 0.0, z);
            let found = sim.corner(THEM, corner).expect("a house has corners");
            assert!(found.distance(corner) < 0.3, "{house} at {corner}: {found}");
        }
    }
}

#[test]
fn a_corner_without_support_falls_and_the_other_rooms_stay_up() {
    for id in CORNERS {
        let mut sim = fight(id);
        let (low, above) = corner(&sim);
        undermine(&mut sim, low);
        wait(&mut sim, 10.0);
        // The top of a chimney may fall with the wall it leans on.
        let rooms = sim.rooms().iter().enumerate();
        for (r, room) in rooms.filter(|(_, room)| !room.id.ends_with(".stack")) {
            let expected = if r == low || r == above {
                RoomStatus::Fallen
            } else {
                RoomStatus::Standing
            };
            assert_eq!(room.status, expected, "{id}: {}", room.id);
        }
        let down = sim.damage_share(THEM);
        assert!((0.1..0.35).contains(&down), "{id}: {down}");
        assert_eq!(sim.damage_share(Owner::You), 0.0);
    }
}

#[test]
fn a_room_cracks_for_a_while_before_it_falls() {
    for id in CORNERS {
        let mut sim = fight(id);
        let (low, _) = corner(&sim);
        undermine(&mut sim, low);
        let events = wait(&mut sim, 10.0);
        let mut fallen = 0;
        for (fell, event) in &events {
            let Event::RoomFell { room, .. } = event else {
                continue;
            };
            let warned = events.iter().find_map(|(at, e)| match e {
                Event::Cracking { room: r, .. } if r == room => Some(*at),
                _ => None,
            });
            assert!(
                fell - warned.expect("a warning") >= 1.49,
                "{id}: room {room}"
            );
            fallen += 1;
        }
        assert!((2..4).contains(&fallen), "{id}: {fallen}");
    }
}

/// A house stands many hits, and comes down in steps that a person can see.
#[test]
fn stones_at_one_place_bring_a_house_down_in_steps() {
    for id in HOUSES {
        let mut sim = fight(id);
        let mut before = 0.0;
        for stone in 1..=12 {
            let (at, way) = places(&sim)[1];
            sim.hit(at, way, 4900.0);
            wait(&mut sim, 5.0);
            let down = sim.damage_share(THEM);
            assert!(down - before < 0.3, "{id}: {before} to {down}");
            assert!(stone > 5 || down < 0.4, "{id}: {down} after {stone}");
            before = down;
        }
    }
}

/// Also wide rooms, which keep ground beyond the reach of the moles.
#[test]
fn moles_bring_a_room_down_at_every_corner_of_every_house() {
    for id in HOUSES {
        let corners = [(-9.0, -9.0), (-9.0, 9.0), (9.0, -9.0), (9.0, 9.0)];
        let falls = |(x, z): &(f32, f32)| {
            let mut sim = fight(id);
            let feet: Vec<Vector> = sim.footings(THEM).collect();
            let middle = feet.iter().sum::<Vector>() / feet.len() as f32;
            let corner = sim.corner(THEM, middle + Vector::new(*x, 0.0, *z));
            sim.undermine(THEM, corner.expect("a corner"), 0.0, 4.0);
            let events = wait(&mut sim, 8.0);
            events
                .iter()
                .any(|(_, e)| matches!(e, Event::RoomFell { .. }))
        };
        let down = corners.iter().filter(|corner| falls(corner)).count();
        assert_eq!(down, 4, "{id}: {down} of 4 corners");
    }
}

#[test]
fn a_post_saves_a_room_until_the_ground_below_it_goes() {
    for id in CORNERS {
        let mut sim = fight(id);
        let (low, above) = corner(&sim);
        undermine(&mut sim, low);
        wait(&mut sim, 1.0);
        let cracks = |sim: &Sim| matches!(sim.rooms()[low].status, RoomStatus::Cracking { .. });
        assert!(cracks(&sim), "{id}");
        let middle = (sim.rooms()[low].min + sim.rooms()[low].max) / 2.0;
        assert!(sim.prop(low, middle), "{id}");
        wait(&mut sim, 10.0);
        for r in [low, above] {
            assert_eq!(sim.rooms()[r].status, RoomStatus::Standing, "{id}: {r}");
        }

        sim.dig_at(middle.with_y(-0.7), 1.0);
        wait(&mut sim, 6.0);
        assert_eq!(sim.rooms()[low].status, RoomStatus::Fallen, "{id}");
        assert!(!sim.prop(low, middle), "{id}: a fallen room stays lost");
    }
}

/// Places all around the neighbour's house at three heights, and the way a thing flies there.
/// Chimneys stand outside the walls and are left out: one good hit may topple them into the house.
fn places(sim: &Sim) -> Vec<(Vector, Vector)> {
    let feet: Vec<Vector> = sim.footings(THEM).collect();
    let middle = feet.iter().sum::<Vector>() / feet.len() as f32;
    let ways = (0..8).flat_map(|k| [1.4, 3.8, 6.2].map(|y| (k as f32 * 0.785 + 0.2, y)));
    ways.filter_map(|(turn, y)| {
        let out = Vector::new(turn.sin(), 0.0, turn.cos());
        let aim = sim.look_at(middle + out * 11.0 + Vector::Y * y, -out, 20.0)?;
        (aim.at.x.abs() < 5.3).then_some((aim.at, -out))
    })
    .collect()
}

/// What one hit destroys at each of those places, in percent of the house.
fn damage(id: &str, energy: f32) -> Vec<f32> {
    let places = places(&fight(id));
    let one = |(at, way): &(Vector, Vector)| {
        let mut sim = fight(id);
        sim.hit(*at, *way, energy);
        wait(&mut sim, 4.0);
        sim.damage_share(THEM) * 100.0
    };
    let one = &one;
    std::thread::scope(|scope| {
        let runs: Vec<_> = places
            .chunks(places.len().div_ceil(4))
            .map(|some| scope.spawn(move || some.iter().map(one).collect::<Vec<_>>()))
            .collect();
        let shares = runs.into_iter().map(|r| r.join().expect("no panic"));
        shares.flatten().collect()
    })
}

fn mean(shares: &[f32]) -> f32 {
    shares.iter().sum::<f32>() / shares.len() as f32
}

#[test]
fn no_single_rock_destroys_more_than_a_twentieth_of_a_house() {
    for id in HOUSES {
        let shares = damage(id, 500.0);
        let most = shares.iter().copied().fold(0.0, f32::max);
        assert!(most > 0.0 && most < 5.0, "{id}: {shares:?}");
    }
}

/// A rock of 3 kg at 16 metres a second, and a stone of 50 kg at 14.
#[test]
fn a_catapult_stone_breaks_much_more_than_a_rock() {
    for id in HOUSES {
        let (rock, stone) = (mean(&damage(id, 400.0)), mean(&damage(id, 4900.0)));
        assert!(stone > 3.0 * rock, "{id}: {stone}% against {rock}%");
    }
}

#[test]
fn a_shared_wall_stays_with_the_room_that_still_stands() {
    let mut sim = fight("brick_cottage");
    let (low, _) = corner(&sim);
    undermine(&mut sim, low);
    wait(&mut sim, 6.0);
    let wall: Vec<bool> = (0..sim.pieces().len())
        .filter(|&i| {
            let p = &sim.pieces()[i];
            let shared = p.room == low || p.shared.contains(&low);
            shared && !p.shared.is_empty() && p.centre().y > 0.3
        })
        .map(|i| sim.piece_stands(i))
        .collect();
    let up = wall.iter().filter(|up| **up).count();
    assert!(up * 2 > wall.len(), "{up} of {} pieces", wall.len());
}

/// A cupboard on the ground floor and one on the upper floor, in the same corner.
fn furnish(sim: &mut Sim) -> [usize; 2] {
    let (low, above) = corner(sim);
    let cupboards = [low, above].map(|r| {
        let room = &sim.rooms()[r];
        let half = Vector::new(0.6, 0.9, 0.3);
        let middle = (room.min + room.max) / 2.0;
        Furniture {
            // Floors are 20 cm thick, and a small gap keeps the boxes apart.
            pose: Pose::from_translation(middle.with_y(room.min.y + 0.21 + half.y)),
            half,
            mass: 70.0,
            hangs: None,
            name: "box",
        }
    });
    sim.furnish(&cupboards);
    [low, above]
}

fn moved(sim: &Sim, object: usize) -> f32 {
    let start = sim.furniture().nth(object).expect("it is there").pose;
    sim.furniture_pose(object)
        .translation
        .distance(start.translation)
}

#[test]
fn furniture_falls_by_itself_when_its_floor_goes() {
    let mut sim = fight("brick_cottage");
    let [low, _] = furnish(&mut sim);
    wait(&mut sim, 3.0);
    assert_eq!([moved(&sim, 0), moved(&sim, 1)], [0.0, 0.0]);
    assert_eq!(sim.moving_bodies(), 0);

    undermine(&mut sim, low);
    wait(&mut sim, 10.0);
    let at = sim.furniture_pose(1).translation;
    assert!(moved(&sim, 1) > 1.0, "it still hangs at {at}");
    assert!(at.y > -1.5 && at.y < 3.0, "it lies on the rubble: {at}");
    // It is no part of the floor any more.
    let floor = sim.pieces().iter().enumerate().find(|(_, p)| {
        let way = p.centre()
            - sim
                .furniture()
                .nth(1)
                .expect("it is there")
                .pose
                .translation;
        way.with_y(0.0).length() < 0.9 && (-1.2..-0.9).contains(&way.y)
    });
    let (number, piece) = floor.expect("a floor below it");
    let floor = sim.piece_pose(number).translation - piece.centre();
    let cupboard = at
        - sim
            .furniture()
            .nth(1)
            .expect("it is there")
            .pose
            .translation;
    assert!(floor.distance(cupboard) > 0.1, "{floor} and {cupboard}");
}

#[test]
fn a_hit_shoves_the_furniture_behind_the_wall() {
    let mut sim = fight("garden_shed");
    furnish(&mut sim);
    let at = sim.furniture_pose(1).translation;
    sim.hit(at + Vector::X * -1.0, Vector::X, 6000.0);
    wait(&mut sim, 0.1);
    // Later, rubble may bump the one below. How far depends on the machine.
    assert_eq!(moved(&sim, 0), 0.0);
    wait(&mut sim, 3.0);
    assert!(moved(&sim, 1) > 0.2, "{}", moved(&sim, 1));
}

#[test]
fn a_swing_between_two_steps_is_reported() {
    let mut sim = fight("garden_shed");
    let wall = (0..sim.pieces().len())
        .find(|&i| sim.pieces()[i].owner == THEM && sim.pieces()[i].centre().y > 1.0);
    let at = sim.pieces()[wall.expect("a wall")].centre();
    sim.swing(at, -Vector::Z, 20_000.0);
    sim.step(&Intent::default());
    let cracks = |e: &Event| matches!(e, Event::Cracked { .. });
    assert!(sim.events().iter().any(cracks), "{:?}", sim.events());
}
