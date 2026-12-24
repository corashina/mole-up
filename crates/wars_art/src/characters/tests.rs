use super::*;

const KINDS: [Kind; 13] = [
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
