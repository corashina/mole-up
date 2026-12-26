//! What goes off: gnomes in the air, a ball in the house, and blasts beside a wall.

use wars_sim::{Burst, BurstKind, Event, Intent, Missile, MissileKind, Owner, STEP, Sim, Vector};

fn fight() -> Sim {
    let campaign = wars_levels::campaign().expect("levels load");
    let house = campaign.houses.iter().find(|h| h.id == "brick_cottage");
    Sim::new([house.expect("there is a cottage"); 2], &campaign.rules)
}

/// What went off in so many seconds, and where.
fn bursts(sim: &mut Sim, seconds: f32) -> Vec<(BurstKind, Vector)> {
    let mut seen = Vec::new();
    for _ in 0..(seconds / STEP).round() as usize {
        sim.step(&Intent::default());
        seen.extend(sim.events().iter().filter_map(|event| match *event {
            Event::Burst { kind, at, .. } => Some((kind, at)),
            _ => None,
        }));
    }
    seen
}

fn throw(sim: &mut Sim, kind: MissileKind, velocity: Vector) {
    sim.launch(Missile {
        kind,
        owner: Owner::You,
        at: Vector::new(1.0, 1.6, 5.0),
        velocity,
    });
}

#[test]
fn a_gnome_bursts_in_the_air_and_each_little_one_goes_off() {
    let mut sim = fight();
    throw(&mut sim, MissileKind::Gnome, Vector::new(0.0, 8.0, -10.0));
    let seen = bursts(&mut sim, 5.0);
    let (first, at) = seen[0];
    assert_eq!(first, BurstKind::Pop);
    assert!(at.y > 1.5, "it burst at {at}");
    assert_eq!(seen.len(), 9, "{seen:?}");
    assert!(seen[1..].iter().all(|b| b.0 == BurstKind::LittleGnome));
    let sides = seen[1..].iter().map(|b| b.1.x);
    let wide = sides.clone().fold(f32::MIN, f32::max) - sides.fold(f32::MAX, f32::min);
    assert!(wide > 1.5, "they rain on {wide} m");
    assert!(sim.damage_share(Owner::Neighbour) > 0.01);
}

#[test]
fn a_bowling_ball_goes_off_once_where_it_has_rolled_to() {
    let mut sim = fight();
    throw(
        &mut sim,
        MissileKind::BowlingBall,
        Vector::new(0.0, 2.5, -9.0),
    );
    let seen = bursts(&mut sim, 8.0);
    assert_eq!(seen.len(), 1, "{seen:?}");
    assert_eq!(seen[0].0, BurstKind::Strike);
    assert!(seen[0].1.z < -4.0, "it only got to {}", seen[0].1);
}

/// The piece that something flew against is often loose when it goes off a moment later.
#[test]
fn every_blast_breaks_a_wall_that_was_hit_before() {
    for kind in BurstKind::ALL {
        let mut sim = fight();
        let from = Vector::new(3.0, 1.2, -3.0);
        let wall = sim.look_at(from, Vector::NEG_Z, 20.0).expect("a wall");
        sim.swing(wall.at, Vector::NEG_Z, 300.0);
        sim.step(&Intent::default());
        let before = sim.damage_share(Owner::Neighbour);
        sim.burst(Burst {
            kind,
            owner: Owner::You,
            at: wall.at,
        });
        assert_eq!(bursts(&mut sim, 0.1).len(), 1);
        let more = sim.damage_share(Owner::Neighbour) - before;
        let harmless = matches!(kind, BurstKind::Pop | BurstKind::Paint);
        assert_eq!(more > 0.0, !harmless, "{kind:?}: {more}");
    }
}
