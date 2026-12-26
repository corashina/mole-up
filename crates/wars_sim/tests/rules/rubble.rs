//! What has come down breaks up into low rubble, and does not shield the rest of the house.

use wars_sim::{Furniture, Intent, Missile, MissileKind, Owner, STEP, Sim, Vector};

const THEM: Owner = Owner::Neighbour;

fn fight(id: &str) -> Sim {
    let campaign = wars_levels::campaign().expect("levels load");
    let house = campaign.houses.iter().find(|h| h.id == id);
    Sim::new([house.expect("a house with this id"); 2], &campaign.rules)
}

fn wait(sim: &mut Sim, seconds: f32) {
    (0..(seconds / STEP) as usize).for_each(|_| sim.step(&Intent::default()));
}

/// Pieces of the neighbour's walls and roof, above the ground.
fn theirs(sim: &Sim) -> Vec<usize> {
    let pieces = sim.pieces().iter().enumerate();
    pieces
        .filter(|(_, p)| p.owner == THEM && p.centre().y > 0.3)
        .map(|(i, _)| i)
        .collect()
}

/// Breaks the wall that looks at your garden, from the middle outwards.
fn break_front(sim: &mut Sim) {
    let front = theirs(sim)
        .into_iter()
        .map(|i| sim.pieces()[i].centre().z)
        .fold(f32::MIN, f32::max);
    for i in theirs(sim) {
        let at = sim.pieces()[i].centre();
        if at.z > front - 1.0 && sim.piece_stands(i) {
            sim.hit(at, -Vector::Z, 3000.0);
        }
    }
}

#[test]
fn fallen_pieces_shrink_and_standing_ones_do_not() {
    let mut sim = fight("brick_cottage");
    break_front(&mut sim);
    wait(&mut sim, 15.0);
    let (up, down): (Vec<_>, Vec<_>) = theirs(&sim).into_iter().partition(|&i| sim.piece_stands(i));
    assert!(down.len() > 20, "only {} pieces fell", down.len());
    assert!(up.iter().all(|&i| sim.piece_size(i) == 1.0));
    let whole = down.iter().filter(|&&i| sim.piece_size(i) > 0.61).count();
    // One may have fallen only just now.
    assert!(
        whole * 20 < down.len(),
        "{whole} of {} are whole",
        down.len()
    );
}

#[test]
fn nothing_that_flies_breaks_a_fridge() {
    let mut sim = fight("garden_shed");
    let middle = theirs(&sim)
        .iter()
        .map(|&i| sim.pieces()[i].centre())
        .sum::<Vector>()
        / theirs(&sim).len() as f32;
    let fridge = Furniture::new([middle.x, 1.11, middle.z], 0.0, [0.35, 0.9, 0.35], 90.0);
    sim.furnish(&[fridge]);
    for n in 0..12 {
        sim.launch(Missile {
            kind: MissileKind::Piano,
            owner: Owner::You,
            at: middle.with_y(14.0) + Vector::X * (n % 3 - 1) as f32,
            velocity: Vector::ZERO,
        });
        wait(&mut sim, 3.0);
    }
    assert!(sim.damage_share(THEM) > 0.3);
    let at = sim.furniture_pose(0).translation;
    let (low, high) = (middle - Vector::splat(12.0), middle + Vector::splat(12.0));
    assert!(
        at.cmpge(low).all() && at.cmple(high).all(),
        "it lies at {at}"
    );
    assert!(at.y > -1.5 && at.y < 3.0, "it lies on the ground: {at}");
}
