//! What a garden has to throw: gnomes, a bowling ball, a frying pan, flower pots and fireworks, and
//! the machines that send them over the fence.

use super::arms::{bore, disc};
use super::{cloth, nail, shiny, spool, v, wood};
use crate::characters::shape::{HALF, Ring, Sculpt, toward};
use crate::house::kit::noise;
use crate::mesh::{Grain, Material, Mesh, Surface};
use crate::palette::{self, Rgb};
use glam::{Affine3A, Quat, Vec3};
use std::f32::consts::{FRAC_PI_2, PI, TAU};

/// Height of the gnome.
pub const GNOME: f32 = 0.35;
/// Radius of the bowling ball.
pub const BALL: f32 = 0.11;
/// The rubber of the slingshot starts at these two places on the fork, left first.
pub const PRONGS: [Vec3; 2] = [v(-0.46, 1.55, 0.0), v(0.46, 1.55, 0.0)];

fn glow(c: Rgb) -> Surface {
    Surface::new(c, Material::Glow)
}

/// A garden gnome who has had enough. The origin is its middle.
#[inline(never)]
pub fn gnome() -> Mesh {
    let mut m = Mesh::new();
    let low = -GNOME / 2.0;
    let at = |x: f32, y: f32, z: f32| v(x, low + y, z);
    let red = shiny(palette::DOOR_RED);
    let blue = shiny(palette::WALL_NAVY.mix(palette::PIPE_WATER, 0.35));
    let beard = shiny(palette::EYE_WHITE);
    let skin = shiny(palette::SKIN_PEACH);
    for x in [-0.034f32, 0.034] {
        m.ball(
            at(x, 0.016, -0.014),
            v(0.030, 0.022, 0.044),
            Quat::IDENTITY,
            4,
            shiny(palette::BOOT),
        );
    }
    let coat: [Ring; 6] = [
        [low + 0.018, 0.062, 0.054, 0.0, 0.0],
        [low + 0.060, 0.076, 0.068, 0.0, 0.0],
        [low + 0.075, 0.076, 0.069, 0.0, 0.0],
        [low + 0.090, 0.074, 0.067, 0.0, 0.0],
        [low + 0.150, 0.050, 0.046, 0.0, 0.0],
        [low + 0.180, 0.0, 0.0, 0.0, 0.0],
    ];
    let belt = palette::BOOT;
    let color = blue.color;
    m.loft(&coat, 10, blue, &|r, _| {
        if r == 1 || r == 2 { belt } else { color }
    });
    m.ball(
        at(0.0, 0.075, -0.069),
        v(0.014, 0.012, 0.005),
        Quat::IDENTITY,
        3,
        shiny(palette::MONEY),
    );
    m.ball(
        at(0.0, 0.185, 0.0),
        v(0.048, 0.046, 0.046),
        Quat::IDENTITY,
        5,
        skin,
    );
    // The beard falls from ear to ear and ends in a point.
    m.limb(
        &[
            (at(0.0, 0.180, -0.022), 0.043),
            (at(0.0, 0.145, -0.046), 0.040),
            (at(0.0, 0.108, -0.064), 0.022),
            (at(0.006, 0.082, -0.070), 0.004),
        ],
        8,
        beard,
    );
    for x in [-1.0f32, 1.0] {
        // Moustache, angry eyebrow and a small dark eye.
        m.limb(
            &[
                (at(0.004 * x, 0.172, -0.058), 0.010),
                (at(0.026 * x, 0.168, -0.060), 0.010),
                (at(0.050 * x, 0.178, -0.044), 0.002),
            ],
            5,
            beard,
        );
        m.ball(
            at(0.017 * x, 0.196, -0.043),
            v(0.007, 0.008, 0.004),
            Quat::IDENTITY,
            3,
            shiny(palette::EYE_DARK),
        );
        m.limb(
            &[
                (at(0.006 * x, 0.203, -0.049), 0.006),
                (at(0.030 * x, 0.215, -0.040), 0.005),
            ],
            4,
            beard,
        );
        // Fists on the hips.
        m.limb(
            &[
                (at(0.045 * x, 0.140, 0.0), 0.020),
                (at(0.092 * x, 0.112, -0.004), 0.019),
                (at(0.072 * x, 0.082, -0.034), 0.017),
            ],
            6,
            blue,
        );
        m.ball(
            at(0.068 * x, 0.080, -0.044),
            v(0.017, 0.016, 0.016),
            Quat::IDENTITY,
            3,
            skin,
        );
    }
    m.ball(
        at(0.0, 0.184, -0.062),
        v(0.014, 0.013, 0.014),
        Quat::IDENTITY,
        4,
        skin.color(palette::BLUSH),
    );
    let hat: [Ring; 6] = [
        [low + 0.200, 0.050, 0.048, 0.0, 0.0],
        [low + 0.206, 0.057, 0.055, 0.0, 0.0],
        [low + 0.220, 0.055, 0.053, 0.0, 0.0],
        [low + 0.270, 0.036, 0.035, 0.0, 0.003],
        [low + 0.320, 0.017, 0.017, 0.004, 0.012],
        [low + 0.350, 0.0, 0.0, 0.014, 0.024],
    ];
    m.loft(&hat, 10, red, &|r, _| {
        if r == 0 {
            palette::ROOF_BRICK
        } else {
            palette::DOOR_RED
        }
    });
    m
}

/// How much larger a little gnome is drawn.
const LARGER: f32 = 1.9;

/// A little gnome with a lit fuse in the tip of its hat. The origin is its middle. It is as wide as
/// it can be and has no face, because it only shows in flight. It is drawn larger than it is, so that
/// one sees it from the garden across the fence.
#[inline(never)]
pub fn shard() -> Mesh {
    let mut m = Mesh::new();
    let blue = shiny(palette::PIPE_WATER.mix(palette::WALL_NAVY, 0.3));
    let red = shiny(palette::DOOR_RED);
    let boot = palette::BOOT;
    let coat: [Ring; 4] = [
        [-0.095, 0.034, 0.034, 0.0, 0.0],
        [-0.082, 0.050, 0.046, 0.0, 0.0],
        [-0.045, 0.048, 0.044, 0.0, 0.0],
        [0.005, 0.026, 0.026, 0.0, 0.0],
    ];
    m.loft(&coat, 6, blue, &|r, _| {
        if r == 0 { boot } else { blue.color }
    });
    m.ball(
        v(0.0, 0.004, 0.0),
        v(0.033, 0.030, 0.033),
        Quat::IDENTITY,
        3,
        shiny(palette::SKIN_PEACH),
    );
    // The beard is most of what one sees from the front.
    m.limb(
        &[
            (v(0.0, 0.006, -0.018), 0.034),
            (v(0.0, -0.030, -0.036), 0.026),
            (v(0.0, -0.066, -0.044), 0.002),
        ],
        5,
        shiny(palette::EYE_WHITE),
    );
    let hat: [Ring; 4] = [
        [0.010, 0.030, 0.030, 0.0, 0.0],
        [0.014, 0.050, 0.048, 0.0, 0.0],
        [0.055, 0.024, 0.024, 0.0, 0.004],
        [0.088, 0.003, 0.003, 0.006, 0.012],
    ];
    m.loft(&hat, 6, red, &|_, _| red.color);
    m.ball(
        v(0.010, 0.094, 0.016),
        Vec3::splat(0.012),
        Quat::IDENTITY,
        3,
        glow(palette::FIRE_HOT),
    );
    m.transform_from(0, Affine3A::from_scale(Vec3::splat(LARGER)));
    m
}

/// A bowling ball that has rolled over a few things. The origin is its middle.
#[inline(never)]
pub fn bowling_ball() -> Mesh {
    let mut m = Mesh::new();
    let (dark, light) = (palette::WALL_NAVY.shade(0.75), palette::WALL_LILAC);
    let rows: Vec<Ring> = (0..=9)
        .map(|r| {
            let (s, c) = (PI * r as f32 / 9.0).sin_cos();
            [-c * BALL, s * BALL, s * BALL, 0.0, 0.0]
        })
        .collect();
    // Swirls like marble.
    m.loft(&rows, 16, shiny(dark), &|r, q| {
        let swirl = (r as f32 * 0.9 + (q as f32 * TAU / 16.0).sin() * 1.6).sin();
        dark.mix(light, (swirl - 0.35).max(0.0) * 1.1)
    });
    // Three holes for the fingers.
    for (x, y) in [(-0.024, 0.030), (0.024, 0.030), (0.0, -0.022)] {
        let out = v(x, y, -0.1).normalize();
        m.dome(
            out * (BALL - 0.0025),
            v(0.015, 0.005, 0.015),
            toward(out),
            HALF,
            (1, 8),
            Surface::paint(palette::INK),
        );
    }
    m
}

/// A clay pot with a flower that does not mind flying. The origin is its middle.
#[inline(never)]
pub fn flower_pot() -> Mesh {
    let mut m = Mesh::new();
    let clay = Surface::new(palette::SOIL_CLAY, Material::Grit);
    let pot = [
        (0.0, -0.20),
        (0.105, -0.20),
        (0.150, 0.015),
        (0.178, 0.015),
        (0.184, 0.085),
        (0.160, 0.085),
        (0.150, 0.045),
    ];
    m.lathe(Vec3::ZERO, &pot, 12, clay);
    m.lathe(
        Vec3::ZERO,
        &[(0.155, 0.045), (0.08, 0.066), (0.0, 0.070)],
        9,
        Surface::new(palette::SOIL_TOPSOIL, Material::Grit),
    );
    let green = Surface::new(palette::GRASS, Material::Soft);
    m.limb(
        &[
            (v(0.0, 0.05, 0.0), 0.012),
            (v(0.012, 0.14, 0.0), 0.011),
            (v(0.0, 0.225, -0.015), 0.010),
        ],
        5,
        green,
    );
    for (a, tip) in [
        (0.4f32, 0.13f32),
        (1.7, 0.11),
        (2.9, 0.14),
        (4.1, 0.12),
        (5.3, 0.13),
    ] {
        let out = v(a.cos(), 0.0, a.sin());
        let side = v(-a.sin(), 0.0, a.cos()) * 0.030;
        let (root, mid, end) = (
            Vec3::Y * 0.06,
            out * tip * 0.6 + Vec3::Y * 0.15,
            out * tip * 1.25 + Vec3::Y * 0.10,
        );
        m.panel([root, mid - side, end, mid + side], green);
        m.panel([root, mid + side, end, mid - side], green);
    }
    let face = v(0.0, 0.235, -0.030);
    let tilt = Quat::from_rotation_x(-1.1);
    for i in 0..7 {
        let turn = tilt * Quat::from_rotation_y(i as f32 * TAU / 7.0);
        m.ball(
            face + turn * v(0.0, -0.004, 0.044),
            v(0.021, 0.008, 0.030),
            turn,
            3,
            Surface::paint(palette::BLOSSOM),
        );
    }
    m.dome(
        face,
        v(0.027, 0.018, 0.027),
        tilt,
        HALF,
        (2, 8),
        Surface::paint(palette::MONEY),
    );
    m
}

/// An iron pan with breakfast still in it. It lies flat with its handle to +Z, and the origin is
/// about its centre of mass.
#[inline(never)]
pub fn frying_pan() -> Mesh {
    let mut m = Mesh::new();
    let iron = shiny(palette::METAL_DARK.shade(0.62));
    let c = v(0.0, -0.02, -0.08);
    let pan = [
        (0.0, 0.0),
        (0.125, 0.0),
        (0.165, 0.045),
        (0.170, 0.050),
        (0.160, 0.050),
    ];
    m.lathe(c, &pan, 16, iron);
    let inside = [(0.161, 0.050), (0.122, 0.010), (0.0, 0.010)];
    m.lathe(c, &inside, 16, iron);
    // The egg has set hard long ago.
    let white: Vec<Vec3> = (0..14)
        .map(|i| {
            let a = i as f32 * TAU / 14.0;
            let r = 0.078 + 0.010 * (a * 3.0).sin() + 0.007 * (a * 2.0 + 1.0).cos();
            c + v(a.cos() * r - 0.01, 0.015, a.sin() * r)
        })
        .collect();
    let middle = c + v(-0.01, 0.022, 0.0);
    for i in 0..14 {
        let (a, b) = (white[i], white[(i + 1) % 14]);
        m.panel([middle, b, a, middle], shiny(palette::EYE_WHITE));
    }
    m.dome(
        c + v(0.004, 0.019, 0.008),
        v(0.031, 0.020, 0.031),
        Quat::IDENTITY,
        HALF,
        (2, 9),
        shiny(palette::PIPE_GAS.mix(palette::HAZARD, 0.4)),
    );
    let handle = [
        c + v(0.0, 0.036, 0.155),
        c + v(0.0, 0.058, 0.215),
        c + v(0.0, 0.066, 0.365),
    ];
    m.beam(handle[0], handle[1], (0.030, 0.014), 1.0, 0.004, iron);
    m.limb(
        &[
            (handle[1] - Vec3::Z * 0.01, 0.015),
            (handle[1].lerp(handle[2], 0.4), 0.020),
            (handle[2], 0.017),
        ],
        7,
        wood(palette::WOOD_DARK, Grain::Z),
    );
    nail(&mut m, c + v(0.0, 0.050, 0.185), Vec3::Y);
    m
}

/// A fork that was a tree last week. It is as wide as a door.
#[inline(never)]
pub fn slingshot() -> Mesh {
    let mut m = Mesh::new();
    let bark = Surface::new(palette::WOOD_DARK, Material::Wood);
    let cut = wood(palette::WOOD_LIGHT, Grain::X);
    let bow = v(0.0, 0.72, 0.0);
    m.limb(
        &[
            (v(0.02, -0.15, 0.02), 0.115),
            (v(0.0, 0.25, 0.0), 0.098),
            (v(-0.01, 0.52, 0.0), 0.100),
            (bow, 0.112),
        ],
        9,
        bark,
    );
    for (i, tip) in PRONGS.into_iter().enumerate() {
        let side = [-1.0, 1.0][i];
        let top = tip + Vec3::Y * 0.13;
        m.limb(
            &[
                (bow - Vec3::Y * 0.08, 0.09),
                (v(side * 0.27, 0.93, 0.0), 0.088),
                (v(side * 0.42, 1.22, 0.0), 0.076),
                (top - Vec3::Y * 0.03, 0.068),
            ],
            8,
            bark,
        );
        m.lathe(
            top - Vec3::Y * 0.04,
            &[(0.069, 0.0), (0.064, 0.024), (0.0, 0.028)],
            8,
            cut,
        );
        // Rope holds the rubber.
        for y in [-0.035f32, 0.0, 0.035] {
            let ring: Vec<Vec3> = (0..8)
                .map(|q| {
                    let (s, c) = (q as f32 * TAU / 8.0).sin_cos();
                    tip + v(c * 0.076, y + 0.006 * c, s * 0.076)
                })
                .collect();
            m.hoop(&ring, 0.017, 4, cloth(palette::DOOR_RED));
        }
    }
    // Pegs and a cross of two boards keep it up.
    for a in [0.6f32, 2.5] {
        let out = v(a.cos(), 0.0, a.sin());
        m.beam(
            out * -0.52 + Vec3::Y * 0.05,
            out * 0.52 + Vec3::Y * 0.05,
            (0.13, 0.07),
            1.0,
            0.015,
            wood(palette::WOOD_LIGHT.shade(0.9), Grain::X),
        );
        for end in [-0.44, 0.44] {
            nail(&mut m, out * end + Vec3::Y * 0.086, Vec3::Y);
        }
    }
    // One twig still thinks it is spring.
    m.limb(
        &[
            (v(0.36, 1.10, 0.03), 0.022),
            (v(0.50, 1.20, 0.09), 0.014),
            (v(0.58, 1.31, 0.10), 0.004),
        ],
        5,
        bark,
    );
    for (at, a) in [
        (v(0.50, 1.21, 0.10), 0.3f32),
        (v(0.56, 1.28, 0.10), 2.2),
        (v(0.58, 1.31, 0.10), 1.2),
    ] {
        let out = v(a.cos(), a.sin(), 0.35) * 0.12;
        let wide = v(-a.sin(), a.cos(), 0.0) * 0.035;
        let green = Surface::new(palette::GRASS_TIP, Material::Soft);
        let mid = at + out * 0.5;
        m.panel([at, mid - wide, at + out, mid + wide], green);
        m.panel([at, mid + wide, at + out, mid - wide], green);
    }
    m
}

/// A strap of rubber, one metre along +Y, to be stretched between the fork and what it shoots.
#[inline(never)]
pub fn band() -> Mesh {
    let mut m = Mesh::new();
    let rubber = Surface::paint(palette::WALL_CORAL);
    // Thinner in the middle, where it is stretched most.
    let at = [(0.0, 0.034), (0.2, 0.024), (0.8, 0.024), (1.0, 0.034)];
    for k in 0..3 {
        let ring = |(y, r): (f32, f32)| {
            [(-1.0, 1.0), (1.0, 1.0), (1.0, -1.0), (-1.0, -1.0)]
                .map(|(x, z)| v(x * r * 0.6, y, z * r))
        };
        let (low, high) = (ring(at[k]), ring(at[k + 1]));
        for i in 0..4 {
            let n = (i + 1) % 4;
            m.panel([low[i], low[n], high[n], high[i]], rubber);
        }
    }
    m
}

const TUBES: [(f32, f32); 6] = [
    (-0.2, -0.13),
    (0.0, -0.13),
    (0.2, -0.13),
    (-0.2, 0.13),
    (0.0, 0.13),
    (0.2, 0.13),
];

/// Six cardboard tubes in a crate, with a rocket in each.
#[inline(never)]
pub fn firework_box() -> Mesh {
    let mut m = Mesh::new();
    let pine = palette::WOOD_LIGHT;
    for side in [-1.0f32, 1.0] {
        for (i, y) in [0.13f32, 0.31, 0.49].into_iter().enumerate() {
            let tone = pine.shade(0.88 + 0.2 * noise(47, i as i32, side as i32));
            let slip = 0.012 * side * (i as f32 - 1.0);
            m.block(
                v(slip, y, side * 0.275),
                v(0.72, 0.145, 0.035),
                0.010,
                wood(tone, Grain::X),
            );
            m.block(
                v(side * 0.345, y, 0.0),
                v(0.035, 0.145, 0.52),
                0.010,
                wood(tone.shade(0.93), Grain::Z),
            );
        }
        for x in [-0.31, 0.31] {
            m.block(
                v(x, 0.30, side * 0.302),
                v(0.075, 0.60, 0.030),
                0.010,
                wood(pine.shade(0.78), Grain::Y),
            );
            nail(&mut m, v(x, 0.13, side * 0.317), Vec3::Z * side);
            nail(&mut m, v(x, 0.49, side * 0.317), Vec3::Z * side);
        }
    }
    // A star that warns nobody.
    let star = |i: usize, r: f32| {
        let a = i as f32 * TAU / 10.0;
        v(-a.sin() * r, 0.31 + a.cos() * r, -0.302)
    };
    let paint = Surface::paint(palette::DOOR_RED);
    for i in 0..5 {
        let (a, tip, b) = (
            star(i * 2 + 1, 0.058),
            star(i * 2, 0.135),
            star(i * 2 + 9, 0.058),
        );
        m.panel([v(0.0, 0.31, -0.302), a, tip, b], paint);
    }
    let colors = [
        palette::WALL_CORAL,
        palette::PIPE_WATER,
        palette::PIPE_GAS,
        palette::WALL_LILAC,
        palette::WALL_MINT,
        palette::BLOSSOM,
    ];
    for (i, (x, z)) in TUBES.into_iter().enumerate() {
        let tube = [
            (0.082, 0.10),
            (0.082, 0.70),
            (0.066, 0.70),
            (0.066, 0.50),
            (0.0, 0.50),
        ];
        m.lathe(v(x, 0.0, z), &tube, 9, cloth(colors[i]));
        // Only the tips of the rockets look out.
        m.lathe(
            v(x, 0.0, z),
            &[(0.045, 0.50), (0.045, 0.72)],
            7,
            shiny(palette::EYE_WHITE),
        );
        m.lathe(
            v(x, 0.0, z),
            &[(0.040, 0.715), (0.062, 0.720), (0.0, 0.86)],
            7,
            shiny(colors[(i + 2) % 6]),
        );
    }
    // The fuse.
    m.limb(
        &[
            (v(0.30, 0.60, 0.20), 0.012),
            (v(0.42, 0.52, 0.28), 0.012),
            (v(0.45, 0.25, 0.34), 0.012),
            (v(0.54, 0.05, 0.36), 0.011),
        ],
        5,
        cloth(palette::ROOT),
    );
    m
}

/// A rocket on its stick, 0.45 m long, with its flame. The front is -Z and the origin is its middle.
#[inline(never)]
pub fn rocket() -> Mesh {
    let mut m = Mesh::new();
    let red = shiny(palette::DOOR_RED);
    bore(
        &mut m,
        Vec3::ZERO,
        &[(0.0, -0.225), (0.055, -0.115)],
        8,
        red,
    );
    bore(
        &mut m,
        Vec3::ZERO,
        &[
            (0.055, -0.115),
            (0.041, -0.112),
            (0.040, 0.075),
            (0.028, 0.085),
        ],
        8,
        red,
    );
    // A paper band and the stick.
    bore(
        &mut m,
        Vec3::ZERO,
        &[(0.0415, -0.05), (0.0415, 0.02)],
        8,
        shiny(palette::EYE_WHITE),
    );
    m.beam(
        v(0.0, -0.045, -0.04),
        v(0.0, -0.045, 0.225),
        (0.012, 0.012),
        1.0,
        0.002,
        wood(palette::WOOD_LIGHT, Grain::Z),
    );
    for (r, long, c) in [
        (0.034, 0.24, palette::HAZARD),
        (0.020, 0.15, palette::EYE_WHITE),
    ] {
        bore(
            &mut m,
            Vec3::ZERO,
            &[(r * 0.6, 0.083), (r, 0.12), (0.0, 0.083 + long)],
            6,
            glow(c),
        );
    }
    m
}

/// A mower with a face, and it is not a happy one. The front is -Z.
#[inline(never)]
pub fn lawnmower() -> Mesh {
    let mut m = Mesh::new();
    let red = shiny(palette::DOOR_RED);
    let dark = shiny(palette::METAL_DARK);
    // The deck: a bowl upside down, longer than wide.
    let deck: [Ring; 5] = [
        [0.10, 0.285, 0.365, 0.0, -0.10],
        [0.17, 0.300, 0.380, 0.0, -0.10],
        [0.25, 0.275, 0.350, 0.0, -0.10],
        [0.32, 0.180, 0.235, 0.0, -0.08],
        [0.33, 0.0, 0.0, 0.0, -0.08],
    ];
    m.loft(&deck, 16, red, &|r, _| {
        if r == 0 {
            palette::ROOF_BRICK.shade(0.8)
        } else {
            palette::DOOR_RED
        }
    });
    m.lathe(
        v(0.0, 0.0, -0.10),
        &[(0.0, 0.11), (0.28, 0.10)],
        12,
        Surface::paint(palette::INK),
    );
    for z in [-0.35, 0.16] {
        for x in [-0.315, 0.315] {
            disc(
                &mut m,
                v(x, 0.125, z),
                if z < 0.0 { 0.115 } else { 0.125 },
                palette::PIPE_GAS,
            );
        }
    }
    // The engine: a drum with ribs, a cap and a cord to pull.
    let drum = [
        (0.0, 0.30),
        (0.145, 0.30),
        (0.150, 0.345),
        (0.125, 0.355),
        (0.150, 0.370),
        (0.125, 0.385),
        (0.150, 0.400),
        (0.140, 0.440),
        (0.075, 0.470),
        (0.0, 0.475),
    ];
    m.lathe(v(0.0, 0.0, -0.05), &drum, 12, dark);
    m.lathe(
        v(0.0, 0.0, -0.05),
        &[(0.055, 0.470), (0.055, 0.500), (0.0, 0.506)],
        8,
        shiny(palette::PIPE_GAS),
    );
    // The exhaust puffs to the side.
    spool(
        &mut m,
        v(0.19, 0.36, -0.05),
        &[
            (0.032, -0.06),
            (0.032, 0.03),
            (0.045, 0.03),
            (0.045, 0.085),
            (0.0, 0.07),
        ],
        8,
        shiny(palette::METAL),
    );
    // Eyes and a row of teeth.
    for x in [-1.0f32, 1.0] {
        let eye = v(0.105 * x, 0.29, -0.375);
        let out = v(0.12 * x, 0.25, -1.0).normalize();
        m.ball(
            eye,
            Vec3::splat(0.068),
            Quat::IDENTITY,
            6,
            shiny(palette::EYE_WHITE),
        );
        m.dome(
            eye + (out + v(-0.12 * x, -0.1, 0.0)).normalize() * 0.058,
            v(0.026, 0.014, 0.026),
            toward(out),
            HALF,
            (1, 8),
            shiny(palette::EYE_DARK),
        );
        // A brow that says it all.
        m.beam(
            eye + v(-0.075 * x, 0.030, -0.042),
            eye + v(0.075 * x, 0.095, -0.022),
            (0.030, 0.050),
            0.9,
            0.008,
            red.color(palette::ROOF_BRICK.shade(0.75)),
        );
    }
    for i in 0..7 {
        let a = (i as f32 - 3.0) * 0.17;
        let at = v(0.292 * a.sin(), 0.135, -0.10 - 0.380 * a.cos());
        let turn = Quat::from_rotation_y(-a);
        let out = turn * Vec3::NEG_Z;
        let wide = turn * Vec3::X * 0.021;
        let tall = Vec3::Y * if i % 2 == 0 { 0.046 } else { 0.036 };
        let bone = shiny(palette::BONE);
        let front = at + out * 0.014;
        m.panel(
            [front + wide, front - wide, front - tall, front - tall],
            bone,
        );
        m.panel(
            [
                front + wide,
                front - wide,
                front - wide + Vec3::Y * 0.012,
                front + wide + Vec3::Y * 0.012,
            ],
            bone,
        );
    }
    // The bag behind, full of grass.
    let bag: [Ring; 5] = [
        [0.12, 0.14, 0.13, 0.0, 0.36],
        [0.18, 0.20, 0.17, 0.0, 0.38],
        [0.36, 0.21, 0.18, 0.0, 0.38],
        [0.45, 0.17, 0.14, 0.0, 0.36],
        [0.47, 0.0, 0.0, 0.0, 0.36],
    ];
    let canvas = palette::HEDGE.mix(palette::GRASS, 0.3);
    m.loft(&bag, 10, cloth(canvas), &|r, _| {
        if r == 2 { canvas.shade(1.2) } else { canvas }
    });
    for (i, a) in [0.5f32, 1.6, 2.4, 3.6, 5.0].into_iter().enumerate() {
        let root = v(0.10 * a.cos(), 0.44, 0.36 + 0.08 * a.sin());
        let tip = root + v(0.06 * a.cos(), 0.09 + 0.02 * i as f32, 0.06 * a.sin());
        let side = v(-a.sin(), 0.0, a.cos()) * 0.018;
        let blade = Surface::new(palette::GRASS_TIP, Material::Grass);
        m.panel([root - side, root + side, tip, tip], blade);
        m.panel([root + side, root - side, tip, tip], blade);
    }
    // The handle leans back over the bag.
    for x in [-1.0f32, 1.0] {
        m.limb(
            &[
                (v(0.23 * x, 0.22, 0.14), 0.018),
                (v(0.235 * x, 0.62, 0.36), 0.017),
                (v(0.225 * x, 0.90, 0.56), 0.017),
            ],
            6,
            shiny(palette::METAL),
        );
    }
    spool(
        &mut m,
        v(0.0, 0.90, 0.56),
        &[(0.0, -0.25), (0.024, -0.25), (0.024, 0.25), (0.0, 0.25)],
        7,
        Surface::paint(palette::CABLE_BLACK),
    );
    m
}

/// One metre of water along +Y, to be stretched along a jet. `r` is its radius. It is thickest near
/// its front, so that a row of them seems to run.
#[inline(never)]
pub(super) fn stream(r: f32) -> Mesh {
    let mut m = Mesh::new();
    let white = palette::EYE_WHITE;
    let blue = palette::PIPE_WATER.mix(white, 0.30);
    let sway = |y: f32, k: f32| v((y * 7.0 + k).sin(), 0.0, (y * 5.0 + k).cos()) * r * 0.22;
    let rows: Vec<Ring> = [
        (-0.12, 0.0),
        (0.10, 0.55),
        (0.35, 0.80),
        (0.62, 0.95),
        (0.85, 0.85),
        (1.05, 0.0),
    ]
    .map(|(y, k)| {
        let c = sway(y, 0.0);
        [y, r * k, r * k, c.x, c.z]
    })
    .into();
    // White streaks run around it.
    m.loft(&rows, 7, shiny(blue), &|row, q| match (q + row) % 7 {
        0 => white,
        1 | 4 => blue.mix(white, 0.45),
        _ => blue,
    });
    for i in 0..4 {
        let a = i as f32 * 2.1;
        let at = v(
            a.cos() * r * 1.25,
            0.15 + 0.24 * i as f32,
            a.sin() * r * 1.25,
        );
        let size = r * (0.16 + 0.12 * noise(61, i, 0));
        m.ball(
            at,
            v(size, size * 1.7, size),
            Quat::IDENTITY,
            3,
            shiny(blue.mix(white, 0.5)),
        );
    }
    m
}

/// The jet of the garden hose.
pub fn jet() -> Mesh {
    stream(0.055)
}

/// Where a jet of water lands: a crown of drops and a puddle of foam. The origin is on the ground.
#[inline(never)]
pub fn splash() -> Mesh {
    let mut m = Mesh::new();
    let white = palette::EYE_WHITE;
    let blue = palette::PIPE_WATER.mix(white, 0.45);
    for i in 0..8 {
        let a = i as f32 * TAU / 8.0 + 0.2 * noise(53, i, 0);
        let far = 0.16 + 0.10 * noise(53, i, 1);
        let up = 0.12 + 0.16 * noise(53, i, 2);
        let out = v(a.cos(), 0.0, a.sin());
        m.limb(
            &[
                (out * far * 0.35, 0.035),
                (out * far + Vec3::Y * up * 0.8, 0.030),
                (out * far * 1.5 + Vec3::Y * up, 0.005),
            ],
            4,
            shiny(blue.mix(white, 0.5 * noise(53, i, 3))),
        );
    }
    m.dome(
        Vec3::ZERO,
        v(0.24, 0.10, 0.24),
        Quat::IDENTITY,
        HALF,
        (2, 9),
        shiny(white),
    );
    m
}

/// The nozzle of the garden hose with the end of the hose. The handle runs along Y and the water
/// comes out at -Z.
#[inline(never)]
pub fn nozzle() -> Mesh {
    let mut m = Mesh::new();
    let brass = shiny(palette::PIPE_GAS.mix(palette::PIPE_COPPER, 0.45));
    let teal = shiny(palette::WALL_TEAL);
    let c = v(0.0, 0.075, 0.0);
    let barrel = [
        (0.0, -0.205),
        (0.020, -0.215),
        (0.034, -0.205),
        (0.030, -0.170),
        (0.021, -0.150),
        (0.024, -0.050),
        (0.033, -0.035),
        (0.033, 0.030),
        (0.020, 0.048),
        (0.0, 0.050),
    ];
    bore(&mut m, c, &barrel, 10, brass);
    bore(
        &mut m,
        c,
        &[
            (0.030, -0.120),
            (0.034, -0.110),
            (0.034, -0.085),
            (0.026, -0.075),
        ],
        10,
        teal,
    );
    m.beam(
        c + v(0.0, -0.01, 0.005),
        v(0.0, -0.075, 0.030),
        (0.036, 0.046),
        0.9,
        0.010,
        teal,
    );
    // The lever.
    m.beam(
        c + v(0.0, 0.0, -0.045),
        v(0.0, -0.030, -0.040),
        (0.016, 0.010),
        0.9,
        0.003,
        shiny(palette::METAL),
    );
    let hose = shiny(palette::GRASS.mix(palette::HEDGE, 0.35));
    m.lathe(
        v(0.0, -0.105, 0.036),
        &[(0.0, 0.0), (0.027, 0.0), (0.027, 0.035), (0.0, 0.035)],
        8,
        brass,
    );
    m.limb(
        &[
            (v(0.0, -0.09, 0.035), 0.019),
            (v(0.01, -0.19, 0.055), 0.019),
            (v(0.05, -0.32, 0.12), 0.019),
            (v(0.12, -0.42, 0.24), 0.019),
            (v(0.16, -0.50, 0.45), 0.019),
        ],
        8,
        hose,
    );
    m
}

/// A leaf blower for two hands. The grip is at the origin, along Y, and the air leaves at -Z.
#[inline(never)]
pub fn leaf_blower() -> Mesh {
    let mut m = Mesh::new();
    let orange = shiny(palette::HAZARD);
    let dark = shiny(palette::METAL_DARK.shade(0.7));
    // The housing of the fan is a fat snail above the grip.
    let c = v(0.0, 0.095, 0.02);
    spool(
        &mut m,
        c,
        &[
            (0.0, -0.058),
            (0.055, -0.058),
            (0.086, -0.040),
            (0.090, 0.040),
            (0.055, 0.058),
            (0.0, 0.058),
        ],
        12,
        orange,
    );
    for i in 0..5 {
        let (s, co) = (i as f32 * TAU / 5.0).sin_cos();
        for x in [-0.060f32, 0.060] {
            m.beam(
                c + v(x, s * 0.012, co * 0.012),
                c + v(x, s * 0.048, co * 0.048),
                (0.009, 0.007),
                1.0,
                0.002,
                dark,
            );
        }
    }
    // The long nose, wide and flat at its end.
    let start = m.vertices.len();
    let mouth = [(0.0, -0.53), (0.038, -0.57)];
    bore(
        &mut m,
        v(0.0, 0.070, 0.0),
        &mouth,
        10,
        Surface::paint(palette::INK),
    );
    let nose = [
        (0.038, -0.57),
        (0.040, -0.48),
        (0.034, -0.28),
        (0.044, -0.10),
        (0.050, -0.02),
    ];
    bore(&mut m, v(0.0, 0.070, 0.0), &nose, 10, dark);
    m.bend_from(start, |p| {
        let k = ((-p.z - 0.32) / 0.25).clamp(0.0, 1.0);
        v(p.x * (1.0 + 0.9 * k), p.y, p.z)
    });
    let collar = [
        (0.044, -0.150),
        (0.052, -0.145),
        (0.052, -0.105),
        (0.044, -0.100),
    ];
    bore(&mut m, v(0.0, 0.070, 0.0), &collar, 10, orange);
    // The grip, with a trigger, and a battery below it.
    m.beam(
        v(0.0, 0.050, 0.005),
        v(0.0, -0.070, 0.022),
        (0.034, 0.044),
        0.95,
        0.010,
        dark,
    );
    m.block(
        v(0.0, 0.010, -0.026),
        v(0.014, 0.030, 0.016),
        0.004,
        shiny(palette::DOOR_RED),
    );
    m.block(v(0.0, -0.090, 0.020), v(0.062, 0.045, 0.100), 0.010, orange);
    m
}

/// A gust: one metre of air along +Y with leaves in it, to be stretched.
#[inline(never)]
pub fn gust() -> Mesh {
    let mut m = Mesh::new();
    let leaves = [
        palette::HAZARD,
        palette::GRASS_TIP,
        palette::DOOR_RED,
        palette::MONEY,
    ];
    for i in 0..9 {
        let a = i as f32 * 2.4;
        let y = (i as f32 + 0.5) / 9.0;
        let r = 0.05 + 0.16 * noise(59, i, 0);
        let at = v(a.cos() * r, y, a.sin() * r);
        let turn = Quat::from_rotation_y(a) * Quat::from_rotation_x(1.0 + 2.0 * noise(59, i, 1));
        let p = |x: f32, z: f32| at + turn * v(x, 0.0, z);
        let size = 0.055 + 0.030 * noise(59, i, 2);
        let leaf = Surface::new(leaves[i as usize % 4], Material::Soft);
        let around = [
            p(0.0, -size),
            p(-size * 0.6, 0.0),
            p(0.0, size),
            p(size * 0.6, 0.0),
        ];
        let [a, b, c, d] = around;
        m.panel([a, b, c, d], leaf);
        m.panel([d, c, b, a], leaf);
    }
    // Lines that show the wind.
    for i in 0..4 {
        let a = i as f32 * FRAC_PI_2 + 0.5;
        let out = v(a.cos(), 0.0, a.sin()) * (0.12 + 0.05 * (i % 2) as f32);
        let low = 0.12 * i as f32;
        let side = v(-a.sin(), 0.0, a.cos()) * 0.007;
        let (from, to) = (out + Vec3::Y * low, out * 1.25 + Vec3::Y * (low + 0.5));
        let mid = from.lerp(to, 0.5);
        m.panel([from, mid + side, to, mid - side], glow(palette::CLOUD));
        m.panel([from, mid - side, to, mid + side], glow(palette::CLOUD));
    }
    m
}
