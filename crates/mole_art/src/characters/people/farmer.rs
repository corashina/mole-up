//! The farmer: as broad as a barn door, with a hen that will not come down.

use super::*;

pub const FARMER: Rig = Rig {
    waist: vec3(0.0, 0.66, 0.0),
    neck: vec3(0.0, 1.24, 0.04),
    eyes: vec3(0.095, 1.480, 0.200),
    shoulder: vec3(0.335, 1.11, 0.0),
    arm: (0.28, 0.30),
    hip: vec3(0.165, 0.62, 0.0),
    ankle: 0.11,
    cuff: 0.34,
    sole: (0.27, 0.13),
    tool: vec3(-0.335, 0.53, 0.0),
    sway: ("hen", HEAD, vec3(0.02, 1.76, 0.02)),
    extra: ("brows", HEAD, vec3(0.0, 1.565, 0.2)),
    mouth: vec3(0.0, 1.290, 0.24),
    ear: vec3(0.235, 1.43, 0.02),
    crown: vec3(0.20, 1.64, 0.12),
    clear: 0.50,
    belly: 0.44,
    back: 0.29,
};

pub fn farmer() -> Mesh {
    let rig = &FARMER;
    let mut m = Mesh::new();
    let skin = pal::SKIN_TAN.mix(pal::BLUSH, 0.12);
    let denim = pal::WALL_NAVY;
    let shirt = pal::WALL_BARN;
    let trunk = refine(
        &[
            [0.48, 0.10, 0.10, 0.0, 0.0],
            [0.53, 0.295, 0.275, 0.0, 0.0],
            [0.70, 0.350, 0.345, 0.0, 0.03],
            [0.90, 0.350, 0.335, 0.0, 0.035],
            [1.07, 0.295, 0.230, 0.0, 0.0],
            [1.18, 0.180, 0.150, 0.0, 0.0],
            [1.24, 0.09, 0.09, 0.0, 0.02],
        ],
        9,
    );
    let mut body = Mesh::new();
    body.loft(&trunk, 16, cloth(denim).joint(BODY), &|r, q| {
        if r < 4 || (r < 6 && (2..6).contains(&q)) {
            denim
        } else if (r + q).is_multiple_of(2) {
            shirt
        } else {
            shirt.shade(0.78)
        }
    });
    m.append(&body);
    for i in 0..2 {
        let x = 0.155 * side(i);
        m.limb(
            &[
                (vec3(x, 1.00, 0.305), 0.026),
                (vec3(x * 1.05, 1.13, 0.185), 0.026),
                (vec3(x, 1.205, 0.0), 0.026),
                (vec3(x * 0.8, 1.09, -0.200), 0.026),
                (vec3(x * 0.5, 0.96, -0.275), 0.026),
                (vec3(x * 0.2, 0.84, -0.290), 0.026),
            ],
            4,
            cloth(denim.shade(0.85)).joint(BODY),
        );
        m.dome(
            vec3(x, 1.01, 0.325),
            vec3(0.034, 0.018, 0.034),
            toward(vec3(0.0, 0.3, 1.0)),
            HALF,
            (1, 8),
            shiny(pal::PIPE_GAS).joint(BODY),
        );
    }
    // A patch on the knee is not enough: one on the belly too.
    m.patch(
        &body,
        vec3(-0.17, 0.70, 0.0),
        Vec3::NEG_Z,
        (1, 4),
        (0.010, 0.0),
        cloth(pal::HAY).joint(BODY),
        &|p| vec2(p.x + 0.8 * p.y, p.y - 0.7 * p.x) * 0.055,
    );

    face(
        &mut m,
        rig,
        Face {
            middle: vec3(0.0, 1.44, 0.035),
            r: vec3(0.195, 0.210, 0.190),
            jowl: 0.28,
            skew: 0.0,
            skin,
            blush: 1.0,
            nose: &[
                (vec3(0.0, 1.44, 0.21), 0.046),
                (vec3(0.0, 1.395, 0.275), 0.066),
            ],
            mouth: Mouth {
                half: 0.060,
                tall: 0.024,
                smile: 0.0,
                lip: skin.mix(pal::BLUSH, 0.6),
                teeth: &[],
            },
        },
    );
    eyes(
        &mut m,
        rig,
        Eyes {
            r: [0.064, 0.070],
            pupil: 0.48,
            look: vec2(0.0, 0.02),
            cross: 0.10,
            lid: skin.mix(pal::BLUSH, 0.25),
            open: 0.50,
            bags: true,
        },
    );
    let grey = fur(pal::HAIR_GREY);
    brows(
        &mut m,
        vec3(0.10, 1.568, 0.215),
        0.070,
        0.026,
        [0.15, -0.3],
        grey.joint(EXTRA),
    );
    m.ball(
        vec3(0.0, 1.47, -0.055),
        vec3(0.212, 0.165, 0.140),
        Quat::IDENTITY,
        5,
        grey.joint(HEAD),
    );
    // A moustache like the horns of a bull.
    for sx in [-1.0f32, 1.0] {
        m.limb(
            &[
                (vec3(-0.01 * sx, 1.350, 0.265), 0.045),
                (vec3(0.10 * sx, 1.325, 0.265), 0.060),
                (vec3(0.250 * sx, 1.335, 0.190), 0.050),
                (vec3(0.335 * sx, 1.455, 0.140), 0.005),
            ],
            6,
            grey.joint(HEAD),
        );
    }
    // Straw hat, chewed at the edge.
    // A little darker, or the far copy keeps too many colours apart.
    let straw = pal::HAY.shade(0.97);
    let from = m.vertices.len();
    let rim = |y: f32, r: f32| disc(y, r, 0.0, 0.02);
    m.loft(
        &[
            rim(1.590, 0.0),
            rim(1.585, 0.18),
            rim(1.600, 0.375),
            rim(1.620, 0.385),
            rim(1.625, 0.30),
            rim(1.615, 0.200),
            rim(1.665, 0.196),
            rim(1.745, 0.185),
            rim(1.765, 0.12),
            rim(1.755, 0.0),
        ],
        11,
        cloth(straw).joint(HEAD),
        &|r, q| match r {
            5 => pal::DOOR_RED,
            2 => straw.shade(0.87),
            _ if (r + q).is_multiple_of(2) => straw,
            _ => straw.shade(0.88),
        },
    );
    m.bend_from(from, |p| {
        let r = vec2(p.x, p.z).length() / 0.38;
        let a = p.z.atan2(p.x);
        p + Vec3::Y * (r * r * (0.030 * (3.0 * a + 0.6).sin() + 0.035 * (2.0 * a).cos()))
    });
    hen(&mut m, rig.sway.2);
    contact(&mut m, 0.5);

    limbs(
        &mut m,
        rig,
        &Limbs {
            sleeve: Sleeve {
                r: (0.112, 0.100, 0.108),
                long: 0.20,
                cloth: cloth(shirt),
                cuff: shirt.shade(0.78),
                skin: paint(skin),
                wrist: 0.062,
            },
            stripe: shirt,
            hand: 1.18,
            leg: (0.145, 0.110),
            trousers: cloth(denim),
            bands: [denim; 4],
            shoe: shiny(pal::PIPE_GAS),
            sole: &[
                (-0.14, 0.0, 0.03),
                (-0.13, 0.070, 0.10),
                (-0.03, 0.092, 0.17),
                (0.09, 0.105, 0.135),
                (0.20, 0.112, 0.115),
                (0.27, 0.080, 0.085),
                (0.29, 0.0, 0.04),
            ],
        },
    );
    // Shafts of the boots, wide open at the top.
    let rubber = shiny(pal::PIPE_GAS);
    tubes(
        &mut m,
        rig,
        FOOT,
        &[
            (0.09, 0.086),
            (0.335, 0.128),
            (0.385, 0.146),
            (0.375, 0.112),
        ],
        rubber,
        pal::TRIM_CREAM,
    );
    m
}

/// Sits on the hat and looks to one side.
fn hen(m: &mut Mesh, at: Vec3) {
    let white = fur(pal::EYE_WHITE).joint(SWAY);
    let red = paint(pal::DOOR_RED).joint(SWAY);
    m.ball(
        at + vec3(0.0, 0.070, 0.0),
        vec3(0.135, 0.090, 0.100),
        Quat::from_rotation_z(0.15),
        5,
        white,
    );
    let head = at + vec3(0.125, 0.215, 0.01);
    m.limb(
        &[(at + vec3(0.075, 0.09, 0.0), 0.068), (head, 0.050)],
        7,
        white,
    );
    // Tail feathers.
    for (z, y) in [(-0.03f32, 0.215), (0.0, 0.245), (0.03, 0.205)] {
        m.limb(
            &[
                (at + vec3(-0.09, 0.09, z * 0.5), 0.045),
                (at + vec3(-0.165, y - 0.05, z), 0.032),
                (at + vec3(-0.185, y, z), 0.005),
            ],
            5,
            white,
        );
    }
    m.limb(
        &[
            (head + vec3(-0.035, 0.040, 0.0), 0.020),
            (head + vec3(0.0, 0.072, 0.0), 0.024),
            (head + vec3(0.040, 0.050, 0.0), 0.016),
        ],
        5,
        red,
    );
    m.limb(
        &[
            (head + vec3(0.03, 0.0, 0.0), 0.022),
            (head + vec3(0.095, -0.012, 0.0), 0.004),
        ],
        4,
        paint(pal::PIPE_COPPER).joint(SWAY),
    );
    m.ball(
        head + vec3(0.045, -0.050, 0.0),
        vec3(0.014, 0.024, 0.016),
        Quat::IDENTITY,
        3,
        red,
    );
    for sz in [-1.0f32, 1.0] {
        m.dome(
            head + vec3(0.022, 0.012, 0.042 * sz),
            Vec3::splat(0.013),
            toward(vec3(0.3, 0.0, sz)),
            HALF,
            (1, 6),
            shiny(pal::EYE_DARK).joint(SWAY),
        );
        m.ball(
            at + vec3(-0.02, 0.080, 0.085 * sz),
            vec3(0.085, 0.050, 0.028),
            Quat::from_rotation_z(0.35),
            3,
            white.color(pal::TRIM_CREAM.shade(0.92)),
        );
    }
}
