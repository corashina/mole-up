//! The mole's own hands, seen in first person. The origin is the camera and it
//! looks along -Z, so here the left hand is on -X.

use super::motion::{key, keys, phase, wave};
use super::rig::euler;
use super::shape::Sculpt;
use super::{Action, Joint, Turn};
use crate::mesh::{Material, Mesh, Surface};
use crate::palette as pal;
use crate::shader::MAX_JOINTS;
use glam::{Affine3A, Quat, Vec3, vec3};
use std::f32::consts::TAU;

/// `-1` for the left hand, `+1` for the right.
const SIDE: [f32; 2] = [-1.0, 1.0];
/// Joints of one hand, counted from its arm: hand, thumb, four fingers.
const ARM: [u8; 2] = [1, 8];
const HAND: u8 = 1;
const DIGIT: u8 = 2;

const ELBOW: Vec3 = vec3(0.56, -0.52, -0.06);
const WRIST: Vec3 = vec3(0.425, -0.345, -0.51);
/// Digits in hand space (fingers along -Z, back of the hand +Y), listed from
/// the thumb outwards for a right hand: root, spread angle, length, thickness.
const DIGITS: [(Vec3, f32, f32, f32); 5] = [
    (vec3(-0.105, -0.010, -0.075), 0.74, 0.80, 0.94),
    (vec3(-0.066, 0.004, -0.145), 0.30, 1.02, 1.0),
    (vec3(-0.006, 0.008, -0.162), 0.0, 1.10, 1.08),
    (vec3(0.054, 0.003, -0.146), -0.28, 1.0, 1.0),
    (vec3(0.100, -0.008, -0.105), -0.62, 0.84, 0.94),
];

fn sided(p: Vec3, i: usize) -> Vec3 {
    vec3(p.x * SIDE[i], p.y, p.z)
}

/// How a hand is held at rest: knuckles up and towards the eye, turned inwards.
fn hold(i: usize) -> Quat {
    euler(vec3(0.86, 0.34 * SIDE[i], 0.30 * SIDE[i]))
}

fn place(i: usize) -> Affine3A {
    Affine3A::from_rotation_translation(hold(i), sided(WRIST, i))
}

pub fn joints() -> Vec<Joint> {
    let names = [
        [
            "arm_left",
            "hand_left",
            "thumb_left",
            "finger_1_left",
            "finger_2_left",
            "finger_3_left",
            "finger_4_left",
        ],
        [
            "arm_right",
            "hand_right",
            "thumb_right",
            "finger_1_right",
            "finger_2_right",
            "finger_3_right",
            "finger_4_right",
        ],
    ];
    let mut v = vec![Joint {
        name: "root",
        parent: None,
        pivot: Vec3::ZERO,
    }];
    for i in 0..2 {
        let a = ARM[i];
        v.push(Joint {
            name: names[i][0],
            parent: Some(0),
            pivot: sided(ELBOW, i),
        });
        v.push(Joint {
            name: names[i][1],
            parent: Some(a),
            pivot: sided(WRIST, i),
        });
        for (d, (root, ..)) in DIGITS.into_iter().enumerate() {
            v.push(Joint {
                name: names[i][d + 2],
                parent: Some(a + HAND),
                pivot: place(i).transform_point3(sided(root, i)),
            });
        }
    }
    v
}

pub fn mesh() -> Mesh {
    let mut m = Mesh::new();
    let pink = pal::MOLE_PINK;
    let fur = Surface::new(pal::MOLE_FUR, Material::Soft);
    for i in 0..2 {
        let j = ARM[i];
        let skin = Surface::paint(pink).joint(j + HAND);
        let at = |x: f32, y: f32, z: f32| sided(vec3(x, y, z), i);
        let mut h = Mesh::new();
        // Broad back of the hand with a dimple before each knuckle.
        h.ball(
            at(0.0, -0.006, -0.082),
            vec3(0.138, 0.052, 0.100),
            Quat::IDENTITY,
            11,
            skin,
        );
        h.ball(
            at(0.0, -0.030, -0.075),
            vec3(0.112, 0.045, 0.085),
            Quat::IDENTITY,
            6,
            skin.color(pink.shade(1.06)),
        );
        for (d, (root, turn, long, fat)) in DIGITS.into_iter().enumerate() {
            let s = Surface::paint(pink).joint(j + DIGIT + d as u8);
            let r = sided(root, i);
            let q = Quat::from_rotation_y(turn * SIDE[i]);
            let p = |y: f32, z: f32| r + q * vec3(0.0, y, -z);
            let k = 0.036 * fat;
            h.limb(
                &[
                    (p(-0.004, -0.012), k * 1.02),
                    (p(0.010, 0.030 * long), k * 1.12),
                    (p(0.004, 0.066 * long), k * 0.98),
                ],
                10,
                s,
            );
            // Claw: a thick curve, darker at the root.
            let claw = Surface::new(pal::CLAW, Material::Shiny).joint(j + DIGIT + d as u8);
            let l = 0.175 * long;
            let c = |t: f32| {
                p(
                    0.010 + 0.052 * (t * 2.4).sin() - 0.100 * t * t,
                    0.066 * long + l * t,
                )
            };
            h.limb_painted(
                &[
                    (c(0.0), k * 0.84),
                    (c(0.2), k * 0.86),
                    (c(0.4), k * 0.79),
                    (c(0.6), k * 0.64),
                    (c(0.8), k * 0.42),
                    (c(1.0), 0.002),
                ],
                10,
                claw,
                |r| {
                    if r == 0 {
                        pal::CLAW.mix(pink, 0.35)
                    } else {
                        pal::CLAW
                    }
                },
            );
        }
        // Fur cuff: two rows of thick tufts round the wrist.
        for (row, n, z, len, c) in [
            (0, 9, 0.012f32, 0.075f32, pal::MOLE_FUR_LIGHT),
            (1, 9, 0.050, 0.085, pal::MOLE_FUR),
        ] {
            for q in 0..n {
                let a = TAU * (q as f32 + 0.5 * row as f32) / n as f32;
                let (s, k) = a.sin_cos();
                let wild = 1.0 + 0.22 * (q as f32 * 2.4 + row as f32).sin();
                let base = at(0.080 * k, 0.056 * s - 0.006, z);
                let tip = at(0.118 * k, 0.088 * s - 0.006, z - len * wild);
                h.limb(
                    &[(base, 0.032), (base.lerp(tip, 0.5), 0.026), (tip, 0.002)],
                    5,
                    fur.color(c).joint(j + HAND),
                );
            }
        }
        h.transform_from(0, place(i));
        m.append(&h);
        // Forearm runs back out of view; a ball hides the wrist joint.
        let (e, w) = (sided(ELBOW, i), sided(WRIST, i));
        let back = hold(i) * vec3(0.0, 0.0, 0.05);
        m.limb(
            &[
                (e + (e - w) * 0.25, 0.125),
                (e.lerp(w, 0.35), 0.115),
                (e.lerp(w, 0.75), 0.100),
                (w + back, 0.088),
            ],
            10,
            fur.joint(j),
        );
    }
    m
}

/// Offsets for one hand, written for the right and mirrored for the left.
struct Pose {
    /// Move of the elbow.
    shift: Vec3,
    /// Pitch up, inward yaw, inward roll of the whole arm about the elbow.
    arm: Vec3,
    hand: Vec3,
    /// Extra curl of thumb and fingers; negative spreads them back.
    curl: [f32; 5],
    scale: f32,
}

pub fn turns(action: Action, t: f32) -> [Turn; MAX_JOINTS] {
    let mut out = [Turn::default(); MAX_JOINTS];
    for i in 0..2 {
        let s = pose(action, t, i);
        let flip = |v: Vec3| euler(vec3(v.x, v.y * SIDE[i], v.z * SIDE[i]));
        out[ARM[i] as usize] = Turn {
            rot: flip(s.arm),
            shift: sided(s.shift, i),
            scale: Vec3::ONE,
        };
        let h = hold(i);
        // The hand turns about its own axes, not the camera's.
        out[(ARM[i] + HAND) as usize] = Turn {
            rot: h * flip(s.hand) * h.inverse(),
            shift: Vec3::ZERO,
            scale: Vec3::splat(s.scale),
        };
        for (d, (_, turn, ..)) in DIGITS.into_iter().enumerate() {
            let axis = Quat::from_rotation_y(turn * SIDE[i]) * Vec3::X;
            let r = Quat::from_axis_angle(axis, -s.curl[d]);
            out[(ARM[i] + DIGIT) as usize + d].rot = h * r * h.inverse();
        }
    }
    out
}

fn pose(action: Action, t: f32, i: usize) -> Pose {
    let side = i as f32;
    let breath = wave(t, 2.8, 0.25 * side);
    let mut s = Pose {
        shift: vec3(0.0, 0.006 * breath, 0.0),
        arm: Vec3::ZERO,
        hand: vec3(0.03 * breath, 0.0, 0.0),
        curl: [0.12; 5],
        scale: 0.92,
    };
    let ripple = |s: &mut Pose, base: f32, size: f32, period: f32, step: f32| {
        for d in 0..5 {
            s.curl[d] = base + size * wave(t, period, step * d as f32 + 0.31 * side);
        }
    };
    match action {
        Action::Idle | Action::WindUp | Action::Strike | Action::Point | Action::Dazed => {
            ripple(&mut s, 0.16, 0.05, 2.8, 0.10);
            // An impatient drum of the claws now and then, one hand at a time.
            let drum = key(
                phase(t + 3.0 * side, 6.0),
                &[
                    (0.0, 0.0),
                    (0.55, 0.0),
                    (0.62, 1.0),
                    (0.78, 1.0),
                    (0.85, 0.0),
                    (1.0, 0.0),
                ],
            );
            for d in 0..5 {
                s.curl[d] += 0.26 * drum * wave(t, 0.42, 0.06 * d as f32);
            }
        }
        Action::Walk => {
            // Paddling along: hands swing in turn, claws relaxed.
            let a = TAU * (phase(t, 0.72) + 0.5 * side);
            s.shift = vec3(0.012 * a.cos(), 0.030 * a.sin(), -0.055 * a.cos());
            s.arm = vec3(0.06 * a.sin(), 0.05 * a.cos(), 0.0);
            s.hand = vec3(-0.14 * (a - 0.7).sin(), 0.0, 0.07 * a.cos());
            for d in 0..5 {
                s.curl[d] = 0.20 + 0.14 * (a - 1.0 - 0.15 * d as f32).sin();
            }
        }
        Action::Alert => {
            // Hands freeze half raised, claws spread, with the odd twitch.
            let twitch = key(
                phase(t + 0.6 * side, 1.9),
                &[
                    (0.0, 0.0),
                    (0.5, 0.0),
                    (0.54, 1.0),
                    (0.60, -0.3),
                    (0.68, 0.0),
                    (1.0, 0.0),
                ],
            );
            s.shift = vec3(-0.02, 0.055 + 0.004 * wave(t, 0.5, 0.0), 0.02);
            s.arm = vec3(0.08, 0.0, 0.0);
            s.hand = vec3(0.26 + 0.04 * twitch, 0.0, -0.10);
            s.curl = [-0.16, -0.20, -0.22, -0.20, -0.16].map(|c| c + 0.14 * twitch);
        }
        Action::Work => {
            // Wind up, plunge into the middle, rake towards the body, fling.
            let p = phase(t + 0.45 * side, 0.9);
            let k = keys(
                p,
                &[
                    (0.0, [0.0, 0.0, 0.0, 0.0, 0.0, 0.1]),
                    (0.16, [0.03, 0.10, 0.07, 0.42, 0.0, -0.28]),
                    (0.24, [0.03, 0.11, 0.08, 0.46, 0.0, -0.32]),
                    (0.38, [-0.22, 0.17, -0.17, -0.20, 0.30, -0.10]),
                    (0.46, [-0.23, 0.11, -0.17, -0.42, 0.36, 0.30]),
                    (0.66, [-0.08, -0.05, 0.02, -0.40, 0.12, 0.75]),
                    (0.80, [0.05, -0.05, 0.05, -0.05, -0.28, 0.30]),
                    (0.90, [0.01, 0.0, 0.0, 0.05, -0.05, 0.02]),
                    (1.0, [0.0, 0.0, 0.0, 0.0, 0.0, 0.1]),
                ],
            );
            s.shift = vec3(k[0], k[1], k[2]);
            s.hand = vec3(k[3], 0.0, k[4]);
            for d in 0..5 {
                s.curl[d] = k[5] * (1.0 - 0.06 * (d as f32 - 2.0).abs());
            }
            s.scale = 0.92 + 0.05 * k[3].clamp(-0.5, 0.5);
        }
        Action::Panic => {
            let a = TAU * phase(t, 0.34) + 1.6 * side;
            s.shift = vec3(
                -0.01 + 0.03 * a.cos(),
                0.08 + 0.05 * a.sin(),
                0.02 * a.cos(),
            );
            s.hand = vec3(
                0.35 + 0.22 * (a - 0.8).sin(),
                0.0,
                0.22 * wave(t, 0.51, 0.1 * side),
            );
            for d in 0..5 {
                s.curl[d] = -0.12 + 0.18 * (a - 1.0 - 0.4 * d as f32).sin();
            }
        }
    }
    s
}
