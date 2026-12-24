//! The furniture of the real houses in the simulation.

use wars_levels::{Campaign, House, Plot};
use wars_sim::{Furniture, Intent, Owner, Sim, Vector};

/// The same house on both sides, with its furniture. The tests of falling use the first fight, whose
/// houses are finished.
fn furnished(campaign: &Campaign, house: &House) -> Sim {
    let houses = [house, house];
    let plot = Plot::new(houses, &campaign.rules);
    let home = wars_homes::home(house);
    let furniture: Vec<Furniture> = Owner::BOTH
        .into_iter()
        .flat_map(|owner| wars_homes::furniture(&home, &plot, owner))
        .map(|b| Furniture {
            hangs: b.hangs.map(|at| at.to_array().into()),
            ..Furniture::new(b.middle.to_array(), b.yaw, b.half.to_array(), b.mass)
        })
        .collect();
    let mut sim = Sim::new(houses, &campaign.rules);
    sim.furnish(&furniture);
    sim
}

/// How far each object of the neighbour's has moved.
fn moves(sim: &Sim) -> Vec<(Furniture, Vector)> {
    sim.furniture()
        .enumerate()
        .filter(|(_, object)| object.pose.translation.z < 0.0)
        .map(|(i, object)| {
            let now = sim.furniture_pose(i).translation;
            (object, now - object.pose.translation)
        })
        .collect()
}

fn wait(sim: &mut Sim, seconds: usize) {
    for _ in 0..60 * seconds {
        sim.step(&Intent::default());
    }
}

#[test]
fn furniture_stands_still_in_a_whole_house() {
    let campaign = wars_levels::campaign().expect("the levels load");
    for house in &campaign.houses {
        let mut sim = furnished(&campaign, house);
        wait(&mut sim, 2);
        for (object, moved) in moves(&sim) {
            assert!(moved.length() < 1e-4, "{}: {object:?}", house.id);
        }
    }
}

#[test]
fn furniture_falls_with_the_floor_below_it() {
    let campaign = wars_levels::campaign().expect("the levels load");
    for house in campaign.pair(0) {
        let mut sim = furnished(&campaign, house);
        let feet: Vec<Vector> = sim.footings(Owner::Neighbour).collect();
        for foot in feet {
            sim.dig_at(foot - Vector::Y * 0.4, 1.2);
        }
        wait(&mut sim, 20);
        let upstairs: Vec<_> = moves(&sim)
            .into_iter()
            .filter(|(object, _)| object.pose.translation.y > 2.5)
            .collect();
        assert!(!upstairs.is_empty(), "{} has two floors", house.id);
        for (object, moved) in upstairs {
            assert!(moved.y < -0.8, "{}: {object:?} moved {moved}", house.id);
        }
    }
}

#[test]
fn loose_furniture_does_not_burst_out_of_its_place() {
    let campaign = wars_levels::campaign().expect("the levels load");
    for house in campaign.pair(0) {
        let count = furnished(&campaign, house).furniture().len() / 2;
        assert!(count >= 5, "{} has {count} objects", house.id);
        let mut sim = furnished(&campaign, house);
        // Lamps and pictures fall to the floor.
        let stands = |object: &Furniture| object.hangs.is_none();
        let standing = sim.furniture().filter(stands);
        let middles: Vec<Vector> = standing.map(|o| o.pose.translation).collect();
        for at in middles {
            // Enough to set it free, but too little to throw it.
            sim.hit(at, Vector::NEG_Y, 1.0);
        }
        wait(&mut sim, 2);
        for (object, moved) in moves(&sim).into_iter().filter(|(o, _)| stands(o)) {
            assert!(
                moved.length() < 0.4,
                "{}: {object:?} moved {moved}",
                house.id
            );
        }
    }
}
