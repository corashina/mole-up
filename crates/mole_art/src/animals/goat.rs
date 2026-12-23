//! A goat that has never met a fence it did not like to eat.

use crate::characters::dog::Build;
use crate::characters::shape::{HALF, Ring, Sculpt, toward};
use crate::mesh::{Material, Mesh, Surface};
use crate::palette as pal;
use glam::{Affine3A, Quat, Vec3, vec3};
use std::f32::consts::{FRAC_PI_2, PI};

const BODY: u8 = 1;
const HEAD: u8 = 2;
const LIDS: u8 = 3;
const JAW: u8 = 4;
const EAR: [u8; 2] = [5, 6];
const TAIL: u8 = 7;
const LEG: [u8; 4] = [8, 9, 10, 11];
const HOOF: [u8; 4] = [12, 13, 14, 15];

pub const GOAT: Build = Build {
    middle: vec3(0.0, 0.58, 0.0),
    neck: vec3(0.0, 0.74, 0.32),
    eyes: vec3(0.078, 1.045, 0.50),
    hinge: vec3(0.0, 0.915, 0.52),
    ears: vec3(0.10, 1.075, 0.42),
    rump: vec3(0.0, 0.76, -0.40),
    hips: [vec3(0.125, 0.46, 0.22), vec3(0.125, 0.47, -0.27)],
    ankle: 0.10,
    sole: (0.055, 0.05),
};
pub const MOUTH: Vec3 = vec3(0.0, 0.925, 0.71);

#[inline(never)]
pub fn mesh() -> Mesh {
    let wool = pal::TRIM_CREAM;
    let brown = pal::WOOD_DARK.mix(pal::HAIR_DARK, 0.25);
    let coat = |j| Surface::new(wool, Material::Fur).joint(j);
    let paint = |c, j| Surface::paint(c).joint(j);
    let shiny = |c, j| Surface::new(c, Material::Shiny).joint(j);
    let mut m = Mesh::new();

    // Slices from the back to the front, turned like the dog's.
    let slices: [Ring; 8] = [
        [-0.44, 0.01, 0.01, 0.0, -0.66],
        [-0.40, 0.13, 0.14, 0.0, -0.64],
        [-0.27, 0.195, 0.205, 0.0, -0.61],
        [-0.02, 0.215, 0.225, 0.0, -0.585],
        [0.20, 0.200, 0.215, 0.0, -0.60],
        [0.33, 0.150, 0.180, 0.0, -0.635],
        [0.39, 0.075, 0.095, 0.0, -0.66],
        [0.41, 0.01, 0.01, 0.0, -0.66],
    ];
    let mut barrel = Mesh::new();
    // A brown saddle, a little off centre.
    barrel.loft(&slices, 13, coat(BODY), &|r, q| match (r, q) {
        (2, 8..12) | (3, 7..12) => brown,
        (_, 2..5) => wool.shade(0.88),
        _ => wool,
    });
    barrel.transform_from(0, Affine3A::from_rotation_x(FRAC_PI_2));
    m.append(&barrel);
    // Tufts below the belly and on the chest.
    for (x, y, z, r) in [
        (0.07, 0.42, 0.10, 0.075),
        (-0.06, 0.41, -0.05, 0.08),
        (0.05, 0.43, -0.18, 0.07),
        (0.0, 0.56, 0.36, 0.085),
    ] {
        m.limb(
            &[(vec3(x, y + 0.05, z), r), (vec3(x, y - r, z - 0.02), 0.004)],
            6,
            coat(BODY),
        );
    }
    let neck = [
        (vec3(0.0, 0.66, 0.25), 0.150),
        (vec3(0.0, 0.84, 0.35), 0.112),
        (vec3(0.0, 0.99, 0.42), 0.098),
    ];
    m.limb(&neck, 9, coat(HEAD));
    // A collar with a bell.
    let ring: Vec<Vec3> = (0..10)
        .map(|i| {
            let (s, c) = (i as f32 * PI / 5.0).sin_cos();
            vec3(0.0, 0.80, 0.33) + Quat::from_rotation_x(0.5) * vec3(0.133 * c, 0.0, 0.133 * s)
        })
        .collect();
    m.hoop(&ring, 0.019, 4, paint(pal::WALL_CORAL, HEAD));
    m.lathe(
        vec3(0.0, 0.665, 0.455),
        &[
            (0.0, 0.0),
            (0.045, 0.002),
            (0.04, 0.03),
            (0.026, 0.07),
            (0.0, 0.08),
        ],
        7,
        shiny(pal::PIPE_GAS, HEAD),
    );

    // A long face, with a brown stripe over each eye.
    let face: [Ring; 7] = [
        [-0.15, 0.01, 0.01, 0.0, -0.955],
        [-0.12, 0.070, 0.058, 0.0, -0.955],
        [-0.03, 0.074, 0.064, 0.0, -0.965],
        [0.08, 0.090, 0.085, 0.0, -0.995],
        [0.19, 0.112, 0.112, 0.0, -1.035],
        [0.27, 0.095, 0.100, 0.0, -1.045],
        [0.33, 0.01, 0.01, 0.0, -1.03],
    ];
    let mut head = Mesh::new();
    head.loft(&face, 11, coat(HEAD), &|r, q| match (r, q) {
        (0..=1, _) => pal::BLUSH.mix(wool, 0.62),
        (3..=4, 6 | 10) => brown,
        _ => wool,
    });
    // The nose points forward and a little down.
    head.transform_from(
        0,
        Affine3A::from_translation(vec3(0.0, 0.0, 0.58))
            * Affine3A::from_rotation_x(FRAC_PI_2)
            * Affine3A::from_scale(vec3(1.0, -1.0, 1.0)),
    );
    m.append(&head);
    for i in 0..2 {
        let side = 1.0 - 2.0 * i as f32;
        let flip = vec3(side, 1.0, 1.0);
        m.dome(
            vec3(0.026, 0.985, 0.722) * flip,
            vec3(0.016, 0.006, 0.011),
            toward(vec3(side * 0.4, 0.3, 1.0)),
            HALF,
            (1, 6),
            paint(pal::ROOF_PLUM, HEAD),
        );
        let c = GOAT.eyes * flip;
        // Eyes that look apart, with a flat pupil.
        let r = [0.052, 0.046][i];
        let out = vec3(side * 0.75, 0.12, 0.75).normalize();
        m.dome(
            c,
            Vec3::splat(r),
            toward(out),
            1.7,
            (3, 9),
            shiny(pal::WINDOW_GLOW.mix(pal::EYE_WHITE, 0.45), HEAD),
        );
        let along = Vec3::Y.cross(out).normalize();
        let up = out.cross(along);
        let p = |a: f32, b: f32| c + (out + along * a + up * b).normalize() * r * 1.03;
        let (w, h) = (0.42, 0.13);
        m.panel(
            [p(-w, -h), p(w, -h), p(w, h), p(-w, h)],
            shiny(pal::EYE_DARK, HEAD),
        );
        m.dome(
            c,
            Vec3::splat(r * 1.15),
            Quat::from_rotation_z(-0.3 * side) * Quat::from_rotation_x(-0.35),
            1.45,
            (2, 9),
            paint(brown.mix(wool, 0.35), LIDS),
        );

        // Horns with rings, curved back.
        let horn = |t: f32| {
            vec3(
                side * (0.045 + 0.075 * t),
                1.12 + 0.24 * (t * 1.9).sin(),
                0.44 - 0.27 * t * t,
            )
        };
        let path: Vec<(Vec3, f32)> = (0..6)
            .map(|k| (horn(k as f32 / 5.0), 0.034 * (1.0 - k as f32 / 5.2)))
            .collect();
        m.limb_painted(
            &path,
            7,
            Surface::new(pal::ROOT, Material::Shiny).joint(HEAD),
            &|k| {
                if k % 2 == 0 {
                    pal::ROOT
                } else {
                    pal::ROOT.shade(0.74)
                }
            },
        );

        // Ears that stand out to the side.
        let at = GOAT.ears * flip;
        let ring =
            |t: f32, w: f32, d: f32| -> Ring { [-0.20 * t, d, w, 0.0, 0.03 * (t * PI).sin()] };
        let ear = [
            ring(1.05, 0.0, 0.0),
            ring(0.9, 0.028, 0.009),
            ring(0.5, 0.048, 0.012),
            ring(0.1, 0.028, 0.012),
            ring(-0.1, 0.0, 0.0),
        ];
        let mut flap = Mesh::new();
        flap.loft(&ear, 6, coat(EAR[i]), &|_, q| {
            if q == 1 || q == 4 {
                pal::BLUSH.mix(wool, 0.5)
            } else {
                wool
            }
        });
        let hang = Quat::from_rotation_z(1.15 * side);
        m.append_at(&flap, Affine3A::from_rotation_translation(hang, at));
    }
    // A fringe between the horns.
    m.limb(
        &[
            (vec3(0.0, 1.13, 0.43), 0.055),
            (vec3(0.02, 1.115, 0.50), 0.045),
            (vec3(0.03, 1.07, 0.55), 0.004),
        ],
        6,
        Surface::new(brown, Material::Fur).joint(HEAD),
    );
    // Lower jaw, two teeth and the beard.
    m.ball(
        vec3(0.0, 0.905, 0.615),
        vec3(0.058, 0.026, 0.095),
        Quat::from_rotation_x(-0.05),
        5,
        paint(wool.shade(0.9), JAW),
    );
    for x in [-0.016f32, 0.018] {
        m.chip(
            vec3(x, 0.935, 0.697),
            vec3(0.028, 0.034, 0.012),
            shiny(pal::BONE, JAW),
        );
    }
    m.limb(
        &[
            (vec3(0.0, 0.895, 0.63), 0.045),
            (vec3(0.0, 0.83, 0.64), 0.034),
            (vec3(0.015, 0.735, 0.615), 0.003),
        ],
        6,
        Surface::new(brown, Material::Fur).joint(JAW),
    );
    m.limb(
        &[
            (GOAT.rump - Vec3::Y * 0.02 + Vec3::Z * 0.04, 0.045),
            (GOAT.rump + vec3(0.0, 0.05, -0.05), 0.045),
            (GOAT.rump + vec3(0.0, 0.15, -0.08), 0.004),
        ],
        6,
        coat(TAIL),
    );
    super::shade(&mut m);

    for i in 0..4 {
        let (h, p) = (GOAT.hip(i), GOAT.paw(i));
        let r = if i < 2 { 0.075 } else { 0.092 };
        let path = [
            (h + Vec3::Y * 0.05, r),
            (h.lerp(p, 0.25), r * 0.86),
            (h.lerp(p, 0.6), 0.046),
            (p, 0.040),
        ];
        let sock = |k: usize| if k >= 3 { brown } else { wool };
        m.limb_painted(&path, 7, coat(LEG[i]), &sock);
        let at = p.with_y(0.0);
        let hoof = [
            (0.058, 0.0),
            (0.054, 0.05),
            (0.042, 0.085),
            (0.044, 0.125),
            (0.0, 0.14),
        ];
        m.lathe(at, &hoof, 7, shiny(pal::HAIR_DARK, HOOF[i]));
    }
    m
}
