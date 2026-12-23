//! The two residents, dressed for bed.

use super::*;

pub const TALL: Rig = Rig {
    waist: vec3(0.0, 0.62, 0.0),
    neck: vec3(0.0, 1.24, 0.02),
    eyes: vec3(0.098, 1.515, 0.180),
    shoulder: vec3(0.180, 1.10, 0.0),
    arm: (0.27, 0.30),
    hip: vec3(0.115, 0.56, 0.0),
    ankle: 0.09,
    cuff: 0.13,
    sole: (0.24, 0.11),
    tool: vec3(0.0, 0.0, 0.0),
    sway: ("bun", HEAD, vec3(0.03, 1.68, -0.04)),
    extra: ("brows", HEAD, vec3(0.0, 1.61, 0.18)),
    mouth: vec3(0.0, 1.350, 0.2),
    ear: vec3(0.215, 1.46, 0.02),
    crown: vec3(0.10, 1.72, 0.10),
    clear: 0.0,
    belly: 0.32,
    back: 0.29,
};

pub fn resident_tall() -> Mesh {
    let rig = &TALL;
    let mut m = Mesh::new();
    let skin = pal::SKIN_TAN;
    let (a, b) = (pal::WINDOW_GLASS, pal::TRIM_CREAM);
    let stripe = |q: usize| if q.is_multiple_of(2) { a } else { b };
    // Pear: narrow shoulders, generous seat.
    let trunk = refine(
        &[
            [0.44, 0.10, 0.10, 0.0, 0.0],
            [0.50, 0.260, 0.245, 0.0, -0.01],
            [0.64, 0.305, 0.290, 0.0, 0.0],
            [0.82, 0.250, 0.245, 0.0, 0.02],
            [1.00, 0.180, 0.165, 0.0, 0.0],
            [1.13, 0.155, 0.120, 0.0, -0.01],
            [1.21, 0.075, 0.07, 0.0, 0.0],
        ],
        9,
    );
    let mut body = Mesh::new();
    body.loft(&trunk, 24, cloth(b).joint(BODY), &|_, q| stripe(q));
    m.append(&body);
    // Jacket hem, collar, buttons.
    m.loft(
        &[
            [0.565, 0.27, 0.25, 0.0, 0.0],
            [0.56, 0.322, 0.307, 0.0, 0.0],
            [0.60, 0.327, 0.312, 0.0, 0.0],
            [0.625, 0.30, 0.28, 0.0, 0.0],
        ],
        16,
        cloth(pal::PIPE_WATER).joint(BODY),
        &|_, _| pal::PIPE_WATER,
    );
    m.loft(
        &[
            [1.13, 0.12, 0.10, 0.0, 0.0],
            [1.15, 0.145, 0.125, 0.0, 0.0],
            [1.20, 0.10, 0.10, 0.0, 0.005],
            [1.22, 0.06, 0.06, 0.0, 0.005],
        ],
        12,
        cloth(pal::PIPE_WATER).joint(BODY),
        &|_, _| pal::PIPE_WATER,
    );
    for y in [0.72f32, 0.86, 1.00] {
        m.patch(
            &body,
            vec3(0.0, y, 0.0),
            Vec3::NEG_Z,
            (1, 8),
            (0.006, 0.01),
            paint(pal::PIPE_WATER).joint(BODY),
            &|p| p * 0.022,
        );
    }
    // Head on a long neck.
    let c = vec3(0.0, 1.480, 0.03);
    m.limb(
        &[
            (vec3(0.0, 1.17, 0.0), 0.058),
            (vec3(0.0, 1.35, 0.01), 0.055),
        ],
        8,
        paint(skin.shade(0.94)).joint(HEAD),
    );
    let mut face = skull(
        c,
        vec3(0.180, 0.215, 0.180),
        0.16,
        0.03,
        8,
        paint(skin).joint(HEAD),
    );
    for i in 0..2 {
        flush(
            &mut face,
            vec3(0.14 * side(i), 1.39, 0.16),
            Vec3::splat(0.10),
            skin.mix(pal::BLUSH, 0.8),
            0.8,
        );
    }
    m.append(&face);
    m.limb(
        &[
            (vec3(0.0, 1.49, 0.195), 0.034),
            (vec3(0.004, 1.43, 0.255), 0.052),
        ],
        8,
        paint(skin.mix(pal::BLUSH, 0.45)).joint(HEAD),
    );
    for i in 0..2 {
        m.ball(
            vec3(0.192 * side(i), 1.46, 0.02),
            vec3(0.028, 0.055, 0.040),
            Quat::from_rotation_y(-0.5 * side(i)),
            3,
            paint(skin.mix(pal::BLUSH, 0.2)).joint(HEAD),
        );
    }
    eyes(
        &mut m,
        rig,
        Eyes {
            r: [0.074, 0.083],
            pupil: 0.38,
            look: vec2(0.0, 0.0),
            cross: 0.10,
            lid: skin.mix(pal::ROOF_PLUM, 0.25),
            open: 0.75,
            bags: true,
        },
    );
    let hair = fur(pal::HAIR_DARK);
    brow(
        &mut m,
        vec3(0.10, 1.625, 0.205),
        0.058,
        0.014,
        -0.42,
        0.012,
        hair.joint(EXTRA),
    );
    brow(
        &mut m,
        vec3(-0.10, 1.635, 0.205),
        0.058,
        0.014,
        0.42,
        0.012,
        hair.joint(EXTRA),
    );
    mouth(
        &mut m,
        &face,
        rig,
        Mouth {
            half: 0.068,
            tall: 0.024,
            smile: -0.014,
            lip: skin.mix(pal::BLUSH, 0.6),
            teeth: &[(-0.12, 0.030, 0.022, true), (0.32, 0.028, 0.018, true)],
        },
    );
    // Sleep mask shoved up over the forehead, and a collapsing bun.
    m.ball(
        vec3(0.0, 1.555, -0.055),
        vec3(0.196, 0.185, 0.160),
        Quat::IDENTITY,
        6,
        hair.joint(HEAD),
    );
    let mask = pal::WALL_LILAC;
    m.loft(
        &[
            [1.635, 0.13, 0.13, 0.0, 0.0],
            [1.63, 0.193, 0.190, 0.0, 0.0],
            [1.665, 0.186, 0.184, 0.0, 0.0],
            [1.685, 0.13, 0.13, 0.0, 0.0],
        ],
        14,
        cloth(mask).joint(HEAD),
        &|_, _| mask.shade(0.8),
    );
    for i in 0..2 {
        let p = vec3(0.080 * side(i), 1.672, 0.165);
        let r = Quat::from_euler(glam::EulerRot::YXZ, 0.35 * side(i), -0.62, 0.10);
        m.ball(p, vec3(0.086, 0.058, 0.028), r, 5, cloth(mask).joint(HEAD));
        // Embroidered closed eye.
        let at = |x: f32, y: f32| p + r * vec3(x, y, 0.026);
        m.limb(
            &[
                (at(-0.04, 0.008), 0.006),
                (at(0.0, -0.014), 0.007),
                (at(0.04, 0.008), 0.006),
            ],
            4,
            paint(pal::EYE_DARK).joint(HEAD),
        );
    }
    m.ball(
        vec3(0.035, 1.765, -0.05),
        vec3(0.090, 0.075, 0.090),
        Quat::from_rotation_z(-0.3),
        6,
        hair.joint(SWAY),
    );
    m.loft(
        &[
            [1.69, 0.03, 0.03, 0.02, -0.04],
            [1.695, 0.068, 0.068, 0.02, -0.04],
            [1.72, 0.068, 0.068, 0.025, -0.04],
            [1.73, 0.03, 0.03, 0.025, -0.04],
        ],
        9,
        cloth(pal::BLOSSOM).joint(SWAY),
        &|_, _| pal::BLOSSOM,
    );
    for (x, y, z, tx, ty) in [
        (0.09f32, 1.78, -0.04, 0.18, 1.83),
        (-0.01, 1.79, -0.05, -0.09, 1.82),
        (0.10, 1.73, -0.08, 0.20, 1.68),
    ] {
        m.limb(
            &[(vec3(x, y, z), 0.018), (vec3(tx, ty, z - 0.02), 0.004)],
            4,
            hair.joint(SWAY),
        );
    }
    contact(&mut m, 0.55);

    let sleeve = Sleeve {
        r: (0.080, 0.070, 0.088),
        long: 0.58,
        cloth: cloth(b),
        cuff: pal::PIPE_WATER,
        skin: paint(skin),
        wrist: 0.036,
    };
    for i in 0..2 {
        arm(&mut m, rig, i, &sleeve, &stripe);
        hand(
            &mut m,
            rig.grip(i),
            i,
            0.98,
            0.35,
            paint(skin).joint(FORE[i]),
        );
        leg(&mut m, rig, i, (0.115, 0.092), cloth(b), &stripe);
        let f = rig.foot(i).with_y(0.0);
        let ring = |y: f32, r: f32| -> Ring { [y, r, r, f.x, f.z] };
        m.loft(
            &[
                ring(0.13, 0.06),
                ring(0.115, 0.10),
                ring(0.155, 0.104),
                ring(0.175, 0.08),
            ],
            10,
            cloth(pal::PIPE_WATER).joint(LEG[i]),
            &|_, _| pal::PIPE_WATER,
        );
        let shoe = cloth(pal::WALL_TEAL).joint(FOOT[i]);
        m.foot(
            f,
            &[
                (-0.13, 0.0, 0.02),
                (-0.12, 0.065, 0.045),
                (-0.03, 0.085, 0.10),
                (0.06, 0.095, 0.13),
                (0.17, 0.10, 0.115),
                (0.235, 0.07, 0.085),
                (0.255, 0.0, 0.04),
            ],
            10,
            shoe,
            &|_, _| pal::WALL_TEAL,
        );
        m.ball(
            f + vec3(0.0, 0.135, 0.13),
            Vec3::splat(0.034),
            Quat::IDENTITY,
            4,
            cloth(pal::TRIM_CREAM).joint(FOOT[i]),
        );
    }
    m
}

pub const SMALL: Rig = Rig {
    waist: vec3(0.0, 0.24, 0.0),
    neck: vec3(0.0, 0.575, 0.01),
    eyes: vec3(0.085, 0.755, 0.150),
    shoulder: vec3(0.135, 0.515, 0.0),
    arm: (0.13, 0.16),
    hip: vec3(0.085, 0.19, 0.0),
    ankle: 0.06,
    cuff: 0.06,
    sole: (0.13, 0.07),
    tool: vec3(0.07, 0.40, 0.23),
    sway: ("nightcap", HEAD, vec3(0.0, 0.87, -0.02)),
    extra: ("bobble", SWAY, vec3(-0.13, 1.06, -0.03)),
    mouth: vec3(-0.005, 0.645, 0.18),
    ear: vec3(0.21, 0.725, 0.0),
    crown: vec3(0.08, 0.93, 0.05),
    clear: 0.0,
    belly: 0.20,
    back: 0.19,
};

pub fn resident_small() -> Mesh {
    let rig = &SMALL;
    let mut m = Mesh::new();
    let skin = pal::SKIN_TAN;
    let shirt = pal::WALL_CORAL;
    let gown = refine(
        &[
            [0.115, 0.13, 0.12, 0.0, 0.0],
            [0.12, 0.215, 0.20, 0.0, 0.0],
            [0.24, 0.185, 0.175, 0.0, 0.01],
            [0.38, 0.150, 0.145, 0.0, 0.015],
            [0.51, 0.125, 0.105, 0.0, 0.0],
            [0.58, 0.06, 0.055, 0.0, 0.0],
        ],
        10,
    );
    let mut body = Mesh::new();
    body.loft(&gown, 18, cloth(shirt).joint(BODY), &|r, _| {
        if r <= 1 { pal::TRIM_CREAM } else { shirt }
    });
    m.append(&body);
    spots(
        &mut m,
        &body,
        &[
            (0.35, 0.30, 0.030),
            (-0.45, 0.25, 0.034),
            (-0.15, 0.42, 0.024),
            (1.2, 0.33, 0.032),
            (-1.3, 0.38, 0.030),
            (2.1, 0.28, 0.034),
            (2.9, 0.38, 0.030),
            (-2.4, 0.26, 0.034),
            (0.95, 0.21, 0.028),
        ],
        cloth(pal::TRIM_CREAM).joint(BODY),
    );
    m.loft(
        &[
            [0.545, 0.05, 0.05, 0.0, 0.0],
            [0.54, 0.115, 0.105, 0.0, 0.0],
            [0.565, 0.12, 0.11, 0.0, 0.0],
            [0.585, 0.07, 0.07, 0.0, 0.0],
        ],
        12,
        cloth(pal::TRIM_CREAM).joint(BODY),
        &|_, _| pal::TRIM_CREAM,
    );

    let c = vec3(0.0, 0.745, 0.015);
    let mut face = skull(
        c,
        vec3(0.185, 0.175, 0.170),
        0.14,
        0.0,
        9,
        paint(skin).joint(HEAD),
    );
    for i in 0..2 {
        flush(
            &mut face,
            vec3(0.135 * side(i), 0.67, 0.13),
            Vec3::splat(0.075),
            skin.mix(pal::BLUSH, 0.85),
            0.9,
        );
    }
    m.append(&face);
    m.ball(
        vec3(0.0, 0.705, 0.200),
        vec3(0.036, 0.032, 0.034),
        Quat::IDENTITY,
        5,
        paint(skin.mix(pal::BLUSH, 0.5)).joint(HEAD),
    );
    for i in 0..2 {
        let sx = side(i);
        m.ball(
            vec3(0.195 * sx, 0.725, 0.0),
            vec3(0.024, 0.045, 0.034),
            Quat::from_rotation_y(-0.6 * sx),
            4,
            paint(skin.mix(pal::BLUSH, 0.2)).joint(HEAD),
        );
    }
    eyes(
        &mut m,
        rig,
        Eyes {
            r: [0.070, 0.066],
            pupil: 0.50,
            look: vec2(0.0, 0.05),
            cross: 0.08,
            lid: skin.shade(0.9),
            open: 0.95,
            bags: false,
        },
    );
    brow(
        &mut m,
        vec3(0.085, 0.853, 0.165),
        0.036,
        0.010,
        -0.35,
        0.008,
        fur(pal::HAIR_DARK).joint(HEAD),
    );
    brow(
        &mut m,
        vec3(-0.085, 0.850, 0.165),
        0.036,
        0.010,
        0.30,
        0.008,
        fur(pal::HAIR_DARK).joint(HEAD),
    );
    mouth(
        &mut m,
        &face,
        rig,
        Mouth {
            half: 0.052,
            tall: 0.026,
            smile: 0.010,
            lip: skin.mix(pal::BLUSH, 0.5),
            teeth: &[(0.30, 0.024, 0.020, true)],
        },
    );
    m.ball(
        vec3(0.0, 0.79, -0.06),
        vec3(0.180, 0.13, 0.13),
        Quat::IDENTITY,
        6,
        fur(pal::HAIR_DARK).joint(HEAD),
    );
    for (x, y, l) in [
        (-0.05f32, 0.865, 0.045),
        (0.02, 0.87, 0.05),
        (0.075, 0.865, 0.035),
    ] {
        m.limb(
            &[
                (vec3(x, y + 0.02, 0.135), 0.018),
                (vec3(x + 0.02, y - l + 0.02, 0.175), 0.005),
            ],
            4,
            fur(pal::HAIR_DARK).joint(HEAD),
        );
    }
    // Nightcap: rolled brim, then a cone that flops to one side.
    let teal = pal::WALL_TEAL;
    m.loft(
        &[
            [0.862, 0.12, 0.12, 0.0, -0.01],
            [0.855, 0.185, 0.175, 0.0, -0.01],
            [0.88, 0.198, 0.188, 0.0, -0.01],
            [0.915, 0.175, 0.168, 0.0, -0.01],
            [0.918, 0.12, 0.12, 0.0, -0.01],
        ],
        14,
        cloth(pal::TRIM_CREAM).joint(SWAY),
        &|_, _| pal::TRIM_CREAM,
    );
    m.limb_painted(
        &[
            (vec3(0.0, 0.90, -0.01), 0.158),
            (vec3(-0.01, 0.955, -0.015), 0.135),
            (vec3(-0.035, 1.005, -0.02), 0.105),
            (vec3(-0.075, 1.04, -0.025), 0.078),
            (vec3(-0.13, 1.055, -0.03), 0.055),
        ],
        11,
        cloth(teal).joint(SWAY),
        &|r| if r % 2 == 1 { pal::TRIM_CREAM } else { teal },
    );
    m.limb_painted(
        &[
            (vec3(-0.125, 1.056, -0.03), 0.048),
            (vec3(-0.19, 1.03, -0.03), 0.042),
            (vec3(-0.235, 0.97, -0.03), 0.028),
        ],
        9,
        cloth(teal).joint(EXTRA),
        &|r| if r % 2 == 0 { teal } else { pal::TRIM_CREAM },
    );
    m.ball(
        vec3(-0.25, 0.92, -0.03),
        Vec3::splat(0.055),
        Quat::IDENTITY,
        5,
        cloth(pal::PIPE_GAS).joint(EXTRA),
    );
    contact(&mut m, 0.5);

    let sleeve = Sleeve {
        r: (0.058, 0.052, 0.060),
        long: 0.42,
        cloth: cloth(shirt),
        cuff: pal::TRIM_CREAM,
        skin: paint(skin),
        wrist: 0.030,
    };
    for i in 0..2 {
        arm(&mut m, rig, i, &sleeve, &|_| shirt);
        hand(
            &mut m,
            rig.grip(i),
            i,
            0.62,
            if i == 0 { 0.7 } else { 0.35 },
            paint(skin).joint(FORE[i]),
        );
        leg(&mut m, rig, i, (0.048, 0.040), paint(skin), &|_| skin);
        let f = rig.foot(i).with_y(0.0);
        m.foot(
            f,
            &[
                (-0.075, 0.0, 0.02),
                (-0.07, 0.035, 0.05),
                (-0.01, 0.046, 0.085),
                (0.05, 0.056, 0.06),
                (0.10, 0.06, 0.045),
                (0.125, 0.0, 0.025),
            ],
            8,
            paint(skin).joint(FOOT[i]),
            &|_, _| skin,
        );
        for (x, z, r) in [
            (-0.038f32, 0.122, 0.025),
            (0.004, 0.128, 0.019),
            (0.038, 0.115, 0.018),
        ] {
            m.dome(
                f + vec3(x * side(i), r * 0.9, z),
                Vec3::splat(r),
                toward(vec3(0.0, 0.2, 1.0)),
                1.9,
                (2, 6),
                paint(skin.mix(pal::BLUSH, 0.2)).joint(FOOT[i]),
            );
        }
    }
    m.append(&teddy(rig.tool));
    m
}

/// A well-loved bear, held round the middle.
fn teddy(at: Vec3) -> Mesh {
    let mut m = Mesh::new();
    let pale = fur(pal::ROOT).joint(TOOL);
    let fur = fur(pal::WOOD_LIGHT).joint(TOOL);
    m.ball(
        at + vec3(0.0, -0.02, 0.0),
        vec3(0.062, 0.075, 0.055),
        Quat::IDENTITY,
        5,
        fur,
    );
    m.ball(
        at + vec3(0.0, -0.02, 0.02),
        vec3(0.042, 0.052, 0.042),
        Quat::IDENTITY,
        4,
        pale,
    );
    let h = at + vec3(0.008, 0.092, 0.012);
    m.ball(
        h,
        vec3(0.064, 0.056, 0.054),
        Quat::from_rotation_z(-0.15),
        5,
        fur,
    );
    m.ball(
        h + vec3(0.0, -0.014, 0.045),
        vec3(0.029, 0.023, 0.022),
        Quat::IDENTITY,
        4,
        pale,
    );
    m.dome(
        h + vec3(0.0, -0.004, 0.064),
        vec3(0.012, 0.009, 0.009),
        toward(Vec3::Z),
        HALF,
        (1, 6),
        shiny(pal::EYE_DARK).joint(TOOL),
    );
    // One button eye, one stitched on in red.
    m.dome(
        h + vec3(-0.026, 0.012, 0.046),
        Vec3::splat(0.011),
        toward(Vec3::Z),
        HALF,
        (1, 7),
        shiny(pal::EYE_DARK).joint(TOOL),
    );
    m.dome(
        h + vec3(0.026, 0.014, 0.045),
        Vec3::splat(0.014),
        toward(Vec3::Z),
        HALF,
        (1, 7),
        shiny(pal::DOOR_RED).joint(TOOL),
    );
    for i in 0..2 {
        let sx = side(i);
        m.ball(
            h + vec3(0.052 * sx, 0.045, 0.0),
            vec3(0.026, 0.026, 0.015),
            Quat::IDENTITY,
            3,
            fur,
        );
        m.limb(
            &[
                (at + vec3(0.045 * sx, 0.025, 0.01), 0.021),
                (at + vec3(0.088 * sx, -0.02, 0.025), 0.022),
            ],
            5,
            fur,
        );
        m.limb(
            &[
                (at + vec3(0.035 * sx, -0.075, 0.01), 0.025),
                (at + vec3(0.050 * sx, -0.135, 0.03), 0.026),
            ],
            5,
            fur,
        );
    }
    m
}
