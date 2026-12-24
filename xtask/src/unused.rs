//! Takes code out of the game file that the compiler has to keep but the game can never run.
//!
//! The physics library picks its code while the game runs: "if this is a soft body, do that". So
//! the compiler can't tell that the game never makes a soft body, and the library has no switch
//! for it either. This was about a sixth of the whole download.
//!
//! The list names parts that need a thing the game never makes. `clippy.toml` refuses code that
//! makes such a thing, so take a part out of both lists before you use it. Check the list again
//! after an update of rapier. If a part is needed after all, the game stops with "unreachable", and
//! the name of the function is on top of the error in a build without wasm-opt.

use walrus::{Module, ir::Unreachable};

/// Smaller functions stay. They save little, and some run for empty lists too.
const LARGE: u64 = 400;

/// The game makes boxes, one block of voxels for the soil, and balls for questions. Each entry is
/// a piece of the path of a function in rapier or parry.
const UNUSED: [&str; 16] = [
    "::dynamics::joint::",
    "::dynamics::soft_body::",
    "::dynamics::solver::joint_constraint::",
    "::dynamics::solver::soft_constraint::",
    "::narrow_phase::soft_contacts::",
    "::shape::compound::",
    "::shape::convex_polyhedron::",
    "::shape::heightfield3::",
    "::shape::polyline::",
    "::shape::trimesh::",
    "::query::nonlinear_shape_cast::",
    "_composite_shape",
    "_cuboid_triangle",
    "_heightfield",
    "_polyline",
    "_trimesh",
];

/// These run in every step, also when there is no soft body.
const NEEDED: [&str; 2] = [
    "SoftConstraintsSet>::assemble::",
    "SoftBodySet>::sync_particle_positions_and_collect",
];

/// Empties the unused functions and drops everything that only they used. Returns how many there
/// were.
pub fn remove(module: &mut Module) -> usize {
    let mut count = 0;
    for function in module.funcs.iter_mut() {
        if !function.name.as_deref().is_some_and(is_unused) {
            continue;
        }
        let walrus::FunctionKind::Local(code) = &mut function.kind else {
            continue;
        };
        if code.size() < LARGE {
            continue;
        }
        let start = code.entry_block();
        let start = code.block_mut(start);
        start.instrs.clear();
        start
            .instrs
            .push((Unreachable {}.into(), Default::default()));
        count += 1;
    }
    walrus::passes::gc::run(module);
    count
}

/// `name` looks like `<rapier3d[b8be7480157719e4]::dynamics::joint::Joint as core::Clone>::clone`.
fn is_unused(name: &str) -> bool {
    let name = without_hashes(name);
    let own = name.trim_start_matches(['<', '&', '*']);
    if !own.starts_with("rapier3d::") && !own.starts_with("parry3d::") {
        return false;
    }
    // What follows are the types that it works with, as in `Arena<SoftBody>`.
    let own = own.split(['<', '>', ' ']).next().unwrap_or(own);
    UNUSED.iter().any(|part| own.contains(part)) && !NEEDED.iter().any(|part| name.contains(part))
}

fn without_hashes(name: &str) -> String {
    let mut parts = name.split('[');
    let mut all = parts.next().unwrap_or_default().to_owned();
    for part in parts {
        match part.split_once(']') {
            Some((hash, rest)) if hash.bytes().all(|b| b.is_ascii_hexdigit()) => all += rest,
            _ => {
                all.push('[');
                all += part;
            }
        }
    }
    all
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_code_for_things_the_game_never_makes() {
        for name in [
            "<rapier3d[b8be7480157719e4]::dynamics::soft_body::soft_body::SoftBody>::split_fan",
            "<parry3d[1f]::shape::trimesh::TriMesh as core[2a]::clone::Clone>::clone",
            "parry3d::query::contact_manifolds::contact_manifolds_trimesh_shape::shapes::<(), ()>",
        ] {
            assert!(is_unused(name), "{name}");
        }
    }

    #[test]
    fn keeps_code_that_the_game_runs() {
        for name in [
            "<rapier3d[b8]::pipeline::physics_pipeline::PhysicsPipeline>::step_inner",
            "<rapier3d::dynamics::soft_body::soft_body_set::SoftBodySet>::sync_particle_positions_and_collect",
            "parry3d::query::contact_manifolds::contact_manifolds_voxels_shape::f::<parry3d::shape::trimesh::TriMesh>",
            "<rapier3d::data::arena::Arena<rapier3d::dynamics::soft_body::SoftBody>>::reserve",
            "<wars_art::characters::Joint>::turn",
            "<parry3d::shape::composite_shape::CompositeShapeRef<Q>>::cast_shape",
        ] {
            assert!(!is_unused(name), "{name}");
        }
    }

    #[test]
    fn empties_a_large_function_and_drops_what_only_it_used() {
        let mut module = Module::default();
        let mut inner = walrus::FunctionBuilder::new(&mut module.types, &[], &[]);
        inner.name("parry3d::helper".into());
        let inner = inner.finish(vec![], &mut module.funcs);
        let mut large = walrus::FunctionBuilder::new(&mut module.types, &[], &[]);
        large.name("parry3d::shape::trimesh::large".into());
        for _ in 0..LARGE {
            large.func_body().call(inner);
        }
        let large = large.finish(vec![], &mut module.funcs);
        module.exports.add("large", large);

        assert_eq!(remove(&mut module), 1);
        assert_eq!(module.funcs.iter().count(), 1);
    }
}
