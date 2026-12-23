//! The dog owner: pink tracksuit, fountain of hair, and a ball for every occasion.

use super::*;

pub const DOG_OWNER: Rig = Rig {
    waist: vec3(0.0, 0.66, 0.0),
    neck: vec3(0.0, 1.17, 0.03),
    eyes: vec3(0.092, 1.425, 0.175),
    shoulder: vec3(0.215, 1.05, 0.0),
    arm: (0.27, 0.28),
    hip: vec3(0.125, 0.62, 0.0),
    ankle: 0.09,
    cuff: 0.13,
    sole: (0.25, 0.13),
    tool: vec3(-0.215, 0.50, 0.0),
    sway: ("ponytail", HEAD, vec3(0.03, 1.62, -0.03)),
    extra: ("thrower", BODY, vec3(0.27, 0.70, -0.06)),
    mouth: vec3(0.0, 1.265, 0.21),
    ear: vec3(0.205, 1.385, 0.02),
    crown: vec3(0.13, 1.60, 0.08),
    clear: 0.0,
    belly: 0.36,
    back: 0.23,
};

pub fn dog_owner() -> Mesh {
    let rig = &DOG_OWNER;
    let mut m = Mesh::new();
    let skin = pal::SKIN_BROWN.mix(pal::SKIN_TAN, 0.25);
    let suit = pal::BLOSSOM;
    let trim = pal::TRIM_CREAM;
    // Narrow shoulders over strong hips.
    let trunk = refine(
        &[
            [0.50, 0.10, 0.10, 0.0, 0.0],
            [0.55, 0.255, 0.240, 0.0, -0.01],
            [0.68, 0.290, 0.270, 0.0, 0.0],
            [0.84, 0.235, 0.235, 0.0, 0.02],
            [0.99, 0.195, 0.175, 0.0, 0.01],
            [1.09, 0.160, 0.125, 0.0, 0.0],
            [1.17, 0.075, 0.07, 0.0, 0.01],
        ],
        9,
    );
    m.loft(&trunk, 14, cloth(suit).joint(BODY), &|r, q| match r {
        3 => trim,
        _ if r > 3 && (3..4).contains(&q) => trim,
        0..=2 => suit.shade(0.88),
        _ => suit,
    });
    band(
        &mut m,
        [0.76, 0.283, 0.265, 0.0, 0.01],
        0.07,
        cloth(suit.shade(0.8)).joint(BODY),
    );
    band(
        &mut m,
        [1.12, 0.130, 0.118, 0.0, 0.01],
        0.09,
        cloth(suit.shade(0.8)).joint(BODY),
    );
    // The lead: a loop around the neck with the hook in front.
    let lead = paint(pal::PIPE_WATER).joint(BODY);
    let loops: Vec<Vec3> = (0..9)
        .map(|j| {
            let (s, c) = (TAU * j as f32 / 9.0).sin_cos();
            vec3(0.165 * c, 1.12 - 0.10 * s, 0.03 + 0.175 * s)
        })
        .collect();
    m.hoop(&loops, 0.022, 5, lead);
    m.limb(
        &[
            (vec3(-0.05, 1.03, 0.20), 0.022),
            (vec3(-0.07, 0.90, 0.255), 0.022),
            (vec3(-0.075, 0.74, 0.300), 0.022),
        ],
        5,
        lead,
    );
    let hook: Vec<Vec3> = (0..6)
        .map(|j| {
            let (s, c) = (TAU * j as f32 / 6.0).sin_cos();
            vec3(-0.075 + 0.036 * c, 0.68 + 0.045 * s, 0.315)
        })
        .collect();
    m.hoop(&hook, 0.013, 4, shiny(pal::PIPE_GAS).joint(BODY));
    // Ball thrower stuck in the waistband.
    let belt = rig.extra.2;
    let cup = belt + vec3(0.25, 0.42, -0.12);
    m.limb(
        &[
            (belt - vec3(0.03, 0.16, -0.05), 0.026),
            (belt + vec3(0.10, 0.18, -0.06), 0.020),
            (cup, 0.022),
        ],
        5,
        shiny(pal::PIPE_WATER).joint(EXTRA),
    );
    m.dome(
        cup + vec3(0.015, 0.05, -0.01),
        Vec3::splat(0.085),
        toward(vec3(0.3, -1.0, -0.1)),
        1.45,
        (2, 9),
        shiny(pal::PIPE_WATER).joint(EXTRA),
    );
    m.ball(
        cup + vec3(0.02, 0.07, -0.01),
        Vec3::splat(0.075),
        Quat::IDENTITY,
        5,
        fur(pal::GRASS_TIP).joint(EXTRA),
    );

    m.limb(
        &[
            (vec3(0.0, 1.11, 0.0), 0.062),
            (vec3(0.0, 1.27, 0.02), 0.058),
        ],
        7,
        paint(skin.shade(0.92)).joint(HEAD),
    );
    face(
        &mut m,
        rig,
        Face {
            middle: vec3(0.0, 1.39, 0.035),
            r: vec3(0.175, 0.200, 0.175),
            jowl: 0.16,
            skew: -0.03,
            skin,
            blush: 0.55,
            nose: &[
                (vec3(0.0, 1.38, 0.19), 0.030),
                (vec3(0.0, 1.345, 0.245), 0.043),
            ],
            mouth: Mouth {
                half: 0.075,
                tall: 0.030,
                smile: 0.016,
                lip: pal::DOOR_RED,
                teeth: &[(-0.18, 0.030, 0.024, true), (0.18, 0.030, 0.024, true)],
            },
        },
    );
    eyes(
        &mut m,
        rig,
        Eyes {
            r: [0.080, 0.074],
            pupil: 0.44,
            look: vec2(0.0, 0.04),
            cross: 0.10,
            lid: pal::WALL_TEAL,
            open: 0.62,
            bags: false,
        },
    );
    let hair = fur(pal::HAIR_GINGER);
    brows(
        &mut m,
        vec3(0.095, 1.530, 0.195),
        0.055,
        0.015,
        [0.25, -0.1],
        hair.joint(HEAD),
    );
    m.ball(
        vec3(0.0, 1.45, -0.04),
        vec3(0.196, 0.185, 0.160),
        Quat::IDENTITY,
        6,
        hair.joint(HEAD),
    );
    m.ball(
        vec3(0.0, 1.555, 0.04),
        vec3(0.170, 0.075, 0.150),
        Quat::IDENTITY,
        4,
        hair.joint(HEAD),
    );
    // Sweatband.
    let from = m.vertices.len();
    band(
        &mut m,
        [1.525, 0.186, 0.196, 0.0, 0.015],
        0.055,
        cloth(pal::WALL_MINT).joint(HEAD),
    );
    m.bend_from(from, |p| p + Vec3::Y * (0.15 * (p.z - 0.10)));
    // Hair shoots up and falls down on one side.
    band(
        &mut m,
        [1.645, 0.062, 0.062, 0.03, -0.03],
        0.05,
        cloth(pal::WALL_MINT).joint(SWAY),
    );
    let gush = |x: f32, y: f32, z: f32, r: f32| (vec3(x, y, z), r);
    m.limb(
        &[
            gush(0.03, 1.62, -0.03, 0.050),
            gush(0.05, 1.73, -0.04, 0.085),
            gush(-0.05, 1.80, -0.06, 0.100),
            gush(-0.19, 1.76, -0.08, 0.090),
            gush(-0.27, 1.62, -0.09, 0.065),
            gush(-0.28, 1.50, -0.09, 0.005),
        ],
        8,
        hair.joint(SWAY),
    );
    m.limb(
        &[
            gush(0.06, 1.70, -0.04, 0.060),
            gush(0.17, 1.78, -0.05, 0.058),
            gush(0.25, 1.71, -0.06, 0.005),
        ],
        6,
        hair.joint(SWAY),
    );
    contact(&mut m, 0.5);

    limbs(
        &mut m,
        rig,
        &Limbs {
            sleeve: Sleeve {
                r: (0.080, 0.070, 0.078),
                long: 0.58,
                cloth: cloth(suit),
                cuff: suit.shade(0.8),
                skin: paint(skin),
                wrist: 0.038,
            },
            stripe: suit,
            hand: 0.98,
            leg: (0.125, 0.075),
            trousers: cloth(suit.shade(0.88)),
            bands: [suit.shade(0.88); 4],
            shoe: paint(pal::EYE_WHITE),
            sole: &[
                (-0.14, 0.0, 0.03),
                (-0.13, 0.075, 0.09),
                (-0.03, 0.098, 0.155),
                (0.07, 0.105, 0.150),
                (0.17, 0.110, 0.110),
                (0.24, 0.078, 0.080),
                (0.262, 0.0, 0.04),
            ],
        },
    );
    tubes(
        &mut m,
        rig,
        LEG,
        &[(0.135, 0.06), (0.13, 0.086), (0.175, 0.090), (0.19, 0.07)],
        cloth(suit.shade(0.8)),
        suit.shade(0.8),
    );
    // Side stripes, and laces.
    for i in 0..2 {
        let sx = side(i);
        let (h, f) = (sided(rig.hip, i), rig.foot(i));
        m.limb(
            &[
                (h + vec3(0.115 * sx, -0.02, 0.0), 0.020),
                (f + vec3(0.075 * sx, 0.10, 0.0), 0.016),
            ],
            4,
            cloth(trim).joint(LEG[i]),
        );
        for (z, y) in [(0.06f32, 0.150), (0.115, 0.133)] {
            m.limb(
                &[
                    (f.with_y(y) + vec3(-0.055, -0.008, z), 0.014),
                    (f.with_y(y) + vec3(0.055, -0.008, z), 0.014),
                ],
                4,
                paint(pal::PIPE_WATER).joint(FOOT[i]),
            );
        }
    }
    m
}
