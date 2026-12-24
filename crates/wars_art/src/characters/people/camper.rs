//! The camper: takes the whole camp along, rolled mat and frying pan included.

use super::*;

pub const CAMPER: Rig = Rig {
    waist: vec3(0.0, 0.56, 0.0),
    neck: vec3(0.0, 1.10, 0.03),
    eyes: vec3(0.092, 1.335, 0.185),
    shoulder: vec3(0.265, 0.98, 0.0),
    arm: (0.25, 0.28),
    hip: vec3(0.125, 0.53, 0.0),
    ankle: 0.08,
    cuff: 0.09,
    sole: (0.24, 0.12),
    tool: vec3(-0.265, 0.45, 0.0),
    sway: ("rucksack", BODY, vec3(0.0, 0.95, -0.22)),
    extra: ("pan", SWAY, vec3(0.35, 0.88, -0.40)),
    mouth: vec3(0.0, 1.195, 0.22),
    ear: vec3(0.215, 1.30, 0.02),
    crown: vec3(0.16, 1.52, 0.10),
    clear: 0.52,
    belly: 0.37,
    back: 0.58,
};

pub fn camper() -> Mesh {
    let rig = &CAMPER;
    let mut m = Mesh::new();
    let skin = pal::SKIN_PEACH.mix(pal::BLUSH, 0.12);
    let shirt = pal::WALL_CORAL;
    let sand = pal::SOIL_SAND;
    let trunk = refine(
        &[
            [0.44, 0.08, 0.08, 0.0, 0.0],
            [0.48, 0.25, 0.235, 0.0, 0.0],
            [0.62, 0.285, 0.280, 0.0, 0.02],
            [0.78, 0.275, 0.270, 0.0, 0.03],
            [0.95, 0.225, 0.190, 0.0, 0.0],
            [1.06, 0.13, 0.12, 0.0, 0.0],
            [1.11, 0.06, 0.06, 0.0, 0.02],
        ],
        9,
    );
    m.loft(&trunk, 14, cloth(shirt).joint(BODY), &|r, q| match r {
        0..=2 => sand,
        _ if q % 3 == 0 => shirt.shade(0.85),
        _ => shirt,
    });
    // Neckerchief with a knot.
    band(
        &mut m,
        [1.06, 0.135, 0.13, 0.0, 0.02],
        0.06,
        cloth(pal::PIPE_GAS).joint(BODY),
    );
    m.limb(
        &[
            (vec3(0.0, 1.05, 0.15), 0.035),
            (vec3(0.03, 0.93, 0.22), 0.012),
        ],
        4,
        cloth(pal::PIPE_GAS).joint(BODY),
    );

    face(
        &mut m,
        rig,
        Face {
            middle: vec3(0.0, 1.30, 0.035),
            r: vec3(0.185, 0.195, 0.180),
            jowl: 0.20,
            skew: 0.0,
            skin,
            blush: 0.8,
            nose: &[
                (vec3(0.0, 1.30, 0.19), 0.036),
                (vec3(0.0, 1.265, 0.255), 0.052),
            ],
            mouth: Mouth {
                half: 0.070,
                tall: 0.026,
                smile: 0.014,
                lip: skin.mix(pal::BLUSH, 0.5),
                teeth: &[(0.0, 0.040, 0.024, true)],
            },
        },
    );
    eyes(
        &mut m,
        rig,
        Eyes {
            r: [0.070, 0.076],
            pupil: 0.42,
            look: vec2(0.0, 0.06),
            cross: 0.10,
            lid: skin.mix(pal::BLUSH, 0.2),
            open: 0.62,
            bags: false,
        },
    );
    let hair = fur(pal::HAIR_DARK).joint(HEAD);
    brows(
        &mut m,
        vec3(0.092, 1.425, 0.205),
        0.055,
        0.017,
        [-0.25, 0.3],
        hair,
    );
    m.ball(
        vec3(0.0, 1.34, -0.04),
        vec3(0.198, 0.165, 0.145),
        Quat::IDENTITY,
        5,
        hair,
    );
    // Wide hat with a pinched top.
    let felt = pal::ROOF_MOSS;
    let from = m.vertices.len();
    let rim = |y: f32, r: f32| disc(y, r, 0.0, 0.03);
    m.loft(
        &[
            rim(1.44, 0.0),
            rim(1.43, 0.17),
            rim(1.425, 0.355),
            rim(1.44, 0.365),
            rim(1.455, 0.345),
            rim(1.46, 0.185),
            rim(1.50, 0.180),
            rim(1.60, 0.165),
            rim(1.68, 0.085),
            rim(1.67, 0.0),
        ],
        14,
        cloth(felt).joint(HEAD),
        &|r, _| match r {
            5 => pal::WOOD_DARK,
            2 | 3 => felt.shade(0.8),
            _ => felt,
        },
    );
    m.bend_from(from, |p| {
        let side = (p.x / 0.36).powi(2);
        let up = (p.y - 1.47).max(0.0);
        vec3(p.x * (1.0 - 1.1 * up), p.y + 0.045 * side, p.z + 0.25 * up)
    });

    // Rucksack, taller than its owner's neck.
    let canvas = pal::ROOF_SEA;
    let sack = cloth(canvas).joint(SWAY);
    let mut pack = |c: Vec3, size: Vec3, bevel: f32, s: Surface| m.block(c, size, bevel, s);
    pack(vec3(0.0, 0.90, -0.395), vec3(0.52, 0.74, 0.31), 0.07, sack);
    pack(
        vec3(0.0, 1.23, -0.40),
        vec3(0.56, 0.16, 0.37),
        0.05,
        cloth(canvas.shade(0.8)).joint(SWAY),
    );
    pack(
        vec3(0.0, 0.76, -0.56),
        vec3(0.34, 0.30, 0.12),
        0.04,
        cloth(canvas.shade(1.15)).joint(SWAY),
    );
    pack(
        vec3(-0.29, 0.76, -0.40),
        vec3(0.11, 0.30, 0.22),
        0.04,
        cloth(canvas.shade(1.15)).joint(SWAY),
    );
    // The mat, with a spiral at each end.
    let mat = cloth(pal::WALL_BUTTER).joint(SWAY);
    let roll = |x: f32, r: f32| (vec3(x, 1.41, -0.42), r);
    m.limb(&[roll(-0.43, 0.105), roll(0.43, 0.105)], 10, mat);
    for sx in [-1.0f32, 1.0] {
        for (r, c) in [
            (0.095, pal::WALL_BUTTER),
            (0.075, pal::WOOD_LIGHT),
            (0.045, pal::WALL_BUTTER),
        ] {
            m.dome(
                vec3(sx * 0.505, 1.41, -0.42) - Vec3::X * sx * r * 0.2,
                vec3(r, 0.03, r),
                toward(Vec3::X * sx),
                HALF,
                (1, 9),
                mat.color(c),
            );
        }
        m.limb(
            &[roll(sx * 0.24, 0.113), roll(sx * 0.29, 0.113)],
            9,
            cloth(pal::WOOD_DARK).joint(SWAY),
        );
        // Straps over the shoulders.
        m.limb(
            &[
                (vec3(sx * 0.16, 0.98, -0.23), 0.030),
                (vec3(sx * 0.165, 1.075, -0.06), 0.034),
                (vec3(sx * 0.17, 1.00, 0.16), 0.034),
                (vec3(sx * 0.18, 0.80, 0.27), 0.032),
                (vec3(sx * 0.27, 0.62, 0.10), 0.028),
            ],
            4,
            cloth(pal::WOOD_DARK).joint(BODY),
        );
    }
    // Frying pan on a string.
    let iron = shiny(pal::METAL_DARK).joint(EXTRA);
    let hook = rig.extra.2;
    m.limb(&[(hook, 0.018), (hook - Vec3::Y * 0.20, 0.018)], 5, iron);
    m.dome(
        hook - Vec3::Y * 0.30,
        vec3(0.125, 0.05, 0.125),
        toward(Vec3::X),
        1.75,
        (3, 11),
        iron,
    );
    contact(&mut m, 0.45);

    let sock = pal::TRIM_CREAM;
    limbs(
        &mut m,
        rig,
        &Limbs {
            sleeve: Sleeve {
                r: (0.088, 0.078, 0.082),
                long: 0.16,
                cloth: cloth(shirt),
                cuff: shirt.shade(0.8),
                skin: paint(skin),
                wrist: 0.046,
            },
            stripe: shirt,
            hand: 1.02,
            leg: (0.070, 0.062),
            trousers: paint(skin),
            bands: [skin, skin, pal::DOOR_RED, sock],
            shoe: cloth(sock),
            sole: &[
                (-0.10, 0.0, 0.05),
                (-0.095, 0.050, 0.10),
                (-0.02, 0.074, 0.15),
                (0.08, 0.080, 0.105),
                (0.19, 0.078, 0.085),
                (0.225, 0.0, 0.05),
            ],
        },
    );
    tubes(
        &mut m,
        rig,
        LEG,
        &[(0.345, 0.08), (0.34, 0.135), (0.37, 0.137), (0.56, 0.09)],
        cloth(sand),
        sand.shade(0.8),
    );
    // Sandals over the socks.
    let hide = paint(pal::WOOD_DARK);
    for (i, joint) in FOOT.into_iter().enumerate() {
        let f = rig.foot(i).with_y(0.0);
        let s = hide.joint(joint);
        m.foot(
            f - Vec3::Y * 0.005,
            &[
                (-0.12, 0.05, 0.03),
                (-0.10, 0.085, 0.032),
                (0.08, 0.10, 0.032),
                (0.20, 0.09, 0.032),
                (0.245, 0.03, 0.03),
            ],
            8,
            s,
            &|_, _| hide.color,
        );
        for (z, y) in [(0.03f32, 0.135), (0.13, 0.098)] {
            m.limb(
                &[
                    (f + vec3(-0.088, 0.02, z), 0.022),
                    (f + vec3(-0.055, y - 0.02, z), 0.022),
                    (f + vec3(0.0, y, z), 0.022),
                    (f + vec3(0.055, y - 0.02, z), 0.022),
                    (f + vec3(0.088, 0.02, z), 0.022),
                ],
                4,
                s,
            );
        }
    }
    m
}
