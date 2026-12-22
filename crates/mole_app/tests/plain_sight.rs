//! A mole that sits still on the lawn must be caught soon after the homeowner has found it.

use mole_app::{Intent, Level};
use mole_guards::Happening;
use mole_sim::STEP;

/// Seconds between the first and the last hit. Usually it takes about 10.
const SOON: f32 = 30.0;

/// Plays the holiday cabin without doing anything, and returns when the mole was hit.
fn hits(seed: u64) -> Vec<f32> {
    let campaign = mole_levels::campaign().expect("the levels load");
    let mut level = Level::new(&campaign.houses[1], &campaign.rules, seed);
    let mut hits = Vec::new();
    let mut time = 0.0;
    while hits.len() < 3 && time < 200.0 {
        time += STEP;
        level.step(&Intent::default());
        let events = level.guards().events().iter();
        let new = events.filter(|event| matches!(event.what, Happening::MoleHit { .. }));
        hits.extend(new.map(|_| time));
    }
    hits
}

#[test]
#[ignore = "open bug: after a hit the homeowner can calm down 3 m from the mole and walk away"]
fn the_homeowner_does_not_lose_a_mole_in_plain_sight() {
    let slow: Vec<(u64, Vec<f32>)> = (0..20)
        .map(|n| (n * 37, hits(n * 37)))
        .filter(|(_, hits)| hits.len() < 3 || hits[2] - hits[0] > SOON)
        .collect();
    assert!(slow.is_empty(), "the homeowner lost the mole: {slow:?}");
}
