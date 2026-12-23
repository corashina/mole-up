//! One habit of the neighbour at a time.

use mole_rival::{
    Character, Doing, Event, Foe, Intent, Job, JobKind, Rival, STEP, Scene, Threat, Tool, Vec3,
    Yard,
};

const HOUSE: (Vec3, Vec3) = (Vec3::new(-5.0, 0.0, -16.0), Vec3::new(5.0, 6.0, -8.0));
const CATAPULT: Vec3 = Vec3::new(3.0, 0.0, -5.0);

const TARGETS: [Vec3; 3] = [
    Vec3::new(-2.0, 1.5, 8.0),
    Vec3::new(2.0, 1.5, 8.0),
    Vec3::new(0.0, 6.0, 11.0),
];

fn free_view(_: Vec3, _: Vec3) -> bool {
    true
}

/// A quiet afternoon, with nothing to use but rocks.
fn quiet() -> Scene<'static> {
    Scene {
        foe: Foe {
            at: Vec3::new(0.0, 0.0, 6.0),
            safe: false,
        },
        damage: 0.0,
        foe_damage: 0.0,
        targets: &TARGETS,
        threats: &[],
        jobs: &[],
        catapult: None,
        catapult_ready: false,
        holds_catapult: false,
        can_call: false,
        plane_coming: false,
        planks: 3,
        plank_pile: Vec3::new(-8.0, 0.0, -6.0),
        line_of_sight: &free_view,
    }
}

fn pensioner(seed: u64) -> Rival {
    let yard = Yard {
        ground: (Vec3::new(-12.0, 0.0, -20.0), Vec3::new(12.0, 0.0, -0.5)),
        walls: vec![HOUSE],
        start: Vec3::new(0.0, 0.0, -4.0),
    };
    Rival::new(Character::pensioner(), yard, seed)
}

/// Runs for this many seconds, and returns every step in which `check` was true.
fn count(
    rival: &mut Rival,
    scene: &Scene,
    seconds: f32,
    mut check: impl FnMut(&Rival, Intent) -> bool,
) -> usize {
    (0..(seconds / STEP) as u32)
        .filter(|_| {
            let intent = rival.step(scene);
            check(rival, intent)
        })
        .count()
}

/// How many rocks go in the direction of the player.
fn throws_at_foe(rival: &mut Rival, scene: &Scene, seconds: f32) -> usize {
    let mut held = false;
    count(rival, scene, seconds, |rival, intent| {
        let threw = held && !intent.fire && intent.tool == Tool::Rocks;
        held = intent.fire;
        let eyes = rival.view().at;
        let to = scene.foe.at - eyes;
        let off = (intent.yaw - to.x.atan2(-to.z)).cos();
        threw && off > 0.98
    })
}

#[test]
fn nobody_attacks_in_the_first_ten_seconds() {
    for seed in 0..20 {
        let mut rival = pensioner(seed);
        let mut held = false;
        let mut first = None;
        for step in 0..(20.0 / STEP) as u32 {
            let scene = Scene {
                catapult: Some(CATAPULT),
                catapult_ready: true,
                holds_catapult: held,
                can_call: true,
                ..quiet()
            };
            let intent = rival.step(&scene);
            held ^= intent.act;
            if intent.fire && first.is_none() {
                first = Some(step as f32 * STEP);
            }
        }
        let first = first.expect("no attack within 20 seconds");
        assert!(first >= 9.9, "attacked after {first} s");
    }
}

#[test]
fn the_neighbour_only_aims_at_a_player_they_can_see() {
    // The player stands far to the side, away from every spot of the house.
    let foe = Foe {
        at: Vec3::new(11.0, 0.0, 2.0),
        safe: false,
    };
    let open = Scene { foe, ..quiet() };
    let hidden = Scene {
        // Blocks only the view of the player, who is the one point this far to the side.
        line_of_sight: &|_, to| to.x < 10.0,
        ..open
    };
    let safe = Scene {
        foe: Foe { safe: true, ..foe },
        ..open
    };
    assert!(throws_at_foe(&mut pensioner(1), &open, 60.0) > 2);
    assert_eq!(throws_at_foe(&mut pensioner(1), &hidden, 60.0), 0);
    assert_eq!(throws_at_foe(&mut pensioner(1), &safe, 60.0), 0);
}

#[test]
fn the_neighbour_runs_from_what_they_notice() {
    let mut escaped = 0;
    for seed in 0..100 {
        let mut rival = pensioner(seed);
        count(&mut rival, &quiet(), 3.0, |_, _| false);
        let at = rival.view().at;
        let threats = [Threat {
            id: 7,
            at,
            radius: 1.0,
        }];
        let scene = Scene {
            threats: &threats,
            ..quiet()
        };
        let startled = count(&mut rival, &scene, 2.2, |r, _| {
            r.events().contains(&Event::Startled)
        });
        assert!(startled <= 1, "startled {startled} times by one thing");
        escaped += usize::from(rival.view().at.ground_distance(at) > 1.0);
    }
    // They notice about six of ten, so the player can hit them, but not always.
    assert!((45..=75).contains(&escaped), "escaped {escaped} of 100");
}

#[test]
fn the_pensioner_never_leaves_the_catapult_while_using_it() {
    let mut watched = 0;
    for seed in 0..40 {
        let mut rival = pensioner(seed);
        let mut held = false;
        for _ in 0..(20.0 / STEP) as u32 {
            let threats = [Threat {
                id: 1,
                at: CATAPULT,
                radius: 2.0,
            }];
            let scene = Scene {
                catapult: Some(CATAPULT),
                catapult_ready: true,
                holds_catapult: held,
                threats: if held { &threats } else { &[] },
                ..quiet()
            };
            held ^= rival.step(&scene).act;
            if held {
                watched += 1;
                assert!(rival.view().at.ground_distance(CATAPULT) < 0.6);
            }
        }
    }
    assert!(watched > 1000);
}

#[test]
fn a_repair_goes_on_until_the_hole_is_closed() {
    let hole = Job {
        id: 4,
        kind: JobKind::Hole,
        at: Vec3::new(2.0, 1.0, -8.0),
        stand: Vec3::new(2.0, 0.0, -7.2),
    };
    let jobs = [hole];
    let mut rival = pensioner(2);
    let mut left = 2.0;
    let mut steps = 0;
    while left > 0.0 {
        let scene = Scene {
            jobs: &jobs,
            ..quiet()
        };
        if rival.step(&scene).act {
            assert!(rival.view().at.ground_distance(hole.stand) < 0.1);
            assert_eq!(rival.view().doing, Doing::Repairing);
            left -= STEP;
        }
        steps += 1;
        assert!(steps < 3600, "did not repair within a minute");
    }
    rival.step(&quiet());
    assert!(!rival.step(&quiet()).act, "goes on hammering");
}

#[test]
fn without_planks_the_neighbour_gets_new_ones_first() {
    let jobs = [Job {
        id: 4,
        kind: JobKind::Hole,
        at: Vec3::new(2.0, 1.0, -8.0),
        stand: Vec3::new(2.0, 0.0, -7.2),
    }];
    let scene = Scene {
        jobs: &jobs,
        planks: 0,
        ..quiet()
    };
    let mut rival = pensioner(5);
    let acts = count(&mut rival, &scene, 9.0, |rival, intent| {
        if intent.act {
            assert!(rival.view().at.ground_distance(scene.plank_pile) < 0.1);
        }
        intent.act
    });
    assert!(acts > 0);
}

#[test]
fn a_hit_knocks_over_once_and_two_hits_send_the_neighbour_into_hiding() {
    // The house blocks the view of the player from behind it.
    let behind = |from: Vec3, to: Vec3| from.z > -8.0 || to.z < -8.0;
    let scene = Scene {
        line_of_sight: &behind,
        ..quiet()
    };
    let mut hid = 0;
    for seed in 0..20 {
        let mut rival = pensioner(seed);
        rival.step(&scene);
        assert!(rival.knock_over());
        let at = rival.view().at;
        count(&mut rival, &scene, 2.9, |r, i| {
            assert_eq!(r.view().doing, Doing::Down);
            assert!(!i.fire && !i.act);
            false
        });
        assert_eq!(rival.view().at, at);
        assert!(!rival.knock_over(), "hit again on the ground");
        count(&mut rival, &scene, 3.3, |_, _| false);
        assert!(rival.knock_over(), "still safe after six seconds");
        hid += count(&mut rival, &scene, 12.0, |r, _| {
            r.view().doing == Doing::Hiding
        })
        .min(1);
    }
    assert!(hid >= 15, "hid only {hid} of 20 times");
}

#[test]
fn a_great_hit_makes_the_neighbour_dance() {
    let mut rival = pensioner(3);
    count(&mut rival, &quiet(), 5.0, |_, _| false);
    let scene = Scene {
        foe_damage: 0.12,
        ..quiet()
    };
    let dances = count(&mut rival, &scene, 12.0, |r, _| {
        r.events().contains(&Event::Gloats)
    });
    assert_eq!(dances, 1);
}

#[test]
fn the_neighbour_walks_around_rubble() {
    let mut rival = pensioner(9);
    let (min, max) = (Vec3::new(-6.0, 0.0, -7.5), Vec3::new(2.0, 0.0, -5.5));
    rival.nav_mut().set_blocked(min, max, true);
    count(&mut rival, &quiet(), 120.0, |r, _| {
        let at = r.view().at;
        let within = at.x > min.x && at.x < max.x && at.z > min.z && at.z < max.z;
        assert!(!within, "walked through rubble at {at:?}");
        false
    });
}
