//! How the residents behave, without the physics.

use std::collections::HashSet;

use mole_levels::{Campaign, House, PartKind};
use mole_residents::{Doing, Event, Happening, Residents, Rubble, STEP, Surroundings};

fn campaign() -> Campaign {
    mole_levels::campaign().expect("the levels load")
}

fn live(number: usize, seed: u64) -> Residents {
    let c = campaign();
    Residents::new(&c.houses[number], &c.rules, seed)
}

/// Lets time pass and returns everything that happened.
fn pass(residents: &mut Residents, seconds: f32, around: &Surroundings) -> Vec<Event> {
    let mut events = Vec::new();
    for _ in 0..(seconds / STEP) as usize {
        residents.step(around);
        events.extend_from_slice(residents.events());
    }
    events
}

fn creaking(strain: f32) -> Surroundings<'static> {
    Surroundings {
        strain,
        ..Surroundings::default()
    }
}

fn count(events: &[Event], what: Happening) -> usize {
    events.iter().filter(|e| e.what == what).count()
}

fn places(residents: &Residents) -> Vec<[f32; 3]> {
    residents.people(1.0).map(|p| p.at).collect()
}

fn far([ax, _, az]: [f32; 3], [bx, bz]: [f32; 2]) -> f32 {
    (ax - bx).hypot(az - bz)
}

/// Everybody outside and calm, with the first shock behind them.
fn outside(number: usize, seed: u64) -> Residents {
    let mut residents = live(number, seed);
    pass(&mut residents, 8.0, &creaking(0.9));
    pass(&mut residents, 12.0, &creaking(0.0));
    assert!(residents.all_out());
    residents
}

fn is_in_house(house: &House, [x, _, z]: [f32; 3]) -> bool {
    house
        .blocks
        .iter()
        .any(|b| (x - b.at[0]).abs() < b.size[0] / 2.0 && (z - b.at[1]).abs() < b.size[1] / 2.0)
}

#[test]
fn every_house_has_people_and_large_ones_have_more() {
    let counts: Vec<usize> = (0..10).map(|h| live(h, 1).people(1.0).count()).collect();
    assert_eq!(counts[0], 1, "somebody naps in the shed");
    assert!(counts.is_sorted_by_key(|c| *c.min(&4)), "{counts:?}");
    assert_eq!(counts[9], 5);
    for (number, house) in campaign().houses.iter().enumerate() {
        for at in places(&live(number, 1)) {
            assert!(is_in_house(house, at), "{} starts at {at:?}", house.id);
        }
    }
}

#[test]
fn a_quiet_house_lets_them_sleep() {
    let mut residents = live(3, 1);
    let before = places(&residents);
    let events = pass(&mut residents, 30.0, &creaking(0.1));
    assert!(events.is_empty());
    assert_eq!(places(&residents), before);
    assert!(residents.people(1.0).all(|p| p.doing == Doing::Dozing));
    assert!(residents.doors().iter().all(|d| d.turned == 0.0));
}

#[test]
fn a_short_creak_wakes_them_but_they_stay() {
    let mut residents = live(3, 1);
    let events = pass(&mut residents, 1.0, &creaking(0.5));
    assert_eq!(
        count(&events, Happening::WokeUp),
        residents.people(1.0).count()
    );
    assert!(residents.people(1.0).all(|p| p.doing == Doing::Listening));
    let events = pass(&mut residents, 10.0, &creaking(0.0));
    assert!(events.is_empty());
    assert!(residents.people(1.0).all(|p| p.doing == Doing::Dozing));
}

#[test]
fn the_first_crack_sends_everybody_out_at_once() {
    let mut residents = live(9, 1);
    residents.step(&Surroundings {
        cracked: true,
        ..Surroundings::default()
    });
    let events = pass(&mut residents, 0.2, &creaking(0.0));
    assert_eq!(count(&events, Happening::Fled), 5);
}

#[test]
fn a_burning_fuse_empties_every_house_in_time() {
    const FUSE: f32 = 5.0;
    let c = campaign();
    for house in &c.houses {
        for seed in 0..5 {
            let mut residents = Residents::new(house, &c.rules, seed);
            let below = [house.blocks[0].at[0], -1.0, house.blocks[0].at[1]];
            let ticking = Surroundings {
                charges: &[below],
                ..Surroundings::default()
            };
            pass(&mut residents, FUSE - 1.5, &ticking);
            for at in places(&residents) {
                assert!(!is_in_house(house, at), "{}: {at:?}", house.id);
            }
        }
    }
}

#[test]
fn they_leave_the_lawn_above_a_burning_fuse() {
    let mut residents = outside(9, 1);
    let home = places(&residents);
    let charge = [home[0][0], -1.0, home[0][2] - 0.5];
    let ticking = Surroundings {
        charges: &[charge],
        ..Surroundings::default()
    };
    pass(&mut residents, 4.0, &ticking);
    for at in places(&residents) {
        assert!(far(at, [charge[0], charge[2]]) > 6.0, "{at:?}");
    }
    pass(&mut residents, 15.0, &creaking(0.0));
    for (at, home) in places(&residents).into_iter().zip(home) {
        assert!(
            far(at, [home[0], home[2]]) < 0.5,
            "{at:?} should be at {home:?}"
        );
    }
}

#[test]
fn everybody_leaves_through_a_door_and_never_through_a_wall() {
    let c = campaign();
    for house in &c.houses {
        for seed in 0..10 {
            let mut residents = Residents::new(house, &c.rules, seed);
            let everybody = residents.people(1.0).count();
            let parts = house.parts(&c.rules);
            let walls: Vec<_> = parts
                .iter()
                .enumerate()
                .filter(|(i, p)| {
                    p.kind == PartKind::Wall && !residents.doors().iter().any(|d| d.part == *i)
                })
                .map(|(_, p)| p)
                .collect();
            let mut seconds = 0.0;
            let mut events = Vec::new();
            while !residents.all_out() {
                assert!(seconds < 7.0, "{} seed {seed} got stuck", house.id);
                residents.step(&creaking(0.9));
                events.extend_from_slice(residents.events());
                seconds += STEP;
                for [x, y, z] in places(&residents) {
                    let belly = [x, y + 1.0, z];
                    let inside = |i: usize, wall: &&&mole_levels::Part| {
                        wall.min[i] < belly[i] && belly[i] < wall.max[i]
                    };
                    let wall = walls.iter().find(|w| (0..3).all(|i| inside(i, w)));
                    assert!(wall.is_none(), "{}: {:?}", house.id, wall.map(|w| &w.id));
                }
            }
            assert_eq!(count(&events, Happening::Fled), everybody);
            assert_eq!(count(&events, Happening::ReachedSafety), everybody);
            assert_eq!(count(&events, Happening::AllOut), 1);
            assert!(count(&events, Happening::OpenedDoor) >= 1);
            for at in places(&residents) {
                assert!(
                    !is_in_house(house, at) && at[1] == 0.0,
                    "{}: {at:?}",
                    house.id
                );
                assert!(
                    far(at, house.start) > 3.0,
                    "{}: in the mole's way",
                    house.id
                );
            }
        }
    }
}

#[test]
fn a_frightened_person_wakes_the_rest() {
    let mut residents = live(9, 4);
    let mut fled = Vec::new();
    for step in 0..600 {
        residents.step(&creaking(0.65));
        fled.extend(
            residents
                .events()
                .iter()
                .filter(|e| e.what == Happening::Fled)
                .map(|_| step),
        );
    }
    assert_eq!(fled.len(), 5);
    assert!(fled[4] - fled[0] < 60, "{fled:?}");
}

#[test]
fn people_jump_down_from_a_house_on_stilts() {
    let mut residents = live(4, 1);
    let floor = 1.8;
    assert!(
        places(&residents)
            .iter()
            .all(|at| (at[1] - floor).abs() < 0.01)
    );
    let mut highest: f32 = 0.0;
    let mut last = places(&residents);
    for _ in 0..360 {
        residents.step(&creaking(0.9));
        for (a, b) in last.iter().zip(places(&residents)) {
            assert!(
                (a[1] - b[1]).abs() < 0.15,
                "fell from {a:?} to {b:?} in one step"
            );
            highest = highest.max(b[1]);
        }
        last = places(&residents);
    }
    assert!(highest > floor + 0.05, "they hop off");
    assert!(last.iter().all(|at| at[1] == 0.0));
}

#[test]
fn doors_swing_out_into_the_garden() {
    let c = campaign();
    for (house, seed) in c.houses.iter().zip(1..) {
        let mut residents = Residents::new(house, &c.rules, seed);
        pass(&mut residents, 8.0, &creaking(0.9));
        let opened: Vec<_> = residents
            .doors()
            .iter()
            .filter(|d| d.turned != 0.0)
            .collect();
        assert!(!opened.is_empty(), "{}", house.id);
        for door in opened {
            let part = &house.parts(&c.rules)[door.part];
            // The shut leaf runs from the hinge to the other side of the doorway.
            let along_x = part.max[0] - part.min[0] > part.max[2] - part.min[2];
            let (sin, cos) = door.turned.sin_cos();
            let edge = if along_x { [cos, -sin] } else { [sin, cos] };
            let edge = [door.hinge[0] + edge[0], 0.0, door.hinge[2] + edge[1]];
            assert!(!is_in_house(house, edge), "{}: {edge:?}", house.id);
        }
    }
}

#[test]
fn they_run_from_the_mole_and_come_back() {
    let mut residents = outside(2, 1);
    let home = places(&residents);
    let mole = [home[0][0] + 0.5, 0.2, home[0][2]];
    let sees = Surroundings {
        mole: Some(mole),
        ..Surroundings::default()
    };
    let events = pass(&mut residents, 3.0, &sees);
    assert_eq!(count(&events, Happening::SawMole), home.len(), "once each");
    for at in places(&residents) {
        assert!(
            far(at, [mole[0], mole[2]]) > 3.0,
            "{at:?} is too near {mole:?}"
        );
    }
    pass(&mut residents, 12.0, &creaking(0.0));
    for (at, home) in places(&residents).into_iter().zip(home) {
        assert!(
            far(at, [home[0], home[2]]) < 0.5,
            "{at:?} should be at {home:?}"
        );
    }
    assert!(residents.people(1.0).all(|p| p.doing != Doing::Panicking));
}

#[test]
fn they_jump_aside_for_rubble_that_comes_their_way() {
    let mut residents = outside(9, 2);
    let target = places(&residents)[0];
    // A chimney stone rolls over the lawn at the first person, straight from the house.
    let mut stone = [target[0], 0.4, target[2] - 9.0];
    let mut nearest = f32::INFINITY;
    for _ in 0..180 {
        stone[2] += 7.0 * STEP;
        residents.step(&Surroundings {
            rubble: &[Rubble {
                at: stone,
                velocity: [0.0, 0.0, 7.0],
                radius: 0.6,
            }],
            ..Surroundings::default()
        });
        for at in places(&residents) {
            nearest = nearest.min(far(at, [stone[0], stone[2]]) - 0.6);
        }
    }
    assert!(nearest > 0.4, "{nearest}");
}

#[test]
fn nobody_stands_on_a_hole() {
    let mut residents = outside(3, 1);
    let hole = places(&residents)[0];
    let lawn = |[x, z]: [f32; 2]| far(hole, [x, z]) > 1.2;
    let holed = Surroundings {
        lawn: &lawn,
        ..Surroundings::default()
    };
    pass(&mut residents, 6.0, &holed);
    assert!(places(&residents).iter().all(|at| lawn([at[0], at[2]])));
}

#[test]
fn a_great_fall_makes_them_scream_and_then_they_doze_off() {
    let mut residents = outside(9, 1);
    residents.step(&Surroundings {
        fell: 0.3,
        ..Surroundings::default()
    });
    assert_eq!(count(residents.events(), Happening::Gasped), 5);
    pass(&mut residents, 1.0, &creaking(0.0));
    let doing: HashSet<String> = residents
        .people(1.0)
        .map(|p| format!("{:?}", p.doing))
        .collect();
    assert!(doing.contains("Panicking"), "{doing:?}");
    pass(&mut residents, 20.0, &creaking(0.0));
    assert!(residents.people(1.0).all(|p| p.doing == Doing::Dozing));
}

#[test]
fn the_same_seed_tells_the_same_story() {
    let story = |seed| {
        let mut residents = live(7, seed);
        let events = pass(&mut residents, 6.0, &creaking(0.7));
        (format!("{events:?}"), places(&residents))
    };
    assert_eq!(story(5), story(5));
    assert_ne!(story(5).0, story(6).0);
}

#[test]
fn movement_is_smooth_between_two_steps() {
    let mut residents = live(5, 3);
    let mut last: Option<Vec<[f32; 3]>> = None;
    for _ in 0..600 {
        residents.step(&creaking(0.9));
        for blend in [0.0, 0.5, 1.0] {
            let now: Vec<_> = residents.people(blend).map(|p| p.at).collect();
            for (a, b) in last.iter().flatten().zip(&now) {
                assert!(far(*a, [b[0], b[2]]) < 8.0 * STEP / 2.0);
            }
            last = Some(now);
        }
    }
}
