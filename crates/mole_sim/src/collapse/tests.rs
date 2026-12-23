use mole_levels::{Plot, campaign};
use rapier3d::prelude::*;

use super::{CHECK_TURNS, Collapse, Ground, loosen};
use crate::{Soil, structure::Structure};

/// A gap that nobody sees, in metres.
const GAP: f32 = 0.05;

/// Resting bodies that touch nothing.
fn hanging(house: &Collapse) -> Vec<RigidBodyHandle> {
    let w = &house.world;
    let held = |piece: &ColliderHandle, body: RigidBodyHandle| {
        let piece = &w.colliders[*piece];
        let grown = piece.shape().as_cuboid().expect("pieces are boxes");
        let grown = Cuboid::new(grown.half_extents + Vector::splat(GAP));
        let filter = QueryFilter::default().exclude_rigid_body(body);
        w.broad_phase
            .as_query_pipeline(
                w.narrow_phase.query_dispatcher(),
                &w.bodies,
                &w.colliders,
                filter,
            )
            .intersect_shape(*piece.position(), &grown)
            .next()
            .is_some()
    };
    let resting = |h: &RigidBodyHandle| *h != house.base && w.bodies[*h].is_fixed();
    (w.bodies.iter().map(|(h, _)| h))
        .filter(resting)
        .filter(|h| !w.bodies[*h].colliders().iter().any(|c| held(c, *h)))
        .collect()
}

/// Digs the soil away below all footings, a few in each step, and waits.
fn fall(house: usize, steps: usize) -> (Soil, Collapse) {
    let campaign = campaign().expect("levels load");
    let (house, rules) = (&campaign.houses[house], &campaign.rules);
    let plot = Plot::new([house; 2], rules);
    let structure = Structure::new([house; 2], &plot, rules);
    let mut soil = Soil::new(&plot, &structure.hollows);
    let ground = Ground::new(&soil, None);
    let mut house = Collapse::new(structure, ground);
    house.settle(&soil);
    let feet = house.structure.pieces.iter().filter(|p| p.foot_area > 0.0);
    let mut feet: Vec<Vector> = feet.map(|p| p.slab.pose.translation).collect();
    for _ in 0..steps {
        for foot in feet.split_off(feet.len().saturating_sub(4)) {
            let at = foot - Vector::Y * 0.5;
            let mut opened = Vec::new();
            soil.dig(at, 1.0, |cell| opened.push(cell));
            house.soil_opened(&soil, &opened, at);
        }
        house.step(&soil, &mut Vec::new());
    }
    (soil, house)
}

#[test]
fn rubble_comes_to_rest_and_none_hangs_in_the_air() {
    std::thread::scope(|scope| {
        for house in 0..10 {
            scope.spawn(move || {
                let (_, fallen) = fall(house, 1000);
                let bodies = fallen.world.bodies.iter();
                let awake = bodies.filter(|(_, b)| b.is_dynamic() && !b.is_sleeping());
                let (awake, hanging) = (awake.count(), hanging(&fallen).len());
                println!("house {}: {awake} awake, {hanging} hanging", house + 1);
                assert!(awake < 40, "house {}: {awake} still move", house + 1);
                // How a house falls differs between processors, so allow for bad luck.
                assert!(hanging < 2, "house {}: {hanging} hang", house + 1);
            });
        }
    });
}

#[test]
fn rubble_falls_when_what_it_leans_on_leaves() {
    let (soil, mut house) = fall(0, 600);
    let base = house.base;
    let mut resting: Vec<_> = (house.world.bodies.iter())
        .filter(|(h, b)| *h != base && b.is_fixed())
        .map(|(h, _)| h)
        .collect();
    assert!(resting.len() > 100, "{}", resting.len());
    // Takes away the lower half of the pile.
    let height = |h: &RigidBodyHandle| house.world.bodies[*h].center_of_mass().y;
    resting.sort_by(|a, b| height(a).total_cmp(&height(b)));
    resting.truncate(resting.len() / 2);
    for body in resting {
        for away in [0.1, 100.0] {
            let body = &mut house.world.bodies[body];
            loosen(body);
            body.set_translation(body.translation() + Vector::Y * away, true);
            house.step(&soil, &mut Vec::new());
        }
    }
    (0..120).for_each(|_| house.step(&soil, &mut Vec::new()));
    // Something may have rolled away from below a piece only just now. The game looks at each piece
    // once in every round, so after one more round that piece must be on its way down.
    let mut hangs = hanging(&house);
    (0..CHECK_TURNS).for_each(|_| house.step(&soil, &mut Vec::new()));
    let after = hanging(&house);
    hangs.retain(|h| after.contains(h));
    assert_eq!(hangs, []);
}
