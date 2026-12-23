//! The pensioner: bent like a question mark, behind glasses as big as saucers.

use super::*;

pub const PENSIONER: Rig = Rig {
    waist: vec3(0.0, 0.52, 0.0),
    neck: vec3(0.0, 1.00, 0.15),
    eyes: vec3(0.100, 1.215, 0.365),
    shoulder: vec3(0.215, 0.92, 0.06),
    arm: (0.25, 0.28),
    hip: vec3(0.110, 0.49, 0.0),
    ankle: 0.08,
    cuff: 0.11,
    sole: (0.27, 0.12),
    tool: vec3(-0.215, 0.39, 0.06),
    sway: ("hat", HEAD, vec3(0.0, 1.33, 0.18)),
    extra: ("brows", HEAD, vec3(0.0, 1.325, 0.37)),
    mouth: vec3(0.0, 1.085, 0.40),
    ear: vec3(0.215, 1.17, 0.18),
    crown: vec3(0.17, 1.38, 0.24),
    clear: 0.0,
    belly: 0.32,
    back: 0.19,
};

pub fn pensioner() -> Mesh {
    let rig = &PENSIONER;
    let mut m = Mesh::new();
    let skin = pal::SKIN_PEACH;
    let wool = pal::HEDGE;
    // The hump is the highest place of the back.
    let trunk = refine(
        &[
            [0.40, 0.08, 0.08, 0.0, 0.0],
            [0.44, 0.215, 0.205, 0.0, 0.0],
            [0.58, 0.240, 0.235, 0.0, 0.02],
            [0.74, 0.235, 0.225, 0.0, -0.01],
            [0.89, 0.220, 0.215, 0.0, -0.02],
            [1.00, 0.165, 0.175, 0.0, 0.03],
            [1.07, 0.07, 0.08, 0.0, 0.09],
        ],
        10,
    );
    let mut body = Mesh::new();
    // The cardigan is open over a shirt.
    body.loft(&trunk, 16, cloth(wool).joint(BODY), &|r, q| {
        if r >= 3 && (3..5).contains(&q) {
            pal::TRIM_CREAM
        } else if r <= 1 {
            pal::METAL_DARK
        } else if r == 2 {
            wool.shade(0.75)
        } else {
            wool
        }
    });
    m.append(&body);
    // Bow tie and one pocket with a hanky.
    let tie = paint(pal::DOOR_RED).joint(BODY);
    for sx in [-1.0f32, 1.0] {
        let knot = vec3(0.0, 0.955, 0.225);
        m.limb(
            &[(knot, 0.012), (knot + vec3(sx * 0.075, 0.0, -0.005), 0.034)],
            4,
            tie,
        );
        m.patch(
            &body,
            vec3(sx * 0.125, 0.63, 0.0),
            Vec3::NEG_Z,
            (1, 4),
            (0.012, 0.0),
            cloth(wool.shade(0.82)).joint(BODY),
            &|p| vec2(p.x + p.y, p.y - p.x) * vec2(0.052, 0.045),
        );
    }
    m.limb(
        &[
            (vec3(0.13, 0.65, 0.235), 0.030),
            (vec3(0.15, 0.71, 0.225), 0.008),
        ],
        4,
        cloth(pal::TRIM_CREAM).joint(BODY),
    );

    m.limb(
        &[
            (vec3(0.0, 0.97, 0.05), 0.075),
            (vec3(0.0, 1.08, 0.17), 0.070),
        ],
        7,
        paint(skin.shade(0.94)).joint(HEAD),
    );
    face(
        &mut m,
        rig,
        Face {
            middle: vec3(0.0, 1.18, 0.215),
            r: vec3(0.175, 0.195, 0.175),
            jowl: 0.18,
            skew: 0.03,
            skin,
            blush: 0.9,
            nose: &[
                (vec3(0.0, 1.20, 0.375), 0.032),
                (vec3(0.0, 1.145, 0.455), 0.050),
                (vec3(0.0, 1.115, 0.475), 0.046),
            ],
            mouth: Mouth {
                half: 0.062,
                tall: 0.022,
                smile: -0.012,
                lip: skin.mix(pal::BLUSH, 0.4),
                teeth: &[(0.25, 0.028, 0.026, false)],
            },
        },
    );
    eyes(
        &mut m,
        rig,
        Eyes {
            r: [0.078, 0.084],
            pupil: 0.50,
            look: vec2(0.0, 0.0),
            cross: 0.10,
            lid: skin.mix(pal::BLUSH, 0.25),
            open: 0.66,
            bags: true,
        },
    );
    frames(&mut m, rig, [0.112, 0.112], 12, 0.018, shiny(pal::EYE_DARK));
    let grey = fur(pal::HAIR_GREY);
    brows(
        &mut m,
        vec3(0.10, 1.332, 0.425),
        0.062,
        0.024,
        [-0.35, 0.35],
        grey.joint(EXTRA),
    );
    // White clouds over the ears.
    for i in 0..2 {
        for (x, y, z, r) in [(0.185f32, 1.245, 0.12, 0.066), (0.195, 1.18, 0.095, 0.054)] {
            m.ball(
                vec3(x * side(i), y, z),
                Vec3::splat(r),
                Quat::IDENTITY,
                3,
                grey.joint(HEAD),
            );
        }
    }
    // A flat cap, two sizes too large.
    let tweed = pal::WOOD_LIGHT;
    let from = m.vertices.len();
    let ring = |y: f32, r: f32, z: f32| disc(y, r, 0.0, z);
    m.loft(
        &[
            ring(1.275, 0.13, 0.18),
            ring(1.265, 0.192, 0.18),
            ring(1.300, 0.200, 0.18),
            ring(1.330, 0.255, 0.20),
            ring(1.365, 0.258, 0.21),
            ring(1.400, 0.185, 0.19),
            ring(1.415, 0.0, 0.17),
        ],
        14,
        cloth(tweed).joint(SWAY),
        &|r, q| match r {
            0 | 1 => tweed.shade(0.7),
            _ if (r + q).is_multiple_of(2) => tweed,
            _ => tweed.shade(0.85),
        },
    );
    // Peak and button.
    m.dome(
        vec3(0.0, 1.275, 0.345),
        vec3(0.175, 0.035, 0.150),
        Quat::from_rotation_x(0.18),
        1.75,
        (3, 12),
        cloth(tweed.shade(0.7)).joint(SWAY),
    );
    m.ball(
        vec3(0.0, 1.420, 0.17),
        vec3(0.030, 0.018, 0.030),
        Quat::IDENTITY,
        3,
        cloth(tweed.shade(0.7)).joint(SWAY),
    );
    m.transform_from(
        from,
        glam::Affine3A::from_translation(rig.sway.2 + Vec3::Y * 0.025)
            * glam::Affine3A::from_quat(euler(vec3(-0.24, 0.0, 0.10)))
            * glam::Affine3A::from_translation(-rig.sway.2),
    );
    contact(&mut m, 0.5);

    let grey_wool = pal::METAL_DARK;
    let check = pal::DOOR_RED;
    limbs(
        &mut m,
        rig,
        &Limbs {
            sleeve: Sleeve {
                r: (0.078, 0.066, 0.072),
                long: 0.60,
                cloth: cloth(wool),
                cuff: wool.shade(0.75),
                skin: paint(skin),
                wrist: 0.038,
            },
            stripe: wool,
            hand: 1.0,
            leg: (0.105, 0.080),
            trousers: cloth(grey_wool),
            bands: [grey_wool; 4],
            shoe: cloth(check),
            sole: &[
                (-0.13, 0.0, 0.03),
                (-0.12, 0.070, 0.065),
                (-0.03, 0.090, 0.095),
                (0.08, 0.110, 0.135),
                (0.19, 0.115, 0.125),
                (0.26, 0.080, 0.090),
                (0.28, 0.0, 0.04),
            ],
        },
    );
    // Turn-ups, and slippers lined with fluff.
    tubes(
        &mut m,
        rig,
        LEG,
        &[(0.125, 0.06), (0.12, 0.092), (0.165, 0.094), (0.17, 0.07)],
        cloth(grey_wool),
        grey_wool.shade(1.3),
    );
    for (i, joint) in FOOT.into_iter().enumerate() {
        let f = rig.foot(i).with_y(0.0);
        m.ball(
            f + vec3(0.0, 0.140, 0.15),
            Vec3::splat(0.042),
            Quat::IDENTITY,
            4,
            fur(pal::TRIM_CREAM).joint(joint),
        );
    }
    m
}
