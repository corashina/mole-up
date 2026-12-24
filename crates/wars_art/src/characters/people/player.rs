//! You, as you see yourself when something throws you across the garden: the teal sleeves and the
//! watch from your own hands, jeans, and hair that nobody combed for this fight.

use super::*;

pub const PLAYER: Rig = Rig {
    waist: vec3(0.0, 0.72, 0.0),
    neck: vec3(0.0, 1.27, 0.02),
    eyes: vec3(0.086, 1.525, 0.168),
    shoulder: vec3(0.225, 1.165, 0.0),
    arm: (0.28, 0.29),
    hip: vec3(0.105, 0.68, 0.0),
    ankle: 0.09,
    cuff: 0.12,
    sole: (0.25, 0.12),
    tool: vec3(-0.225, 0.595, 0.0),
    sway: ("tuft", HEAD, vec3(0.0, 1.66, 0.0)),
    extra: ("brows", HEAD, vec3(0.0, 1.62, 0.17)),
    mouth: vec3(0.0, 1.385, 0.19),
    ear: vec3(0.205, 1.49, 0.02),
    crown: vec3(0.14, 1.70, 0.06),
    clear: 0.0,
    belly: 0.32,
    back: 0.21,
};

pub fn player() -> Mesh {
    let rig = &PLAYER;
    let mut m = Mesh::new();
    let skin = pal::SKIN_PEACH;
    let (shirt, dark) = (pal::WALL_TEAL, pal::WALL_TEAL.shade(1.12));
    let jeans = pal::METAL_DARK.mix(pal::PIPE_WATER, 0.45);
    let trunk = refine(
        &[
            [0.60, 0.08, 0.08, 0.0, 0.0],
            [0.64, 0.190, 0.165, 0.0, 0.0],
            [0.76, 0.196, 0.165, 0.0, 0.01],
            [0.92, 0.200, 0.165, 0.0, 0.015],
            [1.10, 0.208, 0.150, 0.0, 0.0],
            [1.22, 0.125, 0.105, 0.0, 0.0],
            [1.28, 0.06, 0.06, 0.0, 0.015],
        ],
        8,
    );
    // The same large checks as on the sleeves of your hands.
    let mut body = Mesh::new();
    body.loft(&trunk, 16, cloth(shirt).joint(BODY), &|r, q| {
        if r < 2 {
            jeans
        } else if (r + q / 2).is_multiple_of(2) {
            shirt
        } else {
            dark
        }
    });
    m.append(&body);
    // The shirt hangs over a belt that is not needed.
    band(
        &mut m,
        [0.745, 0.206, 0.176, 0.0, 0.01],
        0.05,
        cloth(shirt.shade(0.85)).joint(BODY),
    );
    band(
        &mut m,
        [1.235, 0.118, 0.102, 0.0, 0.01],
        0.05,
        cloth(shirt.shade(0.85)).joint(BODY),
    );
    for y in [0.86f32, 0.97, 1.08] {
        m.patch(
            &body,
            vec3(0.0, y, 0.0),
            Vec3::NEG_Z,
            (1, 6),
            (0.006, 0.004),
            paint(pal::TRIM_CREAM).joint(BODY),
            &|p| p * 0.015,
        );
    }

    m.limb(
        &[
            (vec3(0.0, 1.23, 0.0), 0.062),
            (vec3(0.0, 1.38, 0.015), 0.060),
        ],
        7,
        paint(skin.shade(0.92)).joint(HEAD),
    );
    face(
        &mut m,
        rig,
        Face {
            middle: vec3(0.0, 1.495, 0.03),
            r: vec3(0.180, 0.200, 0.172),
            jowl: 0.14,
            skew: 0.02,
            skin,
            blush: 0.6,
            nose: &[
                (vec3(0.0, 1.505, 0.185), 0.026),
                (vec3(0.0, 1.462, 0.235), 0.040),
            ],
            mouth: Mouth {
                half: 0.075,
                tall: 0.032,
                smile: 0.018,
                lip: skin.mix(pal::BLUSH, 0.5),
                teeth: &[(-0.2, 0.032, 0.024, true), (0.2, 0.032, 0.024, true)],
            },
        },
    );
    eyes(
        &mut m,
        rig,
        Eyes {
            r: [0.072, 0.076],
            pupil: 0.48,
            look: vec2(0.0, 0.0),
            cross: 0.08,
            lid: skin.mix(pal::BLUSH, 0.25),
            open: 0.70,
            bags: false,
        },
    );
    let hair = fur(pal::WOOD_DARK);
    brows(
        &mut m,
        vec3(0.088, 1.618, 0.188),
        0.054,
        0.018,
        [0.18, -0.10],
        hair.joint(EXTRA),
    );
    m.ball(
        vec3(0.0, 1.57, -0.035),
        vec3(0.196, 0.165, 0.172),
        Quat::IDENTITY,
        6,
        hair.joint(HEAD),
    );
    for i in 0..2 {
        m.ball(
            vec3(0.175 * side(i), 1.535, 0.03),
            vec3(0.028, 0.070, 0.050),
            Quat::IDENTITY,
            3,
            hair.joint(HEAD),
        );
    }
    // Each tuft wants to go somewhere else.
    for (root, to, r) in [
        (vec3(0.09, 1.69, 0.06), vec3(0.10, 0.06, 0.09), 0.056),
        (vec3(0.02, 1.71, 0.07), vec3(-0.02, 0.10, 0.12), 0.062),
        (vec3(-0.07, 1.70, 0.06), vec3(-0.11, 0.05, 0.08), 0.054),
        (vec3(0.05, 1.71, -0.04), vec3(0.05, 0.12, -0.05), 0.058),
        (vec3(-0.05, 1.71, -0.05), vec3(-0.06, 0.10, -0.08), 0.056),
        (vec3(0.0, 1.66, -0.13), vec3(0.02, 0.05, -0.12), 0.060),
    ] {
        m.limb(
            &[(root, r), (root + to * 0.55, r * 0.8), (root + to, 0.005)],
            5,
            hair.joint(SWAY),
        );
    }
    contact(&mut m, 0.45);

    limbs(
        &mut m,
        rig,
        &Limbs {
            sleeve: Sleeve {
                r: (0.084, 0.076, 0.078),
                long: 0.34,
                cloth: cloth(shirt),
                cuff: dark,
                skin: paint(skin),
                wrist: 0.040,
            },
            stripe: dark,
            hand: 1.0,
            leg: (0.112, 0.074),
            trousers: cloth(jeans),
            bands: [jeans; 4],
            shoe: paint(pal::EYE_WHITE),
            sole: &[
                (-0.12, 0.0, 0.03),
                (-0.11, 0.070, 0.090),
                (-0.02, 0.088, 0.145),
                (0.08, 0.098, 0.130),
                (0.17, 0.102, 0.105),
                (0.235, 0.070, 0.075),
                (0.25, 0.0, 0.04),
            ],
        },
    );
    // Turned up at the ankles.
    tubes(
        &mut m,
        rig,
        LEG,
        &[(0.135, 0.06), (0.13, 0.090), (0.185, 0.094), (0.20, 0.07)],
        cloth(jeans.shade(1.2)),
        jeans.shade(1.2),
    );
    for (i, foot) in FOOT.into_iter().enumerate() {
        let f = rig.foot(i).with_y(0.0);
        for (z, y) in [(0.06f32, 0.142), (0.115, 0.128)] {
            m.limb(
                &[
                    (f + vec3(-0.05, y - 0.008, z), 0.013),
                    (f + vec3(0.05, y - 0.008, z), 0.013),
                ],
                4,
                paint(pal::DOOR_RED).joint(foot),
            );
        }
    }
    // The watch from your left hand.
    let wrist = rig.elbow(0) - Vec3::Y * (rig.arm.1 * 0.62);
    m.limb(
        &[
            (wrist + Vec3::Y * 0.014, 0.050),
            (wrist - Vec3::Y * 0.014, 0.050),
        ],
        8,
        cloth(pal::WOOD_DARK).joint(FORE[0]),
    );
    m.dome(
        wrist + Vec3::X * 0.045,
        vec3(0.030, 0.014, 0.030),
        toward(Vec3::X),
        HALF,
        (2, 8),
        shiny(pal::MONEY).joint(FORE[0]),
    );
    m
}
