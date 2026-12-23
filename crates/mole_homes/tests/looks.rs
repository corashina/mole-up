//! Checks every look against the level it belongs to.

use glam::{Vec2, Vec3};
use mole_art::home::{Home, Room, Thing};
use mole_art::mesh::Mesh;
use mole_levels::{House, Owner, Plot};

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
fn things_leave_room_for_the_fight() {
    let rules = mole_levels::campaign().expect("the levels load").rules;
    let mut wrong = Vec::new();
    // The eight houses that wait for a room plan have gardens for larger plots.
    for (house, home) in all().iter().filter(|(h, _)| !h.blocks[0].plan.is_empty()) {
        let plot = Plot::new([house, house], &rules);
        // Where the person starts, the catapult and the pile of planks, on your side of the plot.
        let [x, z] = plot.start(Owner::You);
        let spots = [[x, z], [-4.0, 4.5], [5.0, 6.0]].map(Vec2::from);
        for t in &home.things {
            let id = format!("{} thing at {:?}", house.id, t.at);
            let plan = corners(t).into_iter().map(|p| {
                let [x, _, z] = plot.place(Owner::You, [p.x, 0.0, p.y]);
                Vec2::new(x, z)
            });
            let plan: Vec<Vec2> = plan.collect();
            let near =
                |f: &dyn Fn(Vec2) -> f32| plan.iter().map(|p| f(*p)).fold(f32::MAX, f32::min);
            let edge = near(&|p| (plot.half[0] - p.x.abs()).min(plot.half[1] - p.y).min(p.y));
            if edge < 0.3 {
                wrong.push(format!("{id} is {edge:.2} m from the edge"));
            }
            for spot in spots {
                let gap = near(&|p| p.distance(spot));
                if gap < 1.5 {
                    wrong.push(format!("{id} is {gap:.2} m from the spot {spot}"));
                }
            }
            // From the start to the neighbour's front door.
            let ahead = |t: f32| spots[0].lerp(Vec2::new(0.0, -8.0), t);
            let high = t.mesh.bounds().is_some_and(|(_, high)| high.y > 0.6);
            if high && (0..=20).any(|i| near(&|p| p.distance(ahead(i as f32 / 20.0))) < 0.4) {
                wrong.push(format!("{id} hides the neighbour's house"));
            }
            for b in house.footprints() {
                if corners(t).iter().any(|p| away(b, *p) < 0.01) {
                    wrong.push(format!("{id} stands in the house"));
                }
            }
        }
    }
    assert!(wrong.is_empty(), "\n{}", wrong.join("\n"));
}

#[test]
fn things_do_not_stand_in_each_other() {
    for (house, home) in all() {
        for (i, a) in home.things.iter().enumerate() {
            for b in &home.things[..i] {
                let gap = Vec2::from(a.at).distance(Vec2::from(b.at));
                // Water and hedges are built from pieces that touch.
                let together = a.mesh.vertices.len() == b.mesh.vertices.len();
                if together && gap < 3.0 {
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
