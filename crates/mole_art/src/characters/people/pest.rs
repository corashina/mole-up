//! The pest controller: a round orange suit with a silly snout and a scanner.

use super::*;

pub const PEST: Rig = Rig {
    waist: vec3(0.0, 0.34, 0.0),
    neck: vec3(0.0, 1.03, 0.03),
    eyes: vec3(0.098, 1.245, 0.185),
    shoulder: vec3(0.375, 0.90, 0.02),
    arm: (0.21, 0.24),
    hip: vec3(0.17, 0.30, 0.0),
    ankle: 0.09,
    cuff: 0.10,
    sole: (0.20, 0.11),
    tool: vec3(-0.50, 0.62, 0.34),
    sway: ("tank", BODY, vec3(0.0, 0.80, -0.30)),
    extra: ("brows", HEAD, vec3(0.0, 1.355, 0.2)),
    mouth: vec3(0.0, 1.12, 0.22),
};

pub fn pest_controller() -> Mesh {
    let rig = &PEST;
    let mut m = Mesh::new();
    let suit = pal::HAZARD;
    let dark = pal::BOOT;
    let trunk: [Ring; 11] = [
        [0.24, 0.04, 0.04, 0.0, 0.0],
        [0.27, 0.24, 0.23, 0.0, 0.0],
        [0.36, 0.355, 0.335, 0.0, 0.01],
        [0.46, 0.418, 0.402, 0.0, 0.02],
        [0.55, 0.444, 0.428, 0.0, 0.03],
        [0.66, 0.446, 0.430, 0.0, 0.03],
        [0.78, 0.412, 0.395, 0.0, 0.025],
        [0.86, 0.370, 0.350, 0.0, 0.015],
        [0.95, 0.295, 0.275, 0.0, 0.01],
        [1.01, 0.215, 0.205, 0.0, 0.01],
        [1.04, 0.17, 0.16, 0.0, 0.01],
    ];
    let mut body = Mesh::new();
    body.loft(&trunk, 18, paint(suit).joint(BODY), |r, _| match r {
        3 => dark,
        6 => pal::TRIM_CREAM,
        _ => suit,
    });
    m.append(&body);
    // Zip, buckle and a badge with a cross-eyed mole on it.
    m.limb(
        &[
            (vec3(0.0, 1.00, 0.255), 0.012),
            (vec3(0.0, 0.90, 0.345), 0.012),
            (vec3(0.0, 0.76, 0.428), 0.012),
            (vec3(0.0, 0.62, 0.458), 0.012),
            (vec3(0.0, 0.52, 0.445), 0.012),
        ],
        5,
        shiny(dark).joint(BODY),
    );
    m.block(
        vec3(0.0, 0.505, 0.435),
        vec3(0.14, 0.095, 0.05),
        0.014,
        shiny(pal::PIPE_GAS).joint(BODY),
    );
    m.patch(
        &body,
        vec3(0.19, 0.84, 0.0),
        Vec3::NEG_Z,
        (1, 12),
        (0.012, 0.008),
        paint(pal::TRIM_CREAM).joint(BODY),
        |p| p * 0.066,
    );
    m.patch(
        &body,
        vec3(0.19, 0.835, 0.0),
        Vec3::NEG_Z,
        (1, 10),
        (0.022, 0.006),
        paint(pal::MOLE_FUR).joint(BODY),
        |p| vec2(p.x * 0.042, p.y * 0.040),
    );
    m.patch(
        &body,
        vec3(0.19, 0.825, 0.0),
        Vec3::NEG_Z,
        (1, 6),
        (0.030, 0.006),
        paint(pal::MOLE_PINK).joint(BODY),
        |p| p * 0.014,
    );
    // Two-bottle tank with a wheel valve.
    let teal = shiny(pal::WALL_TEAL).joint(SWAY);
    for (x, top) in [(0.125f32, 1.20), (-0.125, 1.13)] {
        let (z, r) = (-0.47, 0.125);
        let ring = |y: f32, k: f32| -> Ring { [y, r * k, r * k, x, z] };
        m.loft(
            &[
                ring(0.42, 0.0),
                ring(0.43, 0.6),
                ring(0.50, 1.0),
                ring(0.66, 1.0),
                ring(0.76, 1.0),
                ring(top - 0.09, 1.0),
                ring(top - 0.02, 0.62),
                ring(top, 0.0),
            ],
            9,
            teal,
            |r, _| {
                if r == 3 {
                    pal::TRIM_CREAM
                } else {
                    pal::WALL_TEAL
                }
            },
        );
        m.limb(
            &[
                (vec3(x, top - 0.02, z), 0.03),
                (vec3(x, top + 0.05, z), 0.03),
            ],
            6,
            shiny(pal::METAL_DARK).joint(SWAY),
        );
    }
    m.limb(
        &[
            (vec3(0.17, 0.80, -0.40), 0.04),
            (vec3(-0.17, 0.80, -0.40), 0.04),
        ],
        4,
        shiny(dark).joint(SWAY),
    );
    let wheel: Vec<Vec3> = (0..6)
        .map(|j| {
            let (s, c) = (TAU * j as f32 / 6.0).sin_cos();
            vec3(0.125 + 0.062 * c, 1.27, -0.47 + 0.062 * s)
        })
        .collect();
    m.hoop(&wheel, 0.016, 4, shiny(pal::DOOR_RED).joint(SWAY));

    // Hood, face, goggles, silly snout, hard hat.
    let skin = pal::SKIN_TAN;
    let c = vec3(0.0, 1.21, 0.04);
    let face = skull(
        c,
        vec3(0.190, 0.19, 0.19),
        0.10,
        0.0,
        6,
        paint(skin).joint(HEAD),
    );
    m.append(&face);
    let hood = [
        [1.00, 0.20, 0.19, 0.0, 0.02],
        [1.10, 0.262, 0.235, 0.0, 0.005],
        [1.24, 0.262, 0.235, 0.0, 0.0],
        [1.37, 0.19, 0.18, 0.0, 0.0],
    ];
    m.coat(
        &hood,
        open_front(0.80),
        0.04,
        10,
        paint(suit).joint(HEAD),
        |_, _| suit,
    );
    m.loft(
        &[
            [0.98, 0.19, 0.18, 0.0, 0.02],
            [1.00, 0.245, 0.225, 0.0, 0.02],
            [1.05, 0.245, 0.225, 0.0, 0.02],
            [1.075, 0.17, 0.16, 0.0, 0.02],
        ],
        12,
        paint(suit.shade(0.92)).joint(HEAD),
        |_, _| suit.shade(0.92),
    );
    eyes(
        &mut m,
        rig,
        Eyes {
            r: [0.080, 0.072],
            pupil: 0.36,
            look: vec2(0.0, 0.02),
            cross: 0.24,
            lid: skin.shade(0.9),
            open: 0.62,
            bags: false,
        },
    );
    for i in 0..2 {
        let (e, r) = (sided(rig.eyes, i), [0.092, 0.084][i]);
        let ring: Vec<Vec3> = (0..10)
            .map(|j| {
                let (s, k) = (TAU * j as f32 / 10.0).sin_cos();
                e + vec3(k * r, s * r, 0.012 - 0.02 * k * side(i))
            })
            .collect();
        m.hoop(&ring, 0.021, 4, shiny(dark).joint(HEAD));
        m.limb(
            &[
                (e + vec3(r * side(i), 0.0, 0.0), 0.024),
                (vec3(0.235 * side(i), 1.25, 0.03), 0.024),
            ],
            5,
            paint(dark).joint(HEAD),
        );
    }
    m.limb(
        &[
            (vec3(0.03, 1.25, 0.205), 0.018),
            (vec3(-0.03, 1.25, 0.205), 0.018),
        ],
        4,
        shiny(dark).joint(HEAD),
    );
    let hair = soft(pal::HAIR_DARK).joint(EXTRA);
    brow(
        &mut m,
        vec3(0.102, 1.352, 0.250),
        0.070,
        0.021,
        0.25,
        0.012,
        hair,
    );
    brow(
        &mut m,
        vec3(-0.097, 1.343, 0.250),
        0.068,
        0.022,
        -0.12,
        0.012,
        hair,
    );
    // A bendy concertina nose with a round filter: more anteater than menace.
    let mut t = Mesh::new();
    let ring = |y: f32, r: f32| -> Ring { [y, r, r, 0.0, 0.0] };
    t.loft(
        &[
            ring(-0.05, 0.085),
            ring(0.0, 0.088),
            ring(0.03, 0.062),
            ring(0.055, 0.080),
            ring(0.08, 0.056),
            ring(0.105, 0.074),
            ring(0.13, 0.052),
            ring(0.145, 0.085),
            ring(0.19, 0.092),
            ring(0.21, 0.075),
            ring(0.205, 0.0),
        ],
        10,
        paint(pal::METAL_DARK).joint(MOUTH),
        |r, _| match r {
            7 | 8 => pal::DOOR_RED,
            9 => pal::TRIM_CREAM,
            _ if r % 2 == 1 => pal::METAL_DARK,
            _ => pal::METAL,
        },
    );
    for j in 0..4 {
        let (s, k) = (TAU * j as f32 / 4.0).sin_cos();
        t.dome(
            vec3(k * 0.04, 0.206, s * 0.04),
            vec3(0.013, 0.003, 0.013),
            Quat::IDENTITY,
            HALF,
            (1, 6),
            paint(pal::EYE_DARK).joint(MOUTH),
        );
    }
    t.bend_from(0, |p| p + Vec3::Z * (p.y.max(0.0).powi(2) * 2.2));
    m.append_at(
        &t,
        glam::Affine3A::from_rotation_translation(
            aim(vec3(0.0, -0.25, 1.0), Vec3::NEG_Y),
            vec3(0.0, 1.135, 0.20),
        ),
    );
    let hat = [
        ring(1.375, 0.0),
        ring(1.375, 0.20),
        ring(1.365, 0.268),
        ring(1.382, 0.274),
        ring(1.405, 0.225),
        ring(1.47, 0.205),
        ring(1.525, 0.145),
        ring(1.555, 0.0),
    ];
    let from = m.vertices.len();
    m.loft(&hat, 13, shiny(pal::TRIM_CREAM).joint(HEAD), |r, q| {
        if r >= 4 && (q == 3 || q == 9) {
            pal::ALERT
        } else {
            pal::TRIM_CREAM
        }
    });
    m.limb(
        &[
            (vec3(0.0, 1.55, 0.0), 0.030),
            (vec3(0.0, 1.575, 0.0), 0.030),
        ],
        7,
        glow(pal::SONAR).joint(HEAD),
    );
    m.bend_from(from, |p| {
        p + vec3((p.y - 1.36) * -0.14, 0.0, (p.z.max(0.0)) * 0.10)
    });
    m.transform_from(
        from,
        glam::Affine3A::from_translation(rig.neck)
            * glam::Affine3A::from_quat(euler(vec3(-0.17, 0.0, -0.09)))
            * glam::Affine3A::from_translation(-rig.neck),
    );
    contact(&mut m, 0.5);

    let sleeve = Sleeve {
        r: (0.125, 0.10, 0.10),
        long: 0.50,
        cloth: paint(suit),
        cuff: pal::TRIM_CREAM,
        skin: paint(dark),
        wrist: 0.055,
    };
    for i in 0..2 {
        arm(&mut m, rig, i, &sleeve, |_| suit);
        hand(
            &mut m,
            rig.grip(i),
            i,
            1.02,
            if i == 0 { 0.6 } else { 1.0 },
            paint(dark).joint(FORE[i]),
        );
        leg(&mut m, rig, i, (0.155, 0.12), paint(suit), |r| {
            if r == 2 { pal::TRIM_CREAM } else { suit }
        });
        let f = rig.foot(i).with_y(0.0);
        m.foot(
            f,
            &[
                (-0.13, 0.0, 0.03),
                (-0.12, 0.08, 0.10),
                (-0.03, 0.108, 0.15),
                (0.08, 0.112, 0.13),
                (0.17, 0.112, 0.115),
                (0.215, 0.08, 0.085),
                (0.23, 0.0, 0.04),
            ],
            10,
            shiny(dark).joint(FOOT[i]),
            |_, _| dark,
        );
    }
    m.append(&scanner(rig.tool));
    m
}

/// How far below the handle the scanner's dish hangs, and how far in front.
pub const DISH: Vec3 = vec3(0.0, -0.44, 0.34);

fn scanner(at: Vec3) -> Mesh {
    let mut m = Mesh::new();
    let dark = shiny(pal::METAL_DARK).joint(TOOL);
    let d = at + DISH;
    m.limb(
        &[
            (at + vec3(0.0, -0.01, -0.11), 0.024),
            (at + vec3(0.0, 0.01, 0.10), 0.024),
        ],
        6,
        dark,
    );
    m.limb(
        &[
            (at + vec3(0.0, 0.03, 0.10), 0.020),
            (at + vec3(0.0, -0.09, 0.17), 0.020),
            (d + vec3(0.0, 0.05, 0.0), 0.022),
        ],
        6,
        shiny(pal::TRIM_CREAM).joint(TOOL),
    );
    // Little screen that faces the owner.
    let mut t = Mesh::new();
    t.block(Vec3::ZERO, vec3(0.17, 0.13, 0.06), 0.018, dark);
    t.chip(
        vec3(0.0, 0.0, 0.028),
        vec3(0.125, 0.085, 0.012),
        glow(pal::SONAR).joint(TOOL),
    );
    m.append_at(
        &t,
        glam::Affine3A::from_rotation_translation(
            Quat::from_euler(glam::EulerRot::YXZ, PI, -0.7, 0.0),
            at + vec3(0.0, 0.085, 0.13),
        ),
    );
    let ring = |y: f32, r: f32| -> Ring { [d.y + y, r, r, d.x, d.z] };
    let glowing = glow(pal::SONAR).joint(TOOL);
    m.loft(
        &[
            ring(-0.03, 0.0),
            ring(-0.03, 0.12),
            ring(-0.02, 0.165),
            ring(0.012, 0.175),
            ring(0.035, 0.15),
            ring(0.06, 0.05),
            ring(0.07, 0.0),
        ],
        12,
        dark,
        |r, _| {
            if r == 4 {
                pal::TRIM_CREAM
            } else {
                pal::METAL_DARK
            }
        },
    );
    let hoop: Vec<Vec3> = (0..14)
        .map(|j| {
            let (s, c) = (TAU * j as f32 / 14.0).sin_cos();
            d + vec3(0.182 * c, 0.0, 0.182 * s)
        })
        .collect();
    m.hoop(&hoop, 0.022, 4, glowing);
    // The underside is what a mole sees, so it glows too.
    m.dome(
        d - Vec3::Y * 0.028,
        vec3(0.105, 0.012, 0.105),
        toward(Vec3::NEG_Y),
        HALF,
        (1, 10),
        glowing,
    );
    m
}
