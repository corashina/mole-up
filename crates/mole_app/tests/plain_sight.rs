//! A mole that sits still on the lawn must be caught soon after the homeowner has found it.

use mole_app::Guards;
use mole_guards::Happening;
use mole_sim::{Intent, STEP, Sim};

/// Seconds between the first and the last hit. Usually it takes about 10.
const SOON: f32 = 30.0;

/// Plays the holiday cabin without doing anything, and returns when the mole was hit.
fn hits(seed: u64) -> Vec<f32> {
    let campaign = mole_levels::campaign().expect("the levels load");
    let house = &campaign.houses[1];
    let mut sim = Sim::new(house, &campaign.rules);
    let mut guards = Guards::new(house, &sim, seed);
    let mut hits = Vec::new();
    let mut time = 0.0;
    while hits.len() < 3 && time < 200.0 {
        time += STEP;
        sim.step(&Intent::default());
        guards.step(&mut sim);
        let events = guards.events().iter();
        let new = events.filter(|event| matches!(event.what, Happening::MoleHit { .. }));
        hits.extend(new.map(|_| time));
    }
    hits
}

#[test]
fn the_homeowner_does_not_lose_a_mole_in_plain_sight() {
    let slow: Vec<(u64, Vec<f32>)> = (0..20)
        .map(|n| (n * 37, hits(n * 37)))
        .filter(|(_, hits)| hits.len() < 3 || hits[2] - hits[0] > SOON)
        .collect();
    assert!(slow.is_empty(), "the homeowner lost the mole: {slow:?}");
}
