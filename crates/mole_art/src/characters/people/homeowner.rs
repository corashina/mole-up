//! The homeowner: gown, curlers, one bunny slipper and a very big shovel.

use super::*;

pub const HOMEOWNER: Rig = Rig {
    waist: vec3(0.0, 0.50, 0.0),
    neck: vec3(0.0, 1.16, 0.03),
    eyes: vec3(0.105, 1.425, 0.205),
    shoulder: vec3(0.405, 1.06, 0.0),
    arm: (0.26, 0.30),
    hip: vec3(0.16, 0.46, 0.0),
    ankle: 0.10,
    cuff: 0.12,
    sole: (0.25, 0.10),
    tool: vec3(-0.62, 0.86, 0.24),
    sway: ("gown", BODY, vec3(0.0, 0.84, -0.05)),
    extra: ("brows", HEAD, vec3(0.0, 1.52, 0.2)),
    mouth: vec3(0.015, 1.265, 0.25),
};

pub fn homeowner() -> Mesh {
    let rig = &HOMEOWNER;
    let mut m = Mesh::new();
    let gown = pal::ROOF_PLUM;
    let trim = pal::WALL_BUTTER;
    // Vest over a proud belly, wide at the shoulders.
    let trunk = refine(
        &[
            [0.50, 0.20, 0.18, 0.0, 0.0],
            [0.60, 0.335, 0.30, 0.0, 0.02],
            [0.76, 0.375, 0.365, 0.0, 0.05],
            [0.94, 0.375, 0.315, 0.0, 0.03],
            [1.08, 0.33, 0.235, 0.0, 0.0],
            [1.18, 0.19, 0.17, 0.0, 0.01],
            [1.23, 0.02, 0.02, 0.0, 0.02],
        ],
        8,
    );
    let mut vest = Mesh::new();
    vest.loft(&trunk, 14, cloth(pal::TRIM_CREAM).joint(BODY), |r, _| {
        if r >= 5 {
            pal::SKIN_PEACH
        } else {
            pal::TRIM_CREAM
        }
    });
    m.append(&vest);
    // Food stain and belly button dent.
    m.patch(
        &vest,
        vec3(0.13, 0.90, 0.0),
        Vec3::NEG_Z,
        (1, 8),
        (0.004, 0.003),
        paint(pal::BLUSH).joint(BODY),
        |p| vec2(p.x * 0.035, p.y * 0.05 - p.x * 0.01),
    );
    m.patch(
        &vest,
        vec3(0.0, 0.71, 0.0),
        Vec3::NEG_Z,
        (1, 6),
        (0.005, 0.002),
        paint(pal::MORTAR).joint(BODY),
        |p| p * 0.020,
    );
    // Striped shorts.
    let stripe = |q: usize| {
        if q.is_multiple_of(2) {
            pal::WINDOW_GLASS
        } else {
            pal::TRIM_CREAM
        }
    };
    let shorts = [
        [0.375, 0.10, 0.10, 0.0, 0.0],
        [0.41, 0.30, 0.25, 0.0, 0.0],
        [0.575, 0.352, 0.320, 0.0, 0.02],
        [0.62, 0.352, 0.325, 0.0, 0.02],
    ];
    m.loft(&shorts, 16, cloth(pal::TRIM_CREAM).joint(BODY), |r, q| {
        if r == 2 { pal::DOOR_RED } else { stripe(q) }
    });

    // Dressing gown: a jacket on the body and a skirt that swings.
    let seg = 11;
    let edge = move |c: Rgb| {
        move |_: usize, q: usize| {
            if q == 0 || q == seg - 1 || (seg..=seg + 2).contains(&q) || q >= seg * 2 - 1 {
                trim
            } else {
                c
            }
        }
    };
    let jacket = [
        [0.765, 0.440, 0.425, 0.0, 0.012],
        [0.825, 0.440, 0.420, 0.0, 0.012],
        [1.02, 0.405, 0.325, 0.0, -0.015],
        [1.13, 0.29, 0.235, 0.0, -0.02],
        [1.19, 0.185, 0.175, 0.0, -0.01],
    ];
    // The lowest band is the belt, which hides where jacket and skirt meet.
    let lapel = edge(gown);
    m.coat(
        &jacket,
        open_front(0.50),
        0.035,
        seg,
        cloth(gown).joint(BODY),
        move |r, q| if r <= 1 { trim } else { lapel(r, q) },
    );
    let skirt = [
        [0.31, 0.50, 0.46, 0.01, -0.03],
        [0.35, 0.495, 0.455, 0.01, -0.03],
        [0.80, 0.405, 0.385, 0.0, 0.01],
    ];
    let hem = edge(gown);
    m.coat(
        &skirt,
        open_front(0.66),
        0.035,
        seg,
        cloth(gown).joint(SWAY),
        move |r, q| if r <= 1 { trim } else { hem(r, q) },
    );
    // Nobody tied it.
    for (x, y1) in [(0.30f32, 0.44), (-0.33, 0.52)] {
        let z = 0.32;
        m.limb(
            &[
                (vec3(x, 0.82, z - 0.02), 0.024),
                (vec3(x * 1.02, 0.68, z + 0.045), 0.022),
                (vec3(x * 0.96, y1, z + 0.05), 0.03),
            ],
            4,
            cloth(trim).joint(SWAY),
        );
    }

    // Head.
    let skin = pal::SKIN_PEACH;
    let c = vec3(0.0, 1.385, 0.035);
    let mut face = skull(
        c,
        vec3(0.205, 0.235, 0.205),
        0.30,
        0.03,
        8,
        paint(skin).joint(HEAD),
    );
    // Stubble all round the jowls.
    let beard = skin.mix(pal::HAIR_DARK, 0.40);
    face.tint_from(0, |p, c0| {
        c0.mix(
            beard,
            ((1.345 - p.y + 0.10 * p.x.abs()) * 16.0).clamp(0.0, 1.0)
                * ((p.z + 0.12) * 8.0).clamp(0.0, 1.0),
        )
    });
    m.append(&face);
    m.dome(
        vec3(0.004, 1.345, 0.285),
        vec3(0.080, 0.085, 0.070),
        toward(vec3(0.0, -0.1, 1.0)),
        2.1,
        (4, 11),
        paint(skin.mix(pal::BLUSH, 0.55)).joint(HEAD),
    );
    for i in 0..2 {
        m.ball(
            vec3(0.225 * side(i), 1.375, 0.02),
            vec3(0.035, 0.062, 0.045),
            Quat::from_rotation_y(-0.5 * side(i)),
            3,
            paint(skin.mix(pal::BLUSH, 0.25)).joint(HEAD),
        );
    }
    eyes(
        &mut m,
        rig,
        Eyes {
            r: [0.078, 0.064],
            pupil: 0.46,
            look: vec2(0.0, 0.0),
            cross: 0.14,
            lid: skin.mix(pal::BLUSH, 0.30),
            open: 0.46,
            bags: true,
        },
    );
    let hair = fur(pal::HAIR_GINGER);
    brow(
        &mut m,
        vec3(0.115, 1.545, 0.235),
        0.085,
        0.027,
        0.22,
        0.02,
        hair.joint(EXTRA),
    );
    brow(
        &mut m,
        vec3(-0.105, 1.505, 0.245),
        0.085,
        0.029,
        0.30,
        0.008,
        hair.joint(EXTRA),
    );
    mouth(
        &mut m,
        &face,
        rig,
        Mouth {
            half: 0.085,
            tall: 0.030,
            smile: -0.018,
            lip: skin.mix(pal::BLUSH, 0.45),
            teeth: &[(-0.35, 0.028, 0.030, false), (0.45, 0.024, 0.022, false)],
        },
    );
    // Fluff round the ears and a wild tuft; curlers that slipped.
    for i in 0..2 {
        let sx = side(i);
        m.ball(
            vec3(0.185 * sx, 1.47, -0.03),
            vec3(0.055, 0.085, 0.10),
            Quat::from_rotation_z(0.3 * sx),
            3,
            hair.joint(HEAD),
        );
    }
    m.ball(
        vec3(0.0, 1.49, -0.09),
        vec3(0.18, 0.14, 0.125),
        Quat::IDENTITY,
        5,
        hair.joint(HEAD),
    );
    for (x, lean, h) in [
        (0.05f32, 0.55, 0.13),
        (0.0, 0.05, 0.15),
        (-0.04, -0.6, 0.10),
    ] {
        let b = vec3(x, 1.59, 0.06);
        m.limb(
            &[
                (b, 0.030),
                (b + vec3(lean * h * 0.35, h * 0.6, 0.02), 0.024),
                (b + vec3(lean * h, h, 0.06), 0.006),
            ],
            5,
            hair.joint(HEAD),
        );
    }
    for (p, axis) in [
        (vec3(0.135, 1.605, 0.03), vec3(0.50, -0.45, 0.75)),
        (vec3(-0.115, 1.625, -0.01), vec3(0.75, 0.45, 0.45)),
    ] {
        let mut t = Mesh::new();
        let pink = cloth(pal::BLOSSOM).joint(HEAD);
        let roll = |y: f32, r: f32| -> Ring { [y, r, r, 0.0, 0.0] };
        t.loft(
            &[
                roll(-0.08, 0.0),
                roll(-0.09, 0.028),
                roll(-0.085, 0.052),
                roll(-0.03, 0.056),
                roll(0.03, 0.056),
                roll(0.085, 0.052),
                roll(0.09, 0.028),
                roll(0.08, 0.0),
            ],
            9,
            pink,
            |r, _| match r {
                0 | 6 => pal::EYE_DARK,
                3 => pal::HAIR_GINGER,
                _ => pal::BLOSSOM,
            },
        );
        m.append_at(
            &t,
            glam::Affine3A::from_rotation_translation(toward(axis), p),
        );
    }
    contact(&mut m, 0.5);

    // Limbs.
    let sleeve = Sleeve {
        r: (0.115, 0.095, 0.105),
        long: 0.42,
        cloth: cloth(gown),
        cuff: trim,
        skin: paint(skin),
        wrist: 0.052,
    };
    for i in 0..2 {
        arm(&mut m, rig, i, &sleeve, |_| gown);
        hand(
            &mut m,
            rig.grip(i),
            i,
            1.18,
            1.0,
            paint(skin).joint(FORE[i]),
        );
        leg(&mut m, rig, i, (0.07, 0.052), paint(skin), |_| skin);
        // Shorts leg, long enough to hide the hip.
        let h = sided(rig.hip, i);
        let ring = |y: f32, r: f32| -> Ring { [y, r, r, h.x, h.z] };
        m.loft(
            &[
                ring(0.325, 0.08),
                ring(0.32, 0.135),
                ring(0.42, 0.14),
                ring(0.50, 0.08),
            ],
            10,
            cloth(pal::TRIM_CREAM).joint(LEG[i]),
            |_, q| stripe(q),
        );
    }
    // Left: a bunny slipper. Right: a bare foot.
    let f = rig.foot(0).with_y(0.0);
    let fluff = fur(pal::BLOSSOM).joint(FOOT[0]);
    m.foot(
        f,
        &[
            (-0.12, 0.0, 0.03),
            (-0.115, 0.06, 0.09),
            (-0.04, 0.092, 0.135),
            (0.08, 0.10, 0.125),
            (0.18, 0.105, 0.13),
            (0.25, 0.07, 0.10),
            (0.275, 0.0, 0.05),
        ],
        10,
        fluff,
        |_, _| pal::BLOSSOM,
    );
    for i in 0..2 {
        let sx = side(i);
        let ear = if i == 0 {
            vec3(0.085, 0.235, 0.05)
        } else {
            vec3(-0.135, 0.175, 0.10)
        };
        m.limb(
            &[
                (f + vec3(0.04 * sx, 0.12, 0.11), 0.026),
                (f + ear * vec3(0.7, 0.9, 1.0), 0.031),
                (f + ear + vec3(0.02 * sx, 0.01, -0.02), 0.018),
            ],
            5,
            fluff,
        );
        m.dome(
            f + vec3(0.045 * sx, 0.120, 0.207),
            Vec3::splat(0.017),
            toward(vec3(0.3 * sx, 0.7, 0.7)),
            HALF,
            (1, 7),
            shiny(pal::EYE_DARK).joint(FOOT[0]),
        );
    }
    m.dome(
        f + vec3(0.0, 0.092, 0.262),
        Vec3::splat(0.022),
        toward(vec3(0.0, 0.3, 1.0)),
        HALF,
        (1, 7),
        paint(pal::DOOR_RED).joint(FOOT[0]),
    );
    let f = rig.foot(1).with_y(0.0);
    let bare = paint(skin).joint(FOOT[1]);
    m.foot(
        f,
        &[
            (-0.12, 0.0, 0.03),
            (-0.11, 0.05, 0.08),
            (-0.03, 0.068, 0.125),
            (0.07, 0.085, 0.09),
            (0.16, 0.098, 0.065),
            (0.21, 0.08, 0.05),
            (0.22, 0.0, 0.03),
        ],
        9,
        bare,
        |_, _| skin,
    );
    for (x, z, r) in [
        (0.068f32, 0.215, 0.040),
        (0.008, 0.222, 0.029),
        (-0.04, 0.208, 0.027),
        (-0.083, 0.185, 0.026),
    ] {
        m.dome(
            f + vec3(x, r * 0.9, z),
            vec3(r, r * 1.4, r),
            toward(vec3(x * 1.5, 0.12, 1.0)),
            1.9,
            (2, 7),
            paint(skin.mix(pal::BLUSH, 0.22)).joint(FOOT[1]),
        );
    }
    m.append(&shovel(rig.tool));
    m
}

/// A shovel standing on its point, held at `at`.
fn shovel(at: Vec3) -> Mesh {
    let mut m = Mesh::new();
    let wood = Surface::wood(pal::WOOD_LIGHT, Grain::Y).joint(TOOL);
    let (x, z) = (at.x, at.z);
    m.limb(
        &[(vec3(x, 0.38, z), 0.021), (vec3(x, 1.12, z), 0.023)],
        7,
        wood,
    );
    let red = shiny(pal::DOOR_RED).joint(TOOL);
    let h = |a: f32, y: f32| (vec3(x + a, y, z), 0.019);
    m.limb(
        &[
            h(0.0, 1.10),
            h(-0.062, 1.15),
            h(-0.062, 1.215),
            h(0.0, 1.225),
            h(0.062, 1.215),
            h(0.062, 1.15),
            h(0.0, 1.10),
        ],
        5,
        red,
    );
    let steel = shiny(pal::METAL).joint(TOOL);
    m.limb(
        &[(vec3(x, 0.36, z), 0.034), (vec3(x, 0.46, z), 0.030)],
        5,
        shiny(pal::METAL_DARK).joint(TOOL),
    );
    let from = m.vertices.len();
    let r = |y: f32, w: f32, d: f32| -> Ring { [y, w, d, x, z] };
    m.loft(
        &[
            r(0.0, 0.0, 0.0),
            r(0.02, 0.035, 0.008),
            r(0.09, 0.105, 0.013),
            r(0.20, 0.142, 0.015),
            r(0.32, 0.145, 0.017),
            r(0.365, 0.135, 0.017),
            r(0.385, 0.04, 0.02),
            r(0.40, 0.0, 0.0),
        ],
        10,
        steel,
        |r, _| {
            if r < 2 {
                pal::METAL.shade(1.1)
            } else {
                pal::METAL
            }
        },
    );
    m.bend_from(from, |p| {
        p + Vec3::Z * ((p.x - x).powi(2) * 2.6 + (p.y - 0.2).powi(2) * 0.35)
    });
    m
}
