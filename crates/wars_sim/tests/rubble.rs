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
fn rubble_of_the_front_does_not_hide_the_back() {
    let mut sim = fight("brick_cottage");
    break_front(&mut sim);
    wait(&mut sim, 15.0);
    let eye = Vector::new(0.0, 1.6, 4.0);
    let (mut seen, mut hidden) = (0, 0);
    for i in theirs(&sim).into_iter().filter(|&i| sim.piece_stands(i)) {
        let way = (sim.pieces()[i].centre() - eye).normalize();
        let Some(aim) = sim.look_at(eye, way, 40.0) else {
            continue;
        };
        // A look that ends at something that has fallen is blocked.
        let on = |j: &usize| {
            let inside = sim.piece_pose(*j).inverse_transform_point(aim.at).abs();
            let half = sim.pieces()[*j].half * sim.piece_size(*j);
            (inside - half).max(Vector::ZERO).length() < 0.07
        };
        if theirs(&sim)
            .iter()
            .filter(|j| sim.piece_stands(**j))
            .any(on)
        {
            seen += 1;
        } else {
            hidden += 1;
        }
    }
    assert!(hidden * 5 < seen, "{hidden} hidden, {seen} seen");
}

#[test]
fn a_nailed_hole_closes_in_full_size() {
    let mut sim = fight("brick_cottage");
    let wall = theirs(&sim).into_iter().find(|&i| {
        let at = sim.pieces()[i].centre();
        at.y > 1.0 && at.y < 2.0
    });
    let at = sim.pieces()[wall.expect("a wall")].centre();
    sim.hit(at, -Vector::Z, 400.0);
    wait(&mut sim, 8.0);
    let hole = sim.holes().into_iter().next().expect("a hole");
    assert!(hole.pieces.iter().any(|&i| sim.piece_size(i) < 1.0));
    assert!(sim.patch(hole.id));
    assert!(hole.pieces.iter().all(|&i| sim.piece_size(i) == 1.0));
    // A stone meets the planks again, from the next step on.
    wait(&mut sim, 0.1);
    let from = hole.at + hole.out * 3.0;
    let aim = sim.look_at(from, -hole.out, 4.0).expect("planks");
    assert!(aim.at.distance(hole.at) < 0.4, "{} {}", aim.at, hole.at);
}

/// A picture on a wall, and the piece that holds it.
fn with_picture(sim: &mut Sim) -> usize {
    let wall = theirs(sim).into_iter().find(|&i| {
        let piece = &sim.pieces()[i];
        let across = piece.slab.pose.rotation * Vector::Z;
        across.z.abs() > 0.9 && (1.2..2.0).contains(&piece.centre().y)
    });
    let wall = wall.expect("a wall across the house");
    let hold = sim.pieces()[wall].centre();
    let depth = sim.pieces()[wall].half.z + 0.05;
    let picture = Furniture::new(
        (hold - Vector::Z * depth).to_array(),
        0.0,
        [0.3, 0.25, 0.03],
        4.0,
    );
    sim.furnish(&[Furniture {
        hangs: Some(hold),
        ..picture
    }]);
    wall
}

#[test]
fn a_picture_hangs_until_its_wall_goes() {
    let mut sim = fight("garden_shed");
    let wall = with_picture(&mut sim);
    let start = sim.furniture_pose(0).translation;
    wait(&mut sim, 2.0);
    assert_eq!(sim.furniture_pose(0).translation, start);
    assert_eq!(sim.furniture_near(start, 1.0), None, "nobody takes it down");
    let at = sim.pieces()[wall].centre();
    sim.hit(at, Vector::Z, 2000.0);
    assert!(!sim.piece_stands(wall));
    wait(&mut sim, 6.0);
    let end = sim.furniture_pose(0).translation;
    assert!(end.y < start.y - 0.5, "from {start} to {end}");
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
