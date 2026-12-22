//! Plays scripted moles against the guards and checks what the player would experience.

use mole_guards::{
    Action, Activity, GuardEvent, GuardKind, GuardPlan, GuardSpawn, Happening, Mole, Mood, Noise,
    NoiseKind, OpenGround, Squad, Vec3, World,
};

const FRAME: f32 = 1.0 / 60.0;

fn at(x: f32, y: f32, z: f32) -> Vec3 {
    Vec3::new(x, y, z)
}

fn hidden(x: f32, y: f32, z: f32) -> Mole {
    Mole {
        at: at(x, y, z),
        surfaced: false,
    }
}

fn surfaced(x: f32, z: f32) -> Mole {
    Mole {
        at: at(x, 0.0, z),
        surfaced: true,
    }
}

/// An empty 30 m garden with these guards.
fn garden(guards: Vec<GuardSpawn>) -> Squad {
    Squad::new(plan(guards))
}

fn plan(guards: Vec<GuardSpawn>) -> GuardPlan {
    GuardPlan {
        garden: (at(-15.0, 0.0, -15.0), at(15.0, 0.0, 15.0)),
        walls: Vec::new(),
        guards,
        hearing: 1.0,
        seed: 3,
    }
}

fn one(kind: GuardKind) -> Squad {
    garden(vec![GuardSpawn::new(kind, Vec3::ZERO)])
}

/// Runs for `seconds`, digging noisily if asked, and returns every event with its time.
fn play(
    squad: &mut Squad,
    world: &impl World,
    seconds: f32,
    noise: Option<NoiseKind>,
    mut mole: impl FnMut(f32) -> Mole,
) -> Vec<(f32, GuardEvent)> {
    let mut log = Vec::new();
    for frame in 0..(seconds / FRAME).round() as u32 {
        let time = frame as f32 * FRAME;
        let mole = mole(time);
        if let Some(kind) = noise {
            squad.report_noise(Noise::new(kind, mole.at));
        }
        log.extend(squad.update(FRAME, mole, world).iter().map(|e| (time, *e)));
    }
    log
}

fn hits(log: &[(f32, GuardEvent)]) -> usize {
    log.iter()
        .filter(|(_, e)| matches!(e.what, Happening::MoleHit { .. }))
        .count()
}

fn did(log: &[(f32, GuardEvent)], action: Action) -> bool {
    log.iter()
        .any(|(_, e)| matches!(e.what, Happening::Acted { action: a, .. } if a == action))
}

#[test]
fn a_silent_mole_is_never_noticed() {
    let mut squad = one(GuardKind::Homeowner);
    let log = play(&mut squad, &OpenGround, 60.0, None, |t| {
        hidden((t * 0.3).sin() * 5.0, -1.5, 3.0)
    });
    assert_eq!(squad.mood(), Mood::Calm);
    assert_eq!(hits(&log), 0);
}

#[test]
fn steady_digging_makes_guards_curious_then_alert_and_silence_calms_them() {
    let mut squad = one(GuardKind::Homeowner);
    let log = play(&mut squad, &OpenGround, 15.0, Some(NoiseKind::Dig), |_| {
        hidden(3.0, -2.0, 0.0)
    });
    let when = |mood| {
        log.iter()
            .find(|(_, e)| e.what == Happening::MoodChanged(mood))
            .map(|(t, _)| *t)
            .unwrap()
    };
    assert!(when(Mood::Curious) > 1.0, "the player gets time to react");
    assert!(when(Mood::Alert) > when(Mood::Curious) + 1.0);
    play(&mut squad, &OpenGround, 40.0, None, |_| {
        hidden(3.0, -2.0, 0.0)
    });
    assert_eq!(squad.mood(), Mood::Calm);
}

#[test]
fn quiet_paws_let_the_mole_work_closer() {
    let noticed_with = |radius: f32| {
        let mut squad = one(GuardKind::Homeowner);
        let mole = hidden(4.0, -1.5, 0.0);
        for _ in 0..600 {
            squad.report_noise(Noise::new(NoiseKind::Dig, mole.at).with_radius(radius));
            squad.update(FRAME, mole, &OpenGround);
        }
        squad.mood() > Mood::Calm
    };
    assert!(noticed_with(9.0));
    assert!(!noticed_with(4.5));
}

#[test]
fn guards_behave_the_same_at_any_frame_rate() {
    let run = |frames_per_second: u32| {
        let mut squad = one(GuardKind::Dog);
        for _ in 0..frames_per_second * 12 {
            squad.report_noise(Noise::new(NoiseKind::Dig, at(6.0, -1.0, 2.0)));
            squad.update(
                1.0 / frames_per_second as f32,
                hidden(6.0, -1.0, 2.0),
                &OpenGround,
            );
        }
        (
            squad.hits_left(),
            squad.alertness(),
            squad.guards().next().unwrap().at,
        )
    };
    let (hits, alertness, place) = run(30);
    for rate in [60, 144, 240] {
        let (h, a, p) = run(rate);
        assert_eq!(h, hits);
        assert!(
            (a - alertness).abs() < 0.05,
            "{rate} fps: {a} against {alertness}"
        );
        assert!(
            p.distance(place) < 1.0,
            "{rate} fps: {p:?} against {place:?}"
        );
    }
}

#[test]
fn the_same_seed_replays_exactly() {
    let run = || {
        let mut squad = garden(vec![
            GuardSpawn::new(GuardKind::Dog, at(-5.0, 0.0, 0.0)),
            GuardSpawn::new(GuardKind::Gardener, at(5.0, 0.0, 0.0)),
        ]);
        play(&mut squad, &OpenGround, 30.0, Some(NoiseKind::Dig), |t| {
            hidden(t.sin() * 4.0, -1.0, 2.0)
        })
    };
    assert_eq!(run(), run());
}

#[test]
fn the_homeowner_whacks_a_mole_that_stays_up_but_misses_one_that_leaves() {
    let mut squad = one(GuardKind::Homeowner);
    let log = play(&mut squad, &OpenGround, 4.5, None, |_| surfaced(0.0, 4.0));
    assert!(did(&log, Action::Whack));
    assert_eq!(hits(&log), 1);

    // Ducks a step to the side as soon as the broom goes up.
    let mut squad = one(GuardKind::Homeowner);
    let mut ducked = false;
    let mut swings = 0;
    for _ in 0..600 {
        let mole = if ducked {
            hidden(2.0, -1.5, 4.0)
        } else {
            surfaced(0.0, 4.0)
        };
        for event in squad.update(FRAME, mole, &OpenGround) {
            ducked |= matches!(event.what, Happening::WindingUp { .. });
            swings += u32::from(matches!(event.what, Happening::Acted { .. }));
        }
    }
    assert_eq!((swings, squad.hits_left()), (1, 3));
}

#[test]
fn a_fast_mole_is_hit_if_it_keeps_going_and_missed_if_it_turns() {
    let hit = |turns: bool| {
        let mut squad = one(GuardKind::Homeowner);
        let mut place = at(-3.0, 0.0, 1.0);
        let mut heading = at(2.3, 0.0, 0.0);
        for _ in 0..180 {
            place = place + heading * FRAME;
            let mole = Mole {
                at: place,
                surfaced: true,
            };
            for event in squad.update(FRAME, mole, &OpenGround) {
                if turns && matches!(event.what, Happening::WindingUp { .. }) {
                    heading = at(0.0, 0.0, 2.3);
                }
            }
        }
        squad.hits_left() < 3
    };
    assert!(hit(false));
    assert!(!hit(true));
}

#[test]
fn a_guard_cuts_off_a_fast_mole_instead_of_trailing_it() {
    // It tunnels flat out in a wide curve, always just ahead of whoever runs after it.
    let hits_on = |radius: f32| {
        let nearby = GuardSpawn::new(GuardKind::Homeowner, at(radius - 4.0, 0.0, 0.0));
        let mut squad = garden(vec![nearby]);
        let log = play(&mut squad, &OpenGround, 60.0, Some(NoiseKind::Dig), |t| {
            let angle = t * 2.3 / radius;
            hidden(angle.cos() * radius, -0.8, angle.sin() * radius)
        });
        hits(&log)
    };
    for radius in [6.0, 9.0, 12.0] {
        let hits = hits_on(radius);
        assert!(hits >= 2, "hit only {hits} times on a {radius} m curve");
    }
}

#[test]
fn nobody_loses_a_mole_in_plain_sight() {
    // It sits still on the lawn. Guards may take their time to find it, but not to finish.
    for kind in [GuardKind::Homeowner, GuardKind::Dog] {
        for seed in 0..40 {
            let patrol = [at(6.0, 0.0, 5.0), at(6.0, 0.0, -5.0), at(-6.0, 0.0, 0.0)];
            let mut squad = Squad::new(GuardPlan {
                seed,
                ..plan(vec![GuardSpawn::new(kind, Vec3::ZERO).patrolling(patrol)])
            });
            let log = play(&mut squad, &OpenGround, 120.0, None, |_| surfaced(3.0, 6.0));
            let times: Vec<f32> = log
                .iter()
                .filter(|(_, e)| matches!(e.what, Happening::MoleHit { .. }))
                .map(|(t, _)| *t)
                .collect();
            assert_eq!(times.len(), 3, "{kind:?}, seed {seed}: {times:?}");
            let took = times[2] - times[0];
            assert!(took < 12.0, "{kind:?}, seed {seed} took {took} s");
        }
    }
}

#[test]
fn a_dog_follows_a_curve_but_not_a_sharp_turn() {
    // Circles 3 m wide on each side, at full speed. The careful mole turns back at each warning.
    let hits_on = |dodges: bool| {
        let mut squad = garden(vec![GuardSpawn::new(GuardKind::Dog, at(0.0, 0.0, 0.0))]);
        let (mut angle, mut way, mut react) = (0.0_f32, 1.0, None);
        let mut hits = 0;
        for _ in 0..60 * 60 {
            react = react.map(|left: f32| left - FRAME);
            if react.is_some_and(|left| left <= 0.0) {
                (way, react) = (-way, None);
            }
            angle += way * 2.3 / 3.0 * FRAME;
            let mole = hidden(angle.cos() * 3.0, -1.0, angle.sin() * 3.0);
            squad.report_noise(Noise::new(NoiseKind::Dig, mole.at));
            for event in squad.update(FRAME, mole, &OpenGround) {
                match event.what {
                    Happening::WindingUp { .. } if dodges => react = Some(0.35),
                    Happening::MoleHit { .. } => hits += 1,
                    _ => {}
                }
            }
        }
        hits
    };
    assert_eq!(hits_on(false), 3);
    assert_eq!(hits_on(true), 0);
}

#[test]
fn the_broom_reaches_the_foundations_but_not_far_below() {
    let hits_at = |depth: f32| {
        let mut squad = one(GuardKind::Homeowner);
        let log = play(&mut squad, &OpenGround, 30.0, Some(NoiseKind::Dig), |_| {
            hidden(3.0, -depth, 0.0)
        });
        hits(&log)
    };
    assert!(hits_at(1.3) > 0);
    assert_eq!(hits_at(1.8), 0);
}

#[test]
fn walls_hide_the_mole() {
    struct Wall;
    impl World for Wall {
        fn line_of_sight(&self, _: Vec3, _: Vec3) -> bool {
            false
        }
    }
    let mut squad = one(GuardKind::Homeowner);
    play(&mut squad, &Wall, 10.0, None, |_| surfaced(0.0, 5.0));
    assert_eq!(squad.mood(), Mood::Calm);
}

#[test]
fn the_dog_digs_out_a_shallow_mole_but_not_a_deep_one() {
    let mut squad = one(GuardKind::Dog);
    let log = play(&mut squad, &OpenGround, 25.0, Some(NoiseKind::Dig), |_| {
        hidden(3.0, -1.0, 0.0)
    });
    assert!(did(&log, Action::DigDown));
    assert!(hits(&log) > 0);
    assert!(
        log.iter()
            .any(|(_, e)| matches!(e.what, Happening::Burrowed { .. }))
    );

    let mut squad = one(GuardKind::Dog);
    let log = play(&mut squad, &OpenGround, 25.0, Some(NoiseKind::Dig), |_| {
        hidden(3.0, -2.5, 0.0)
    });
    assert_eq!(hits(&log), 0);
}

#[test]
fn three_hits_catch_the_mole_with_a_breather_after_each() {
    let mut squad = one(GuardKind::Homeowner);
    let log = play(&mut squad, &OpenGround, 60.0, None, |_| surfaced(0.0, 2.0));
    let times: Vec<f32> = log
        .iter()
        .filter(|(_, e)| matches!(e.what, Happening::MoleHit { .. }))
        .map(|(t, _)| *t)
        .collect();
    assert_eq!(times.len(), 3);
    assert!(times.windows(2).all(|w| w[1] - w[0] >= 3.0));
    assert_eq!(log.last().unwrap().1.what, Happening::MoleCaught);

    squad.restart();
    assert_eq!((squad.hits_left(), squad.alarm()), (3, 0.0));
    assert!(squad.traps().is_empty());
}

/// Digs in one place until the gardener has buried a trap there, then goes far away and deep.
fn garden_with_a_trap() -> (Squad, mole_guards::Trap) {
    let mut squad = one(GuardKind::Gardener);
    for _ in 0..60 * 30 {
        let mole = hidden(4.0, -1.2, 0.0);
        squad.report_noise(Noise::new(NoiseKind::Dig, mole.at));
        squad.update(FRAME, mole, &OpenGround);
        if let Some(&trap) = squad.traps().first() {
            play(&mut squad, &OpenGround, 3.0, None, |_| {
                hidden(14.0, -4.5, 14.0)
            });
            return (squad, trap);
        }
    }
    panic!("the gardener never set a trap");
}

#[test]
fn the_gardener_traps_a_hunch_and_the_trap_waits_for_the_mole() {
    let (mut squad, trap) = garden_with_a_trap();
    assert_eq!(squad.hits_left(), 3);
    let log = play(&mut squad, &OpenGround, 0.5, None, |_| Mole {
        at: trap.at,
        surfaced: false,
    });
    assert!(
        log.iter()
            .any(|(_, e)| e.what == Happening::TrapSprung { trap: trap.id })
    );
    assert_eq!(hits(&log), 1);
}

#[test]
fn an_explosion_clears_traps_and_dazes_guards() {
    let (mut squad, trap) = garden_with_a_trap();
    squad.report_noise(Noise::new(NoiseKind::Explosion, trap.at));
    let log = play(&mut squad, &OpenGround, 0.1, None, |_| {
        hidden(14.0, -4.5, 14.0)
    });
    assert!(squad.traps().is_empty());
    assert!(
        log.iter()
            .any(|(_, e)| matches!(e.what, Happening::Dazed { .. }))
    );
    assert!(squad.guards().next().unwrap().dazed);
}

#[test]
fn a_blocked_tunnel_stops_the_water() {
    struct Blocked(bool);
    impl World for Blocked {
        fn line_of_sight(&self, _: Vec3, _: Vec3) -> bool {
            true
        }
        fn tunnels_connect(&self, _: Vec3, _: Vec3) -> bool {
            !self.0
        }
    }
    let soaked = |blocked: bool| {
        let mut squad = one(GuardKind::Gardener);
        let world = Blocked(blocked);
        // Pops up once so the gardener knows where to aim, then hides at the same spot.
        let log = play(&mut squad, &world, 14.0, None, |t| {
            if t < 2.0 {
                surfaced(0.0, 5.0)
            } else {
                hidden(0.0, -2.0, 5.0)
            }
        });
        assert!(did(&log, Action::Hose));
        hits(&log)
    };
    assert_eq!(soaked(false), 1);
    assert_eq!(soaked(true), 0);
}

#[test]
fn holding_still_fools_the_scanner() {
    let found = |speed: f32| {
        let mut squad = one(GuardKind::PestController);
        let log = play(&mut squad, &OpenGround, 20.0, None, |t| {
            hidden((t * speed).sin() * 2.0, -2.0, 2.0)
        });
        assert!(did(&log, Action::Scan));
        log.iter()
            .any(|(_, e)| e.what == Happening::ScanFinished { found: true })
    };
    assert!(found(1.0));
    assert!(!found(0.0));
}

#[test]
fn guards_join_when_the_house_is_alarmed_enough() {
    let mut squad = garden(vec![
        GuardSpawn::new(GuardKind::Dog, Vec3::ZERO).joining_at(0.2),
    ]);
    squad.update(FRAME, hidden(9.0, -3.0, 9.0), &OpenGround);
    assert_eq!(squad.guards().count(), 0);
    squad.set_house_damage(0.5);
    let log = play(&mut squad, &OpenGround, 0.2, None, |_| {
        hidden(9.0, -3.0, 9.0)
    });
    assert!(log.iter().any(|(_, e)| e.what == Happening::Joined));
    assert_eq!(squad.guards().count(), 1);
}

#[test]
fn a_burst_pipe_draws_the_gardener_away() {
    let mut squad = one(GuardKind::Gardener);
    squad.send_away(GuardKind::Gardener, at(-10.0, 0.0, 0.0), 20.0);
    let log = play(&mut squad, &OpenGround, 15.0, Some(NoiseKind::Dig), |_| {
        hidden(4.0, -1.2, 0.0)
    });
    assert!(
        squad
            .guards()
            .next()
            .unwrap()
            .at
            .distance(at(-10.0, 0.0, 0.0))
            < 1.0
    );
    assert!(!did(&log, Action::SetTrap));
}

#[test]
fn a_power_cut_stops_the_scanner() {
    let mut squad = one(GuardKind::PestController);
    squad.set_scanner_works(false);
    let log = play(&mut squad, &OpenGround, 30.0, None, |t| {
        hidden(t.sin(), -2.0, 2.0)
    });
    assert!(!did(&log, Action::Scan));
}

#[test]
fn looping_sounds_always_stop_before_the_next_one_starts() {
    let mut squad = everyone();
    let log = play(
        &mut squad,
        &OpenGround,
        120.0,
        Some(NoiseKind::Dig),
        wandering,
    );
    let mut playing: [Option<Activity>; 4] = [None; 4];
    for (_, event) in log {
        match event.what {
            Happening::ActivityStarted(a) => {
                assert_eq!(playing[event.guard].replace(a), None);
            }
            Happening::ActivityStopped(a) => {
                assert_eq!(playing[event.guard].take(), Some(a));
            }
            _ => {}
        }
    }
}

#[test]
fn guards_walk_around_rubble_and_never_through_it() {
    let mut squad = everyone();
    let mut landed = false;
    for frame in 0..60 * 120 {
        let time = frame as f32 * FRAME;
        if time > 20.0 && !landed {
            landed = true;
            for (x, z) in [(-6.0, -2.0), (2.0, 1.0), (5.0, -7.0), (-3.0, 5.0)] {
                squad
                    .nav_mut()
                    .set_blocked(at(x, 0.0, z), at(x + 3.0, 0.0, z + 2.0), true);
            }
        }
        let mole = wandering(time);
        squad.report_noise(Noise::new(NoiseKind::Dig, mole.at));
        squad.update(FRAME, mole, &OpenGround);
        // Whoever stood where rubble fell gets a few seconds to climb out.
        if time > 25.0 {
            let places: Vec<Vec3> = squad.guards().map(|g| g.at).collect();
            for place in places {
                assert!(
                    squad.nav_mut().is_open(place),
                    "inside rubble at {place:?}, {time} s"
                );
            }
        }
    }
}

#[test]
fn a_dark_garden_hides_the_mole() {
    let mut squad = one(GuardKind::Homeowner);
    squad.set_visibility(0.3);
    play(&mut squad, &OpenGround, 5.0, None, |_| surfaced(0.0, 8.0));
    assert_eq!(squad.mood(), Mood::Calm);
    squad.set_visibility(1.0);
    play(&mut squad, &OpenGround, 5.0, None, |_| surfaced(0.0, 8.0));
    assert!(squad.mood() > Mood::Calm);
}

#[test]
fn blasts_cannot_stun_a_guard_all_the_time() {
    let mut squad = one(GuardKind::Homeowner);
    for second in 0..60 {
        squad.report_noise(Noise::new(NoiseKind::Explosion, Vec3::ZERO));
        play(&mut squad, &OpenGround, 1.0, None, |_| surfaced(0.0, 2.0));
        if squad.hits_left() < 3 {
            return;
        }
        assert!(second < 59, "never got to act");
    }
}

#[test]
fn sounds_stop_when_the_mole_is_caught_or_the_house_restarts() {
    let balance = |log: &[(f32, GuardEvent)]| {
        log.iter().fold(0, |on, (_, e)| match e.what {
            Happening::ActivityStarted(_) => on + 1,
            Happening::ActivityStopped(_) => on - 1,
            _ => on,
        })
    };
    let mut squad = everyone();
    let caught = play(&mut squad, &OpenGround, 120.0, None, |_| surfaced(0.0, 0.0));
    assert_eq!((squad.hits_left(), balance(&caught)), (0, 0));

    let mut squad = one(GuardKind::Dog);
    let dig = Some(NoiseKind::Dig);
    let mut time = 0.0;
    let mut log = Vec::new();
    while balance(&log) == 0 {
        log.extend(play(&mut squad, &OpenGround, 0.1, dig, |_| {
            hidden(5.0, -2.5, 0.0)
        }));
        time += 0.1;
        assert!(time < 30.0, "the dog never sniffed");
    }
    squad.restart();
    log.extend(play(&mut squad, &OpenGround, FRAME, None, |_| {
        hidden(9.0, -3.0, 9.0)
    }));
    assert_eq!(balance(&log), 0);
}

#[test]
fn odd_frames_do_no_lasting_harm() {
    let mut squad = one(GuardKind::Homeowner);
    squad.update(f32::NAN, hidden(5.0, -1.0, 0.0), &OpenGround);
    squad.update(FRAME, hidden(f32::NAN, -1.0, 0.0), &OpenGround);
    squad.report_noise(Noise::new(NoiseKind::Explosion, Vec3::ZERO));
    squad.update(0.0, hidden(5.0, -1.0, 0.0), &OpenGround);
    play(&mut squad, &OpenGround, 0.1, None, |_| {
        hidden(5.0, -1.0, 0.0)
    });
    assert!(
        squad.guards().next().unwrap().dazed,
        "the blast during an empty frame was lost"
    );
}

#[test]
fn two_guards_on_the_same_line_get_past_each_other() {
    let (a, b) = (at(-8.0, 0.0, 0.0), at(8.0, 0.0, 0.0));
    let mut squad = garden(vec![
        GuardSpawn::new(GuardKind::Homeowner, a).patrolling([b, a]),
        GuardSpawn::new(GuardKind::Homeowner, b).patrolling([a, b]),
    ]);
    let mut touching = 0;
    for _ in 0..60 * 120 {
        squad.update(FRAME, hidden(14.0, -4.0, 14.0), &OpenGround);
        let places: Vec<Vec3> = squad.guards().map(|g| g.at).collect();
        touching += u32::from(places[0].distance(places[1]) < 0.8);
    }
    assert!(touching < 60 * 12, "stuck together for {touching} frames");
}

#[test]
fn guards_do_not_run_laps_while_the_mole_digs_under_the_middle() {
    let mut plan = plan(vec![GuardSpawn::new(
        GuardKind::Homeowner,
        at(6.0, 0.0, 0.0),
    )]);
    plan.walls = vec![(at(-4.0, 0.0, -4.0), at(4.0, 0.0, 4.0))];
    let mut squad = Squad::new(plan);
    let mut sides = Vec::new();
    for _ in 0..60 * 100 {
        let mole = hidden(0.0, -1.5, 0.0);
        squad.report_noise(Noise::new(NoiseKind::Dig, mole.at));
        squad.update(FRAME, mole, &OpenGround);
        let place = squad.guards().next().unwrap().at;
        let side = (place.x.abs() > place.z.abs(), place.x + place.z > 0.0);
        if sides.last() != Some(&side) {
            sides.push(side);
        }
    }
    assert!(squad.mood() >= Mood::Alert);
    assert!(sides.len() <= 6, "changed sides {} times", sides.len());
}

#[test]
fn the_broom_does_not_go_through_walls() {
    struct Indoors;
    impl World for Indoors {
        fn line_of_sight(&self, _: Vec3, _: Vec3) -> bool {
            false
        }
    }
    let mut squad = one(GuardKind::Homeowner);
    let log = play(&mut squad, &Indoors, 20.0, Some(NoiseKind::Dig), |_| {
        hidden(1.0, -0.8, 0.0)
    });
    assert_eq!(squad.mood(), Mood::Alert);
    assert!(!did(&log, Action::Whack));
}

#[test]
fn the_gardener_moves_old_traps_when_all_are_used() {
    let mut squad = one(GuardKind::Gardener);
    // A new place to dig every half minute.
    let log = play(&mut squad, &OpenGround, 240.0, Some(NoiseKind::Dig), |t| {
        let angle = (t / 30.0).floor() * 0.8;
        hidden(angle.cos() * 8.0, -1.2, angle.sin() * 8.0)
    });
    let placed = log
        .iter()
        .filter(|(_, e)| matches!(e.what, Happening::TrapPlaced { .. }))
        .count();
    assert!(placed > 0);
    assert!(squad.traps().len() <= 4);
}

#[test]
fn a_guard_who_is_not_there_yet_gets_no_chores() {
    let mut squad = garden(vec![
        GuardSpawn::new(GuardKind::Gardener, Vec3::ZERO).joining_at(0.2),
    ]);
    squad.send_away(GuardKind::Gardener, at(-10.0, 0.0, 0.0), 20.0);
    squad.set_house_damage(1.0);
    play(&mut squad, &OpenGround, 10.0, None, |_| {
        hidden(14.0, -4.0, 14.0)
    });
    assert!(squad.guards().next().unwrap().at.distance(Vec3::ZERO) < 1.0);
}

#[test]
fn moods_do_not_flicker() {
    let mut squad = everyone();
    let log = play(
        &mut squad,
        &OpenGround,
        120.0,
        Some(NoiseKind::Dig),
        wandering,
    );
    for guard in 0..4 {
        let times: Vec<f32> = log
            .iter()
            .filter(|(_, e)| e.guard == guard && matches!(e.what, Happening::MoodChanged(_)))
            .map(|(t, _)| *t)
            .collect();
        for window in times.windows(4) {
            assert!(
                window[3] - window[0] > 1.0,
                "guard {guard} flickers at {} s",
                window[0]
            );
        }
    }
}

fn everyone() -> Squad {
    garden(vec![
        GuardSpawn::new(GuardKind::Homeowner, at(-8.0, 0.0, -8.0)),
        GuardSpawn::new(GuardKind::Dog, at(8.0, 0.0, -8.0)),
        GuardSpawn::new(GuardKind::Gardener, at(8.0, 0.0, 8.0)),
        GuardSpawn::new(GuardKind::PestController, at(-8.0, 0.0, 8.0)),
    ])
}

/// Digs slow loops at different depths and pops up now and then.
fn wandering(t: f32) -> Mole {
    let place = at(
        (t * 0.13).sin() * 7.0,
        -1.5 + (t * 0.31).sin(),
        (t * 0.17).cos() * 7.0,
    );
    Mole {
        at: place,
        surfaced: place.y > -0.55,
    }
}
