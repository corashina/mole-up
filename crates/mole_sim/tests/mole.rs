//! The mole, played through the same controls as the player has.

use std::f32::consts::{FRAC_PI_2, PI};

use mole_sim::{Event, Intent, MOLE_RADIUS, STEP, Sim, Vector};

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
