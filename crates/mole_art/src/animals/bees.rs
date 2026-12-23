//! A swarm of fat bees. Each one is a joint, so all of them cost one draw call.

use super::AnimalAction;
use crate::characters::motion::wave;
use crate::characters::rig::aim;
use crate::characters::shape::{HALF, Ring, Sculpt, toward};
use crate::characters::{Joint, Turn};
use crate::house::kit::noise;
use crate::mesh::{Material, Mesh, Surface};
use crate::palette as pal;
use crate::shader::MAX_JOINTS;
use glam::{Affine3A, Quat, Vec3, vec3};

/// Joint 0 is the root.
const BEES: usize = MAX_JOINTS - 1;

pub fn joints() -> Vec<Joint> {
    (0..MAX_JOINTS)
        .map(|i| Joint {
            name: if i == 0 { "root" } else { "bee" },
            parent: (i > 0).then_some(0),
            pivot: Vec3::ZERO,
        })
        .collect()
}

#[inline(never)]
pub fn mesh() -> Mesh {
    let mut m = Mesh::new();
    for i in 1..=BEES {
        let size = 0.85 + 0.4 * noise(3, i as i32, 0);
        bee(&mut m, i as u8, size);
    }
    m
}

/// 14 cm long, and much friendlier than it thinks.
fn bee(m: &mut Mesh, joint: u8, size: f32) {
    let from = m.vertices.len();
    let yellow = pal::PIPE_GAS;
    let dark = pal::HAIR_DARK;
    let fur = Surface::new(yellow, Material::Soft).joint(joint);
    let mut body = Mesh::new();
    let slices: [Ring; 7] = [
        [-0.078, 0.0, 0.0, 0.0, 0.0],
        [-0.058, 0.020, 0.020, 0.0, 0.0],
        [-0.030, 0.038, 0.038, 0.0, 0.0],
        [0.000, 0.043, 0.043, 0.0, 0.0],
        [0.030, 0.039, 0.039, 0.0, 0.0],
        [0.055, 0.030, 0.030, 0.0, 0.0],
        [0.070, 0.0, 0.0, 0.0, 0.0],
    ];
    body.loft(
        &slices,
        6,
        fur,
        |r, _| if r % 2 == 0 { dark } else { yellow },
    );
    body.transform_from(0, Affine3A::from_rotation_x(std::f32::consts::FRAC_PI_2));
    m.append(&body);
    for side in [-1.0f32, 1.0] {
        let eye = vec3(0.021 * side, 0.012, 0.052);
        m.dome(
            eye,
            Vec3::splat(0.017),
            toward(vec3(side * 0.5, 0.3, 1.0)),
            HALF,
            (1, 5),
            Surface::new(pal::EYE_WHITE, Material::Shiny).joint(joint),
        );
        m.dome(
            eye + vec3(side * 0.003, 0.004, 0.012),
            Vec3::splat(0.008),
            toward(vec3(0.0, 0.2, 1.0)),
            HALF,
            (1, 5),
            Surface::new(pal::EYE_DARK, Material::Shiny).joint(joint),
        );
        // One wing up and one a little lower, as if they were beating.
        let wing =
            Surface::new(pal::WINDOW_GLASS.mix(pal::EYE_WHITE, 0.7), Material::Shiny).joint(joint);
        let root = vec3(0.012 * side, 0.036, 0.004);
        let high = if (joint as f32 * 1.3).sin() * side > 0.0 {
            0.070
        } else {
            0.035
        };
        let a = root + vec3(0.030 * side, high * 0.55, 0.026);
        let b = root + vec3(0.075 * side, high, 0.0);
        let c = root + vec3(0.036 * side, high * 0.5, -0.034);
        m.panel([root, a, b, c], wing);
        m.panel([c, b, a, root], wing);
    }
    m.transform_from(from, Affine3A::from_scale(Vec3::splat(size)));
}

/// Where bee `i` is, `t` seconds into its life. `wide` stretches the swarm.
fn place(i: usize, t: f32, wide: f32) -> Vec3 {
    let r = |k| noise(7, i as i32, k);
    let speed = 1.5 + 1.3 * r(0);
    let (a, b, c) = (r(1) * 6.3, r(2) * 6.3, r(3) * 6.3);
    let far = 0.24 + 0.36 * r(4);
    vec3(
        far * (t * speed + a).sin() + 0.09 * (t * 4.3 + b).sin(),
        0.32 * (t * speed * 0.7 + b).sin() + 0.07 * (t * 5.1 + c).sin(),
        far * (t * speed * 1.1 + a).cos() + 0.09 * (t * 3.7 + c).cos(),
    ) * wide
}

pub fn turns(action: AnimalAction, t: f32) -> [Turn; MAX_JOINTS] {
    let (wide, hurry) = match action {
        AnimalAction::Startled => (1.0 + 0.55 * (t * 5.0).clamp(0.0, 1.0), 1.7),
        AnimalAction::Run => (0.9, 1.5),
        _ => (1.0, 1.0),
    };
    std::array::from_fn(|i| {
        if i == 0 {
            return Turn::default();
        }
        let at = place(i, t * hurry, wide);
        let way = place(i, t * hurry + 0.04, wide) - at;
        // It faces where it flies, but keeps its feet down.
        let flat = way.with_y(way.y * 0.4).normalize_or(Vec3::Z);
        let up = (Vec3::Y - flat * flat.y).normalize_or(Vec3::Y);
        let hum = wave(t, 0.05, i as f32 * 0.013);
        Turn {
            rot: aim(up, flat) * Quat::from_rotation_z(0.28 * hum),
            shift: at + Vec3::Y * 0.006 * hum,
            scale: Vec3::ONE,
        }
    })
}
