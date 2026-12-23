//! The gardener: all legs and hat, with a hose for a sash.

use super::*;

pub const GARDENER: Rig = Rig {
    waist: vec3(0.0, 0.84, 0.0),
    neck: vec3(0.0, 1.37, 0.03),
    eyes: vec3(0.090, 1.630, 0.170),
    shoulder: vec3(0.205, 1.27, 0.0),
    arm: (0.31, 0.33),
    hip: vec3(0.095, 0.80, 0.0),
    ankle: 0.11,
    cuff: 0.36,
    sole: (0.24, 0.12),
    tool: vec3(-0.30, 0.95, 0.34),
    sway: ("hat", HEAD, vec3(0.0, 1.76, 0.03)),
    extra: ("hose", 0, vec3(-0.09, 1.17, 0.195)),
    mouth: vec3(0.01, 1.458, 0.2),
};

/// Where the loose end of the hose leaves the coil, in body space.
pub const HOSE_FROM: Vec3 = vec3(-0.09, 1.17, 0.195);
/// Rest length of the loose hose, which hangs straight down when modelled.
pub const HOSE_LONG: f32 = 0.45;

pub fn gardener() -> Mesh {
    let rig = &GARDENER;
    let mut m = Mesh::new();
    let denim = pal::METAL_DARK.mix(pal::PIPE_WATER, 0.35);
    let shirt = pal::WALL_CORAL;
    let skin = pal::SKIN_BROWN.mix(pal::SKIN_TAN, 0.6);
    // Stooped, narrow trunk with a small pot belly.
    let trunk = refine(
        &[
            [0.70, 0.08, 0.08, 0.0, 0.0],
            [0.76, 0.185, 0.155, 0.0, 0.0],
            [0.92, 0.20, 0.185, 0.0, 0.035],
            [1.10, 0.175, 0.155, 0.0, 0.02],
            [1.26, 0.175, 0.13, 0.0, -0.01],
            [1.35, 0.10, 0.09, 0.0, 0.0],
            [1.39, 0.05, 0.05, 0.0, 0.02],
        ],
        9,
    );
    let mut body = Mesh::new();
    // Bib in front, open sides and back above the waist.
    body.loft(&trunk, 16, cloth(denim).joint(BODY), |r, q| {
        if r < 4 || (r < 6 && (2..6).contains(&q)) {
            denim
        } else {
            shirt
        }
    });
    m.append(&body);
    // Straps, buttons and a pocket.
    for i in 0..2 {
        let x = 0.10 * side(i);
        m.limb(
            &[
                (vec3(x, 1.12, 0.165), 0.018),
                (vec3(x * 1.1, 1.27, 0.115), 0.018),
                (vec3(x, 1.345, 0.0), 0.018),
                (vec3(x * 0.8, 1.22, -0.135), 0.018),
                (vec3(x * 0.3, 1.02, -0.13), 0.018),
            ],
            4,
            cloth(denim).joint(BODY),
        );
        m.dome(
            vec3(x, 1.12, 0.180),
            vec3(0.024, 0.014, 0.024),
            toward(Vec3::Z),
            HALF,
            (1, 8),
            shiny(pal::PIPE_GAS).joint(BODY),
        );
    }
    m.patch(
        &body,
        vec3(0.01, 1.03, 0.0),
        Vec3::NEG_Z,
        (1, 4),
        (0.012, 0.0),
        cloth(denim.shade(0.9)).joint(BODY),
        |p| vec2(p.x + p.y, p.y - p.x) * vec2(0.065, 0.045),
    );
    // Carrot in the pocket.
    m.limb(
        &[
            (vec3(0.02, 1.03, 0.205), 0.018),
            (vec3(0.03, 1.09, 0.20), 0.024),
        ],
        6,
        paint(pal::PIPE_COPPER).joint(BODY),
    );
    for x in [-0.018f32, 0.0, 0.02] {
        m.limb(
            &[
                (vec3(0.03, 1.105, 0.20), 0.009),
                (vec3(0.03 + x * 2.0, 1.17, 0.20), 0.006),
            ],
            4,
            cloth(pal::GRASS).joint(BODY),
        );
    }
    // Hose slung over the right shoulder, three uneven loops.
    for (k, (dy, grow, turn)) in [
        (0.0f32, 0.0f32, 0.0f32),
        (-0.045, 0.028, 0.10),
        (0.04, 0.02, -0.12),
    ]
    .into_iter()
    .enumerate()
    {
        let n = 12;
        let path: Vec<Vec3> = (0..n)
            .map(|j| {
                let (sn, cs) = (TAU * j as f32 / n as f32 + turn).sin_cos();
                let (rx, rz) = (0.245 + grow, 0.215 + grow);
                let y = 1.09 + dy - cs * 0.255 - 0.03 * sn;
                vec3(
                    cs * rx * if cs < 0.0 { 0.72 } else { 1.0 },
                    y,
                    sn * rz + 0.01,
                )
            })
            .collect();
        m.hoop(
            &path,
            0.027,
            5,
            paint(pal::GRASS_TIP.shade(0.92 + 0.07 * k as f32)).joint(BODY),
        );
    }

    // Long face, long nose, small sour mouth.
    let c = vec3(0.0, 1.575, 0.045);
    let mut face = skull(
        c,
        vec3(0.155, 0.215, 0.155),
        0.12,
        -0.03,
        8,
        paint(skin).joint(HEAD),
    );
    for i in 0..2 {
        flush(
            &mut face,
            vec3(0.13 * side(i), 1.50, 0.14),
            Vec3::splat(0.09),
            skin.mix(pal::BLUSH, 0.7),
            0.8,
        );
    }
    m.append(&face);
    m.limb(
        &[
            (vec3(0.0, 1.335, 0.02), 0.062),
            (vec3(0.0, 1.45, 0.02), 0.058),
        ],
        8,
        paint(skin.shade(0.92)).joint(HEAD),
    );
    m.limb(
        &[
            (vec3(0.0, 1.635, 0.17), 0.028),
            (vec3(0.0, 1.575, 0.245), 0.040),
            (vec3(0.006, 1.525, 0.290), 0.047),
        ],
        8,
        paint(skin.mix(pal::BLUSH, 0.35)).joint(HEAD),
    );
    m.ball(
        vec3(0.0, 1.415, 0.12),
        vec3(0.060, 0.048, 0.055),
        Quat::IDENTITY,
        4,
        paint(skin).joint(HEAD),
    );
    for i in 0..2 {
        m.ball(
            vec3(0.162 * side(i), 1.56, 0.03),
            vec3(0.024, 0.060, 0.038),
            Quat::from_rotation_y(-0.5 * side(i)),
            3,
            paint(skin.shade(0.93)).joint(HEAD),
        );
    }
    eyes(
        &mut m,
        rig,
        Eyes {
            r: [0.062, 0.071],
            pupil: 0.46,
            look: vec2(0.0, -0.04),
            cross: 0.12,
            lid: skin.mix(pal::BLUSH, 0.18),
            open: 0.40,
            bags: true,
        },
    );
    let grey = fur(pal::HAIR_GREY);
    brow(
        &mut m,
        vec3(0.092, 1.713, 0.205),
        0.068,
        0.021,
        -0.10,
        0.012,
        grey.joint(HEAD),
    );
    brow(
        &mut m,
        vec3(-0.095, 1.728, 0.200),
        0.072,
        0.022,
        0.38,
        0.016,
        grey.joint(HEAD),
    );
    mouth(
        &mut m,
        &face,
        rig,
        Mouth {
            half: 0.062,
            tall: 0.020,
            smile: -0.012,
            lip: skin.mix(pal::BLUSH, 0.6),
            teeth: &[(-0.3, 0.026, 0.018, true)],
        },
    );
    // A straw in the corner of the mouth, and a grey plait down the back.
    m.limb(
        &[
            (vec3(0.045, 1.452, 0.185), 0.007),
            (vec3(0.14, 1.43, 0.29), 0.007),
        ],
        4,
        fur(pal::SOIL_SAND).joint(MOUTH),
    );
    m.ball(
        vec3(0.0, 1.62, -0.055),
        vec3(0.160, 0.17, 0.115),
        Quat::IDENTITY,
        5,
        grey.joint(HEAD),
    );
    let plait: Vec<_> = (0..5)
        .map(|j| {
            (
                vec3(
                    0.02 * (j % 2) as f32 - 0.01,
                    1.53 - 0.065 * j as f32,
                    -0.14 - 0.02 * j as f32,
                ),
                if j % 2 == 0 { 0.042 } else { 0.032 },
            )
        })
        .collect();
    m.limb(&plait, 5, grey.joint(HEAD));

    // The hat.
    let from = m.vertices.len();
    let straw = pal::SOIL_SAND;
    let rim = |y: f32, r: f32| -> Ring { [y, r, r, 0.0, 0.02] };
    let hat = [
        rim(1.735, 0.0),
        rim(1.735, 0.17),
        rim(1.73, 0.33),
        rim(1.72, 0.47),
        rim(1.735, 0.49),
        rim(1.75, 0.465),
        rim(1.765, 0.32),
        rim(1.77, 0.175),
        rim(1.825, 0.172),
        rim(1.90, 0.16),
        rim(1.965, 0.12),
        rim(1.99, 0.05),
        rim(1.99, 0.0),
    ];
    m.loft(&hat, 15, cloth(straw).joint(SWAY), |r, q| match r {
        7 => pal::DOOR_RED,
        3 | 4 => straw.shade(0.86),
        _ if (r + q).is_multiple_of(2) => straw,
        _ => straw.shade(0.92),
    });
    m.bend_from(from, |p| {
        let q = vec2(p.x, p.z - 0.02);
        let r = q.length();
        let a = q.y.atan2(q.x);
        let k = (r / 0.47).powi(2);
        // Droops at the sides and back, lifts over the face.
        let wave =
            0.045 * (2.0 * a + 0.5).cos() + 0.03 * (3.0 * a + 1.2).sin() + 0.05 * a.sin() - 0.035;
        p + Vec3::Y * (wave * k) + Vec3::X * ((p.y - 1.77).max(0.0) * 0.18)
    });
    // Sunflower stuck in the band.
    let f = vec3(0.12, 1.83, 0.155);
    let out = vec3(0.5, 0.25, 0.8).normalize();
    for j in 0..6 {
        let r = toward(out);
        let d = r * (Quat::from_rotation_y(TAU * j as f32 / 6.0) * Vec3::X);
        m.dome(
            f + d * 0.042,
            vec3(0.032, 0.010, 0.020),
            r * Quat::from_rotation_y(TAU * j as f32 / 6.0),
            1.9,
            (2, 5),
            paint(pal::PIPE_GAS).joint(SWAY),
        );
    }
    m.dome(
        f + out * 0.002,
        vec3(0.028, 0.020, 0.028),
        toward(out),
        HALF,
        (2, 8),
        cloth(pal::WOOD_DARK).joint(SWAY),
    );
    m.transform_from(
        from,
        glam::Affine3A::from_translation(rig.sway.2)
            * glam::Affine3A::from_quat(euler(vec3(-0.27, 0.0, 0.13)))
            * glam::Affine3A::from_translation(-rig.sway.2),
    );
    contact(&mut m, 0.3);

    let sleeve = Sleeve {
        r: (0.066, 0.056, 0.064),
        long: 0.30,
        cloth: cloth(shirt),
        cuff: shirt.shade(0.85),
        skin: paint(skin),
        wrist: 0.036,
    };
    for i in 0..2 {
        arm(&mut m, rig, i, &sleeve, |_| shirt);
        hand(
            &mut m,
            rig.grip(i),
            i,
            0.98,
            if i == 0 { 0.55 } else { 1.0 },
            paint(skin).joint(FORE[i]),
        );
        leg(&mut m, rig, i, (0.092, 0.075), cloth(denim), |_| denim);
        let f = rig.foot(i).with_y(0.0);
        let boot = shiny(pal::HEDGE).joint(FOOT[i]);
        m.foot(
            f,
            &[
                (-0.125, 0.0, 0.03),
                (-0.115, 0.055, 0.10),
                (-0.03, 0.074, 0.16),
                (0.08, 0.084, 0.12),
                (0.18, 0.09, 0.105),
                (0.24, 0.065, 0.08),
                (0.262, 0.0, 0.04),
            ],
            9,
            boot,
            |_, _| pal::HEDGE,
        );
        let ring = |y: f32, r: f32| -> Ring { [y, r, r, f.x, f.z - 0.02] };
        m.loft(
            &[
                ring(0.08, 0.07),
                ring(0.35, 0.098),
                ring(0.36, 0.110),
                ring(0.405, 0.110),
                ring(0.40, 0.085),
            ],
            9,
            boot,
            |r, _| if r >= 1 { pal::BONE } else { pal::HEDGE },
        );
    }
    // Loose hose between coil and nozzle, modelled hanging straight down.
    let a = rig.extra.2;
    let n = 9;
    let path: Vec<_> = (0..n)
        .map(|j| {
            let t = j as f32 / (n - 1) as f32;
            (a + vec3(0.0, -HOSE_LONG * t, -(PI * t).sin() * 0.13), 0.026)
        })
        .collect();
    m.limb(&path, 5, paint(pal::GRASS_TIP).joint(EXTRA));
    m.append(&nozzle(rig.tool));
    m
}

/// Spray gun pointing along +Z, held by its handle.
fn nozzle(at: Vec3) -> Mesh {
    let mut m = Mesh::new();
    let red = shiny(pal::DOOR_RED).joint(TOOL);
    let brass = shiny(pal::PIPE_GAS).joint(TOOL);
    m.limb(
        &[
            (at + vec3(0.0, -0.10, -0.03), 0.027),
            (at + vec3(0.0, 0.08, 0.02), 0.030),
        ],
        7,
        red,
    );
    m.limb(
        &[
            (at + vec3(0.0, 0.09, -0.04), 0.034),
            (at + vec3(0.0, 0.11, 0.10), 0.036),
        ],
        8,
        red,
    );
    m.limb(
        &[
            (at + vec3(0.0, 0.11, 0.10), 0.024),
            (at + vec3(0.0, 0.12, 0.24), 0.022),
        ],
        7,
        brass,
    );
    let mut t = Mesh::new();
    t.loft(
        &[
            [0.0, 0.0, 0.0, 0.0, 0.0],
            [0.0, 0.028, 0.028, 0.0, 0.0],
            [0.06, 0.055, 0.055, 0.0, 0.0],
            [0.075, 0.05, 0.05, 0.0, 0.0],
            [0.06, 0.02, 0.02, 0.0, 0.0],
            [0.055, 0.0, 0.0, 0.0, 0.0],
        ],
        10,
        brass,
        |r, _| if r >= 3 { pal::EYE_DARK } else { pal::PIPE_GAS },
    );
    m.append_at(
        &t,
        glam::Affine3A::from_rotation_translation(
            toward(vec3(0.0, 0.07, 1.0)),
            at + vec3(0.0, 0.12, 0.23),
        ),
    );
    m
}
