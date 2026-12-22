//! The run to an open hole, in the real simulation.

use mole_feel::Escape;
use mole_sim::{Intent, STEP, Sim, Vector};

const SHED: [f32; 2] = [2.6, 2.1];

fn level(house: usize) -> Sim {
    let campaign = mole_levels::campaign().expect("levels load");
    Sim::new(&campaign.houses[house], &campaign.rules)
}

/// Heads for a point like a player would: look at it and dig.
fn dig_towards(sim: &mut Sim, target: Vector) {
    for _ in 0..480 {
        let way = target - sim.mole().eye();
        if way.length() < 0.5 {
            return;
        }
        sim.step(&Intent {
            forward: 1.0,
            dig: true,
            yaw: way.x.atan2(-way.z),
            pitch: way.y.atan2(way.x.hypot(way.z)),
            ..Intent::default()
        });
    }
    panic!("the mole did not reach {target}");
}

/// Runs until it is over. Returns the seconds and the last look.
fn escape(sim: &mut Sim, view: [f32; 2]) -> (f32, Intent) {
    let mut player = Intent {
        yaw: view[0],
        pitch: view[1],
        ..Intent::default()
    };
    let mut escape = Escape::new(sim, &player, SHED).expect("the mole is below");
    for step in 0..900_u16 {
        let Some(lead) = escape.step(sim, &player, false) else {
            return (f32::from(step) * STEP, player);
        };
        player.yaw += lead.turn[0];
        player.pitch += lead.turn[1];
        sim.step(&lead.intent);
    }
    panic!("still at {} after 15 seconds", sim.mole().position);
}

fn assert_out(sim: &Sim, look: &Intent) {
    let at = sim.mole().position;
    assert!(at.y > 0.2 && sim.mole().grounded, "{at}");
    let to_house = Vector::new(-at.x, 0.0, -at.z).normalize();
    assert!(look.look().dot(to_house) > 0.9, "looks at the house");
}

#[test]
fn runs_back_through_a_winding_tunnel_and_looks_at_the_house() {
    let mut sim = level(0);
    let points = [
        [-3.5, -1.5, 5.0],
        [-2.4, -2.5, 1.0],
        [2.4, -2.0, 1.0],
        [2.4, -1.5, -3.5],
    ];
    for p in points {
        dig_towards(&mut sim, Vector::from_array(p));
    }
    let dug = sim.mole().position;
    let (seconds, look) = escape(&mut sim, [0.0, 0.0]);
    assert_out(&sim, &look);
    // 17 m of tunnel, and 0.9 s to look round.
    assert!(seconds < 6.0, "{seconds} s from {dug}");
    assert_eq!(sim.damage_share(), 0.0);
}

#[test]
fn takes_the_nearest_of_two_holes() {
    let mut sim = level(0);
    dig_towards(&mut sim, Vector::new(-5.0, -1.8, 6.0));
    dig_towards(&mut sim, Vector::new(6.0, -1.8, 6.0));
    dig_towards(&mut sim, Vector::new(7.5, 0.3, 6.0));
    dig_towards(&mut sim, Vector::new(5.0, -1.8, 6.5));
    let (seconds, look) = escape(&mut sim, [1.0, 0.0]);
    assert_out(&sim, &look);
    assert!(sim.mole().position.x > 2.0, "{}", sim.mole().position);
    assert!(seconds < 3.0, "{seconds}");
}

#[test]
fn any_new_key_gives_the_controls_back() {
    let mut sim = level(0);
    dig_towards(&mut sim, Vector::new(-5.0, -2.0, 5.0));
    let digging = Intent {
        dig: true,
        forward: 1.0,
        ..Intent::default()
    };
    let mut run = Escape::new(&sim, &digging, SHED).expect("the mole is below");
    let released = Intent::default();
    assert!(
        run.step(&sim, &digging, false).is_some(),
        "still held from before"
    );
    assert!(run.step(&sim, &released, false).is_some());
    assert!(run.step(&sim, &digging, false).is_none(), "pressed again");
}

#[test]
fn the_player_can_look_round_during_the_run() {
    let mut sim = level(0);
    dig_towards(&mut sim, Vector::new(-5.0, -2.0, 5.0));
    let player = Intent::default();
    let mut run = Escape::new(&sim, &player, SHED).expect("the mole is below");
    let turned = run.step(&sim, &player, true).expect("goes on");
    assert_eq!(turned.turn, [0.0; 2]);
}

#[test]
fn on_the_lawn_there_is_nothing_to_escape_from() {
    assert!(Escape::new(&level(0), &Intent::default(), SHED).is_none());
}

/// The usual moment to press the key: the posts have lost their soil and the shed comes down.
#[test]
fn gets_out_from_under_a_falling_house() {
    let feet = [
        [-3.5, -1.2, 5.0],
        [-2.4, -1.0, 1.9],
        [0.0, -1.0, 1.9],
        [2.4, -1.0, 1.9],
        [2.4, -1.0, -1.9],
        [0.0, -1.0, -1.9],
        [-2.4, -1.0, -1.9],
    ];
    for reached in 2..=feet.len() {
        let mut sim = level(0);
        for foot in &feet[..reached] {
            dig_towards(&mut sim, Vector::from_array(*foot));
        }
        let from = sim.mole().position;
        let (seconds, look) = escape(&mut sim, [0.0, 0.0]);
        println!(
            "{reached}: {seconds:.1} s from {from:.1} to {:.1}",
            sim.mole().position
        );
        assert_out(&sim, &look);
        assert!(seconds < 7.0, "{seconds} s from {from}");
    }
}
