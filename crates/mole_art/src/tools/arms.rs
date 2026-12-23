//! The potato cannon, the laser, and the two things that stop them.
//!
//! A machine comes as a stand and a part that turns on it. The turning part has its origin at the
//! pivot.

use super::{cloth, nail, shiny, spool, v, wood};
use crate::house::kit::{noise, rail};
use crate::mesh::{Grain, Material, Mesh, Surface};
use crate::palette::{self, Rgb};
use glam::{Affine3A, Quat, Vec3};
use std::f32::consts::{FRAC_PI_2, TAU};

/// The barrel turns this high above the lawn, and its mouth is this far ahead.
pub const PIVOT: f32 = 1.1;
pub const MOUTH: f32 = 0.8;
/// The same for the laser and its lens.
pub const EYE: f32 = 1.2;
pub const LENS: f32 = 0.55;
/// Radius of a potato.
pub const POTATO: f32 = 0.09;
/// Width, height and thickness.
pub const MATTRESS: Vec3 = v(1.6, 1.9, 0.24);
pub const MIRROR: Vec3 = v(1.2, 1.9, 0.08);

/// Spins a profile around the Z axis: `(radius, z)` points from the front to the back.
#[inline(never)]
pub(super) fn bore(m: &mut Mesh, at: Vec3, profile: &[(f32, f32)], segs: u32, s: Surface) {
    let mut part = Mesh::new();
    part.lathe(Vec3::ZERO, profile, segs, s);
    let turn = Quat::from_rotation_x(FRAC_PI_2);
    m.append_at(&part, Affine3A::from_rotation_translation(turn, at));
}

/// A solid wheel from a toy cart, turning about X. 200 triangles.
#[inline(never)]
pub(super) fn disc(m: &mut Mesh, at: Vec3, r: f32, rim: Rgb) {
    let w = r * 0.24;
    let tyre = [
        (r * 0.74, -w),
        (r * 0.96, -w * 0.9),
        (r, 0.0),
        (r * 0.96, w * 0.9),
        (r * 0.74, w),
    ];
    spool(m, at, &tyre, 12, Surface::paint(palette::CABLE_BLACK));
    let plate = [
        (0.0, -w * 1.5),
        (r * 0.2, -w * 1.3),
        (r * 0.26, -w * 0.4),
        (r * 0.76, -w * 0.7),
        (r * 0.76, w * 0.7),
        (r * 0.26, w * 0.4),
        (r * 0.2, w * 1.3),
        (0.0, w * 1.5),
    ];
    spool(m, at, &plate, 8, shiny(rim));
}

/// The wheels and the carriage of the cannon.
#[inline(never)]
pub fn cannon() -> Mesh {
    let mut m = Mesh::new();
    let axle = v(0.0, 0.31, 0.06);
    for side in [-1.0f32, 1.0] {
        disc(
            &mut m,
            axle + Vec3::X * side * 0.47,
            0.31,
            palette::WALL_TEAL,
        );
        // A cheek from an old shelf, with the paint still on it.
        let x = |out: f32| side * (0.235 + out);
        let (a, b) = (x(-0.035), x(0.035));
        let (left, right) = (a.min(b), a.max(b));
        let at = |x: f32, i: usize| match i {
            0 => v(x, 0.24, -0.24),
            1 => v(x, PIVOT + 0.09, -0.11),
            2 => v(x, 0.20, 0.42),
            _ => v(x, PIVOT + 0.07, 0.12),
        };
        let corners = std::array::from_fn(|i| {
            let x = if i & 1 == 0 { left } else { right };
            at(x, (i >> 1 & 1) | (i >> 2) << 1)
        });
        let paint = palette::WOOD_LIGHT.mix(palette::WALL_BUTTER, 0.35);
        m.hexa(
            corners,
            0.022,
            wood(paint.shade(1.0 - 0.05 * side), Grain::Y),
        );
        // The bearing is a tin lid.
        let lid = [
            (0.0, -0.05),
            (0.075, -0.045),
            (0.085, 0.0),
            (0.075, 0.045),
            (0.0, 0.05),
        ];
        spool(
            &mut m,
            v(x(0.02), PIVOT, 0.0),
            &lid,
            8,
            shiny(palette::METAL),
        );
        for (y, z) in [(0.46, -0.14), (0.46, 0.30)] {
            nail(&mut m, v(x(0.038), y, z), Vec3::X * side);
        }
    }
    let rod = [(0.0, -0.52), (0.03, -0.52), (0.03, 0.52), (0.0, 0.52)];
    spool(&mut m, axle, &rod, 6, shiny(palette::METAL_DARK));
    let dark = palette::WOOD_DARK.shade(1.1);
    let across = |m: &mut Mesh, y: f32, z: f32| {
        let s = wood(dark, Grain::X);
        m.beam(v(-0.26, y, z), v(0.26, y, z), (0.09, 0.10), 1.0, 0.02, s);
    };
    across(&mut m, 0.50, -0.17);
    across(&mut m, 0.42, 0.30);
    // The trail digs into the lawn behind it.
    let trail = wood(dark, Grain::Z);
    m.beam(
        v(0.0, 0.46, 0.20),
        v(0.03, 0.07, 1.22),
        (0.13, 0.11),
        0.85,
        0.022,
        trail,
    );
    // A bucket of potatoes hangs on the trail.
    let pail = v(0.25, 0.0, 0.74);
    let tin = shiny(palette::PIPE_WATER.mix(palette::METAL, 0.35));
    let sides = [
        (0.0, 0.01),
        (0.13, 0.01),
        (0.175, 0.28),
        (0.19, 0.29),
        (0.18, 0.31),
        (0.168, 0.305),
        (0.16, 0.24),
        (0.0, 0.22),
    ];
    m.lathe(pail, &sides, 9, tin);
    for (i, (x, y, z)) in [
        (-0.06, 0.30, 0.03),
        (0.07, 0.30, -0.04),
        (0.02, 0.31, 0.09),
        (0.0, 0.37, 0.0),
    ]
    .into_iter()
    .enumerate()
    {
        let turn = Quat::from_euler(glam::EulerRot::YXZ, i as f32 * 1.9, 0.5, 0.0);
        m.ball(pail + v(x, y, z), v(0.085, 0.06, 0.065), turn, 3, peel(i));
    }
    m
}

fn peel(i: usize) -> Surface {
    let skin = palette::ROOT.mix(palette::SOIL_TOPSOIL, 0.12 + 0.14 * (i % 3) as f32);
    Surface::new(skin, Material::Grit)
}

/// The barrel: a drain pipe with a funnel in front and a fire extinguisher for the pressure.
#[inline(never)]
pub fn cannon_barrel() -> Mesh {
    let mut m = Mesh::new();
    let dark = Surface::paint(palette::EYE_DARK);
    bore(
        &mut m,
        Vec3::ZERO,
        &[(0.0, -0.52), (0.095, -0.52), (0.10, -0.72)],
        12,
        dark,
    );
    let funnel = [
        (0.10, -0.70),
        (0.125, -MOUTH + 0.01),
        (0.165, -MOUTH),
        (0.172, -0.785),
        (0.13, -0.66),
        (0.118, -0.60),
    ];
    bore(&mut m, Vec3::ZERO, &funnel, 14, shiny(palette::METAL));
    let orange = Surface::paint(palette::PIPE_COPPER);
    bore(
        &mut m,
        Vec3::ZERO,
        &[(0.112, -0.64), (0.112, 0.20)],
        12,
        orange,
    );
    // The chamber is a wider pipe with a screw cap.
    let chamber = [
        (0.10, 0.10),
        (0.155, 0.14),
        (0.165, 0.20),
        (0.165, 0.50),
        (0.15, 0.53),
    ];
    bore(
        &mut m,
        Vec3::ZERO,
        &chamber,
        12,
        Surface::paint(palette::PIPE_COPPER.shade(0.86)),
    );
    let cap = [
        (0.17, 0.50),
        (0.18, 0.52),
        (0.18, 0.60),
        (0.15, 0.625),
        (0.0, 0.63),
    ];
    bore(&mut m, Vec3::ZERO, &cap, 9, shiny(palette::METAL_DARK));
    let grip = shiny(palette::DOOR_RED);
    m.beam(
        v(-0.13, 0.03, 0.665),
        v(0.13, -0.03, 0.665),
        (0.05, 0.05),
        0.9,
        0.015,
        grip,
    );
    // Clips and tape where the pipe once broke.
    for (z, r, wide, s) in [
        (-0.36, 0.123, 0.03, shiny(palette::METAL)),
        (0.0, 0.128, 0.045, shiny(palette::METAL_DARK)),
        (-0.20, 0.118, 0.05, cloth(palette::PAPER)),
    ] {
        bore(
            &mut m,
            v(0.0, 0.0, z),
            &[
                (r - 0.012, -wide),
                (r, -wide * 0.8),
                (r, wide * 0.8),
                (r - 0.012, wide),
            ],
            10,
            s,
        );
    }
    // The fire extinguisher under the pipe.
    let tank = v(0.0, -0.205, 0.0);
    let body = [
        (0.0, -0.44),
        (0.035, -0.43),
        (0.075, -0.38),
        (0.082, -0.33),
        (0.082, 0.10),
        (0.06, 0.15),
        (0.025, 0.17),
        (0.025, 0.24),
        (0.0, 0.24),
    ];
    bore(&mut m, tank, &body, 9, shiny(palette::DOOR_RED));
    bore(
        &mut m,
        tank,
        &[
            (0.083, -0.18),
            (0.0845, -0.17),
            (0.0845, -0.02),
            (0.083, -0.01),
        ],
        9,
        Surface::paint(palette::TRIM_CREAM),
    );
    let hose = [
        v(0.0, -0.205, 0.22),
        v(0.10, -0.20, 0.33),
        v(0.17, -0.10, 0.36),
        v(0.15, 0.0, 0.33),
    ];
    rail(
        &mut m,
        &hose,
        Vec3::Y,
        (0.035, 0.035),
        0.012,
        false,
        Surface::paint(palette::CABLE_BLACK),
    );
    // The gauge sits on top, where the shooter sees it, and it is always in the red.
    let face = v(0.0, 0.225, 0.33);
    m.beam(
        v(0.0, 0.14, 0.33),
        v(0.0, 0.20, 0.33),
        (0.03, 0.03),
        1.0,
        0.006,
        shiny(palette::METAL),
    );
    let case = [
        (0.0, -0.03),
        (0.06, -0.025),
        (0.068, 0.0),
        (0.068, 0.02),
        (0.055, 0.028),
    ];
    bore(&mut m, face, &case, 8, shiny(palette::PIPE_GAS));
    bore(
        &mut m,
        face,
        &[(0.056, 0.022), (0.0, 0.024)],
        8,
        Surface::paint(palette::EYE_WHITE),
    );
    let needle = [
        v(-0.007, -0.01, 0.027),
        v(0.007, -0.01, 0.027),
        v(0.04, 0.032, 0.027),
        v(0.036, 0.036, 0.027),
    ];
    m.panel(needle, Surface::paint(palette::DOOR_RED));
    m
}

/// What the cannon shoots.
#[inline(never)]
pub fn potato() -> Mesh {
    let mut m = Mesh::new();
    m.ball(
        Vec3::ZERO,
        v(0.066, 0.062, POTATO),
        Quat::IDENTITY,
        5,
        peel(0),
    );
    m.bend_from(0, |p| {
        p + v(0.0, 0.012, 0.006) * (p.z * 38.0).sin() + Vec3::X * 0.01 * (p.y * 50.0 + 1.0).sin()
    });
    m.tint_from(0, |p, c| {
        let spot = noise(5, (p.x * 45.0) as i32, (p.z * 45.0) as i32);
        c.shade(if spot > 0.75 { 0.72 } else { 0.96 + 0.1 * spot })
    });
    let far = |p: &[f32; 3]| Vec3::from(*p).length() / POTATO;
    let most = m.vertices.iter().map(|v| far(&v.pos)).fold(1.0, f32::max);
    m.transform_from(0, Affine3A::from_scale(Vec3::splat(1.0 / most)));
    m
}

/// The stand of the laser: three broomsticks and a car battery.
#[inline(never)]
pub fn laser() -> Mesh {
    let mut m = Mesh::new();
    let hub = v(0.0, 0.94, 0.0);
    for i in 0..3 {
        let (s, c) = (i as f32 * TAU / 3.0 + TAU / 12.0).sin_cos();
        let out = v(c, 0.0, s);
        let paint = [palette::WALL_CORAL, palette::WALL_SKY, palette::WALL_BUTTER][i];
        let (top, foot) = (hub + out * 0.07, out * 0.50 + Vec3::Y * 0.03);
        m.beam(top, foot, (0.05, 0.05), 0.9, 0.016, wood(paint, Grain::Y));
        m.block(
            foot,
            v(0.09, 0.06, 0.09),
            0.02,
            Surface::paint(palette::CABLE_BLACK),
        );
    }
    let post = [
        (0.0, 0.84),
        (0.09, 0.86),
        (0.10, 0.93),
        (0.05, 0.98),
        (0.045, 1.09),
        (0.12, 1.10),
        (0.12, 1.125),
        (0.0, 1.13),
    ];
    m.lathe(Vec3::ZERO, &post, 10, shiny(palette::METAL_DARK));
    // A board between the legs carries the battery.
    m.block(
        v(0.0, 0.40, 0.0),
        v(0.44, 0.035, 0.34),
        0.01,
        wood(palette::WOOD_LIGHT, Grain::X),
    );
    let box_at = v(0.0, 0.53, 0.0);
    m.block(
        box_at,
        v(0.32, 0.21, 0.20),
        0.02,
        Surface::paint(palette::WALL_NAVY),
    );
    m.block(
        box_at + Vec3::Y * 0.115,
        v(0.33, 0.04, 0.21),
        0.012,
        Surface::paint(palette::CABLE_BLACK),
    );
    let flash = Surface::new(palette::PIPE_GAS, Material::Paint);
    for (z, k) in [(-0.103, 1.0), (0.103, -1.0)] {
        let p = |x: f32, y: f32| box_at + v(x * k, y, z);
        m.panel(
            [
                p(0.03, 0.07),
                p(-0.05, -0.015),
                p(-0.005, -0.015),
                p(0.035, 0.07),
            ],
            flash,
        );
        m.panel(
            [
                p(0.01, 0.01),
                p(-0.04, -0.08),
                p(-0.03, -0.08),
                p(0.055, 0.01),
            ],
            flash,
        );
    }
    for (side, paint) in [(-1.0, palette::CABLE_RED), (1.0, palette::CABLE_BLACK)] {
        let pole = box_at + v(side * 0.10, 0.13, 0.0);
        m.lathe(
            pole,
            &[(0.024, 0.0), (0.02, 0.04), (0.0, 0.045)],
            6,
            shiny(palette::METAL),
        );
        let cable = [
            pole + Vec3::Y * 0.03,
            pole + v(side * 0.10, 0.12, 0.05),
            pole + v(side * 0.06, 0.32, 0.10),
            v(side * 0.05, 1.10, 0.08),
        ];
        rail(
            &mut m,
            &cable,
            Vec3::Z,
            (0.024, 0.024),
            0.008,
            false,
            Surface::paint(paint),
        );
    }
    m
}

/// The turning part of the laser: a toaster behind the lens of a magnifying glass.
#[inline(never)]
pub fn laser_head() -> Mesh {
    let mut m = Mesh::new();
    let chrome = palette::METAL.mix(palette::TRIM_CREAM, 0.35);
    let body = v(0.0, 0.05, 0.13);
    m.block(body, v(0.27, 0.25, 0.42), 0.05, shiny(chrome));
    m.block(
        body - Vec3::Y * 0.12,
        v(0.29, 0.05, 0.44),
        0.018,
        Surface::paint(palette::CABLE_BLACK),
    );
    // Two slots that glow, and one slice of toast.
    for x in [-0.055, 0.055] {
        let p = |a: f32, b: f32| body + v(x + a, 0.1265, b);
        let slot = [
            p(-0.024, 0.14),
            p(0.024, 0.14),
            p(0.024, -0.14),
            p(-0.024, -0.14),
        ];
        m.panel(slot, Surface::new(palette::HAZARD, Material::Glow));
    }
    m.block(
        body + v(0.055, 0.15, 0.0),
        v(0.028, 0.11, 0.17),
        0.013,
        Surface::new(palette::WALL_HONEY, Material::Grit),
    );
    let lever = Surface::paint(palette::DOOR_RED);
    m.block(
        body + v(0.15, 0.03, 0.10),
        v(0.05, 0.035, 0.07),
        0.012,
        lever,
    );
    // Rings from curtain rods, smaller and smaller, lead to the lens.
    let nose = v(0.0, 0.0, 0.0);
    let fins = [
        (0.085, -0.42),
        (0.075, -0.33),
        (0.12, -0.325),
        (0.12, -0.295),
        (0.065, -0.285),
        (0.065, -0.235),
        (0.13, -0.225),
        (0.13, -0.19),
        (0.065, -0.18),
        (0.065, -0.06),
    ];
    bore(&mut m, nose, &fins, 11, shiny(palette::PIPE_COPPER));
    let hoop = [
        (0.105, -0.44),
        (0.105, -LENS + 0.01),
        (0.125, -LENS),
        (0.135, -0.53),
        (0.13, -0.42),
        (0.08, -0.40),
    ];
    bore(
        &mut m,
        nose,
        &hoop,
        13,
        Surface::paint(palette::WALL_LILAC.shade(0.8)),
    );
    let lens = Surface::new(
        palette::ALERT.mix(palette::WINDOW_GLOW, 0.25),
        Material::Glow,
    );
    bore(
        &mut m,
        nose,
        &[(0.0, -LENS + 0.015), (0.06, -LENS + 0.028), (0.106, -0.49)],
        13,
        lens,
    );
    // An aerial from a radio, and the bolt it all turns on.
    for (x, lean) in [(-0.08, -0.13), (0.08, 0.10)] {
        let (low, high) = (body + v(x, 0.11, 0.17), body + v(x + lean, 0.40, 0.21));
        m.beam(low, high, (0.014, 0.014), 0.6, 0.004, shiny(palette::METAL));
        m.ball(high, Vec3::splat(0.026), Quat::IDENTITY, 3, lever);
    }
    spool(
        &mut m,
        Vec3::ZERO,
        &[(0.0, -0.165), (0.045, -0.16), (0.045, 0.16), (0.0, 0.165)],
        8,
        shiny(palette::METAL_DARK),
    );
    m
}

/// A shot of the laser: one metre along +Y, to be stretched. Hot in the middle of each side.
pub fn beam() -> Mesh {
    let hot = palette::EYE_WHITE.mix(palette::WINDOW_GLOW, 0.4);
    ray(0.042, 6, [palette::ALERT, hot])
}

/// The thin line that warns of a shot.
pub fn beam_line() -> Mesh {
    ray(
        0.009,
        4,
        [
            palette::ALERT,
            palette::ALERT.mix(palette::WINDOW_GLOW, 0.3),
        ],
    )
}

fn ray(r: f32, sides: u32, paint: [Rgb; 2]) -> Mesh {
    let mut m = Mesh::new();
    let glow = |c| Surface::new(c, Material::Glow);
    for i in 0..=sides {
        let (s, c) = (i as f32 * TAU / sides as f32).sin_cos();
        let out = v(c, 0.0, -s);
        for y in [0.0, 1.0] {
            m.vertex(out * r + Vec3::Y * y, out, glow(paint[i as usize % 2]));
        }
    }
    for i in 0..sides {
        let a = i * 2;
        m.quad(a, a + 2, a + 3, a + 1);
    }
    m
}

/// Where a beam ends: a ball with spikes, 0.3 m across.
pub fn glare() -> Mesh {
    let mut m = Mesh::new();
    let hot = Surface::new(
        palette::EYE_WHITE.mix(palette::WINDOW_GLOW, 0.4),
        Material::Glow,
    );
    m.ball(Vec3::ZERO, Vec3::splat(0.065), Quat::IDENTITY, 4, hot);
    for i in 0..9 {
        let y = 1.0 - (2 * i + 1) as f32 / 9.0;
        let (s, c) = (i as f32 * 2.4).sin_cos();
        let out = v((1.0 - y * y).sqrt() * c, y, (1.0 - y * y).sqrt() * s);
        let (x, _, z) = crate::mesh::frame(out);
        let long = 0.115 + 0.035 * (i % 2) as f32;
        let foot = |k: usize| {
            let (s, c) = (k as f32 * TAU / 3.0).sin_cos();
            out * 0.045 + (x * c + z * s) * 0.028
        };
        for k in 0..3 {
            let (a, b, tip) = (foot(k), foot((k + 1) % 3), out * long);
            let n = (tip - a).cross(b - a);
            let a = m.vertex(a, n, hot);
            let tip = m.vertex(tip, n, hot.color(palette::ALERT));
            let b = m.vertex(b, n, hot);
            m.tri(a, tip, b);
        }
    }
    m
}

const COLUMNS: usize = 6;
const ROWS: usize = 6;

/// A quilted sheet with a button in each corner of each cushion. `place` maps the sheet, from -1 to
/// 1 across and 0 to 1 up, and `out` says which way it swells.
#[inline(never)]
fn quilt(
    m: &mut Mesh,
    place: impl Fn(f32, f32) -> Vec3,
    flip: bool,
    torn: impl Fn(usize, usize) -> bool,
) {
    let blue = palette::WALL_SKY.mix(palette::WALL_NAVY, 0.25);
    let at = |x: f32, y: f32| place(x * 2.0 / COLUMNS as f32 - 1.0, y / ROWS as f32);
    for i in 0..COLUMNS {
        let paint = if i % 2 == 0 {
            palette::TRIM_CREAM
        } else {
            blue
        };
        for k in 0..ROWS {
            if torn(i, k) {
                continue;
            }
            let (x, y) = (i as f32, k as f32);
            let mut c = [
                at(x, y),
                at(x + 1.0, y),
                at(x + 1.0, y + 1.0),
                at(x, y + 1.0),
            ];
            if flip {
                c.reverse();
            }
            let n = (c[1] - c[0]).cross(c[3] - c[0]).normalize_or(Vec3::Y);
            let middle = (c[0] + c[1] + c[2] + c[3]) / 4.0;
            let top = m.vertex(middle + n * 0.03, n, cloth(paint));
            let rim = c.map(|p| m.vertex(p, n + (p - middle) * 2.6, cloth(paint.shade(0.86))));
            for q in 0..4 {
                m.tri(rim[q], rim[(q + 1) % 4], top);
            }
        }
    }
}

/// Stands upright on its short side. The origin is the middle of the lower edge.
#[inline(never)]
pub fn mattress() -> Mesh {
    let mut m = Mesh::new();
    let half = MATTRESS * 0.5;
    let inset = 0.05;
    for side in [-1.0f32, 1.0] {
        let sheet = |x: f32, y: f32| {
            v(
                x * (half.x - inset),
                inset + y * (MATTRESS.y - 2.0 * inset),
                side * (half.z - 0.032),
            )
        };
        quilt(&mut m, sheet, side < 0.0, |_, _| false);
    }
    // The border runs around it, with a thick seam on both sides.
    let around = |by: f32| {
        [(-1.0, 0.0), (1.0, 0.0), (1.0, 1.0), (-1.0, 1.0)]
            .map(|(x, y): (f32, f32)| v(x * (half.x - by), by + y * (MATTRESS.y - 2.0 * by), 0.0))
    };
    let blue = palette::WALL_SKY.mix(palette::WALL_NAVY, 0.45);
    rail(
        &mut m,
        &around(0.03),
        Vec3::Z,
        (0.05, MATTRESS.z - 0.06),
        0.02,
        true,
        cloth(blue),
    );
    for z in [-1.0f32, 1.0] {
        let seam = around(0.035).map(|p| p + Vec3::Z * z * (half.z - 0.03));
        rail(
            &mut m,
            &seam,
            Vec3::Z,
            (0.05, 0.045),
            0.016,
            true,
            cloth(palette::WALL_NAVY),
        );
    }
    m
}

/// After too many hits: a heap of cloth on the lawn, with springs and stuffing.
#[inline(never)]
pub fn mattress_torn() -> Mesh {
    let mut m = Mesh::new();
    // It lies where it fell, backwards.
    let sheet = |lift: f32| {
        move |x: f32, y: f32| {
            let sag = 0.05 * (x * 3.0 + y * 5.0).sin() + 0.04 * (y * 11.0).cos();
            let fold = 0.22 * (1.0 - ((y - 0.35) * 6.0).abs()).max(0.0);
            v(
                x * (0.76 - 0.10 * (y * 7.0).sin().abs()),
                (lift + sag * (1.0 - x * x * 0.5) + fold).max(0.012),
                -0.25 + y * 1.55 + 0.06 * (x * 4.0).sin(),
            )
        }
    };
    let holes = [(1, 1), (2, 1), (4, 3), (1, 4), (4, 4), (0, 5), (5, 0)];
    quilt(&mut m, sheet(0.15), true, |i, k| holes.contains(&(i, k)));
    let edge: Vec<Vec3> = (0..14)
        .map(|i| {
            let t = i as f32 / 14.0 * 4.0;
            let (x, y) = match t as u32 {
                0 => (t * 2.0 - 1.0, 0.0),
                1 => (1.0, t - 1.0),
                2 => (5.0 - t * 2.0, 1.0),
                _ => (-1.0, 4.0 - t),
            };
            sheet(0.12)(x, y) * v(1.0, 0.62, 1.0)
        })
        .collect();
    rail(
        &mut m,
        &edge,
        Vec3::Y,
        (0.05, 0.13),
        0.02,
        true,
        cloth(palette::WALL_NAVY),
    );
    let steel = shiny(palette::METAL);
    for (x, z, lean, high) in [
        (-0.33, 0.12, 0.25, 0.42),
        (0.42, 0.62, -0.3, 0.36),
        (-0.36, 0.95, -0.1, 0.30),
    ] {
        let coil: Vec<Vec3> = (0..11)
            .map(|i| {
                let (s, c) = (i as f32 * 1.6).sin_cos();
                let up = i as f32 / 10.0;
                v(
                    x + c * 0.055 + lean * up * high,
                    0.08 + up * high,
                    z + s * 0.055,
                )
            })
            .collect();
        for pair in coil.windows(2) {
            wire(&mut m, pair[0], pair[1], 0.011, steel);
        }
    }
    let fluff = Surface::new(palette::EYE_WHITE, Material::Soft);
    for (x, y, z, r) in [
        (-0.2, 0.17, 0.16, 0.12),
        (0.45, 0.16, 0.72, 0.13),
        (-0.42, 0.15, 1.0, 0.11),
        (0.66, 0.05, 0.1, 0.09),
        (-0.78, 0.05, 0.5, 0.08),
    ] {
        m.ball(
            v(x, y, z),
            v(r, r * 0.6, r * 0.9),
            Quat::from_rotation_y(x * 9.0),
            3,
            fluff,
        );
    }
    m
}

/// A three-sided wire without ends. 6 triangles.
pub(super) fn wire(m: &mut Mesh, a: Vec3, b: Vec3, r: f32, s: Surface) {
    let (x, _, z) = crate::mesh::frame(b - a);
    let base = m.vertices.len() as u32;
    for i in 0..3 {
        let (sn, cs) = (i as f32 * TAU / 3.0).sin_cos();
        let out = x * cs + z * sn;
        m.vertex(a + out * r, out, s);
        m.vertex(b + out * r, out, s);
    }
    for i in 0..3 {
        let (p, q) = (base + i * 2, base + (i + 1) % 3 * 2);
        m.quad(p, p + 1, q + 1, q);
    }
}

/// Half the width of the mirror's glass, and its lower and upper edge.
const GLASS: (f32, f32, f32) = (0.49, 0.21, 1.78);

/// The outline of the glass, counter-clockwise from the front, with round upper corners.
fn pane() -> Vec<Vec3> {
    let (w, low, high) = GLASS;
    let r = 0.30;
    let mut out = vec![v(w, low, 0.0), v(-w, low, 0.0)];
    for (side, from) in [(-1.0f32, 0.0), (1.0, 1.0)] {
        for i in 0..=3 {
            let k = (i as f32 / 3.0 - from).abs() * FRAC_PI_2;
            let (s, c) = k.sin_cos();
            out.push(v(side * (w - r + r * c), high - r + r * s, 0.0));
        }
    }
    out
}

#[inline(never)]
fn mirror_frame(m: &mut Mesh) {
    let gold = palette::WALL_HONEY.mix(palette::WALL_BUTTER, 0.35);
    let frame: Vec<Vec3> = pane()
        .into_iter()
        .map(|p| {
            let middle = v(0.0, 1.0, 0.0);
            let out = p - middle;
            middle + v(out.x * 1.07, out.y * 1.05, 0.0)
        })
        .collect();
    rail(
        m,
        &frame,
        Vec3::Z,
        (0.085, MIRROR.z),
        0.022,
        true,
        wood(gold, Grain::Y),
    );
    // A shell on top, as grandmother liked it.
    let shell = [
        (0.0, -0.04),
        (0.07, -0.035),
        (0.085, 0.0),
        (0.07, 0.035),
        (0.0, 0.04),
    ];
    super::arms::bore(m, v(0.0, 1.81, 0.0), &shell, 9, shiny(gold.shade(1.12)));
    for side in [-1.0f32, 1.0] {
        let x = side * 0.44;
        let dark = wood(palette::WOOD_DARK, Grain::Z);
        m.beam(
            v(x, 0.05, -0.24),
            v(x, 0.05, 0.24),
            (0.09, 0.10),
            1.0,
            0.025,
            dark,
        );
        m.beam(
            v(x, 0.05, 0.0),
            v(x, 0.22, 0.0),
            (0.09, 0.07),
            0.9,
            0.018,
            wood(palette::WOOD_DARK, Grain::Y),
        );
    }
    let plate = pane()
        .iter()
        .rev()
        .map(|p| *p + Vec3::Z * 0.02)
        .collect::<Vec<_>>();
    fan(m, &plate, |_| {
        wood(palette::WOOD_LIGHT.shade(0.9), Grain::Y)
    });
}

/// A flat shape with any number of corners, counter-clockwise from the front.
fn fan(m: &mut Mesh, around: &[Vec3], look: impl Fn(Vec3) -> Surface) {
    let n = (around[1] - around[0]).cross(around[2] - around[0]);
    let ids: Vec<u32> = around.iter().map(|p| m.vertex(*p, n, look(*p))).collect();
    for k in 1..ids.len() - 1 {
        m.tri(ids[0], ids[k], ids[k + 1]);
    }
}

/// What the glass seems to show: sky above, garden below.
fn reflected(y: f32) -> Rgb {
    let sky = palette::WINDOW_GLASS.mix(palette::EYE_WHITE, 0.35);
    let near = palette::WALL_SKY.mix(palette::EYE_WHITE, 0.15);
    if y > 0.95 {
        near.mix(sky, (y - 0.95) / 0.85)
    } else {
        palette::GRASS.mix(palette::WINDOW_GLASS, 0.35)
    }
}

/// A wardrobe mirror on two feet. The glass looks along -Z.
#[inline(never)]
pub fn mirror() -> Mesh {
    let mut m = Mesh::new();
    mirror_frame(&mut m);
    let z = -0.018;
    let glass = |p: Vec3| shiny(reflected(p.y));
    let (w, low, high) = GLASS;
    let horizon = 0.95;
    let front = |p: Vec3| p.with_z(z);
    // The lawn, then the sky. The seam between them is the far end of the garden.
    m.panel(
        [
            v(w, low, z),
            v(-w, low, z),
            v(-w, horizon, z),
            v(w, horizon - 0.04, z),
        ],
        shiny(reflected(0.5)),
    );
    let mut sky: Vec<Vec3> = vec![v(w, horizon - 0.04, z), v(-w, horizon, z)];
    sky.extend(pane().into_iter().skip(2).map(front));
    fan(&mut m, &sky, |p| glass(p.with_y(p.y.max(0.96))));
    // Two streaks of light, a hand in front of the glass.
    let light = Surface::new(palette::EYE_WHITE, Material::Shiny);
    for (x, wide) in [(0.20, 0.10), (0.02, 0.035)] {
        let p = |a: f32, y: f32| v(a, y, z - 0.004);
        let (y0, y1) = (0.62, high - 0.16);
        let slant = 0.34;
        m.panel(
            [
                p(x + wide, y0),
                p(x, y0),
                p(x - slant, y1),
                p(x - slant + wide, y1),
            ],
            light,
        );
    }
    m
}

/// The frame with a few splinters left in it, and the rest on the lawn.
#[inline(never)]
pub fn mirror_broken() -> Mesh {
    let mut m = Mesh::new();
    mirror_frame(&mut m);
    // The board behind the glass, now in the open.
    let board: Vec<Vec3> = pane().iter().map(|p| p.with_z(0.0)).collect();
    fan(&mut m, &board, |_| {
        wood(palette::WOOD_DARK.mix(palette::PLASTER, 0.35), Grain::Y)
    });
    let (w, low, high) = GLASS;
    let shards: [[(f32, f32); 3]; 7] = [
        [(w, low), (0.1, low), (0.38, 0.62)],
        [(0.0, low), (-w, low), (-0.3, 0.46)],
        [(-w, low + 0.1), (-w, 0.9), (-0.31, 0.62)],
        [(-w, 1.0), (-w, 1.45), (-0.24, 1.22)],
        [(-0.36, high - 0.06), (0.1, high), (-0.1, 1.38)],
        [(w, 1.42), (w, 0.86), (0.27, 1.12)],
        [(0.2, high), (0.42, high - 0.12), (0.33, 1.5)],
    ];
    for s in shards {
        let mut c = s.map(|(x, y)| v(x, y, -0.018));
        if (c[1] - c[0]).cross(c[2] - c[0]).z > 0.0 {
            c.swap(1, 2);
        }
        fan(&mut m, &c, |p| shiny(reflected(p.y)));
    }
    for i in 0..7 {
        let r = |k| noise(31, i, k);
        let at = v(r(0) * 1.3 - 0.65, 0.012, -0.12 - 0.5 * r(1));
        let turn = Quat::from_rotation_y(r(2) * TAU) * Quat::from_rotation_x(0.10);
        let size = 0.06 + 0.09 * r(3);
        let c = [
            v(-size, 0.0, size * 0.5),
            v(size, 0.0, size * 0.4),
            v(size * 0.2, 0.0, -size),
        ];
        fan(&mut m, &c.map(|p| at + turn * p), |_| {
            shiny(reflected(1.0 + r(4)))
        });
    }
    m
}
