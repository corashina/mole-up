//! A mole at work: hard hat, large hands and no idea where it is.

use super::AnimalAction;
use crate::characters::motion::{key, phase, wave};
use crate::characters::rig::{euler, side, sided};
use crate::characters::shape::{HALF, Ring, Sculpt, toward};
use crate::characters::{Joint, Turn};
use crate::house::kit::noise;
use crate::mesh::{Material, Mesh, Surface};
use crate::palette as pal;
use crate::shader::MAX_JOINTS;
use glam::{Mat3, Quat, Vec3, vec3};
use std::f32::consts::TAU;

const BODY: u8 = 1;
const HEAD: u8 = 2;
const HAT: u8 = 3;
const NOSE: u8 = 4;
const ARM: [u8; 2] = [5, 6];
const LIDS: u8 = 7;

/// Height of a hill. The mole's chest is at the top of it.
pub const HILL: f32 = 0.30;
const NECK: Vec3 = vec3(0.0, 0.46, 0.0);
const SHOULDER: Vec3 = vec3(0.165, 0.40, 0.03);
const CROWN: Vec3 = vec3(0.0, 0.76, -0.01);
const SNOUT: Vec3 = vec3(0.0, 0.585, 0.16);

pub fn joints() -> Vec<Joint> {
    let j = |name, parent, pivot| Joint {
        name,
        parent,
        pivot,
    };
    vec![
        j("root", None, Vec3::ZERO),
        j("body", Some(0), Vec3::Y * 0.1),
        j("head", Some(BODY), NECK),
        j("hat", Some(HEAD), CROWN),
        j("nose", Some(HEAD), SNOUT),
        j("arm_left", Some(BODY), SHOULDER),
        j("arm_right", Some(BODY), sided(SHOULDER, 1)),
        j("eyelids", Some(HEAD), vec3(0.0, 0.66, 0.14)),
    ]
}

#[inline(never)]
pub fn mesh() -> Mesh {
    let fur = pal::MOLE_FUR.mix(pal::MOLE_FUR_LIGHT, 0.35);
    let pale = pal::MOLE_FUR_LIGHT.mix(pal::TRIM_CREAM, 0.25);
    let coat = |j| Surface::new(fur, Material::Fur).joint(j);
    let paint = |c, j| Surface::paint(c).joint(j);
    let shiny = |c, j| Surface::new(c, Material::Shiny).joint(j);
    let mut m = Mesh::new();
    // Chest and belly in one, wide below where the hill hides it.
    let body: [Ring; 6] = [
        [0.06, 0.15, 0.13, 0.0, 0.0],
        [0.20, 0.205, 0.175, 0.0, 0.01],
        [0.32, 0.200, 0.170, 0.0, 0.01],
        [0.43, 0.165, 0.145, 0.0, 0.0],
        [0.51, 0.120, 0.115, 0.0, 0.0],
        [0.54, 0.01, 0.01, 0.0, 0.0],
    ];
    m.loft(&body, 11, coat(BODY), &|r, q| {
        if r < 4 && (2..5).contains(&q) {
            pale
        } else {
            fur
        }
    });
    // An orange vest with bright bands, open in front.
    let vest: [Ring; 4] = [
        [0.17, 0.222, 0.192, 0.0, 0.01],
        [0.26, 0.226, 0.194, 0.0, 0.01],
        [0.32, 0.214, 0.184, 0.0, 0.01],
        [0.44, 0.176, 0.158, 0.0, 0.0],
    ];
    let band = pal::EYE_WHITE;
    let orange = pal::HAZARD.mix(pal::DOOR_RED, 0.3);
    m.coat(
        &vest,
        (TAU * 0.33, TAU * 1.17),
        0.012,
        11,
        Surface::new(orange, Material::Cloth).joint(BODY),
        &|r, _| if r == 1 { band } else { orange },
    );

    // The head: a pear on its side with a long nose.
    m.ball(
        vec3(0.0, 0.625, 0.01),
        vec3(0.165, 0.150, 0.165),
        Quat::IDENTITY,
        6,
        coat(HEAD),
    );
    m.limb(
        &[
            (vec3(0.0, 0.60, 0.05), 0.115),
            (vec3(0.0, 0.585, 0.17), 0.074),
            (vec3(0.0, 0.59, 0.24), 0.045),
        ],
        9,
        paint(pale, NOSE),
    );
    m.ball(
        vec3(0.0, 0.60, 0.285),
        vec3(0.048, 0.040, 0.036),
        Quat::IDENTITY,
        5,
        shiny(pal::MOLE_PINK, NOSE),
    );
    for (i, x) in [(0, 0.1), (1, 0.1)] {
        for (k, up) in [(0, 0.03), (1, -0.015)] {
            let a = sided(vec3(0.045, 0.585, 0.21), i);
            let b = sided(vec3(x + 0.05, 0.585 + up, 0.215 + 0.01 * k as f32), i);
            whisker(&mut m, a, b, paint(pal::HAIR_DARK, NOSE));
        }
    }
    for x in [-0.014f32, 0.015] {
        m.chip(
            vec3(x, 0.533, 0.215),
            vec3(0.026, 0.040, 0.012),
            shiny(pal::BONE, NOSE),
        );
    }
    for i in 0..2 {
        // Thick round glasses make small eyes huge.
        let c = sided(vec3(0.068, 0.668, 0.135), i);
        let out = vec3(0.22 * side(i), 0.05, 1.0).normalize();
        let r = [0.056, 0.050][i];
        m.dome(
            c,
            vec3(r, r * 0.55, r),
            toward(out),
            HALF,
            (3, 10),
            shiny(pal::EYE_WHITE, HEAD),
        );
        // Straight on the eyeball, a little towards the nose.
        let look = (out + vec3(-0.10 * side(i), 0.0, 0.0)).normalize();
        let pupil = c + out * r * 0.46 + vec3(-0.18 * side(i) * r, 0.0, 0.0);
        m.dome(
            pupil,
            vec3(r * 0.42, r * 0.22, r * 0.42),
            toward(look),
            HALF,
            (2, 9),
            shiny(pal::EYE_DARK, HEAD),
        );
        m.dome(
            pupil + look * r * 0.17 + vec3(-0.008, 0.010, 0.0),
            vec3(r * 0.13, r * 0.08, r * 0.13),
            toward(look),
            HALF,
            (1, 5),
            Surface::new(pal::EYE_WHITE, Material::Glow).joint(HEAD),
        );
        let across = Vec3::Y.cross(out).normalize();
        let lid = Quat::from_mat3(&Mat3::from_cols(across, out.cross(across), out));
        let (x, _, z) = crate::mesh::frame(out);
        let rim: Vec<Vec3> = (0..9)
            .map(|k| {
                let (s, co) = (k as f32 * TAU / 9.0).sin_cos();
                c + (x * co + z * s) * (r * 1.06)
            })
            .collect();
        m.hoop(&rim, 0.010, 4, shiny(pal::CABLE_BLACK, HEAD));
        m.dome(
            c - out * 0.004,
            vec3(r, r, r * 0.6) * 1.1,
            lid,
            1.12,
            (2, 9),
            paint(fur.shade(0.85), LIDS),
        );

        // Short arms with hands like shovels.
        let (a, b) = (sided(SHOULDER, i), sided(vec3(0.27, 0.36, 0.15), i));
        m.limb(
            &[(a, 0.062), (a.lerp(b, 0.6), 0.056), (b, 0.048)],
            7,
            coat(ARM[i]),
        );
        let palm = b + sided(vec3(0.015, 0.02, 0.05), i);
        let turn = Quat::from_rotation_y(0.35 * side(i)) * Quat::from_rotation_x(-0.25);
        m.ball(
            palm,
            vec3(0.070, 0.062, 0.034),
            turn,
            4,
            paint(pal::MOLE_PINK, ARM[i]),
        );
        for k in 0..4 {
            let fan = (k as f32 - 1.5) * 0.42;
            let dir = turn * vec3(fan.sin(), fan.cos(), 0.18);
            let from = palm + dir * 0.045;
            m.limb(
                &[
                    (from, 0.019),
                    (from + dir * 0.035, 0.016),
                    (from + dir * 0.075, 0.003),
                ],
                5,
                shiny(pal::CLAW, ARM[i]),
            );
        }
    }
    // A hard hat with a lamp.
    let hat = shiny(pal::PIPE_GAS, HAT);
    let shell = [
        (0.200, 0.700),
        (0.205, 0.712),
        (0.172, 0.718),
        (0.166, 0.775),
        (0.125, 0.835),
        (0.06, 0.862),
        (0.0, 0.866),
    ];
    m.lathe(vec3(0.0, 0.0, -0.01), &shell, 13, hat);
    m.lathe(
        vec3(0.0, 0.0, -0.01),
        &[(0.0, 0.705), (0.200, 0.700)],
        13,
        paint(pal::PIPE_GAS.shade(0.6), HAT),
    );
    m.limb(
        &[
            (vec3(0.0, 0.77, 0.155), 0.012),
            (vec3(0.0, 0.85, 0.09), 0.016),
            (vec3(0.0, 0.88, -0.01), 0.016),
            (vec3(0.0, 0.85, -0.11), 0.016),
            (vec3(0.0, 0.77, -0.175), 0.012),
        ],
        5,
        hat,
    );
    let lamp = vec3(0.0, 0.775, 0.165);
    m.dome(
        lamp,
        vec3(0.045, 0.035, 0.045),
        toward(vec3(0.0, 0.1, 1.0)),
        HALF,
        (2, 9),
        Surface::new(pal::WINDOW_GLOW, Material::Glow).joint(HAT),
    );
    m.ball(
        lamp - Vec3::Z * 0.012,
        vec3(0.055, 0.055, 0.022),
        Quat::IDENTITY,
        4,
        shiny(pal::METAL_DARK, HAT),
    );
    super::shade(&mut m);
    m
}

/// Seen from both sides, four triangles.
fn whisker(m: &mut Mesh, a: Vec3, b: Vec3, s: Surface) {
    let w = Vec3::Y * 0.004;
    m.panel([a - w, b, b, a + w], s);
    m.panel([a + w, b, b, a - w], s);
}

pub fn turns(action: AnimalAction, t: f32) -> [Turn; MAX_JOINTS] {
    let t = t.max(0.0);
    let mut out = [Turn::default(); MAX_JOINTS];
    // How far it is out of the ground, from 0 to 1 and a little more.
    let up;
    let mut lean = Vec3::ZERO;
    let mut head = Vec3::ZERO;
    let mut stretch = 1.0;
    let mut hat = 0.0;
    let mut arms = [Vec3::ZERO; 2];
    let mut lids = key(
        phase(t, 2.7),
        &[
            (0.0, 0.0),
            (0.92, 0.0),
            (0.95, 1.0),
            (0.98, 0.0),
            (1.0, 0.0),
        ],
    );
    let sniff = wave(t, 0.19, 0.0);
    match action {
        AnimalAction::Idle | AnimalAction::Peek | AnimalAction::Eat | AnimalAction::Jump => {
            up = key(
                t,
                &[
                    (0.0, 0.0),
                    (0.12, 0.3),
                    (0.32, 1.18),
                    (0.45, 0.94),
                    (0.58, 1.0),
                    (1e6, 1.0),
                ],
            );
            stretch = 1.0 + 0.5 * (up - 1.0).max(0.0);
            let p = phase(t - 0.6, 3.4);
            // Left, right, and then it greets whoever is there.
            let look = key(
                p,
                &[
                    (0.0, 0.0),
                    (0.08, 0.7),
                    (0.28, 0.6),
                    (0.36, -0.7),
                    (0.56, -0.6),
                    (0.64, 0.0),
                    (1.0, 0.0),
                ],
            );
            let greet = key(
                p,
                &[
                    (0.0, 0.0),
                    (0.62, 0.0),
                    (0.70, 1.0),
                    (0.94, 1.0),
                    (1.0, 0.0),
                ],
            );
            lean.y = 0.35 * look;
            head = vec3(-0.12, 0.65 * look, 0.12 * look);
            arms[0] = vec3(-0.2, 0.0, 0.0);
            arms[1] = vec3(
                -1.2 * greet - 0.2,
                0.0,
                -greet * (0.5 + 0.45 * wave(t, 0.34, 0.0)),
            );
            hat = 0.05 * wave(t, 1.7, 0.0);
        }
        AnimalAction::Dig => {
            // Both hands in turn, and the whole mole with them.
            let a = TAU * phase(t, 0.36);
            up = 0.62 + 0.10 * (2.0 * a).sin();
            lean = vec3(0.28, 0.22 * a.sin(), 0.12 * a.cos());
            head = vec3(0.18, -0.15 * a.sin(), 0.0);
            for (i, arm) in arms.iter_mut().enumerate() {
                let b = a + std::f32::consts::PI * i as f32;
                *arm = vec3(-0.5 + 0.9 * b.sin(), 0.35 * b.cos() * side(i), 0.0);
            }
            hat = 0.12 * (2.0 * a - 0.8).sin();
            lids = 0.35;
        }
        AnimalAction::Walk | AnimalAction::Run => {
            // On its way below the lawn.
            up = -0.25;
        }
        AnimalAction::Startled => {
            up = key(
                t,
                &[
                    (0.0, 1.0),
                    (0.14, 1.45),
                    (0.24, 1.4),
                    (0.46, -0.25),
                    (1e6, -0.25),
                ],
            );
            stretch = 1.0 + 0.25 * (up - 1.0).max(0.0);
            let high = key(t, &[(0.0, 0.0), (0.12, 1.0), (1e6, 1.0)]);
            arms = [0, 1].map(|i| vec3(-0.6, 0.0, 1.7 * side(i)) * high);
            hat = 0.25 * high;
            head.x = -0.25 * high;
            lids = -0.5;
            out[HAT as usize].shift.y = 0.16
                * key(
                    t,
                    &[(0.0, 0.0), (0.2, 1.0), (0.42, 0.6), (0.6, 0.0), (1e6, 0.0)],
                );
        }
    }
    let w = f32::powf(stretch, -0.5);
    out[BODY as usize] = Turn {
        rot: euler(lean),
        // All of it, with the hat, fits under the hill.
        shift: Vec3::Y * 0.66 * (up - 1.0),
        scale: vec3(w, stretch, w),
    };
    out[HEAD as usize].rot = euler(head);
    out[HAT as usize].rot = euler(vec3(hat, 0.0, hat * 0.6));
    out[NOSE as usize].rot = euler(vec3(0.05 * sniff, 0.05 * wave(t, 0.7, 0.0), 0.0));
    out[NOSE as usize].scale = vec3(1.0, 1.0, 1.0 + 0.04 * sniff);
    out[LIDS as usize].rot = Quat::from_rotation_x(lids.clamp(-0.5, 1.0) * 1.3);
    for i in 0..2 {
        out[ARM[i] as usize].rot = euler(arms[i]);
    }
    out
}

/// A molehill on the lawn, 1 m across and [`HILL`] high, with a dent for the mole.
#[inline(never)]
pub fn hill() -> Mesh {
    let mut m = Mesh::new();
    let soil = Surface::new(pal::SOIL_TOPSOIL, Material::Grit);
    let slices: [Ring; 6] = [
        [-0.04, 0.52, 0.50, 0.0, 0.0],
        [0.03, 0.47, 0.45, 0.0, 0.0],
        [0.15, 0.38, 0.36, 0.01, 0.0],
        [0.26, 0.29, 0.27, 0.0, 0.01],
        [HILL, 0.23, 0.22, 0.0, 0.01],
        [0.18, 0.0, 0.0, 0.0, 0.01],
    ];
    m.loft(&slices, 14, soil, &|r, q| {
        let k = 0.86 + 0.22 * noise(19, r as i32, q as i32);
        if r == 4 {
            pal::SOIL_MUD
        } else {
            pal::SOIL_TOPSOIL.shade(k)
        }
    });
    m.bend_from(0, |p| {
        let a = p.z.atan2(p.x);
        let lump = 1.0 + 0.07 * (a * 3.0 + 1.0).sin() + 0.05 * (a * 7.0).sin() * (p.y * 14.0).cos();
        vec3(p.x * lump, p.y * (1.0 + 0.10 * (a * 2.0).cos()), p.z * lump)
    });
    let crumbs: [(f32, f32, f32, f32); 8] = [
        (0.55, 0.02, 0.1, 0.05),
        (-0.42, 0.06, 0.34, 0.07),
        (0.2, 0.05, -0.50, 0.06),
        (-0.55, 0.02, -0.12, 0.045),
        (0.3, 0.17, 0.27, 0.06),
        (-0.26, 0.23, -0.17, 0.055),
        (0.42, 0.03, -0.36, 0.045),
        (0.05, 0.12, 0.44, 0.06),
    ];
    for (i, (x, y, z, r)) in crumbs.into_iter().enumerate() {
        let shade = 0.8 + 0.3 * noise(23, i as i32, 1);
        m.ball(
            vec3(x, y, z),
            vec3(r, r * 0.8, r * 0.9),
            Quat::from_rotation_y(i as f32),
            3,
            soil.color(pal::SOIL_TOPSOIL.shade(shade)),
        );
    }
    // One root and one surprised worm.
    m.limb(
        &[
            (vec3(-0.30, 0.10, 0.20), 0.016),
            (vec3(-0.40, 0.19, 0.27), 0.012),
            (vec3(-0.50, 0.17, 0.30), 0.004),
        ],
        5,
        Surface::wood(pal::ROOT, crate::mesh::Grain::X),
    );
    m.limb(
        &[
            (vec3(0.33, 0.12, 0.12), 0.016),
            (vec3(0.42, 0.20, 0.14), 0.016),
            (vec3(0.45, 0.25, 0.20), 0.015),
            (vec3(0.42, 0.28, 0.25), 0.013),
        ],
        6,
        Surface::paint(pal::WORM),
    );
    m
}
