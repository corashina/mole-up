//! Your grandpa: long and bent like a hook, bald, with a beard that arrives before he does.

use super::*;

pub const GRANDPA: Rig = Rig {
    waist: vec3(0.0, 0.76, 0.0),
    neck: vec3(0.0, 1.19, 0.13),
    eyes: vec3(0.086, 1.420, 0.380),
    shoulder: vec3(0.200, 1.07, 0.02),
    arm: (0.31, 0.32),
    hip: vec3(0.095, 0.70, 0.0),
    ankle: 0.09,
    cuff: 0.13,
    sole: (0.27, 0.13),
    tool: vec3(-0.200, 0.44, 0.02),
    sway: ("scarf", BODY, vec3(0.0, 1.17, -0.10)),
    extra: ("brows", HEAD, vec3(0.0, 1.52, 0.38)),
    mouth: vec3(0.0, 1.285, 0.41),
    ear: vec3(0.195, 1.37, 0.22),
    crown: vec3(0.13, 1.57, 0.27),
    clear: 0.0,
    belly: 0.38,
    back: 0.19,
};

pub fn grandpa() -> Mesh {
    let rig = &GRANDPA;
    let mut m = Mesh::new();
    let skin = pal::SKIN_PEACH;
    let trousers = pal::WOOD_DARK;
    // The hump is the highest place of the back, and the trousers nearly reach it.
    let trunk = refine(
        &[
            [0.60, 0.08, 0.08, 0.0, 0.0],
            [0.64, 0.170, 0.160, 0.0, 0.0],
            [0.80, 0.190, 0.185, 0.0, 0.01],
            [0.95, 0.188, 0.180, 0.0, -0.03],
            [1.08, 0.195, 0.175, 0.0, -0.03],
            [1.18, 0.140, 0.150, 0.0, 0.03],
            [1.24, 0.060, 0.070, 0.0, 0.11],
        ],
        9,
    );
    m.loft(&trunk, 14, cloth(trousers).joint(BODY), &|r, q| {
        if r < 5 {
            trousers
        } else if matches!(q, 2 | 4 | 9 | 11) {
            pal::DOOR_RED
        } else {
            shirt(r, q)
        }
    });
    scarf(
        &mut m,
        [1.165, 0.165, 0.150, 0.0, 0.045],
        0.052,
        &[
            [0.66, 0.0, 0.0, 0.05, -0.215],
            [0.665, 0.090, 0.020, 0.05, -0.215],
            [0.76, 0.092, 0.024, 0.05, -0.215],
            [0.86, 0.088, 0.024, 0.045, -0.225],
            [0.96, 0.084, 0.024, 0.04, -0.235],
            [1.06, 0.078, 0.026, 0.03, -0.225],
            [1.15, 0.060, 0.034, 0.01, -0.140],
        ],
    );

    m.limb(
        &[
            (vec3(0.0, 1.15, 0.05), 0.070),
            (vec3(0.0, 1.27, 0.19), 0.064),
        ],
        6,
        paint(skin.shade(0.94)).joint(HEAD),
    );
    face(
        &mut m,
        rig,
        Face {
            middle: vec3(0.0, 1.385, 0.24),
            r: vec3(0.160, 0.200, 0.170),
            jowl: 0.0,
            skew: -0.03,
            skin,
            blush: 1.0,
            nose: &[
                (vec3(0.0, 1.41, 0.395), 0.030),
                (vec3(0.0, 1.345, 0.485), 0.046),
                (vec3(0.0, 1.305, 0.500), 0.040),
            ],
            mouth: Mouth {
                half: 0.056,
                tall: 0.022,
                smile: 0.014,
                lip: skin.mix(pal::BLUSH, 0.5),
                teeth: &[(-0.2, 0.026, 0.022, true)],
            },
        },
    );
    // One eye for the world and one for the target.
    eyes(
        &mut m,
        rig,
        Eyes {
            r: [0.062, 0.080],
            pupil: 0.46,
            look: vec2(0.0, 0.0),
            cross: 0.08,
            lid: skin.mix(pal::BLUSH, 0.25),
            open: 0.50,
            bags: false,
        },
    );
    let lens: Vec<Vec3> = (0..10)
        .map(|j| {
            let (s, c) = (TAU * j as f32 / 10.0).sin_cos();
            sided(rig.eyes, 1) + vec3(0.094 * c, 0.094 * s, 0.040 + 0.022 * c)
        })
        .collect();
    m.hoop(&lens, 0.013, 4, shiny(pal::PIPE_COPPER).joint(HEAD));
    let white = fur(pal::TRIM_CREAM);
    brows(
        &mut m,
        vec3(0.088, 1.515, 0.400),
        0.062,
        0.026,
        [0.18, -0.12],
        white.joint(EXTRA),
    );
    // Hair grows only where it is not needed: two wings over the ears.
    for i in 0..2 {
        for (out, up, r) in [(0.135f32, 0.125, 0.056), (0.145, 0.020, 0.052)] {
            let root = sided(vec3(0.135, 1.395, 0.165), i);
            let to = vec3(out * side(i), up, -0.045);
            m.limb(
                &[(root, r), (root + to * 0.5, r * 0.95), (root + to, 0.005)],
                6,
                white.joint(HEAD),
            );
        }
    }
    m.loft(
        &[
            [0.930, 0.0, 0.0, 0.03, 0.375],
            [1.000, 0.052, 0.036, 0.015, 0.370],
            [1.110, 0.100, 0.066, 0.0, 0.355],
            [1.215, 0.142, 0.100, 0.0, 0.310],
            [1.290, 0.155, 0.120, 0.0, 0.255],
            [1.330, 0.150, 0.100, 0.0, 0.225],
        ],
        9,
        white.joint(HEAD),
        &|r, q| pal::TRIM_CREAM.shade(if (r + q).is_multiple_of(2) { 1.0 } else { 0.93 }),
    );
    contact(&mut m, 0.5);

    limbs(
        &mut m,
        rig,
        &Limbs {
            sleeve: Sleeve {
                r: (0.070, 0.058, 0.066),
                long: 0.55,
                cloth: cloth(pal::WALL_TEAL),
                cuff: pal::WALL_TEAL.shade(0.8),
                skin: paint(skin),
                wrist: 0.034,
            },
            stripe: pal::WALL_TEAL,
            hand: 1.0,
            leg: (0.088, 0.066),
            trousers: cloth(trousers),
            bands: [trousers; 4],
            shoe: paint(pal::BOOT),
            sole: &[
                (-0.13, 0.0, 0.03),
                (-0.12, 0.066, 0.100),
                (-0.02, 0.082, 0.150),
                (0.08, 0.096, 0.125),
                (0.20, 0.100, 0.110),
                (0.27, 0.060, 0.080),
                (0.285, 0.0, 0.04),
            ],
        },
    );
    m
}
