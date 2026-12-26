//! Checks every look against the level it belongs to.

use std::collections::HashSet;

use glam::Vec3;
use wars_art::home::{Home, Room};
use wars_art::mesh::Mesh;
use wars_levels::House;

fn all() -> Vec<(House, Home)> {
    let campaign = wars_levels::campaign().expect("the levels load");
    let looks = campaign.houses.into_iter();
    looks.map(|h| (h.clone(), wars_homes::home(&h))).collect()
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

#[test]
fn every_house_has_a_sky_of_its_own() {
    let skies: HashSet<String> = all().iter().map(|(_, h)| format!("{:?}", h.sky)).collect();
    assert_eq!(skies.len(), all().len());
}
