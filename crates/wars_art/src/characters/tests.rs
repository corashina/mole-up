use super::*;
use crate::mesh::Vertex;

const KINDS: [Kind; 14] = [
    Kind::Homeowner,
    Kind::Dog,
    Kind::Gardener,
    Kind::PestController,
    Kind::Camper,
    Kind::Pensioner,
    Kind::DogOwner,
    Kind::Surfer,
    Kind::TvFan,
    Kind::Farmer,
    Kind::Millionaire,
    Kind::Grandpa,
    Kind::Son,
    Kind::Player,
];

#[test]
fn stays_inside_the_budget() {
    for k in KINDS {
        let c = build(k);
        let tris = c.mesh.triangle_count();
        println!(
            "{k:?}: {tris} triangles, {} vertices, {} joints",
            c.mesh.vertices.len(),
            c.joints.len()
        );
        assert!(tris <= 4_000, "{k:?} has {tris} triangles");
        assert!(tris >= 2_000, "{k:?} has only {tris} triangles");
        assert!(c.joints.len() <= MAX_JOINTS);
        assert!(
            c.mesh
                .vertices
                .iter()
                .all(|v| (v.info[1] as usize) < c.joints.len())
        );
    }
}

/// A limp body that has not moved is the model in its rest pose, and the joints take every corner
/// along.
#[test]
fn a_limp_body_starts_as_the_upright_one() {
    for k in KINDS.into_iter().filter(|k| *k != Kind::Dog) {
        let c = build(k);
        let still = |turn: Quat, at: Vec3| Limp {
            parts: [(at.to_array(), turn.to_array()); PARTS],
            lids: 0.0,
            mouth: 1.0,
        };
        let at = |m: &[Mat4; MAX_JOINTS], v: &Vertex| {
            m[v.info[1] as usize].transform_point3(v.position())
        };
        let rest = c.limp(&still(Quat::IDENTITY, Vec3::ZERO));
        let place = Mat4::from_rotation_translation(Quat::from_rotation_x(1.0), Vec3::X);
        let turned = c.limp(&still(Quat::from_rotation_x(1.0), Vec3::X));
        for v in &c.mesh.vertices {
            assert!(at(&rest, v).distance(v.position()) < 1e-4, "{k:?}");
            let should = place.transform_point3(v.position());
            assert!(at(&turned, v).distance(should) < 1e-4, "{k:?}");
        }
        for (part, want) in [(0.0, &rest), (1.0, &turned)] {
            let m = c.mix(&rest, &turned, part);
            let all = m.iter().zip(want).take(c.joints.len());
            assert!(
                all.into_iter().all(|(m, w)| m.abs_diff_eq(*w, 1e-3)),
                "{k:?}"
            );
        }
    }
}
