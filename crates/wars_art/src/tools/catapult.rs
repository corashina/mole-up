//! A catapult from planks, a washing tub, a cushion and the wheels of a pram.

use super::{about, cloth, nail, rock, shiny, spool, v, wheel, wood};
use crate::house::kit::rail;
use crate::mesh::{Grain, Mesh, Surface};
use crate::palette;
use crate::shader::MAX_JOINTS;
use glam::{Mat4, Quat, Vec3};
use std::f32::consts::TAU;

const ARM: u8 = 1;
const WINCH: u8 = 2;
const WHEELS: [u8; 2] = [3, 4];
/// The rope between the winch and the arm. It stretches along Z.
const ROPE: u8 = 5;

const PIVOT: Vec3 = v(0.0, 0.86, -0.38);
const REEL: Vec3 = v(0.0, 0.42, 0.98);
/// From the pivot to the middle of the tub.
const REACH: f32 = 1.62;
/// The arm points back and a little down when it is ready, and nearly up after a shot.
const READY: f32 = -0.14;
const DONE: f32 = 1.38;
/// The middle of a stone lies this high above the bottom of the tub.
pub const STONE_RESTS: f32 = rock::BOULDER * 0.85;
const AXLES: [f32; 2] = [-0.82, 0.78];
const WHEEL: f32 = 0.27;

/// About 1.5 m wide, 2.4 m long and 1.9 m high. It shoots along -Z.
#[inline(never)]
pub fn build() -> Mesh {
    let mut m = Mesh::new();
    frame(&mut m);
    for (z, joint) in AXLES.into_iter().zip(WHEELS) {
        let rim = if joint == WHEELS[0] {
            palette::DOOR_RED
        } else {
            palette::PIPE_WATER
        };
        for x in [-0.68, 0.68] {
            wheel(&mut m, v(x, WHEEL, z), WHEEL, rim, joint);
        }
        let axle = [(0.03, -0.72), (0.03, 0.72)];
        spool(
            &mut m,
            v(0.0, WHEEL, z),
            &axle,
            6,
            shiny(palette::METAL_DARK).joint(joint),
        );
    }
    arm(&mut m);
    winch(&mut m);
    // The rope lies along Z with a length of 1, so that a pose can stretch it.
    let hemp = cloth(palette::ROOT).joint(ROPE);
    m.tube(&[(Vec3::ZERO, 0.02), (Vec3::Z, 0.02)], 5, hemp);
    m
}

fn frame(m: &mut Mesh) {
    let dark = palette::WOOD_DARK;
    let light = palette::WOOD_LIGHT;
    for side in [-1.0f32, 1.0] {
        let x = side * 0.5;
        let skid = wood(light.shade(0.96), Grain::Z);
        m.beam(
            v(x, 0.36, 1.18),
            v(x, 0.38, -1.16),
            (0.13, 0.16),
            0.95,
            0.025,
            skid,
        );
        // An A of two planks, with a third one nailed across because it wobbled.
        let up = wood(dark.shade(1.1), Grain::Y);
        let top = v(x * 0.92, 1.42, -0.42);
        m.beam(v(x, 0.40, -1.02), top, (0.12, 0.09), 0.92, 0.02, up);
        m.beam(
            v(x, 0.40, 0.36),
            top + v(0.0, -0.06, 0.08),
            (0.12, 0.09),
            0.9,
            0.02,
            up,
        );
        let patch = wood(palette::WALL_TEAL.mix(light, 0.25), Grain::Z);
        m.beam(
            v(x + side * 0.07, 0.66, -0.98),
            v(x + side * 0.07, 0.74, 0.28),
            (0.03, 0.13),
            1.05,
            0.01,
            patch,
        );
        for z in [-0.86, 0.12] {
            nail(m, v(x + side * 0.09, 0.70, z), Vec3::X * side);
            nail(m, v(x + side * 0.09, 0.67, z + 0.05), Vec3::X * side);
        }
        // The bearing of the arm.
        spool(
            m,
            v(x * 1.02, PIVOT.y, PIVOT.z),
            &[(0.0, -0.09), (0.085, -0.08), (0.085, 0.08), (0.0, 0.09)],
            10,
            shiny(palette::METAL),
        );
    }
    let across = |m: &mut Mesh, y: f32, z: f32, size: (f32, f32), s: Surface| {
        m.beam(v(-0.62, y, z), v(0.62, y + 0.02, z), size, 1.0, 0.02, s);
    };
    across(m, 0.40, -1.06, (0.13, 0.13), wood(dark, Grain::X));
    across(m, 0.40, 0.52, (0.12, 0.12), wood(dark, Grain::X));
    across(
        m,
        1.42,
        -0.44,
        (0.14, 0.12),
        wood(dark.shade(1.05), Grain::X),
    );
    // The arm hits a sofa cushion, tied on with string.
    let pillow = cloth(palette::WALL_CORAL);
    m.block(v(0.0, 1.44, -0.30), v(0.52, 0.30, 0.17), 0.075, pillow);
    for x in [-0.16, 0.17] {
        let around: Vec<Vec3> = (0..8)
            .map(|i| {
                let (s, c) = (i as f32 * TAU / 8.0).sin_cos();
                v(x + 0.01 * s, 1.43 + 0.165 * c, -0.37 + 0.175 * s)
            })
            .collect();
        rail(
            m,
            &around,
            Vec3::X,
            (0.018, 0.025),
            0.004,
            true,
            cloth(palette::TRIM_CREAM),
        );
    }
    // A child's flag shows the wind and the front.
    let pole = v(0.46, 1.42, -0.50);
    m.beam(
        pole,
        pole + v(0.04, 0.62, 0.0),
        (0.03, 0.03),
        0.8,
        0.008,
        wood(light, Grain::Y),
    );
    let red = cloth(palette::DOOR_RED);
    let tip = pole + v(0.04, 0.62, 0.0);
    let flag = [tip, tip + v(0.02, -0.22, 0.0), tip + v(0.24, -0.13, 0.05)];
    m.panel([flag[0], flag[1], flag[2], flag[2]], red);
    m.panel([flag[2], flag[2], flag[1], flag[0]], red);
}

/// The arm, straight back from the pivot along +Z.
fn arm(m: &mut Mesh) {
    let s = wood(palette::WALL_HONEY, Grain::Z).joint(ARM);
    let at = |z: f32, y: f32| PIVOT + v(0.0, y, z);
    spool(
        m,
        PIVOT,
        &[(0.0, -0.44), (0.05, -0.44), (0.05, 0.44), (0.0, 0.44)],
        8,
        shiny(palette::METAL_DARK).joint(ARM),
    );
    m.beam(
        at(-0.22, 0.0),
        at(REACH - 0.2, 0.0),
        (0.15, 0.12),
        0.72,
        0.025,
        s,
    );
    // Two strips of cloth hold a splint over an old crack.
    m.beam(
        at(0.42, 0.075),
        at(0.92, 0.07),
        (0.09, 0.035),
        1.0,
        0.01,
        wood(palette::WOOD_LIGHT, Grain::Z).joint(ARM),
    );
    for z in [0.5, 0.82] {
        m.block(
            at(z, 0.02),
            v(0.16, 0.19, 0.075),
            0.02,
            cloth(palette::PAPER).joint(ARM),
        );
    }
    // The washing tub, with a rim and two handles.
    let tin = shiny(palette::METAL.mix(palette::WINDOW_GLASS, 0.25)).joint(ARM);
    let c = at(REACH, 0.0);
    let bowl = [
        (0.0, 0.02),
        (0.20, 0.02),
        (0.235, 0.05),
        (0.31, 0.27),
        (0.335, 0.275),
        (0.335, 0.31),
        (0.30, 0.31),
        (0.22, 0.09),
        (0.0, 0.07),
    ];
    m.lathe(c, &bowl, 16, tin);
    for side in [-1.0f32, 1.0] {
        let grip = |y: f32, z: f32, out: f32| c + v(side * (0.30 + out), y, z);
        let path = [
            (grip(0.2, -0.08, -0.01), 0.014),
            (grip(0.21, -0.07, 0.06), 0.014),
            (grip(0.21, 0.07, 0.06), 0.014),
            (grip(0.2, 0.08, -0.01), 0.014),
        ];
        m.tube(&path, 5, tin);
    }
}

/// A reel with a crank, made from a bicycle pedal.
fn winch(m: &mut Mesh) {
    for x in [-0.43, 0.43] {
        let post = wood(palette::WOOD_DARK, Grain::Y);
        m.beam(
            v(x, 0.36, REEL.z),
            v(x, REEL.y + 0.12, REEL.z),
            (0.09, 0.12),
            0.9,
            0.015,
            post,
        );
    }
    let hemp = cloth(palette::ROOT).joint(WINCH);
    let reel = [(0.0, -0.40), (0.05, -0.40), (0.05, 0.40), (0.0, 0.40)];
    spool(
        m,
        REEL,
        &reel,
        8,
        wood(palette::WOOD_LIGHT, Grain::X).joint(WINCH),
    );
    let coil: Vec<(f32, f32)> = (0..=8)
        .map(|i| {
            (
                if i % 2 == 0 { 0.055 } else { 0.085 },
                (i as f32 - 4.0) * 0.035,
            )
        })
        .collect();
    spool(m, REEL, &coil, 9, hemp);
    let metal = shiny(palette::METAL_DARK).joint(WINCH);
    let end = REEL + v(0.56, 0.0, 0.0);
    spool(
        m,
        REEL + v(0.49, 0.0, 0.0),
        &[(0.022, -0.09), (0.022, 0.08)],
        6,
        metal,
    );
    m.beam(end, end + v(0.0, 0.24, 0.0), (0.03, 0.05), 0.9, 0.01, metal);
    m.block(
        end + v(0.08, 0.24, 0.0),
        v(0.15, 0.055, 0.09),
        0.018,
        Surface::paint(palette::DOOR_RED).joint(WINCH),
    );
}

/// How far the arm is wound back, `since` seconds after a shot: 1 is ready, 0 is thrown. The shot
/// takes a tenth of a second, and the arm is ready again after `reload` seconds.
pub fn wound(since: f32, reload: f32) -> f32 {
    if since < 0.0 {
        return 1.0;
    }
    if since < 0.1 {
        let t = since / 0.1;
        return 1.0 - t * t;
    }
    // The arm bounces off the cushion, then somebody winds it back.
    let after = since - 0.1;
    let bounce = 0.16 * (after * 16.0).sin().abs() * (-after * 4.5).exp();
    let back = ((since - 1.2) / (reload - 1.2).max(0.1)).clamp(0.0, 1.0);
    // The winch stops for a moment at each half turn.
    let clicks = back + 0.012 * (back * TAU * 9.0).sin();
    if back > 0.0 {
        clicks.clamp(0.0, 1.0).max(bounce)
    } else {
        bounce
    }
}

fn lean(wound: f32) -> f32 {
    DONE + (READY - DONE) * wound
}

/// Where the stone lies in the tub, and where it starts to fly.
pub fn stone(wound: f32, place: Mat4) -> Vec3 {
    let turn = about(PIVOT, Quat::from_rotation_x(-lean(wound)));
    let rest = PIVOT + v(0.0, 0.09 + STONE_RESTS, REACH);
    (place * turn).transform_point3(rest)
}

/// `wound` as from [`wound`]. `rolled` is how far it was pushed, in metres. `broken` goes from 0 to
/// 1 when it falls apart, and back when somebody repairs it.
pub fn pose(wound: f32, rolled: f32, broken: f32, place: Mat4) -> [Mat4; MAX_JOINTS] {
    let broken = broken.clamp(0.0, 1.0);
    let fall = broken * broken;
    // One front wheel comes off, so the machine kneels.
    let kneel = about(
        v(0.0, WHEEL, AXLES[1]),
        Quat::from_euler(glam::EulerRot::XYZ, 0.20 * fall, 0.0, 0.10 * fall),
    );
    let body = place * Mat4::from_translation(v(0.0, -0.10 * fall, 0.0)) * kneel;
    let mut joints = [body; MAX_JOINTS];
    let lean = lean(wound) * (1.0 - fall) + READY * 1.6 * fall;
    let arm = about(
        PIVOT,
        Quat::from_rotation_x(-lean) * Quat::from_rotation_z(0.35 * fall),
    );
    joints[ARM as usize] = body * arm;
    joints[WINCH as usize] = body * about(REEL, Quat::from_rotation_x(wound * TAU * 4.5));
    let back = about(
        v(0.0, WHEEL, AXLES[1]),
        Quat::from_rotation_x(-rolled / WHEEL),
    );
    joints[WHEELS[1] as usize] = body * back;
    // The front wheels run away from the wreck.
    let front = v(0.0, WHEEL, AXLES[0]);
    joints[WHEELS[0] as usize] = place
        * Mat4::from_translation(v(0.22, 0.0, -0.55) * fall)
        * about(front, Quat::from_rotation_y(-0.6 * fall))
        * about(
            front,
            Quat::from_rotation_x(-(rolled + 0.55 * fall) / WHEEL),
        );
    let hook = arm.transform_point3(PIVOT + v(0.0, -0.04, REACH - 0.42));
    let from = REEL + Vec3::Y * 0.07;
    let along = hook - from;
    joints[ROPE as usize] = body
        * Mat4::from_translation(from)
        * Mat4::from_quat(Quat::from_rotation_arc(
            Vec3::Z,
            along.normalize_or(Vec3::Z),
        ))
        * Mat4::from_scale(v(1.0, 1.0, along.length()) * (1.0 - fall));
    joints
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_arm_throws_forward_and_comes_back() {
        assert_eq!(wound(-1.0, 8.0), 1.0);
        assert_eq!(wound(8.0, 8.0), 1.0);
        assert!(wound(0.1, 8.0) < 0.01);
        for i in 0..900 {
            let w = wound(i as f32 * 0.01, 8.0);
            assert!((0.0..=1.0).contains(&w), "{w}");
        }
        let at = |w| stone(w, Mat4::IDENTITY);
        assert!(at(1.0).z > 1.0 && at(1.0).y < 1.2, "{}", at(1.0));
        assert!(at(0.0).y > 2.0 && at(0.0).z < 0.4, "{}", at(0.0));
    }

    #[test]
    fn it_stands_on_the_ground() {
        let m = build();
        for broken in [0.0, 1.0] {
            let joints = pose(1.0, 0.0, broken, Mat4::IDENTITY);
            let low = m
                .vertices
                .iter()
                .map(|p| joints[p.info[1] as usize].transform_point3(p.position()).y)
                .fold(f32::MAX, f32::min);
            assert!((-0.18..0.02).contains(&low), "{broken}: {low}");
        }
    }
}
