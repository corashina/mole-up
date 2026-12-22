//! What the player feels while they dig and while the shed falls.

use mole_feel::{Cue, Feel};
use mole_sim::{Event, Intent, STEP, Sim, Vector};

fn shed() -> Sim {
    let campaign = mole_levels::campaign().expect("levels load");
    Sim::new(&campaign.houses[0], &campaign.rules)
}

const DOWN: Intent = Intent {
    forward: 1.0,
    right: 0.0,
    yaw: 0.0,
    pitch: -0.9,
    dig: true,
    up: false,
    through: None,
};

#[test]
fn digging_pushes_the_view_in_time_with_the_paws() {
    let (mut sim, mut feel) = (shed(), Feel::default());
    let mut furthest = 0.0_f32;
    for step in 0..60 {
        sim.step(&DOWN);
        feel.step(&sim, &DOWN);
        feel.frame(STEP);
        furthest = furthest.max(feel.sway(false).forward);
        if step == 5 {
            assert!(furthest > 0.015, "it answers within a tenth of a second");
        }
    }
    assert!(furthest < 0.06, "{furthest}");
    assert_eq!(feel.sway(true), mole_feel::Sway::default(), "calm is still");
}

#[test]
fn the_mole_bursts_out_of_the_ground_once() {
    let (mut sim, mut feel) = (shed(), Feel::default());
    let mut cues = Vec::new();
    let climb = Intent {
        up: true,
        ..Intent::default()
    };
    for step in 0..180 {
        let intent = if step < 80 { DOWN } else { climb };
        sim.step(&intent);
        cues.extend(feel.step(&sim, &intent));
    }
    assert_eq!(cues.len(), 1, "{cues:?}");
    assert!(matches!(cues[0], Cue::BurstOut(at) if at.y > 0.0));
}

/// Digs out under the shed from outside, so the mole can stay where the test wants it.
fn undermine(sim: &mut Sim) {
    let claws = mole_sim::Claws {
        speed: 4.0,
        hardness: 1,
        radius: 1.2,
    };
    let feet: Vec<Vector> = sim.footings().collect();
    for foot in feet {
        for _ in 0..30 {
            sim.dig_at(foot - Vector::Y * 0.4, &claws);
        }
    }
}

#[test]
fn a_large_fall_is_slow_only_for_a_mole_that_watches() {
    for (watches, view) in [(true, 0.0), (false, std::f32::consts::PI)] {
        let (mut sim, mut feel) = (shed(), Feel::default());
        undermine(&mut sim);
        let start = sim.mole().position;
        let look = Intent {
            yaw: (-start.x).atan2(start.z) + view,
            ..Intent::default()
        };
        let (mut largest, mut slowest, mut most) = (0.0_f32, 1.0_f32, 0.0_f32);
        for _ in 0..900 {
            sim.step(&look);
            feel.step(&sim, &look);
            feel.frame(STEP);
            for event in sim.events() {
                if let Event::Fell { share, .. } = event {
                    largest = largest.max(*share);
                }
            }
            slowest = slowest.min(feel.pace());
            most = most.max(feel.sway(false).yaw.abs());
        }
        assert!(largest > 0.2, "{largest}");
        assert_eq!(slowest < 0.5, watches, "{slowest}");
        assert_eq!(feel.pace(), 1.0, "normal again at the end");
        assert!(most > 0.0005, "the ground shakes: {most}");
    }
}
