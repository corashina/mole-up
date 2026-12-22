//! Every house must stand by itself, survive one tunnel and fall when it is undermined.

use mole_sim::{Claws, Event, Intent, STEP, Sim, Vector};

const HOUSES: usize = 10;
const CLAWS: Claws = Claws {
    speed: 60.0,
    hardness: 9,
    radius: 1.0,
};

fn level(house: usize) -> Sim {
    let campaign = mole_levels::campaign().expect("levels load");
    Sim::new(&campaign.houses[house], &campaign.rules)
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
    let mut feet: Vec<Vector> = sim.footings().filter(|f| chosen(*f)).collect();
    feet.sort_by(|a, b| a.x.total_cmp(&b.x));
    for foot in feet {
        let at = foot - Vector::Y * 0.7;
        if sim.soil().sample(at) > 0.0 {
            (0..3).for_each(|_| sim.dig_at(at, &CLAWS));
            sim.step(&Intent::default());
        }
    }
}

/// West end and width of the house.
fn extent(sim: &Sim) -> (f32, f32) {
    let ends = sim
        .footings()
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
fn one_tunnel_through_the_middle_does_not_win() {
    for_each_house(|sim| {
        let (west, width) = extent(sim);
        undermine(sim, |f| (f.x - west - width / 2.0).abs() < 0.5);
        wait(sim, 8.0);
        let down = sim.damage_share();
        if down < 0.7 {
            Ok(())
        } else {
            Err(format!("{:.0}% came down", down * 100.0))
        }
    });
}

#[test]
fn undermining_most_of_a_house_wins() {
    for_each_house(|sim| {
        let (west, width) = extent(sim);
        undermine(sim, |f| f.x < west + width * 0.8);
        wait(sim, 14.0);
        let down = sim.damage_share();
        if down >= 0.7 {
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
            .any(|e| matches!(e, Event::Fell { share, .. } if *share > 0.2))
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
