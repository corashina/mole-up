//! What the player feels while they fight and while a house falls.

use std::f32::consts::PI;

use feud_feel::{Feel, Sway};
use feud_sim::{Event, Intent, Missile, MissileKind, Owner, STEP, Sim, Vector};

fn fight() -> Sim {
    let campaign = feud_levels::campaign().expect("levels load");
    Sim::new([&campaign.houses[0]; 2], &campaign.rules)
}

/// The largest movement of the view in this many steps.
fn most(sim: &mut Sim, feel: &mut Feel, intent: Intent, steps: usize) -> f32 {
    let mut most = 0.0_f32;
    for _ in 0..steps {
        sim.step(&intent);
        feel.step(sim, &intent);
        feel.frame(STEP);
        let sway = feel.sway(false);
        most = most.max(sway.forward.abs().max(sway.up.abs()).max(sway.pitch.abs()));
    }
    most
}

#[test]
fn walking_bobs_a_little_and_standing_does_not() {
    let (mut sim, mut feel) = (fight(), Feel::default());
    assert_eq!(most(&mut sim, &mut feel, Intent::default(), 60), 0.0);
    let walk = Intent {
        right: 1.0,
        ..Intent::default()
    };
    let bob = most(&mut sim, &mut feel, walk, 60);
    assert!((0.005..0.03).contains(&bob), "{bob}");
    assert_eq!(feel.sway(true), Sway::default(), "calm is still");
}

#[test]
fn being_knocked_over_pushes_the_view() {
    let (mut sim, mut feel) = (fight(), Feel::default());
    let eye = sim.person().eye();
    sim.launch(Missile {
        kind: MissileKind::Rock,
        owner: Owner::Neighbour,
        at: eye - Vector::Z * 3.0,
        velocity: Vector::Z * 14.0,
    });
    let push = most(&mut sim, &mut feel, Intent::default(), 40);
    assert!(sim.down(Owner::You) > 0.0);
    assert!(push > 0.08, "{push}");
}

#[test]
fn a_large_fall_is_slow_only_for_a_player_who_watches() {
    for (watches, view) in [(true, 0.0), (false, PI)] {
        let (mut sim, mut feel) = (fight(), Feel::default());
        let feet: Vec<Vector> = sim.footings(Owner::Neighbour).collect();
        for foot in feet {
            sim.dig_at(foot - Vector::Y * 0.4, 1.2);
        }
        let look = Intent {
            yaw: view,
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
        assert!(largest > 0.09, "{largest}");
        assert_eq!(slowest < 0.5, watches, "{slowest}");
        assert_eq!(feel.pace(), 1.0, "normal again at the end");
        assert!(most > 0.0002, "the ground shakes: {most}");
    }
}
