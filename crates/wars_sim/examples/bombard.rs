//! Shows how much one hit of each thing destroys, and how long the steps take.
//! Usage: bombard [id of a house]

use std::time::Instant;

use wars_sim::{Intent, Missile, MissileKind, Owner, STEP, Sim, Vector};

/// Seconds between two throws.
const PAUSE: f32 = 1.2;

fn main() {
    let id = std::env::args().nth(1).unwrap_or("brick_cottage".into());
    let campaign = wars_levels::campaign().expect("levels load");
    let house = campaign.houses.iter().find(|h| h.id == id);
    let house = house.expect("a house with this id");
    // Speed over the fence, or 0 for something that a plane drops from 25 m.
    for (kind, speed, count) in [
        (MissileKind::Rock, 15.5, 60),
        (MissileKind::Stone, 17.0, 20),
        (MissileKind::Bathtub, 0.0, 6),
        (MissileKind::Piano, 0.0, 6),
    ] {
        let mut sim = Sim::new([house; 2], &campaign.rules);
        let (mut shares, mut times, mut most) = (Vec::new(), Vec::new(), 0);
        for n in 0..count {
            // Spreads them evenly over the front, or over the roof.
            let place = |golden: f32| (n as f32 * golden).fract();
            let across = (place(0.618) - 0.5) * 8.0;
            let (at, velocity) = if speed > 0.0 {
                let up = 1.5 + place(0.414) * 2.0;
                (Vector::new(across, 1.6, 5.0), Vector::new(0.0, up, -speed))
            } else {
                (
                    Vector::new(across, 25.0, -9.0 - place(0.414) * 5.0),
                    Vector::ZERO,
                )
            };
            let owner = Owner::You;
            sim.launch(Missile {
                kind,
                owner,
                at,
                velocity,
            });
            let pause = if speed > 0.0 { PAUSE } else { 6.0 };
            for _ in 0..(pause / STEP) as usize {
                let begin = Instant::now();
                sim.step(&Intent::default());
                times.push(begin.elapsed().as_secs_f32() * 1e3);
                most = most.max(sim.moving_bodies());
            }
            shares.push(sim.damage_share(Owner::Neighbour) * 100.0);
        }
        times.sort_by(f32::total_cmp);
        let at = |q: usize| times[(times.len() - 1) * q / 100];
        let shown: Vec<String> = shares.iter().map(|s| format!("{s:.1}")).collect();
        println!(
            "{kind:?}: {} pieces, at most {most} moving, step p50 {:.2} p95 {:.2} max {:.1} ms, destroyed: {}",
            sim.pieces().len(),
            at(50),
            at(95),
            at(100),
            shown.join(" "),
        );
    }
}
