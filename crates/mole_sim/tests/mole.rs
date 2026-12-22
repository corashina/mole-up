//! The mole, played through the same controls as the player has.

use std::f32::consts::{FRAC_PI_2, FRAC_PI_4, PI};

use mole_sim::{Claws, Event, Intent, MOLE_RADIUS, STEP, Sim, Vector};

fn shed() -> Sim {
    let campaign = mole_levels::campaign().expect("levels load");
    Sim::new(&campaign.houses[0], &campaign.rules)
}

fn hold(sim: &mut Sim, seconds: f32, intent: Intent) -> Vec<Event> {
    let mut events = Vec::new();
    for _ in 0..(seconds / STEP) as usize {
        sim.step(&intent);
        events.extend_from_slice(sim.events());
    }
    events
}

/// Heads for a point like a player would: look at it and dig.
fn dig_towards(sim: &mut Sim, target: Vector, seconds: f32) {
    for _ in 0..(seconds / STEP) as usize {
        let way = target - sim.mole().eye();
        if way.length() < 0.5 {
            return;
        }
        let yaw = way.x.atan2(-way.z);
        let pitch = way.y.atan2(way.x.hypot(way.z));
        sim.step(&Intent {
            forward: 1.0,
            dig: true,
            yaw,
            pitch,
            ..Intent::default()
        });
    }
}

#[test]
fn walks_on_the_lawn_without_sinking() {
    let mut sim = shed();
    hold(&mut sim, 0.5, Intent::default());
    let start = sim.mole().position;
    hold(
        &mut sim,
        1.0,
        Intent {
            forward: 1.0,
            yaw: FRAC_PI_2,
            ..Intent::default()
        },
    );
    let end = sim.mole().position;
    assert!(
        (3.0..4.4).contains(&(end - start).length()),
        "from {start} to {end}"
    );
    assert!((end.y - MOLE_RADIUS).abs() < 0.1, "{end}");
    assert!(sim.mole().grounded && !sim.mole().burrowed);
}

#[test]
fn digs_down_and_along_at_the_promised_speed() {
    let mut sim = shed();
    let down = Intent {
        forward: 1.0,
        dig: true,
        pitch: -0.9,
        ..Intent::default()
    };
    let events = hold(&mut sim, 1.2, down);
    assert!(
        sim.mole().burrowed && sim.mole().position.y < -1.0,
        "{}",
        sim.mole().position
    );
    assert!(
        events
            .iter()
            .any(|e| matches!(e, Event::Dug { volume, .. } if *volume > 0.1))
    );
    let below = sim.mole().position;
    let along = Intent {
        forward: 1.0,
        dig: true,
        yaw: FRAC_PI_2,
        ..Intent::default()
    };
    hold(&mut sim, 1.5, along);
    let speed = (sim.mole().position.x - below.x) / 1.5;
    assert!((1.8..2.5).contains(&speed), "{speed} m/s");
}

#[test]
fn soil_stops_a_mole_that_does_not_dig() {
    let mut sim = shed();
    hold(
        &mut sim,
        1.0,
        Intent {
            forward: 1.0,
            dig: true,
            pitch: -0.9,
            ..Intent::default()
        },
    );
    let before = sim.mole().position;
    hold(
        &mut sim,
        2.0,
        Intent {
            forward: 1.0,
            pitch: -1.2,
            ..Intent::default()
        },
    );
    assert!(sim.mole().position.distance(before) < 1.5);
}

#[test]
fn cannot_leave_the_garden_or_walk_through_the_house() {
    let mut sim = shed();
    hold(
        &mut sim,
        5.0,
        Intent {
            forward: 1.0,
            yaw: PI,
            ..Intent::default()
        },
    );
    assert!(sim.mole().position.z < 12.0);
    // Now straight at the shed, which stands in the middle.
    let to_house = -sim.mole().position;
    let yaw = to_house.x.atan2(-to_house.z);
    hold(
        &mut sim,
        5.0,
        Intent {
            forward: 1.0,
            yaw,
            ..Intent::default()
        },
    );
    let p = sim.mole().position;
    assert!(p.x.abs() > 2.6 || p.z.abs() > 2.1, "inside the shed at {p}");
    assert_eq!(sim.damage_share(), 0.0);
}

#[test]
fn a_mole_that_digs_under_the_corners_wins_the_first_level() {
    let mut sim = shed();
    dig_towards(&mut sim, Vector::new(-3.5, -1.2, 5.0), 5.0);
    for (x, z) in [
        (-2.4, 1.9),
        (0.0, 1.9),
        (2.4, 1.9),
        (2.4, -1.9),
        (0.0, -1.9),
        (-2.4, -1.9),
    ] {
        dig_towards(&mut sim, Vector::new(x, -1.0, z), 4.0);
    }
    hold(&mut sim, 10.0, Intent::default());
    assert!(sim.damage_share() >= 0.7, "{}", sim.damage_share());
}

#[test]
fn the_house_and_the_soil_block_the_view() {
    let mut sim = shed();
    sim.step(&Intent::default());
    let (front, back) = (Vector::new(0.7, 1.0, 6.0), Vector::new(0.7, 1.0, -6.0));
    assert!(!sim.line_of_sight(front, back));
    assert!(sim.line_of_sight(front, Vector::new(8.0, 1.0, 6.0)));
    assert!(!sim.line_of_sight(front, Vector::new(0.7, -2.0, 6.0)));
}

/// Digs straight down, and rests at the bottom.
fn in_a_hole() -> Sim {
    let mut sim = shed();
    let down = Intent {
        forward: 1.0,
        dig: true,
        pitch: -1.4,
        ..Intent::default()
    };
    hold(&mut sim, 1.2, down);
    hold(&mut sim, 0.5, Intent::default());
    assert!(sim.mole().position.y < -1.5, "{}", sim.mole().position);
    sim
}

/// Steps until the mole is over the lawn beside a hole. Returns the seconds it took.
fn seconds_to_leave(sim: &mut Sim, intent: &Intent) -> Option<f32> {
    (0..240_u8).find_map(|step| {
        sim.step(intent);
        let at = sim.mole().position;
        let on_lawn = at.y > 0.2 && sim.soil().sample(Vector::new(at.x, -0.15, at.z)) > 0.0;
        on_lawn.then_some(f32::from(step) * STEP)
    })
}

#[test]
fn climbs_over_the_rim_on_every_side_of_a_hole() {
    for turn in 0..8_u8 {
        for (name, forward, up, pitch) in [
            ("the climb key", 0.0, true, 0.0),
            ("walking and the climb key", 1.0, true, 0.0),
            ("walking and looking up", 1.0, false, 0.8),
        ] {
            let mut sim = in_a_hole();
            let climb = Intent {
                forward,
                up,
                pitch,
                yaw: f32::from(turn) * FRAC_PI_4,
                ..Intent::default()
            };
            let seconds = seconds_to_leave(&mut sim, &climb);
            assert!(
                seconds.is_some_and(|s| s < 2.0),
                "{name}, turned {turn} eighths: {seconds:?}, {}",
                sim.mole().position
            );
            hold(&mut sim, 1.0, Intent::default());
            let at = sim.mole().position;
            assert!(
                sim.mole().grounded && at.y > 0.2,
                "{name}, turned {turn} eighths: fell back to {at}"
            );
        }
    }
}

#[test]
fn digging_up_ends_on_the_lawn_and_digging_along_does_not() {
    let mut sim = in_a_hole();
    let mut intent = Intent {
        forward: 1.0,
        dig: true,
        yaw: FRAC_PI_2,
        ..Intent::default()
    };
    hold(&mut sim, 2.0, intent);
    assert!(sim.mole().position.y < -1.5, "{}", sim.mole().position);
    intent.pitch = 0.8;
    assert!(seconds_to_leave(&mut sim, &intent).is_some());
}

#[test]
fn better_claws_and_open_tunnels_are_faster() {
    let along = |claws: f32, dig: bool, run: bool| {
        let mut sim = in_a_hole();
        let mut intent = Intent {
            forward: 1.0,
            dig: true,
            yaw: FRAC_PI_2,
            ..Intent::default()
        };
        sim.set_claws(Claws {
            speed: claws,
            hardness: 1,
            radius: 1.0,
        });
        if !dig {
            // Open the tunnel first, then go back through it.
            hold(&mut sim, 3.0, intent);
            intent.yaw = -FRAC_PI_2;
            (intent.dig, intent.run) = (false, run);
        }
        hold(&mut sim, 0.3, intent);
        let from = sim.mole().position;
        hold(&mut sim, 0.5, intent);
        sim.mole().position.distance(from) / 0.5
    };
    let digging = [1.0, 1.35, 1.7, 2.2].map(|claws| along(claws, true, false));
    for (speed, promised) in digging.into_iter().zip([2.3, 2.7, 3.0, 3.4]) {
        assert!((speed - promised).abs() < 0.15, "{digging:?}");
    }
    let (crawling, running) = (along(1.0, false, false), along(1.0, false, true));
    assert!(crawling > 3.0 && running > 5.0, "{crawling} {running}");
}

#[test]
fn says_that_soil_is_too_hard_while_clay_beside_it_gives_way() {
    let campaign = mole_levels::campaign().expect("levels load");
    // The town house stands on gravel, which starts at 2.4 m.
    let mut sim = Sim::new(&campaign.houses[6], &campaign.rules);
    let down = Intent {
        forward: 1.0,
        dig: true,
        pitch: -1.5,
        ..Intent::default()
    };
    let above = hold(&mut sim, 0.5, down);
    let too_hard = |events: &[Event]| {
        events
            .iter()
            .filter(|e| matches!(e, Event::TooHard { .. }))
            .count()
    };
    assert_eq!(too_hard(&above), 0);
    hold(&mut sim, 1.5, down);
    assert!(too_hard(&hold(&mut sim, 1.0, down)) >= 4);
}
