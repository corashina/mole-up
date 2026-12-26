//! What helps its owner instead of breaking something: a barbecue on broomsticks, a toy jeep with its
//! remote control, and a suitcase full of loudspeakers.

use super::{cloth, nail, shiny, v, wood};
use crate::characters::shape::{HALF, Ring, Sculpt, toward};
use crate::house::kit::{noise, slab};
use crate::mesh::{Grain, Material, Mesh, Surface, box_corners};
use crate::palette::{self, Rgb};
use glam::{Affine3A, Quat, Vec3};
use std::f32::consts::PI;

/// How far the standing grill reaches to its sides. It lies on this when it has fallen over.
pub const GRILL_SIDE: f32 = 0.33;
/// Where the middle of a hand is on the folded grill, on both sides of it.
pub const GRILL_GRIP: f32 = 0.42;
/// Where the thumbs are on the remote control: to the side, and towards whoever holds it.
pub const REMOTE_GRIP: [f32; 2] = [0.135, 0.030];
/// Width, height and depth of the party speaker without its handle.
pub const SPEAKER: Vec3 = v(0.70, 0.40, 0.22);

/// Spins a profile of `(radius, height)` around `out`, from its foot at `at`. `paint` gets the number
/// of the row.
#[inline(never)]
fn turned(
    m: &mut Mesh,
    (at, out): (Vec3, Vec3),
    profile: &[(f32, f32)],
    segs: usize,
    s: Surface,
    paint: &dyn Fn(usize) -> Rgb,
) {
    let rings: Vec<Ring> = profile.iter().map(|&(r, y)| [y, r, r, 0.0, 0.0]).collect();
    let start = m.vertices.len();
    m.loft(&rings, segs, s, &|row, _| paint(row));
    m.transform_from(start, Affine3A::from_rotation_translation(toward(out), at));
}

/// A box with sharp edges (12 triangles), from its middle and its size, turned by `turn`.
#[inline(never)]
fn plain_box(m: &mut Mesh, at: Vec3, size: Vec3, turn: Quat, s: Surface) {
    let c = box_corners(size * -0.5, size * 0.5).map(|p| at + turn * p);
    slab(
        m,
        [c[4], c[5], c[7], c[6]],
        [c[0], c[1], c[3], c[2]],
        s,
        s,
        s,
    );
}

/// An eye that is stuck on, looking along `out`.
fn eye(m: &mut Mesh, at: Vec3, out: Vec3, r: f32) {
    let white = [(r, -0.4 * r), (r * 0.85, 0.35 * r), (0.0, 0.55 * r)];
    let glance = v(-0.18, -0.10, 0.0) * r;
    turned(m, (at, out), &white, 8, shiny(palette::EYE_WHITE), &|_| {
        palette::EYE_WHITE
    });
    let ink = Surface::paint(palette::INK);
    let pupil = [(r * 0.42, 0.45 * r), (0.0, 0.72 * r)];
    turned(m, (at + glance, out), &pupil, 7, ink, &|_| palette::INK);
}

// ---- The barbecue.

/// The enamel of the kettle, and that of the lid, which is from another one.
const KETTLE: Rgb = palette::DOOR_RED;
const LID: Rgb = palette::WALL_TEAL;

/// The bowl with its lower end at `y`.
fn bowl(m: &mut Mesh, y: f32, inside: bool) {
    let profile = [
        (0.0, 0.0),
        (0.170, 0.025),
        (0.285, 0.115),
        (0.335, 0.255),
        (0.355, 0.262),
        (0.350, 0.285),
        (0.315, 0.285),
        (0.300, 0.235),
        (0.0, 0.245),
    ];
    let seen = if inside { profile.len() } else { 6 };
    let place = (Vec3::Y * y, Vec3::Y);
    turned(
        m,
        place,
        &profile[..seen],
        14,
        shiny(KETTLE),
        &|r| match r {
            0..=2 => KETTLE,
            3..=5 => palette::METAL,
            _ => palette::SOOT,
        },
    );
}

/// The lid is a dome with a thick edge and a wooden knob. It looks along `out`.
fn lid(m: &mut Mesh, at: Vec3, out: Vec3) {
    let dome = [
        (0.0, 0.015),
        (0.340, 0.0),
        (0.330, 0.090),
        (0.235, 0.175),
        (0.0, 0.215),
    ];
    turned(m, (at, out), &dome, 11, shiny(LID), &|r| match r {
        0 => palette::SOOT,
        1 => palette::METAL,
        _ => LID,
    });
    let knob = [(0.020, 0.205), (0.026, 0.235), (0.042, 0.258), (0.0, 0.275)];
    let old = palette::WOOD_LIGHT;
    turned(m, (at, out), &knob, 6, wood(old, Grain::Y), &|_| old);
}

/// A broomstick with some of its paint left.
fn stick(m: &mut Mesh, from: Vec3, to: Vec3) {
    let old = palette::WALL_BUTTER;
    let path = [(from, 0.021), (from.lerp(to, 0.72), 0.020), (to, 0.019)];
    m.limb_painted(&path, 4, wood(old, Grain::Y), &|r| {
        if r == 0 { old } else { palette::WOOD_LIGHT }
    });
}

/// A kettle on three broomsticks. Its grate is 0.85 m high. The cook stands on +Z.
#[inline(never)]
pub fn grill() -> Mesh {
    let mut m = Mesh::new();
    bowl(&mut m, 0.565, true);
    // Coals below the grate: ashes, embers and soot in turns.
    for i in 0..7 {
        let a = i as f32 * 2.4;
        let r = 0.082 * (i as f32).sqrt();
        let size = 0.050 + 0.020 * noise(61, i, 0);
        let s = match i % 3 {
            0 => Surface::new(palette::FIRE, Material::Glow),
            1 => Surface::paint(palette::HAIR_GREY),
            _ => Surface::paint(palette::SOOT),
        };
        m.dome(
            v(r * a.cos(), 0.803, r * a.sin()),
            v(size, 0.034, size * 0.8),
            Quat::from_rotation_y(a),
            HALF,
            (1, 5),
            s,
        );
    }
    // Bars like small roofs, so that they shine from both sides.
    let steel = shiny(palette::METAL);
    for i in 0..7 {
        let x = (i as f32 - 3.0) * 0.088;
        let half = (0.325f32.powi(2) - x * x).sqrt();
        let at = |dx: f32, y: f32, z: f32| v(x + dx, y, z);
        for side in [-1.0f32, 1.0] {
            let low = 0.011 * side;
            let mut quad = [
                at(low, 0.838, half),
                at(low, 0.838, -half),
                at(0.0, 0.850, -half),
                at(0.0, 0.850, half),
            ];
            if side < 0.0 {
                quad.reverse();
            }
            m.panel(quad, steel);
        }
    }
    // Two sticks have wheels from a pram. The third one was sawn off too short.
    let feet = [
        v(-0.29, 0.10, -0.20),
        v(0.29, 0.10, -0.20),
        v(0.02, 0.085, 0.33),
    ];
    for foot in feet {
        let top = v(foot.x * 0.62, 0.66, foot.z * 0.62);
        stick(&mut m, top, foot);
    }
    for side in [-1.0f32, 1.0] {
        let wheel = [
            (0.0, -0.020),
            (0.092, -0.020),
            (0.085, 0.022),
            (0.055, 0.016),
            (0.0, 0.034),
        ];
        let at = v(0.315 * side, 0.10, -0.20);
        let tyre = palette::CABLE_BLACK;
        turned(
            &mut m,
            (at, Vec3::X * side),
            &wheel,
            8,
            Surface::paint(tyre),
            &|r| if r < 3 { tyre } else { palette::TRIM_CREAM },
        );
    }
    plain_box(
        &mut m,
        v(0.02, 0.04, 0.335),
        v(0.20, 0.08, 0.11),
        Quat::from_rotation_y(0.2),
        Surface::paint(palette::BRICK),
    );
    // A shelf from a kitchen, with ketchup and mustard.
    let shelf = v(0.475, 0.80, 0.02);
    plain_box(
        &mut m,
        shelf,
        v(0.27, 0.030, 0.34),
        Quat::from_rotation_z(-0.03),
        wood(palette::WOOD_LIGHT, Grain::Z),
    );
    for (z, c, cap) in [
        (-0.07, palette::CABLE_RED, palette::EYE_WHITE),
        (0.06, palette::MONEY, palette::DOOR_RED),
    ] {
        let bottle = [(0.036, 0.0), (0.041, 0.105), (0.014, 0.132), (0.0, 0.200)];
        let at = v(0.50, 0.815, z);
        turned(&mut m, (at, Vec3::Y), &bottle, 6, shiny(c), &|r| {
            if r < 2 { c } else { cap }
        });
    }
    // The lid hangs on the other side.
    let out = v(-1.0, 0.18, 0.0).normalize();
    let from = m.vertices.len();
    lid(&mut m, Vec3::ZERO, out);
    m.transform_from(
        from,
        Affine3A::from_scale_rotation_translation(
            Vec3::splat(0.86),
            Quat::IDENTITY,
            v(-0.335, 0.62, 0.0),
        ),
    );
    // Two bottle tops look over the fence, above the hole for the air.
    for x in [-0.095, 0.095] {
        let out = v(x * 1.6, -0.22, -0.9).normalize();
        eye(&mut m, v(x, 0.745, -0.300), out, 0.050);
    }
    let mouth = [
        v(0.075, 0.665, -0.262),
        v(-0.075, 0.665, -0.262),
        v(-0.050, 0.635, -0.232),
        v(0.050, 0.635, -0.232),
    ];
    m.panel(
        mouth.map(|p| p + v(0.0, -0.004, -0.018)),
        Surface::paint(palette::INK),
    );
    m
}

/// The same with its lid on and the sticks tied below it. The origin is its middle, and it has a handle
/// on both sides.
#[inline(never)]
pub fn grill_folded() -> Mesh {
    let mut m = Mesh::new();
    bowl(&mut m, -0.235, false);
    lid(&mut m, v(0.0, 0.045, 0.0), v(0.05, 1.0, 0.03));
    for (i, z) in [-0.055, 0.0, 0.055].into_iter().enumerate() {
        let aside = 0.05 * (i as f32 - 1.0);
        let lean = 0.02 * (i as f32 - 1.0);
        stick(
            &mut m,
            v(-0.40 + aside, -0.262 + 0.5 * lean, z + lean),
            v(0.42 + aside, -0.262 - 0.5 * lean, z - lean),
        );
    }
    // String around all of it.
    let string = cloth(palette::MONEY);
    for x in [-0.15, 0.15] {
        let ring = [
            v(x, -0.292, 0.0),
            v(x, -0.262, 0.088),
            v(x, -0.150, 0.225),
            v(x, 0.035, 0.335),
            v(x, 0.150, 0.300),
            v(x, 0.222, 0.200),
            v(x * 0.9, 0.262, 0.070),
            v(x * 0.9, 0.262, -0.070),
            v(x, 0.222, -0.200),
            v(x, 0.150, -0.300),
            v(x, 0.035, -0.335),
            v(x, -0.150, -0.225),
            v(x, -0.262, -0.088),
        ];
        m.hoop(&ring, 0.011, 3, string);
    }
    let handle = wood(palette::WOOD_DARK, Grain::Z);
    for side in [-1.0f32, 1.0] {
        let at = |x: f32, y: f32, z: f32| v(x * side, y, z);
        let bow = [
            (at(0.33, 0.005, -0.085), 0.012),
            (at(GRILL_GRIP, 0.010, -0.070), 0.017),
            (at(GRILL_GRIP, 0.010, 0.070), 0.017),
            (at(0.33, 0.005, 0.085), 0.012),
        ];
        m.limb(&bow, 5, handle);
    }
    m
}

/// How far a sausage has got.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Roast {
    Pale,
    Golden,
    Black,
}

/// Four sausages side by side along X, on a grate at the origin. Colour, brightness and shape all tell
/// how far they are.
#[inline(never)]
pub fn sausages(roast: Roast) -> Mesh {
    let mut m = Mesh::new();
    let (skin, marks) = match roast {
        Roast::Pale => {
            let pale = palette::MOLE_PINK.mix(palette::EYE_WHITE, 0.35);
            (pale, pale)
        }
        Roast::Golden => (
            palette::PIPE_COPPER.mix(palette::WOOD_DARK, 0.18),
            palette::SOIL_MUD,
        ),
        Roast::Black => (palette::EYE_DARK.shade(0.72), palette::SOOT),
    };
    for i in 0..4 {
        let z = (i as f32 - 1.5) * 0.112;
        let r = |k| noise(67, i, k) - 0.5;
        // Raw ones are slack, golden ones plump, and black ones have shrunk and curl up.
        let (half, thick, curl) = match roast {
            Roast::Pale => (0.185, 0.043, 0.010),
            Roast::Golden => (0.180, 0.050, 0.022),
            Roast::Black => (0.150, 0.036, 0.070),
        };
        let half = half - 0.10 * z.abs();
        let aside = 0.05 * r(0);
        let turn = Quat::from_rotation_y(0.18 + 0.25 * r(1));
        // Every second part between these is a stripe from the grate.
        let path: Vec<(Vec3, f32)> = [-1.0f32, -0.46, -0.24, 0.24, 0.46, 1.0]
            .into_iter()
            .map(|t| {
                let up = thick + curl * t * t;
                let bow = 0.030 * (1.0 - t * t) * if i % 2 == 0 { 1.0 } else { -1.0 };
                let end = if t.abs() > 0.9 { 0.74 } else { 1.0 };
                let at = turn * v(half * t, 0.0, bow) + v(aside, up, z);
                (at, thick * end)
            })
            .collect();
        // Not shiny, or they would all have the colour of the sky.
        let material = match roast {
            Roast::Black => Material::Grit,
            _ => Material::Paint,
        };
        let s = Surface::new(skin, material);
        m.limb_painted(&path, 5, s, &|k| if k % 2 == 1 { marks } else { skin });
    }
    m
}

// ---- The remote-controlled car.

/// The bed is this high, and the car carries its load there.
const BED: f32 = 0.35;

/// A toy jeep of 0.9 m that drives along -Z, with a flag as tall as a child.
#[inline(never)]
pub fn toy_car() -> Mesh {
    let mut m = Mesh::new();
    let yellow = Surface::paint(palette::MONEY);
    let dark = Surface::paint(palette::CABLE_BLACK);
    // The tub is wider at the top, and its nose hangs a little.
    let mut tub = box_corners(v(-0.20, 0.115, -0.42), v(0.20, 0.315, 0.42));
    for corner in &mut tub {
        if corner.y > 0.2 {
            corner.x *= 1.12;
            corner.z *= 1.04;
        }
    }
    m.hexa(tub, 0.022, yellow);
    // The hood is a biscuit tin.
    let mut hood = box_corners(v(-0.185, 0.30, -0.425), v(0.185, 0.395, -0.115));
    for corner in &mut hood {
        if corner.y > 0.35 {
            corner.x *= 0.90;
            corner.y -= if corner.z < -0.2 { 0.025 } else { 0.0 };
        }
    }
    m.hexa(hood, 0.018, yellow);
    let stripe = |z: f32| 0.399 - 0.025 * ((-0.115 - z) / 0.31);
    m.panel(
        [
            v(-0.045, stripe(-0.13), -0.135),
            v(0.045, stripe(-0.13), -0.135),
            v(0.045, stripe(-0.40), -0.402),
            v(-0.045, stripe(-0.40), -0.402),
        ],
        Surface::paint(palette::DOOR_RED),
    );
    // Sides around the bed, each a ruler or a piece of a crate.
    let level = Quat::IDENTITY;
    m.panel(
        [
            v(-0.20, BED - 0.025, 0.415),
            v(0.20, BED - 0.025, 0.415),
            v(0.20, BED - 0.025, -0.02),
            v(-0.20, BED - 0.025, -0.02),
        ],
        dark,
    );
    let board = wood(palette::WOOD_LIGHT, Grain::Z);
    for x in [-0.218, 0.218] {
        plain_box(
            &mut m,
            v(x, 0.355, 0.200),
            v(0.022, 0.10, 0.46),
            level,
            board,
        );
    }
    plain_box(
        &mut m,
        v(0.0, 0.355, 0.428),
        v(0.44, 0.10, 0.022),
        Quat::from_rotation_z(0.03),
        wood(palette::WALL_HONEY, Grain::X),
    );
    // The windscreen leans back, and a roll bar stands behind the seat.
    plain_box(
        &mut m,
        v(0.0, 0.455, -0.090),
        v(0.37, 0.150, 0.018),
        Quat::from_rotation_x(0.28),
        shiny(palette::WINDOW_GLASS),
    );
    plain_box(
        &mut m,
        v(0.0, 0.535, -0.066),
        v(0.41, 0.026, 0.034),
        Quat::from_rotation_x(0.28),
        Surface::paint(palette::DOOR_RED),
    );
    // Wheels are fat jar lids. One sees only their outer side.
    for (x, z) in [
        (-1.0f32, -0.265),
        (1.0, -0.265),
        (-1.0, 0.265),
        (1.0, 0.265),
    ] {
        let wheel = [
            (0.118, -0.060),
            (0.128, 0.020),
            (0.108, 0.045),
            (0.066, 0.035),
            (0.0, 0.052),
        ];
        let at = v(0.215 * x, 0.128, z);
        let (tyre, rim) = (palette::CABLE_BLACK, palette::TRIM_CREAM);
        turned(&mut m, (at, Vec3::X * x), &wheel, 10, dark, &|r| {
            if r < 3 { tyre } else { rim }
        });
    }
    // A bumper, and lamps that look where it goes.
    plain_box(
        &mut m,
        v(0.0, 0.170, -0.450),
        v(0.46, 0.055, 0.045),
        Quat::from_rotation_z(-0.03),
        shiny(palette::METAL),
    );
    for x in [-0.125, 0.125] {
        eye(&mut m, v(x, 0.315, -0.435), v(0.3 * x, 0.10, -1.0), 0.058);
    }
    plain_box(
        &mut m,
        v(0.0, 0.250, -0.438),
        v(0.20, 0.050, 0.02),
        level,
        dark,
    );
    // The pole bends in the wind of the drive. The flag stands across, so that one sees it from every
    // side.
    let foot = v(0.175, 0.30, 0.395);
    let top = v(0.185, 1.06, 0.460);
    let pole = [
        (foot, 0.013),
        (foot.lerp(top, 0.5) - Vec3::Z * 0.015, 0.011),
        (top, 0.010),
    ];
    m.limb(&pole, 4, Surface::paint(palette::EYE_WHITE));
    let way = v(-0.80, 0.0, 0.62).normalize();
    let side = way.cross(Vec3::Y);
    let cut = |k: usize| {
        let t = k as f32 / 3.0;
        let at = top - Vec3::Y * 0.015 + way * (0.36 * t) + side * (0.045 * (t * 5.5).sin());
        let high = 0.25 * (1.0 - 0.55 * t);
        let sag = Vec3::Y * (0.05 * t);
        [at - sag, at - sag - Vec3::Y * high]
    };
    for k in 0..3 {
        let ([a, b], [c, d]) = (cut(k), cut(k + 1));
        let color = [palette::CABLE_RED, palette::EYE_WHITE, palette::CABLE_RED][k];
        m.panel([a, b, d, c], cloth(color));
        m.panel([c, d, b, a], cloth(color));
    }
    m.dome(
        top - Vec3::Y * 0.005,
        Vec3::splat(0.028),
        level,
        2.2,
        (2, 6),
        shiny(palette::MONEY),
    );
    m
}

/// A lunch box with two levers and a long aerial. The origin is its middle. Its levers look up, and
/// whoever holds it is on +Z.
#[inline(never)]
pub fn remote_control() -> Mesh {
    let mut m = Mesh::new();
    let mut tin = box_corners(v(-0.145, -0.030, -0.085), v(0.145, 0.030, 0.085));
    for corner in &mut tin {
        corner.x *= if corner.z < 0.0 { 0.90 } else { 1.0 };
    }
    m.hexa(tin, 0.012, Surface::paint(palette::MONEY));
    let ink = Surface::paint(palette::CABLE_BLACK);
    let red = shiny(palette::CABLE_RED);
    for (x, lean) in [(-0.075, v(0.10, 1.0, -0.35)), (0.075, v(-0.30, 1.0, 0.10))] {
        let at = v(x, 0.031, 0.005);
        turned(
            &mut m,
            (at, Vec3::Y),
            &[(0.034, 0.0), (0.026, 0.010), (0.0, 0.014)],
            7,
            ink,
            &|_| palette::CABLE_BLACK,
        );
        let end = at + lean.normalize() * 0.062;
        m.limb(&[(at, 0.008), (end, 0.017)], 5, red);
    }
    // Two lamps, and tape that keeps the aerial in place.
    for (x, c) in [(-0.012, palette::ACID), (0.016, palette::FIRE)] {
        plain_box(
            &mut m,
            v(x, 0.032, 0.050),
            v(0.018, 0.012, 0.018),
            Quat::IDENTITY,
            Surface::new(c, Material::Glow),
        );
    }
    plain_box(
        &mut m,
        v(0.0, 0.0, -0.080),
        v(0.050, 0.070, 0.030),
        Quat::IDENTITY,
        Surface::paint(palette::EYE_WHITE),
    );
    let (foot, tip) = (v(0.0, 0.025, -0.085), v(0.175, 0.150, -0.200));
    let wire = [
        (foot, 0.0075),
        (foot.lerp(tip, 0.55) + v(-0.012, 0.0, 0.0), 0.0060),
        (tip, 0.0050),
    ];
    m.limb(&wire[..2], 4, shiny(palette::METAL));
    m.limb(
        &[wire[1], (tip, 0.0075)],
        4,
        shiny(palette::METAL.mix(palette::EYE_WHITE, 0.4)),
    );
    m.dome(tip, Vec3::splat(0.019), Quat::IDENTITY, PI, (4, 6), red);
    m
}

// ---- The party speaker.

/// Once a suitcase. It looks along -Z with two loudspeakers for eyes, and it stands on its origin.
#[inline(never)]
pub fn party_speaker() -> Mesh {
    let mut m = Mesh::new();
    let half = SPEAKER * 0.5;
    let (skin, trim) = (palette::MOLE_FUR_LIGHT, palette::MONEY);
    let mut case = box_corners(v(-half.x, 0.0, -half.z), v(half.x, SPEAKER.y, half.z));
    // Somebody sat on it, so one end is higher.
    for corner in &mut case {
        if corner.y > 0.1 {
            corner.x *= 0.955;
            corner.y += 0.022 * corner.x.signum();
        }
    }
    m.hexa(case, 0.030, Surface::paint(skin));
    // Two straps go over it.
    for x in [-0.092, 0.092] {
        let (w, y, z) = (0.018, SPEAKER.y + 0.006 + 0.055 * x, half.z + 0.006);
        let ring = [(-0.004, -z), (y, -z), (y, z), (-0.004, z)];
        for i in 0..4 {
            let ((y0, z0), (y1, z1)) = (ring[i], ring[(i + 1) % 4]);
            m.panel(
                [
                    v(x + w, y0, z0),
                    v(x - w, y0, z0),
                    v(x - w, y1, z1),
                    v(x + w, y1, z1),
                ],
                cloth(palette::WOOD_DARK),
            );
        }
    }
    // The loudspeakers come from two radios, so they are not the same.
    for (x, y, r, rim) in [
        (-0.215, 0.180, 0.128, trim),
        (0.212, 0.192, 0.140, palette::WALL_CORAL),
    ] {
        let cone = [
            (1.0 * r, -0.010),
            (1.0 * r, 0.022),
            (0.84 * r, 0.026),
            (0.78 * r, 0.018),
            (0.34 * r, 0.004),
            (0.30 * r, 0.018),
            (0.0, 0.034),
        ];
        let at = v(x, y, -half.z);
        let black = palette::CABLE_BLACK;
        let paint = |row| match row {
            0..=2 => rim,
            3 => black,
            _ => palette::EYE_WHITE,
        };
        turned(
            &mut m,
            (at, Vec3::NEG_Z),
            &cone,
            12,
            Surface::paint(black),
            &paint,
        );
    }
    // A cassette for a mouth, below a row of lamps.
    let front = -half.z - 0.004;
    let face = |m: &mut Mesh, x: f32, y: f32, w: f32, h: f32, lift: f32, s: Surface| {
        let z = front - lift;
        m.panel(
            [
                v(x + w, y - h, z),
                v(x - w, y - h, z),
                v(x - w, y + h, z),
                v(x + w, y + h, z),
            ],
            s,
        );
    };
    face(&mut m, 0.0, 0.105, 0.070, 0.048, 0.004, shiny(palette::INK));
    face(
        &mut m,
        0.0,
        0.105,
        0.052,
        0.030,
        0.007,
        Surface::paint(palette::PAPER),
    );
    for x in [-0.024, 0.024] {
        face(
            &mut m,
            x,
            0.105,
            0.011,
            0.011,
            0.010,
            Surface::paint(palette::INK),
        );
    }
    let lamps = [palette::ACID, trim, palette::FIRE, palette::BLOSSOM];
    for (i, c) in lamps.into_iter().enumerate() {
        let (x, high) = ((i as f32 - 1.5) * 0.032, [0.030, 0.055, 0.045, 0.022][i]);
        let glow = Surface::new(c, Material::Glow);
        face(&mut m, x, 0.195 + high, 0.011, high, 0.004, glow);
    }
    // Buttons, and the handle of the suitcase.
    for (i, c) in [palette::CABLE_RED, trim, palette::WALL_MINT]
        .into_iter()
        .enumerate()
    {
        for side in [-1.0f32, 1.0] {
            let x = side * (0.185 + i as f32 * 0.050);
            plain_box(
                &mut m,
                v(x, SPEAKER.y + 0.009 + 0.055 * x, -0.045),
                v(0.036, 0.030, 0.045),
                Quat::IDENTITY,
                Surface::paint(c),
            );
        }
    }
    let up = SPEAKER.y;
    let handle = [
        (v(-0.150, up - 0.015, 0.02), 0.014),
        (v(-0.120, up + 0.075, 0.02), 0.018),
        (v(0.120, up + 0.088, 0.02), 0.018),
        (v(0.150, up + 0.005, 0.02), 0.014),
    ];
    m.limb(&handle, 6, Surface::paint(palette::CABLE_BLACK));
    // Behind: two small loudspeakers, and a lid for the batteries with tape over it. Its owner carries
    // it with this side to the eye.
    for (x, rim) in [(-0.215, palette::WALL_CORAL), (0.215, trim)] {
        let r = 0.092;
        let cone = [
            (r, -0.010),
            (r, 0.014),
            (0.80 * r, 0.018),
            (0.34 * r, 0.004),
            (0.0, 0.026),
        ];
        let black = palette::CABLE_BLACK;
        turned(
            &mut m,
            (v(x, 0.185 + 0.03 * x, half.z), Vec3::Z),
            &cone,
            10,
            Surface::paint(black),
            &|row| match row {
                0 | 1 => rim,
                2 => black,
                _ => palette::EYE_WHITE,
            },
        );
    }
    let mut back = |(x, y): (f32, f32), (w, h): (f32, f32), lean: f32, lift: f32, c: Rgb| {
        let turn = Quat::from_rotation_z(lean);
        let corner = |dx: f32, dy: f32| v(x, y, half.z + 0.003 + lift) + turn * v(dx, dy, 0.0);
        m.panel(
            [corner(-w, -h), corner(w, -h), corner(w, h), corner(-w, h)],
            Surface::paint(c),
        );
    };
    back((0.0, 0.18), (0.062, 0.105), 0.0, 0.0, palette::MOLE_FUR);
    back((0.0, 0.27), (0.082, 0.018), 0.12, 0.007, palette::EYE_WHITE);
    for (x, y) in [(-0.31, 0.04), (0.31, 0.04), (-0.295, 0.345), (0.295, 0.375)] {
        nail(&mut m, v(x, y, half.z + 0.001), Vec3::Z);
    }
    m
}
