//! Every house must stand by itself, survive one hole and fall when it is undermined.

use mole_sim::{Event, Intent, Owner, STEP, Sim, Vector};

const HOUSES: usize = 10;

fn level(house: usize) -> Sim {
    let campaign = mole_levels::campaign().expect("levels load");
    Sim::new([&campaign.houses[house]; 2], &campaign.rules)
}

/// Runs a check on each house at the same time, and names the houses that fail.
fn for_each_house(check: impl Fn(&mut Sim) -> Result<(), String> + Sync) {
    let failures: Vec<String> = std::thread::scope(|scope| {
        let check = &check;
        let run = |h: usize| check(&mut level(h)).map_err(|e| format!("house {}: {e}", h + 1));
        let runs: Vec<_> = (0..HOUSES).map(|h| scope.spawn(move || run(h))).collect();
        runs.into_iter()
            .filter_map(|r| r.join().expect("no panic").err())
            .collect()
    });
    assert!(failures.is_empty(), "{failures:#?}");
}

fn wait(sim: &mut Sim, seconds: f32) -> Vec<Event> {
    let mut events = Vec::new();
    for _ in 0..(seconds / STEP) as usize {
        sim.step(&Intent::default());
        events.extend_from_slice(sim.events());
    }
    events
}

/// Digs away the soil below the footings that `chosen` accepts, from west to east.
fn undermine(sim: &mut Sim, chosen: impl Fn(Vector) -> bool) {
    undermine_shifted(sim, chosen, Vector::ZERO);
}

/// The same, with each bite moved by `shift`. A few millimetres give a different collapse.
fn undermine_shifted(sim: &mut Sim, chosen: impl Fn(Vector) -> bool, shift: Vector) {
    let mut feet: Vec<Vector> = sim
        .footings(Owner::Neighbour)
        .filter(|f| chosen(*f))
        .collect();
    feet.sort_by(|a, b| a.x.total_cmp(&b.x));
    for foot in feet {
        let at = foot - Vector::Y * 0.7 + shift;
        if sim.soil().sample(at) > 0.0 {
            sim.dig_at(at, 1.0);
            sim.step(&Intent::default());
        }
    }
}

/// West end and width of the house.
fn extent(sim: &Sim) -> (f32, f32) {
    let ends = sim
        .footings(Owner::Neighbour)
        .fold((f32::INFINITY, f32::NEG_INFINITY), |e, f| {
            (e.0.min(f.x), e.1.max(f.x))
        });
    (ends.0, ends.1 - ends.0)
}

#[test]
fn houses_stand_by_themselves() {
    for_each_house(|sim| {
        let events = wait(sim, 3.0);
        if events.is_empty() && sim.strain().worst < 0.2 {
            return Ok(());
        }
        Err(format!(
            "{:?} with strain {}",
            events.first(),
            sim.strain().worst
        ))
    });
}

#[test]
fn one_ditch_through_the_middle_does_not_win() {
    for_each_house(|sim| {
        let (west, width) = extent(sim);
        undermine(sim, |f| (f.x - west - width / 2.0).abs() < 0.5);
        wait(sim, 8.0);
        let down = sim.damage_share(Owner::Neighbour);
        if down < 0.7 {
            Ok(())
        } else {
            Err(format!("{:.0}% came down", down * 100.0))
        }
    });
}

/// Fallen pieces whose middle is more than a soil cell inside solid ground.
fn buried(sim: &Sim) -> usize {
    let places = (0..sim.pieces().len()).map(|i| sim.piece_pose(i).translation);
    places.filter(|p| sim.soil().sample(*p) >= 1.0).count()
}

fn highest(sim: &Sim) -> f32 {
    (0..sim.pieces().len())
        .map(|i| sim.piece_pose(i).translation.y)
        .fold(0.0, f32::max)
}

/// Lets the house fall for ten seconds, and checks that its pieces stay on the ground.
fn falls_well(sim: &mut Sim, shift: Vector) -> Result<(), String> {
    let top = highest(sim);
    undermine_shifted(sim, |_| true, shift);
    let mut peak = top;
    for _ in 0..60 * 10 {
        sim.step(&Intent::default());
        peak = peak.max(highest(sim));
    }
    let (down, buried) = (sim.damage_share(Owner::Neighbour) * 100.0, buried(sim));
    if down >= 70.0 && buried == 0 && peak < top + 2.0 {
        return Ok(());
    }
    Err(format!(
        "{down:.0}% came down, {buried} pieces are in the ground, one flew {peak} m high"
    ))
}

#[test]
fn a_house_without_any_foundation_falls_and_its_pieces_stay_on_the_ground() {
    for_each_house(|sim| falls_well(sim, Vector::ZERO));
}

#[test]
fn a_slightly_different_dig_keeps_the_shed_on_the_ground_too() {
    let failures: Vec<String> = (1..=8)
        .filter_map(|n| {
            let shift = Vector::new(0.003, 0.0, 0.002) * n as f32;
            let error = falls_well(&mut level(0), shift).err()?;
            Some(format!("dig {n}: {error}"))
        })
        .collect();
    assert!(failures.is_empty(), "{failures:#?}");
}

#[test]
fn a_flat_house_becomes_quiet() {
    for_each_house(|sim| {
        undermine(sim, |_| true);
        wait(sim, 25.0);
        // One last part may still fall in one of these seconds, but most must be quiet.
        let mut landings = [0; 5].map(|_: usize| {
            let events = wait(sim, 1.0);
            let lands = |e: &&Event| matches!(e, Event::Impact { .. });
            events.iter().filter(lands).count()
        });
        landings.sort_unstable();
        let moving = sim.moving_bodies();
        if landings[2] < 10 && moving < 40 {
            return Ok(());
        }
        Err(format!(
            "{landings:?} landings in five seconds and {moving} moving bodies"
        ))
    });
}

#[test]
fn drawing_between_steps_follows_falling_pieces() {
    let mut sim = level(0);
    undermine(&mut sim, |_| true);
    // First the rooms only creak.
    wait(&mut sim, 4.0);
    let mut checked = 0;
    for _ in 0..120 {
        let before: Vec<Vector> = (0..sim.pieces().len())
            .map(|i| sim.piece_pose(i).translation)
            .collect();
        sim.step(&Intent::default());
        for (i, before) in before.iter().enumerate() {
            let now = sim.piece_pose(i).translation;
            assert!(sim.piece_pose_between(i, 1.0).translation.distance(now) < 1e-4);
            if now.distance(*before) > 0.05 {
                let start = sim.piece_pose_between(i, 0.0).translation;
                // A piece also loses its sag after it lets go, a few millimetres a step.
                assert!(start.distance(*before) < 0.02, "{start} is not {before}");
                checked += 1;
            }
        }
    }
    assert!(checked > 100, "only {checked} fast pieces");
}

#[test]
fn undermining_most_of_a_house_brings_most_of_it_down() {
    for_each_house(|sim| {
        let (west, width) = extent(sim);
        undermine(sim, |f| f.x < west + width * 0.8);
        wait(sim, 14.0);
        let down = sim.damage_share(Owner::Neighbour);
        // The rooms on the last fifth can stay up.
        if down >= 0.55 {
            Ok(())
        } else {
            Err(format!("only {:.0}% came down", down * 100.0))
        }
    });
}

#[test]
fn the_house_warns_before_it_falls() {
    let mut sim = level(0);
    let (west, width) = extent(&sim);
    undermine(&mut sim, |f| f.x < west + width * 0.6);
    let (mut strained, mut fell) = (None, None);
    for step in 0..60 * 15 {
        sim.step(&Intent::default());
        if sim.strain().worst > 0.4 {
            strained.get_or_insert(step);
        }
        if sim
            .events()
            .iter()
            .any(|e| matches!(e, Event::Fell { share, .. } if *share > 0.05))
        {
            fell.get_or_insert(step);
        }
    }
    let (strained, fell) = (strained.expect("strain rises"), fell.expect("it falls"));
    assert!(
        fell > strained + 20,
        "strain at step {strained}, fall at step {fell}"
    );
}

#[test]
fn the_same_digging_gives_the_same_collapse() {
    let play = || {
        let mut sim = level(0);
        let (west, width) = extent(&sim);
        undermine(&mut sim, |f| f.x < west + width * 0.6);
        let events = wait(&mut sim, 6.0);
        let count = sim.pieces().len();
        (
            events,
            (0..count)
                .map(|i| sim.piece_pose(i).translation)
                .collect::<Vec<_>>(),
        )
    };
    assert!(play() == play());
}
