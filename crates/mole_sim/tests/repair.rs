//! Shoots holes in the wall of a house and nails planks over them.

use mole_levels::PartKind;
use mole_sim::{Hole, Intent, Owner, Sim, Vector};

fn cottage() -> Sim {
    let campaign = mole_levels::campaign().expect("levels load");
    Sim::new([&campaign.houses[2]; 2], &campaign.rules)
}

fn wait(sim: &mut Sim, seconds: f32) {
    for _ in 0..(seconds * 60.0) as u32 {
        sim.step(&Intent::default());
    }
}

/// A place on the outside of the west wall, at the height of a person.
fn wall(sim: &Sim) -> Vector {
    let west = sim.pieces().iter();
    let west = west
        .filter(|p| p.owner == Owner::Neighbour)
        .map(|p| p.centre());
    let west = west.filter(|c| (1.0..2.0).contains(&c.y));
    west.min_by(|a, b| a.x.total_cmp(&b.x)).expect("a wall")
}

fn shoot(sim: &mut Sim, at: Vector) {
    sim.explode(at - Vector::X * 0.2, 0.6, 1.0);
    wait(sim, 4.0);
}

fn near(sim: &Sim, at: Vector) -> Vec<Hole> {
    let mut holes = sim.holes();
    holes.retain(|h| h.at.distance(at) < 3.0);
    holes
}

#[test]
fn a_whole_house_has_no_holes() {
    assert_eq!(cottage().holes(), []);
}

#[test]
fn planks_close_a_hole_and_hold() {
    let mut sim = cottage();
    let at = wall(&sim);
    shoot(&mut sim, at);
    let holes = near(&sim, at);
    assert!(!holes.is_empty());
    let damage = sim.damage_share(Owner::Neighbour);
    assert!(damage > 0.0);
    for _ in 0..12 {
        let Some(hole) = near(&sim, at).first().cloned() else {
            break;
        };
        assert!(sim.patch(hole.id));
        for &piece in &hole.pieces {
            assert!(sim.piece_patched(piece));
            let gap = sim.piece_pose(piece).translation - sim.pieces()[piece].centre();
            assert!(gap.length() < 0.15, "{gap}");
        }
        wait(&mut sim, 1.0);
    }
    assert_eq!(near(&sim, at), []);
    let patched = |sim: &Sim| {
        (0..sim.pieces().len())
            .filter(|i| sim.piece_patched(*i))
            .count()
    };
    let before = patched(&sim);
    wait(&mut sim, 10.0);
    assert_eq!(patched(&sim), before, "planks hold");
    assert!(sim.damage_share(Owner::Neighbour) >= damage);
    assert!(sim.damage_share(Owner::Neighbour) < damage + 0.03);
    // They are weaker than the wall was, and what falls twice counts once.
    let planks: Vec<bool> = (0..sim.pieces().len())
        .map(|i| sim.piece_patched(i))
        .collect();
    shoot(&mut sim, at);
    assert!(patched(&sim) < before);
    let (mut lost, mut all) = (0.0, 0.0);
    for (i, piece) in sim.pieces().iter().enumerate() {
        if piece.owner == Owner::Neighbour && piece.kind != PartKind::Footing {
            all += piece.mass;
            if planks[i] || !sim.piece_stands(i) {
                lost += piece.mass;
            }
        }
    }
    let share = sim.damage_share(Owner::Neighbour);
    assert!(share <= lost / all + 1e-4, "{share} of {}", lost / all);
}

#[test]
fn a_hole_that_is_not_there_can_not_be_closed() {
    let mut sim = cottage();
    assert!(!sim.patch(5));
}
