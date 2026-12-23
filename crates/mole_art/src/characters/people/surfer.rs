//! The surfer: a beanpole under a haystack.

use super::*;

pub const SURFER: Rig = Rig {
    waist: vec3(0.0, 0.86, 0.0),
    neck: vec3(0.0, 1.43, 0.03),
    eyes: vec3(0.082, 1.660, 0.155),
    shoulder: vec3(0.205, 1.30, 0.0),
    arm: (0.32, 0.33),
    hip: vec3(0.100, 0.82, 0.0),
    ankle: 0.07,
    cuff: 0.08,
    sole: (0.24, 0.10),
    tool: vec3(-0.205, 0.65, 0.0),
    sway: ("hair", HEAD, vec3(0.0, 1.76, -0.02)),
    extra: ("brows", HEAD, vec3(0.0, 1.75, 0.16)),
    mouth: vec3(0.005, 1.520, 0.18),
    ear: vec3(0.20, 1.62, 0.02),
    crown: vec3(0.15, 1.86, 0.08),
    clear: 0.0,
    belly: 0.28,
    back: 0.205,
};

pub fn surfer() -> Mesh {
    let rig = &SURFER;
    let mut m = Mesh::new();
    let skin = pal::SKIN_TAN;
    let shirt = pal::DOOR_RED;
    let shorts = pal::PIPE_WATER;
    let trunk = refine(
        &[
            [0.72, 0.08, 0.08, 0.0, 0.0],
            [0.76, 0.170, 0.150, 0.0, 0.0],
            [0.90, 0.152, 0.132, 0.0, 0.015],
            [1.08, 0.165, 0.135, 0.0, 0.01],
            [1.25, 0.175, 0.120, 0.0, 0.0],
            [1.35, 0.10, 0.085, 0.0, 0.0],
            [1.41, 0.05, 0.05, 0.0, 0.02],
        ],
        8,
    );
    let mut chest = Mesh::new();
    chest.loft(&trunk, 12, paint(skin).joint(BODY), &|r, _| {
        if r <= 1 { shorts } else { skin }
    });
    m.append(&chest);
    band(
        &mut m,
        [0.885, 0.166, 0.146, 0.0, 0.012],
        0.045,
        cloth(pal::TRIM_CREAM).joint(BODY),
    );
    m.patch(
        &chest,
        vec3(0.0, 0.97, 0.0),
        Vec3::NEG_Z,
        (1, 6),
        (0.004, 0.002),
        paint(skin.shade(0.7)).joint(BODY),
        &|p| p * 0.016,
    );
    // The shirt never meets in front.
    let mut coat = Mesh::new();
    coat.coat(
        &[
            [0.76, 0.275, 0.235, 0.0, -0.01],
            [0.95, 0.230, 0.195, 0.0, -0.005],
            [1.15, 0.212, 0.172, 0.0, 0.0],
            [1.29, 0.190, 0.150, 0.0, 0.0],
            [1.385, 0.105, 0.100, 0.0, 0.0],
        ],
        open_front(0.62),
        0.024,
        11,
        cloth(shirt).joint(BODY),
        &|_, _| shirt,
    );
    m.append(&coat);
    spots(
        &mut m,
        &coat,
        &[
            (0.95, 0.88, 0.044),
            (-1.00, 0.98, 0.046),
            (-0.90, 0.80, 0.032),
            (1.10, 1.10, 0.040),
            (2.2, 0.90, 0.050),
            (3.0, 1.12, 0.050),
            (-2.3, 0.86, 0.048),
            (3.5, 0.86, 0.040),
        ],
        cloth(pal::WALL_BUTTER).joint(BODY),
    );
    // A string of shells.
    let shells: Vec<Vec3> = (0..8)
        .map(|j| {
            let (s, c) = (TAU * j as f32 / 8.0).sin_cos();
            vec3(0.092 * c, 1.355 - 0.045 * s, 0.015 + 0.105 * s)
        })
        .collect();
    m.hoop(&shells, 0.017, 4, shiny(pal::BONE).joint(BODY));

    m.limb(
        &[
            (vec3(0.0, 1.36, 0.0), 0.056),
            (vec3(0.0, 1.53, 0.02), 0.054),
        ],
        7,
        paint(skin.shade(0.92)).joint(HEAD),
    );
    face(
        &mut m,
        rig,
        Face {
            middle: vec3(0.0, 1.625, 0.035),
            r: vec3(0.150, 0.205, 0.152),
            jowl: 0.14,
            skew: 0.03,
            skin,
            blush: 0.7,
            nose: &[
                (vec3(0.0, 1.655, 0.165), 0.026),
                (vec3(0.0, 1.590, 0.225), 0.042),
                (vec3(0.0, 1.570, 0.238), 0.040),
            ],
            mouth: Mouth {
                half: 0.080,
                tall: 0.032,
                smile: 0.026,
                lip: skin.mix(pal::BLUSH, 0.6),
                teeth: &[
                    (-0.36, 0.030, 0.024, true),
                    (0.0, 0.032, 0.028, true),
                    (0.36, 0.030, 0.024, true),
                ],
            },
        },
    );
    // Sun cream on the nose.
    m.ball(
        vec3(0.0, 1.592, 0.228),
        vec3(0.052, 0.026, 0.050),
        Quat::from_rotation_x(-0.5),
        4,
        paint(pal::EYE_WHITE).joint(HEAD),
    );
    eyes(
        &mut m,
        rig,
        Eyes {
            r: [0.066, 0.070],
            pupil: 0.46,
            look: vec2(0.0, 0.02),
            cross: 0.06,
            lid: skin.mix(pal::BLUSH, 0.25),
            open: 0.28,
            bags: false,
        },
    );
    let hair = fur(pal::HAY);
    brows(
        &mut m,
        vec3(0.085, 1.742, 0.185),
        0.056,
        0.017,
        [-0.12, 0.3],
        fur(pal::HAY.shade(0.75)).joint(EXTRA),
    );
    // Shaggy hair to the shoulders, thicker than he is.
    m.ball(
        vec3(0.0, 1.76, -0.02),
        vec3(0.215, 0.165, 0.200),
        Quat::IDENTITY,
        7,
        hair.joint(HEAD),
    );
    for (a, long, r) in [
        (0.62f32, 0.20, 0.058),
        (1.15, 0.34, 0.072),
        (1.75, 0.36, 0.078),
        (2.35, 0.38, 0.080),
        (3.00, 0.40, 0.085),
        (3.70, 0.36, 0.080),
        (4.40, 0.40, 0.078),
        (5.00, 0.32, 0.074),
        (5.55, 0.24, 0.060),
    ] {
        let out = vec3(a.sin(), 0.0, a.cos());
        let top = vec3(0.0, 1.80, -0.02);
        m.limb(
            &[
                (top + out * 0.12, r * 0.8),
                (top + out * 0.205 - Vec3::Y * 0.10, r),
                (top + out * 0.225 - Vec3::Y * (long * 0.75), r * 0.85),
                (top + out * 0.285 - Vec3::Y * long, 0.005),
            ],
            5,
            hair.joint(SWAY)
                .color(pal::HAY.shade(if (a as u32).is_multiple_of(2) {
                    0.9
                } else {
                    1.0
                })),
        );
    }
    for (x, y) in [(-0.10f32, 1.73), (0.02, 1.77)] {
        m.limb(
            &[
                (vec3(x + 0.05, 1.87, 0.08), 0.050),
                (vec3(x, 1.83, 0.175), 0.042),
                (vec3(x - 0.05, y, 0.20), 0.005),
            ],
            5,
            hair.joint(SWAY),
        );
    }
    contact(&mut m, 0.4);

    limbs(
        &mut m,
        rig,
        &Limbs {
            sleeve: Sleeve {
                r: (0.076, 0.078, 0.080),
                long: 0.10,
                cloth: cloth(shirt),
                cuff: shirt.shade(0.85),
                skin: paint(skin),
                wrist: 0.038,
            },
            stripe: shirt,
            hand: 0.98,
            leg: (0.068, 0.046),
            trousers: paint(skin),
            bands: [skin; 4],
            shoe: paint(skin),
            sole: &[
                (-0.11, 0.0, 0.03),
                (-0.10, 0.050, 0.075),
                (-0.02, 0.066, 0.115),
                (0.08, 0.080, 0.080),
                (0.18, 0.090, 0.060),
                (0.215, 0.0, 0.03),
            ],
        },
    );
    tubes(
        &mut m,
        rig,
        LEG,
        &[(0.485, 0.07), (0.48, 0.128), (0.53, 0.130), (0.86, 0.075)],
        cloth(shorts),
        pal::TRIM_CREAM,
    );
    for i in 0..2 {
        toes(&mut m, rig, i, 0.205, skin);
    }
    m
}
