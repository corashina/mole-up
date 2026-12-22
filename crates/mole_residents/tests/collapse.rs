//! The promise of the game: however the house comes down, nobody is ever below it.

mod common;

use common::{Report, play};

const HOUSES: usize = 10;
/// The furthest that anybody can go in one step: a run and a jump at the same time.
const MOST: f32 = 0.2;

/// Brings every house down at the same time, and names the houses with a problem.
fn in_every_house(from: [f32; 2], pace: f32, seed: u64, check: fn(&Report) -> bool) {
    let campaign = mole_levels::campaign().expect("the levels load");
    let problems: Vec<String> = std::thread::scope(|scope| {
        let campaign = &campaign;
        let runs: Vec<_> = (0..HOUSES)
            .map(|h| scope.spawn(move || play(campaign, h, from, pace, seed, true)))
            .collect();
        let reports = runs.into_iter().map(|r| r.join().expect("no panic"));
        let bad = reports.enumerate().filter(|(_, r)| !check(r));
        bad.map(|(h, r)| format!("house {}: {r:?}", h + 1))
            .collect()
    });
    assert!(problems.is_empty(), "{problems:#?}");
}

fn is_good(report: &Report) -> bool {
    report.hit.is_none() && report.all_out.is_some() && report.jump < MOST && report.damage > 0.7
}

#[test]
fn nobody_is_hit_when_the_mole_digs_from_the_door_side() {
    in_every_house([0.01, -1.0], 1.0, 1, is_good);
}

#[test]
fn nobody_is_hit_when_the_house_falls_faster_than_any_mole_can_dig() {
    in_every_house([1.0, 0.01], 0.3, 2, is_good);
}

/// Without this, the two tests above could pass because they look for the wrong thing.
#[test]
fn people_who_slept_on_would_be_hit() {
    let campaign = mole_levels::campaign().expect("the levels load");
    let report = play(&campaign, 2, [1.0, 0.01], 0.3, 1, false);
    assert!(report.hit.is_some() && report.woke.is_none(), "{report:?}");
}
