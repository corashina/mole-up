//! Your son: a stick with a cap on backwards, in a scarf that was knitted for somebody larger.

use super::*;

pub const SON: Rig = Rig {
    waist: vec3(0.0, 0.46, 0.0),
    neck: vec3(0.0, 0.82, 0.01),
    eyes: vec3(0.080, 1.050, 0.140),
    shoulder: vec3(0.135, 0.735, 0.0),
    arm: (0.20, 0.20),
    hip: vec3(0.072, 0.43, 0.0),
    ankle: 0.08,
    cuff: 0.11,
    sole: (0.22, 0.11),
    tool: vec3(-0.135, 0.335, 0.0),
    sway: ("scarf", BODY, vec3(0.0, 0.80, -0.08)),
    extra: ("brows", HEAD, vec3(0.0, 1.14, 0.16)),
    mouth: vec3(0.0, 0.925, 0.165),
    ear: vec3(0.200, 1.02, 0.01),
    crown: vec3(0.12, 1.23, 0.02),
    clear: 0.0,
    belly: 0.27,
    back: 0.20,
};

pub fn son() -> Mesh {
    let rig = &SON;
    let mut m = Mesh::new();
    let skin = pal::SKIN_PEACH;
    let shorts = pal::TRIM_CREAM;
    let trunk = [
        [0.35, 0.06, 0.06, 0.0, 0.0],
        [0.38, 0.128, 0.115, 0.0, 0.0],
        [0.47, 0.124, 0.112, 0.0, 0.0],
        [0.57, 0.120, 0.106, 0.0, 0.005],
        [0.67, 0.124, 0.100, 0.0, 0.0],
        [0.76, 0.098, 0.080, 0.0, 0.0],
        [0.82, 0.045, 0.045, 0.0, 0.0],
    ];
    m.loft(&trunk, 12, cloth(shorts).joint(BODY), &|r, q| {
        if r < 2 { shorts } else { shirt(r, q) }
    });
    scarf(
        &mut m,
        [0.795, 0.128, 0.120, 0.0, 0.01],
        0.048,
        &[
            [0.26, 0.0, 0.0, 0.05, -0.165],
            [0.265, 0.078, 0.018, 0.05, -0.165],
            [0.35, 0.080, 0.022, 0.05, -0.165],
            [0.45, 0.078, 0.022, 0.045, -0.160],
            [0.55, 0.074, 0.022, 0.04, -0.150],
            [0.65, 0.070, 0.022, 0.03, -0.145],
            [0.78, 0.055, 0.030, 0.01, -0.105],
        ],
    );

    m.limb(
        &[
            (vec3(0.0, 0.78, 0.0), 0.046),
            (vec3(0.0, 0.92, 0.01), 0.044),
        ],
        6,
        paint(skin.shade(0.92)).joint(HEAD),
    );
    face(
        &mut m,
        rig,
        Face {
            middle: vec3(0.0, 1.025, 0.02),
            r: vec3(0.162, 0.175, 0.160),
            jowl: 0.10,
            skew: 0.03,
            skin,
            blush: 0.8,
            nose: &[
                (vec3(0.0, 1.015, 0.17), 0.024),
                (vec3(0.0, 0.995, 0.215), 0.034),
            ],
            mouth: Mouth {
                half: 0.082,
                tall: 0.034,
                smile: 0.030,
                lip: skin.mix(pal::BLUSH, 0.5),
                teeth: &[(-0.24, 0.034, 0.030, true), (0.24, 0.034, 0.030, true)],
            },
        },
    );
    eyes(
        &mut m,
        rig,
        Eyes {
            r: [0.074, 0.068],
            pupil: 0.52,
            look: vec2(0.0, 0.03),
            cross: 0.06,
            lid: skin.mix(pal::BLUSH, 0.25),
            open: 0.85,
            bags: false,
        },
    );
    let hair = fur(pal::WOOD_DARK);
    brows(
        &mut m,
        vec3(0.082, 1.145, 0.165),
        0.046,
        0.014,
        [0.15, -0.35],
        hair.joint(EXTRA),
    );
    m.ball(
        vec3(0.0, 1.05, -0.03),
        vec3(0.180, 0.140, 0.150),
        Quat::IDENTITY,
        4,
        hair.joint(HEAD),
    );
    // The cap sits the wrong way round, so its peak shades the neck and hair spills out in front.
    let from = m.vertices.len();
    let ring = |y: f32, r: f32| disc(y, r, 0.0, 0.0);
    let cap = cloth(pal::MONEY).joint(HEAD);
    m.loft(
        &[
            ring(1.110, 0.120),
            ring(1.100, 0.186),
            ring(1.160, 0.186),
            ring(1.225, 0.135),
            ring(1.255, 0.0),
        ],
        12,
        cap,
        &|_, _| cap.color,
    );
    m.dome(
        vec3(0.0, 1.105, -0.165),
        vec3(0.140, 0.036, 0.165),
        Quat::from_rotation_x(-0.22),
        1.75,
        (2, 10),
        cap.color(pal::WALL_TEAL),
    );
    m.transform_from(
        from,
        glam::Affine3A::from_translation(vec3(0.0, 1.13, 0.0))
            * glam::Affine3A::from_quat(euler(vec3(-0.14, 0.12, 0.05)))
            * glam::Affine3A::from_translation(vec3(0.0, -1.13, 0.0)),
    );
    for (x, z, to) in [
        (0.06f32, 0.13, vec3(0.05, 0.02, 0.10)),
        (-0.02, 0.14, vec3(-0.05, 0.05, 0.11)),
        (-0.09, 0.11, vec3(-0.08, 0.00, 0.07)),
    ] {
        let root = vec3(x, 1.155, z);
        m.limb(
            &[(root, 0.034), (root + to * 0.6, 0.030), (root + to, 0.005)],
            5,
            hair.joint(HEAD),
        );
    }
    contact(&mut m, 0.45);

    limbs(
        &mut m,
        rig,
        &Limbs {
            sleeve: Sleeve {
                r: (0.054, 0.060, 0.062),
                long: 0.12,
                cloth: cloth(pal::WALL_TEAL),
                cuff: pal::WALL_TEAL.shade(0.8),
                skin: paint(skin),
                wrist: 0.028,
            },
            stripe: pal::WALL_TEAL,
            hand: 0.80,
            leg: (0.050, 0.036),
            trousers: paint(skin),
            bands: [skin; 4],
            shoe: paint(pal::DOOR_RED),
            sole: &[
                (-0.11, 0.0, 0.03),
                (-0.10, 0.060, 0.085),
                (-0.02, 0.076, 0.135),
                (0.07, 0.088, 0.120),
                (0.16, 0.092, 0.098),
                (0.215, 0.060, 0.070),
                (0.23, 0.0, 0.04),
            ],
        },
    );
    tubes(
        &mut m,
        rig,
        LEG,
        &[(0.255, 0.05), (0.25, 0.088), (0.30, 0.088), (0.45, 0.060)],
        cloth(shorts),
        shorts.shade(0.85),
    );
    m
}
