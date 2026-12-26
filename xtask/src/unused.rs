//! Takes code out of the game file that the compiler has to keep but the game can never run.
//!
//! The physics library picks its code while the game runs: "if this is a soft body, do that". So
//! the compiler can't tell that the game never makes a soft body, and the library has no switch
//! for it either. This was about a sixth of the whole download.
//!
//! The list names parts that need a thing the game never makes. `clippy.toml` refuses code that
//! makes such a thing, so take a part out of both lists before you use it. Check the list again
//! after an update of rapier. If a part is needed after all, the game stops with "unreachable", and
//! the name of the function is on top of the error in a build that keeps the names (web.rs).

use walrus::{Module, ir::Unreachable};

/// Smaller functions stay. They save little, and some run for empty lists too.
const LARGE: u64 = 400;

/// The game makes boxes, one block of voxels for the soil, and balls for questions. Each entry is
/// a piece of the path of a function in rapier or parry.
const UNUSED: [&str; 20] = [
    // `Ground::new` turns continuous collision off.
    "::dynamics::ccd::",
    "::query::sweep_toi::",
    "::dynamics::joint::",
    "::dynamics::soft_body::",
    "::dynamics::solver::joint_constraint::",
    "::dynamics::solver::soft_constraint::",
    // For `FrictionModel::Coulomb` and multibodies. The game keeps the simplified friction.
    "::contact_constraint::contact_with_coulomb_friction::",
    "::contact_constraint::generic_contact_constraint::",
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

/// Types that a function in rapier or parry works with, for the same reason.
const UNUSED_TYPES: [&str; 2] = [
    // Contacts without data are for `KinematicCharacterController`.
    "<(), ()",
    "<parry3d::shape::convex_polyhedron::ConvexPolyhedron>",
];

/// These run in every step and find nothing to do, because there is no soft body and no multibody.
const IDLE: [&str; 4] = [
    "NarrowPhase>::update_soft_self_contacts",
    "SoftBodySet>::sync_particle_positions_and_collect",
    "SoftConstraintsSet>::assemble::",
    "StagedIslandSolver>::rebuild_generic_joints_staged",
];

/// What to do with a function.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Use {
    /// The game may run it.
    Needed,
    /// The game runs it, but it does nothing.
    Idle,
    /// The game never runs it.
    Never,
}

/// Empties the unused functions and drops everything that only they used. Returns how many there
/// were.
pub fn remove(module: &mut Module) -> usize {
    let mut count = 0;
    for function in module.funcs.iter_mut() {
        let used = function.name.as_deref().map_or(Use::Needed, find_use);
        if used == Use::Needed {
            continue;
        }
        let results = module.types.results(function.ty());
        let walrus::FunctionKind::Local(code) = &mut function.kind else {
            continue;
        };
        if code.size() < LARGE {
            continue;
        }
        let start = code.entry_block();
        let start = code.block_mut(start);
        start.instrs.clear();
        // An empty function returns at once, which only works without a result.
        if used == Use::Never || !results.is_empty() {
            let stop = Unreachable {}.into();
            start.instrs.push((stop, Default::default()));
        }
        count += 1;
    }
    walrus::passes::gc::run(module);
    count
}

/// `name` looks like `<rapier3d[b8be7480157719e4]::dynamics::joint::Joint as core::Clone>::clone`.
fn find_use(name: &str) -> Use {
    let name = without_hashes(name);
    let own = name.trim_start_matches(['<', '&', '*']);
    let has = |text: &str, parts: &[&str]| parts.iter().any(|part| text.contains(part));
    // Sorting a list of such things. An empty list never gets this far.
    if own.starts_with("core::slice::sort::") && has(own, &UNUSED) {
        return Use::Never;
    }
    if !own.starts_with("rapier3d::") && !own.starts_with("parry3d::") {
        return Use::Needed;
    }
    if has(&name, &IDLE) {
        return Use::Idle;
    }
    // What follows are the types that it works with, as in `Arena<SoftBody>`.
    let path = own.split(['<', '>', ' ']).next().unwrap_or(own);
    if has(path, &UNUSED) || has(own, &UNUSED_TYPES) {
        Use::Never
    } else {
        Use::Needed
    }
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
            "<parry3d::shape::polygonal_feature3d::PolygonalFeature>::contacts::<(), ()>",
            "core::slice::sort::stable::driftsort_main::<rapier3d::dynamics::joint::Joint, f>",
        ] {
            assert_eq!(find_use(name), Use::Never, "{name}");
        }
    }

    #[test]
    fn keeps_code_that_the_game_runs() {
        for name in [
            "<rapier3d[b8]::pipeline::physics_pipeline::PhysicsPipeline>::step_inner",
            "parry3d::query::contact_manifolds::contact_manifolds_voxels_shape::f::<parry3d::shape::trimesh::TriMesh>",
            "<rapier3d::data::arena::Arena<rapier3d::dynamics::soft_body::SoftBody>>::reserve",
            "<wars_art::characters::Joint>::turn",
            "<parry3d::shape::composite_shape::CompositeShapeRef<Q>>::cast_shape",
        ] {
            assert_eq!(find_use(name), Use::Needed, "{name}");
        }
        let idle = "<rapier3d[b8]::geometry::narrow_phase::NarrowPhase>::update_soft_self_contacts";
        assert_eq!(find_use(idle), Use::Idle);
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
