//! Checks every look against the level it belongs to.

use std::collections::BTreeSet;

use glam::{Vec2, Vec3};
use mole_art::home::{Home, Room, Thing};
use mole_art::mesh::Mesh;
use mole_levels::{Guard, House};
use mole_residents::{Residents, Surroundings};

fn all() -> Vec<(House, Home)> {
    let campaign = mole_levels::campaign().expect("the levels load");
    let looks = campaign.houses.into_iter();
    looks.map(|h| (h.clone(), mole_homes::home(&h))).collect()
}

/// Finite, not empty, and every triangle faces the way its normals say.
fn sound(what: &str, m: &Mesh) {
    assert!(!m.indices.is_empty(), "{what} is empty");
    let finite = m.vertices.iter().all(|v| v.position().is_finite());
    assert!(finite, "{what} has a broken corner");
    for t in m.indices.chunks(3) {
        let v = [t[0], t[1], t[2]].map(|i| m.vertices[i as usize]);
        let [a, b, c] = v.map(|v| v.position());
        let face = (b - a).cross(c - a);
        let normal: Vec3 = v.iter().map(|v| v.normal_vec()).sum();
        let right = face.length() < 1e-4 || face.dot(normal) > 0.0;
        assert!(right, "{what} has an inverted face at {a}");
    }
}

/// How far a thing reaches from its foot over the lawn.
fn reach(t: &Thing) -> f32 {
    let far = t.mesh.vertices.iter().map(|v| {
        let p = v.position();
        p.x.hypot(p.z)
    });
    far.fold(0.0, f32::max)
}

/// Corners of a thing's ground plan.
fn corners(t: &Thing) -> Vec<Vec2> {
    let (s, c) = t.yaw.sin_cos();
    let turn = |p: Vec3| Vec2::new(t.at[0] + p.x * c + p.z * s, t.at[1] + p.z * c - p.x * s);
    // What is above head height is in nobody's way.
    let low = t.mesh.vertices.iter().map(|v| v.position());
    low.filter(|p| p.y < 1.8).map(turn).collect()
}

fn away([x0, z0, x1, z1]: [f32; 4], p: Vec2) -> f32 {
    let x = (x0 - p.x).max(p.x - x1).max(0.0);
    x.hypot((z0 - p.y).max(p.y - z1).max(0.0))
}

/// Whether a thing is the steps right in front of a door, where everybody may walk.
fn steps(home: &Home, t: &Thing) -> bool {
    let low = t.mesh.bounds().map_or(0.0, |(low, _)| low.z);
    home.things.len() > 1 && t.yaw == 0.0 && low > -0.2
}

/// Whether a body of radius `r` at `p` touches the outline around a ground plan.
fn holds(plan: &[Vec2], p: Vec2, r: f32) -> bool {
    (0..16).all(|i| {
        let way = Vec2::from_angle(i as f32 * std::f32::consts::TAU / 16.0);
        let edge = plan.iter().map(|q| q.dot(way)).fold(f32::MIN, f32::max);
        p.dot(way) < edge + r
    })
}

fn from_line(a: [f32; 2], b: [f32; 2], p: Vec2) -> f32 {
    let (a, b) = (Vec2::from(a), Vec2::from(b));
    let along = ((p - a).dot(b - a) / (b - a).length_squared().max(1e-6)).clamp(0.0, 1.0);
    (a.lerp(b, along) - p).length()
}

#[test]
fn every_house_looks_different() {
    let all = all();
    for (i, (house, home)) in all.iter().enumerate() {
        assert!(!home.coats.is_empty(), "{} has no look", house.id);
        for (other, look) in &all[..i] {
            let (a, b) = (&home.coats[0], &look.coats[0]);
            let same = a.wall == b.wall || (a.roof == b.roof && a.wall.0 == b.wall.0);
            assert!(!same, "{} looks like {}", house.id, other.id);
            let sky = |h: &Home| (h.light.sky_top, h.light.sky_horizon);
            assert_ne!(sky(home), sky(look), "{} and {}", house.id, other.id);
        }
    }
}

#[test]
fn every_model_is_sound() {
    for (house, home) in all() {
        for (i, f) in home.fittings.iter().enumerate() {
            sound(&format!("{} fitting {i}", house.id), &f.mesh);
        }
        for t in &home.things {
            sound(&format!("{} thing at {:?}", house.id, t.at), &t.mesh);
        }
    }
}

#[test]
fn things_leave_room_for_the_player_and_the_guards() {
    let mut wrong = Vec::new();
    for (house, home) in all() {
        let [w, d] = house.ground.plot;
        let blocks = &house.blocked()[..house.blocks.len() + house.chimneys.len()];
        for t in &home.things {
            let id = format!("{} thing at {:?}", house.id, t.at);
            let plan = corners(t);
            let near =
                |f: &dyn Fn(Vec2) -> f32| plan.iter().map(|p| f(*p)).fold(f32::MAX, f32::min);
            let edge = near(&|p| (w * 0.5 - p.x.abs()).min(d * 0.5 - p.y.abs()));
            if edge < 0.3 {
                wrong.push(format!("{id} is {edge:.2} m from the edge"));
            }
            // Guards already walk around obstacles, so things may stand there.
            let foot = Vec2::from(t.at);
            let fills = house.obstacles.iter().any(|&o| away(o, foot) < 0.01);
            if fills {
                let out = -near(&|p| {
                    let gap = |&o: &[f32; 4]| -away(o, p);
                    house.obstacles.iter().map(gap).fold(f32::MIN, f32::max)
                });
                if out > 0.45 {
                    wrong.push(format!("{id} leaves its obstacle by {out:.2} m"));
                }
                continue;
            }
            let steps = steps(&home, t);
            for b in blocks {
                let gap = near(&|p| away(*b, p));
                if gap < 0.01 && !steps {
                    wrong.push(format!("{id} stands in the house"));
                }
            }
            for spot in house.viewpoints.iter().chain([&house.start]) {
                let gap = near(&|p| p.distance(Vec2::from(*spot)));
                if gap < 1.5 {
                    wrong.push(format!("{id} is {gap:.2} m from the spot {spot:?}"));
                }
            }
            for Guard { spawn, patrol, .. } in &house.guards {
                let from = [*spawn, patrol[0]];
                let next = patrol.iter().cycle().skip(1);
                let legs = patrol.iter().copied().zip(next.copied());
                for (a, b) in legs.chain([(from[0], from[1])]) {
                    let gap = near(&|p| from_line(a, b, p));
                    if gap < 0.6 {
                        wrong.push(format!("{id} is {gap:.2} m from the walk {a:?} to {b:?}"));
                    }
                }
            }
        }
    }
    assert!(wrong.is_empty(), "\n{}", wrong.join("\n"));
}

/// Residents run out and wait in the garden without knowing about the things there.
#[test]
fn residents_have_room_in_the_garden() {
    const BODY: f32 = 0.25;
    let rules = mole_levels::campaign().expect("the levels load").rules;
    let creaks = Surroundings {
        strain: 0.9,
        ..Surroundings::default()
    };
    let mut wrong = BTreeSet::new();
    for (house, home) in all() {
        let things: Vec<_> = home.things.iter().map(|t| (t, corners(t))).collect();
        for seed in 0..12 {
            let mut residents = Residents::new(&house, &rules, seed);
            for step in 0..20 * 60 {
                residents.step(&creaks);
                if step % 6 != 0 {
                    continue;
                }
                for at in residents.people(1.0).map(|p| p.at) {
                    let at = Vec2::new(at[0], at[2]);
                    for (t, plan) in &things {
                        // They run through a gate.
                        let gate = plan.iter().all(|q| q.distance(t.at.into()) > 0.5);
                        let hit = if gate {
                            plan.iter().any(|q| q.distance(at) < BODY)
                        } else {
                            holds(plan, at, BODY)
                        };
                        if hit && !steps(&home, t) {
                            wrong.insert(format!("{} thing at {:?}", house.id, t.at));
                        }
                    }
                }
            }
        }
    }
    assert!(wrong.is_empty(), "somebody runs through {wrong:#?}");
}

#[test]
fn the_house_shows_from_the_start() {
    let mut wrong = Vec::new();
    for (house, home) in all() {
        let start = Vec2::from(house.start);
        for t in &home.things {
            let high = t.mesh.bounds().is_some_and(|(_, high)| high.y > 0.6);
            let hides = |b: &mole_levels::Block| {
                let near = start.move_towards(Vec2::from(b.at), 7.0);
                (0..=20).any(|i| holds(&corners(t), start.lerp(near, i as f32 / 20.0), 0.4))
            };
            if high && house.blocks.iter().any(hides) {
                wrong.push(format!("{} thing at {:?}", house.id, t.at));
            }
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?} hide the house");
}

#[test]
fn things_do_not_stand_in_each_other() {
    for (house, home) in all() {
        for (i, a) in home.things.iter().enumerate() {
            for b in &home.things[..i] {
                let gap = Vec2::from(a.at).distance(Vec2::from(b.at));
                // Water and hedges are built from pieces that touch.
                let pieces =
                    |t: &Thing| house.obstacles.iter().any(|&o| away(o, t.at.into()) < 0.01);
                if pieces(a) && pieces(b) {
                    continue;
                }
                let need = 0.55 * (reach(a) + reach(b));
                assert!(gap > need, "{}: {:?} and {:?}", house.id, a.at, b.at);
            }
        }
    }
}

#[test]
fn looks_stay_cheap() {
    let mut most = 0;
    for (house, home) in all() {
        let count = |inside| {
            let some = home.fittings.iter().filter(|f| f.inside == inside);
            some.map(|f| f.mesh.triangle_count()).sum::<usize>()
        };
        let things: usize = home.things.iter().map(|t| t.mesh.triangle_count()).sum();
        let (shell, rooms) = (count(false), count(true));
        println!(
            "{:14} shell {shell:6} rooms {rooms:6} garden {things:6}",
            house.id
        );
        most = most.max(shell + things);
        // Only rooms near the eye show their furniture in full, so the limit is for one room.
        let mut one = vec![0; home.rooms.len()];
        for f in home.fittings.iter().filter(|f| f.inside) {
            let at = f.hold + Vec3::Y * 0.3;
            let inside = |r: &Room| at.cmpge(r.min).all() && at.cmple(r.max).all();
            if let Some(i) = home.rooms.iter().position(inside) {
                one[i] += f.mesh.triangle_count();
            }
        }
        let fullest = one.into_iter().max().unwrap_or(0);
        assert!(fullest < 10_000, "{}: {fullest} in one room", house.id);
    }
    assert!(most < 24_000, "{most}");
}
