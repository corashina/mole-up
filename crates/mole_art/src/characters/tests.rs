use super::*;
use crate::mesh::Vertex;

const KINDS: [Kind; 6] = [
    Kind::Homeowner,
    Kind::Dog,
    Kind::Gardener,
    Kind::PestController,
    Kind::ResidentTall,
    Kind::ResidentSmall,
];
const ACTIONS: [Action; 18] = [
    Action::Idle,
    Action::Walk,
    Action::Alert,
    Action::Work,
    Action::Panic,
    Action::WindUp,
    Action::Strike,
    Action::Point,
    Action::Dazed,
    Action::Run,
    Action::Aim,
    Action::Throw,
    Action::Phone,
    Action::Repair,
    Action::Operate,
    Action::Hide,
    Action::Gloat,
    Action::Fall,
];

fn joint_named(c: &Character, name: &str) -> usize {
    c.joints.iter().position(|j| j.name == name).unwrap()
}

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

#[test]
fn parents_come_first() {
    for k in KINDS {
        for (i, j) in build(k).joints.iter().enumerate() {
            match j.parent {
                None => assert_eq!(i, 0, "{k:?} {}", j.name),
                Some(p) => assert!((p as usize) < i, "{k:?} {}", j.name),
            }
        }
    }
}

#[test]
fn heights_match_the_brief() {
    let near = |k: Kind, h: f32, want: f32| {
        assert!((h / want - 1.0).abs() < 0.12, "{k:?} is {h} m, not {want}")
    };
    for (k, want) in [
        (Kind::Homeowner, 1.75),
        (Kind::Gardener, 2.0),
        (Kind::PestController, 1.6),
        (Kind::ResidentTall, 1.8),
        (Kind::ResidentSmall, 1.1),
    ] {
        let (lo, hi) = build(k).mesh.bounds().unwrap();
        near(k, hi.y, want);
        assert!(lo.y.abs() < 0.02, "{k:?} starts at {}", lo.y);
    }
    let dog = build(Kind::Dog);
    let back = dog
        .mesh
        .vertices
        .iter()
        .filter(|v| v.info[1] == 1 && v.pos[2] < 0.2)
        .map(|v| v.pos[1])
        .fold(0.0, f32::max);
    near(Kind::Dog, back, 0.75);
}

#[test]
fn faces_agree_with_normals() {
    for k in KINDS {
        let m = build(k).mesh;
        let bad = m.indices.chunks_exact(3).filter(|t| {
            let v = [0, 1, 2].map(|i| m.vertices[t[i] as usize]);
            let [a, b, c] = v.map(|v| v.position());
            (b - a)
                .cross(c - a)
                .dot(v.iter().map(Vertex::normal_vec).sum())
                < -1e-6
        });
        assert_eq!(
            bad.count(),
            0,
            "{k:?} has triangles that face away from their normals"
        );
    }
}

/// Follows every pose for ten seconds at 60 frames a second.
#[test]
fn motion_is_smooth_and_feet_stay_up() {
    for k in KINDS {
        let c = build(k);
        let feet: Vec<usize> = (0..c.joints.len())
            .filter(|i| {
                c.joints[*i].name.starts_with("foot") || c.joints[*i].name.starts_with("paw_")
            })
            .collect();
        for a in ACTIONS {
            let mut last: Option<Vec<Vec3>> = None;
            let (mut step, mut low, mut culprit) = (0.0f32, f32::MAX, "");
            // Start below zero: callers may offset the clock.
            for f in -120..=600 {
                let m = c.pose(a, f as f32 / 60.0, Mat4::IDENTITY);
                let now: Vec<Vec3> = c
                    .mesh
                    .vertices
                    .iter()
                    .step_by(3)
                    .map(|v| m[v.info[1] as usize].transform_point3(v.position()))
                    .collect();
                assert!(
                    now.iter().all(|p| p.is_finite()),
                    "{k:?} {a:?} at frame {f}"
                );
                for (v, p) in c.mesh.vertices.iter().step_by(3).zip(&now) {
                    if feet.contains(&(v.info[1] as usize)) {
                        low = low.min(p.y);
                    }
                }
                if let Some(last) = last {
                    for (i, (p, q)) in now.iter().zip(&last).enumerate() {
                        let d = p.distance(*q);
                        if d > step {
                            step = d;
                            culprit = c.joints[c.mesh.vertices[i * 3].info[1] as usize].name;
                        }
                    }
                }
                last = Some(now);
            }
            println!("{k:?} {a:?}: fastest {step:.3} m a frame ({culprit}), lowest foot {low:.3}");
            // 0.2 m a frame is 12 m/s. A throw may be faster than the eye, and it starts over with a
            // jump below zero.
            let limit = match a {
                Action::Strike | Action::Throw => 0.85,
                Action::WindUp | Action::Fall => 0.30,
                _ => 0.20,
            };
            assert!(
                step < limit,
                "{k:?} {a:?} jumps {step} m in one frame at {culprit}"
            );
            if !feet.is_empty() {
                assert!(low > -0.05 && low < 0.05, "{k:?} {a:?} feet reach {low}");
            }
        }
    }
}

/// A strike starts where its wind-up ends, so nothing jumps between them.
#[test]
fn strikes_follow_wind_ups() {
    for k in [Kind::Homeowner, Kind::Dog] {
        let c = build(k);
        let (a, b) = (
            c.pose(Action::WindUp, 0.96, Mat4::IDENTITY),
            c.pose(Action::Strike, 0.0, Mat4::IDENTITY),
        );
        for v in c.mesh.vertices.iter().step_by(5) {
            let at = |m: &[Mat4; MAX_JOINTS]| m[v.info[1] as usize].transform_point3(v.position());
            let d = at(&a).distance(at(&b));
            assert!(d < 0.12, "{k:?} {} {d}", c.joints[v.info[1] as usize].name);
        }
    }
}

#[test]
fn blends_start_and_end_on_the_poses() {
    let c = build(Kind::Gardener);
    let (from, to) = ((Action::Walk, 0.3), (Action::Dazed, 0.1));
    for (k, (a, t)) in [(0.0, from), (1.0, to)] {
        let (m, want) = (
            c.pose_between(from, to, k, Mat4::IDENTITY),
            c.pose(a, t, Mat4::IDENTITY),
        );
        assert!(m.iter().zip(want).all(|(m, w)| m.abs_diff_eq(w, 1e-4)));
    }
}

/// The hand that carries the tool must really reach it.
#[test]
fn tools_are_held() {
    for k in [Kind::Homeowner, Kind::Gardener, Kind::PestController] {
        let c = build(k);
        let (hand, tool) = (joint_named(&c, "hand_right"), joint_named(&c, "tool"));
        for a in ACTIONS {
            for f in 0..600 {
                let t = turns(k, a, f as f32 / 60.0);
                let m = c.pose(a, f as f32 / 60.0, Mat4::IDENTITY);
                // Skip the solver and compare finished matrices: the grip point
                // of the hand, against the line of the handle.
                let grip = c.joints[hand].pivot - Vec3::Y * fore(k);
                let g = m[tool]
                    .inverse()
                    .transform_point3(m[hand].transform_point3(grip))
                    - c.joints[tool].pivot;
                let off = match k {
                    Kind::Homeowner => g.with_y(0.0).length(),
                    _ => g.length(),
                };
                assert!(
                    off < 0.035,
                    "{k:?} {a:?} lets go by {off} m at frame {f}, {:?}",
                    t[tool].shift
                );
            }
        }
    }
}

fn fore(k: Kind) -> f32 {
    match k {
        Kind::Homeowner => people::HOMEOWNER.arm.1,
        Kind::Gardener => people::GARDENER.arm.1,
        _ => people::PEST.arm.1,
    }
}
