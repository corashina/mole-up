//! How people move. Every pose is a pure function of time, built from looping
//! key frames plus a few sine waves, then handed to [`solve`].
//!
//! To add an action, write one more `match` arm that edits a [`Stance`].

use super::people::{DISH, GARDENER, HOMEOWNER, HOSE_FROM, HOSE_LONG, PEST, SMALL, TALL};
use super::rig::*;
use super::{Action, Kind, Turn};
use crate::shader::MAX_JOINTS;
use glam::{Quat, Vec3, vec3};
use std::f32::consts::{PI, TAU};

/// Position in a loop, 0 to 1. Works for negative times too.
pub fn phase(t: f32, period: f32) -> f32 {
    (t / period).rem_euclid(1.0)
}

/// Sine wave with a delay in seconds.
pub fn wave(t: f32, period: f32, lag: f32) -> f32 {
    (TAU * phase(t - lag, period)).sin()
}

/// Looping key frames `(time 0..1, value)`, easing in and out of each. The
/// last key must sit at 1 and repeat the first value.
pub fn keys<const N: usize>(p: f32, k: &[(f32, [f32; N])]) -> [f32; N] {
    let i = k
        .iter()
        .rposition(|a| a.0 <= p)
        .unwrap_or(0)
        .min(k.len() - 2);
    let (a, b) = (&k[i], &k[i + 1]);
    let x = ((p - a.0) / (b.0 - a.0)).clamp(0.0, 1.0);
    let x = x * x * (3.0 - 2.0 * x);
    std::array::from_fn(|j| a.1[j] + (b.1[j] - a.1[j]) * x)
}

pub fn key(p: f32, k: &[(f32, f32)]) -> f32 {
    let i = k
        .iter()
        .rposition(|a| a.0 <= p)
        .unwrap_or(0)
        .min(k.len() - 2);
    let (a, b) = (k[i], k[i + 1]);
    let x = ((p - a.0) / (b.0 - a.0)).clamp(0.0, 1.0);
    a.1 + (b.1 - a.1) * x * x * (3.0 - 2.0 * x)
}

/// 0, with a quick shut and open every few seconds.
pub fn blink(t: f32) -> f32 {
    key(
        phase(t, 3.3),
        &[
            (0.0, 0.0),
            (0.90, 0.0),
            (0.925, 1.0),
            (0.94, 1.0),
            (0.975, 0.0),
            (1.0, 0.0),
        ],
    )
}

/// Adds blinking to everyone who is not running for their life.
fn blinks(s: &mut Stance, action: Action, t: f32) {
    if action != Action::Panic {
        s.lids = s.lids.max(s.lids + (1.0 - s.lids) * blink(t));
    }
}

/// One foot of a walk on the spot: planted and sliding back for 60 percent of
/// the loop, then swinging forward.
pub fn tread(p: f32, stride: f32, lift: f32) -> Step {
    const PLANT: f32 = 0.6;
    let (y, z) = if p < PLANT {
        (0.0, 1.0 - 2.0 * p / PLANT)
    } else {
        let u = (p - PLANT) / (1.0 - PLANT);
        ((PI * u).sin(), -(PI * u).cos())
    };
    let pitch = key(
        p,
        &[
            (0.0, -0.38),
            (0.10, 0.0),
            (0.42, 0.0),
            (0.64, 0.75),
            (0.82, 0.1),
            (1.0, -0.38),
        ],
    );
    Step {
        at: vec3(0.0, y * lift, z * stride),
        pitch,
        out: 0.12,
    }
}

/// Knees up on the spot, for panic and stomping about.
fn trot(p: f32, lift: f32) -> Step {
    let up = (TAU * p).sin().max(0.0);
    Step {
        at: vec3(0.0, up * up * lift, 0.10 * (TAU * p).cos()),
        pitch: 0.55 * (TAU * p).cos().min(0.0) * -up - 0.25 * up,
        out: 0.15,
    }
}

fn free(i: usize, at: [f32; 3], grip: Vec3) -> Hand {
    Hand::Free {
        at: sided(Vec3::from(at), i),
        grip: sided(grip, i),
    }
}

/// Arms hanging, feet flat, tool where it was modelled.
fn stand(rig: &Rig) -> Stance {
    let s = rig.shoulder;
    let y = s.y - (rig.arm.0 + rig.arm.1) * 0.93;
    let h = |i| free(i, [s.x * 1.12 + 0.03, y, 0.10], Vec3::Z);
    Stance {
        shift: Vec3::ZERO,
        lean: Vec3::ZERO,
        stretch: 1.0,
        head: Vec3::ZERO,
        head_shift: Vec3::ZERO,
        feet: [Step {
            out: 0.2,
            ..Step::default()
        }; 2],
        hands: [h(0), h(1)],
        elbows: [vec3(0.6, -0.2, -1.0); 2],
        tool: (rig.tool, Vec3::ZERO, false),
        lids: 0.0,
        mouth: Vec3::ONE,
        sway: Turn::default(),
        extra: Turn::default(),
    }
}

/// Shared walk: bounce, sway and counter-swing. `p` is 0 when the left heel lands.
fn stroll(s: &mut Stance, p: f32, stride: f32, lift: f32, bob: f32, sway: f32) {
    s.feet = [
        tread(p, stride, lift),
        tread((p + 0.5).fract(), stride, lift),
    ];
    let a = TAU * p;
    let beat = -(2.0 * a - 0.9).cos();
    s.shift += vec3(sway * 0.35 * a.sin(), bob * beat, 0.0);
    s.stretch = 1.0 + 0.035 * (2.0 * a - 1.3).sin();
    s.lean += vec3(0.0, -0.13 * a.cos(), -sway * a.sin());
    s.head += vec3(
        0.05 * (2.0 * a - 1.8).cos(),
        0.11 * a.cos(),
        sway * 0.8 * (a - 0.4).sin(),
    );
}

/// Shared panic: running on the spot, arms flung up, mouth wide.
fn flee(s: &mut Stance, rig: &Rig, t: f32, period: f32, lift: f32) {
    let p = phase(t, period);
    let a = TAU * p;
    s.feet = [trot(p, lift), trot((p + 0.5).fract(), lift)];
    s.shift = vec3(
        0.02 * a.cos(),
        0.035 * (2.0 * a).sin().abs() * rig.shoulder.y,
        0.0,
    );
    s.stretch = 1.04 + 0.05 * (2.0 * a + 0.6).sin();
    s.lean = vec3(
        -0.08 + 0.05 * wave(t, 1.7, 0.0),
        0.16 * a.cos(),
        0.12 * a.sin(),
    );
    s.head = vec3(
        -0.10 + 0.08 * (2.0 * a).sin(),
        0.45 * wave(t, 1.9, 0.0),
        0.16 * wave(t, period * 2.0, 0.1),
    );
    s.lids = -0.55;
    s.mouth = vec3(0.85, 2.3 + 0.35 * wave(t, 0.31, 0.0), 1.0);
    let up = rig.shoulder.y + (rig.arm.0 + rig.arm.1) * 0.80;
    for i in 0..2 {
        let w = wave(t, period, 0.25 * period * i as f32);
        let v = wave(t, period * 0.5, 0.07);
        s.hands[i] = free(
            i,
            [
                rig.shoulder.x + 0.15 + 0.07 * w,
                up + 0.06 * v,
                0.06 + 0.07 * w,
            ],
            vec3(-1.0, 0.0, 0.25),
        );
        s.elbows[i] = vec3(1.0, -0.2, 0.1);
    }
}

/// Shared alert: a start, then a held look to each side.
fn listen(s: &mut Stance, t: f32) -> f32 {
    let p = phase(t, 3.2);
    let look = key(
        p,
        &[
            (0.0, 0.0),
            (0.05, 0.72),
            (0.08, 0.62),
            (0.34, 0.62),
            (0.38, 0.70),
            (0.45, -0.78),
            (0.48, -0.66),
            (0.80, -0.66),
            (0.86, 0.10),
            (0.89, 0.0),
            (1.0, 0.0),
        ],
    );
    let jump = key(
        p,
        &[
            (0.0, 0.0),
            (0.87, 0.0),
            (0.91, -0.6),
            (0.95, 1.0),
            (0.98, -0.25),
            (1.0, 0.0),
        ],
    );
    s.head = vec3(-0.06, look, -0.10 * look);
    s.head_shift = vec3(0.0, 0.0, 0.03);
    s.lean = vec3(0.13 + 0.01 * wave(t, 0.8, 0.0), 0.30 * look, 0.0);
    s.shift.y = 0.05 * jump.max(0.0);
    s.stretch = 1.02 + 0.06 * jump;
    s.lids = -0.5;
    s.mouth = vec3(0.55, 1.5, 1.0);
    look
}

/// Rises to 1 in 0.5 s and stays there, for actions that play once.
fn ready(t: f32) -> f32 {
    key(
        t.max(0.0),
        &[(0.0, 0.0), (0.12, -0.08), (0.5, 1.0), (1e6, 1.0)],
    )
}

/// Shared pointing: one arm straight ahead, mouth wide, hopping mad.
fn point(s: &mut Stance, rig: &Rig, t: f32) {
    let beat = wave(t, 0.36, 0.0);
    let hop = beat.max(0.0);
    s.shift.y = 0.05 * hop;
    s.stretch = 1.03 + 0.05 * beat;
    s.lean = vec3(0.16, -0.30, 0.0);
    s.head = vec3(-0.12 + 0.05 * beat, 0.26, 0.0);
    s.lids = -0.4;
    s.mouth = vec3(0.95, 2.1 + 0.6 * wave(t, 0.18, 0.0), 1.0);
    let reach = (rig.arm.0 + rig.arm.1) * 0.94;
    s.hands[0] = free(
        0,
        [rig.shoulder.x * 0.75, rig.shoulder.y + 0.05 * beat, reach],
        Vec3::Y,
    );
    s.elbows[0] = vec3(1.0, -0.6, 0.0);
    s.feet[0].at.z = 0.14;
    s.feet[1].at.z = -0.10;
}

/// Shared daze: the head circles, the knees give, the eyes will not open.
fn reel(s: &mut Stance, rig: &Rig, t: f32) {
    let (a, b) = (wave(t, 1.3, 0.0), wave(t, 1.3, 0.325));
    s.lean = vec3(0.10 + 0.10 * b, 0.10 * a, 0.15 * a);
    s.shift = vec3(0.05 * a, -0.05 + 0.015 * b, 0.03 * b);
    s.stretch = 0.97 + 0.015 * b;
    s.head = vec3(0.20 + 0.24 * b, 0.12 * a, 0.32 * wave(t, 1.3, 0.12));
    s.lids = 0.55 + 0.12 * wave(t, 0.65, 0.0);
    s.mouth = vec3(0.8, 1.7 + 0.2 * b, 1.0);
    s.hands[0] = free(
        0,
        [
            rig.shoulder.x + 0.16 + 0.05 * a,
            rig.shoulder.y - (rig.arm.0 + rig.arm.1) * 0.72,
            0.12 + 0.08 * b,
        ],
        Vec3::Z,
    );
    s.feet[0].at = vec3(0.07, 0.0, 0.03);
    s.feet[1].at = vec3(-0.07, 0.0, -0.03);
    s.feet[0].out = 0.4;
    s.feet[1].out = 0.4;
}

/// The homeowner's shovel over the head and down again. `lift` runs from 0
/// (held ready) to 1 (behind the head), `slam` from 0 to 1 (in the lawn).
fn shovel(s: &mut Stance, lift: f32, slam: f32, shake: f32) {
    let mix = |a: f32, up: f32, down: f32| {
        let v = a + (up - a) * lift;
        v + (down - v) * slam
    };
    // The blade goes over the top, not past the knees.
    let turn = mix(0.9, 2.55, 5.25);
    let over = (slam * PI).sin().max(0.0);
    s.tool = (
        vec3(
            mix(-0.05, -0.02, 0.0),
            mix(1.05, 1.62, 0.70) + 0.10 * over,
            mix(0.46, 0.20, 0.53) + 0.06 * over,
        ),
        vec3(turn + 0.05 * shake, 0.0, 0.04 * shake),
        true,
    );
    let hold = |y: f32| Hand::Tool {
        at: Vec3::Y * y,
        grip: Vec3::NEG_Y,
    };
    s.hands = [hold(0.17), hold(-0.13)];
    s.elbows = [vec3(1.0, 0.1, 0.4); 2];
    s.lean = vec3(mix(0.05, -0.24, 0.42), 0.0, 0.0);
    s.stretch = mix(1.0, 1.09, 0.90);
    s.shift = vec3(0.0, mix(0.0, 0.03, -0.05), mix(0.0, -0.05, 0.06));
    s.head = vec3(mix(0.0, 0.22, -0.22), 0.0, 0.03 * shake);
    s.feet[0].at = vec3(0.05, 0.0, mix(0.05, 0.12, 0.16));
    s.feet[1].at = vec3(-0.05, 0.0, mix(-0.03, -0.12, -0.12));
}

fn tilt(raise: f32, roll: f32) -> Turn {
    Turn {
        shift: Vec3::Y * raise,
        rot: Quat::from_rotation_z(roll),
        ..Turn::default()
    }
}

fn swing(v: Vec3) -> Turn {
    Turn {
        rot: euler(v),
        ..Turn::default()
    }
}

pub fn person(kind: Kind, action: Action, t: f32) -> [Turn; MAX_JOINTS] {
    match kind {
        Kind::Homeowner => homeowner(action, t),
        Kind::Gardener => gardener(action, t),
        Kind::PestController => pest(action, t),
        Kind::ResidentTall => tall(action, t),
        _ => small(action, t),
    }
}

/// Fist round an upright handle.
fn on_pole(y: f32) -> Hand {
    Hand::Tool {
        at: Vec3::Y * y,
        grip: Vec3::Y,
    }
}

fn homeowner(action: Action, t: f32) -> [Turn; MAX_JOINTS] {
    let rig = &HOMEOWNER;
    let mut s = stand(rig);
    let breath = wave(t, 2.6, 0.0);
    match action {
        Action::Idle => {
            // Leaning on the shovel, scratching his belly, bare toes tapping.
            let look = keys(
                phase(t, 7.0),
                &[
                    (0.0, [0.0, 0.0]),
                    (0.30, [0.0, 0.0]),
                    (0.34, [0.45, 0.05]),
                    (0.52, [0.40, 0.05]),
                    (0.57, [-0.35, 0.0]),
                    (0.80, [-0.30, 0.0]),
                    (0.86, [0.0, 0.0]),
                    (1.0, [0.0, 0.0]),
                ],
            );
            s.shift = vec3(-0.03 + 0.015 * wave(t, 5.2, 0.0), 0.0, 0.0);
            s.lean = vec3(0.02, 0.0, 0.05 + 0.02 * wave(t, 5.2, 0.0));
            s.stretch = 1.0 + 0.012 * breath;
            s.head = vec3(0.02 + 0.02 * breath + look[1], look[0], -0.05);
            s.tool = (vec3(-0.64, 0.86, 0.26), vec3(0.06, 0.2, 0.05), false);
            s.hands[1] = on_pole(0.16);
            s.elbows[1] = vec3(1.0, -0.5, -0.6);
            let itch = key(
                phase(t, 3.5),
                &[(0.0, 0.0), (0.45, 0.0), (0.55, 1.0), (0.9, 1.0), (1.0, 0.0)],
            );
            s.hands[0] = free(
                0,
                [
                    0.20 + 0.03 * itch * wave(t, 0.34, 0.0),
                    0.80 + 0.05 * itch * wave(t, 0.34, 0.08),
                    0.475,
                ],
                Vec3::Y,
            );
            s.elbows[0] = vec3(1.0, -0.3, -0.5);
            let tap = key(
                phase(t, 0.9),
                &[
                    (0.0, 0.0),
                    (0.25, -0.35),
                    (0.40, 0.05),
                    (0.5, 0.0),
                    (1.0, 0.0),
                ],
            );
            s.feet[1].pitch = tap.min(0.0);
            s.extra = tilt(0.012 * look[0].abs(), 0.10 * look[0]);
        }
        Action::Walk => {
            let p = phase(t, 0.94);
            stroll(&mut s, p, 0.17, 0.13, 0.030, 0.14);
            s.lean.x = 0.10;
            let j = 0.025 * (2.0 * TAU * p - 1.6).cos();
            s.tool = (
                vec3(-0.02, 0.86 + j, 0.52),
                vec3(0.0, 0.0, -0.95 + 0.06 * (TAU * p).sin()),
                true,
            );
            s.hands = [on_pole(0.24), on_pole(-0.24)];
            s.elbows = [vec3(1.0, -0.6, -0.4); 2];
            s.extra = tilt(-0.008, 0.0);
        }
        Action::Alert => {
            let look = listen(&mut s, t);
            s.tool = (
                vec3(-0.12, 0.98 + 0.01 * wave(t, 0.33, 0.0), 0.50),
                vec3(0.25, 0.0, -0.50),
                true,
            );
            s.hands = [on_pole(-0.20), on_pole(0.16)];
            s.elbows = [vec3(1.0, -0.6, -0.4); 2];
            s.feet[0].at.z = 0.12;
            s.feet[1].at.z = -0.08;
            s.extra = tilt(0.035, 0.12 * look);
        }
        Action::Work => {
            let p = phase(t, 2.3);
            // Stomp with the slipper, then haul the shovel up and stab.
            let knee = key(
                p,
                &[
                    (0.0, 0.0),
                    (0.05, -0.05),
                    (0.18, 1.0),
                    (0.23, 1.0),
                    (0.285, 0.0),
                    (1.0, 0.0),
                ],
            )
            .max(0.0);
            let squash = key(
                p,
                &[
                    (0.0, 0.0),
                    (0.18, 0.045),
                    (0.23, 0.05),
                    (0.30, -0.12),
                    (0.37, 0.04),
                    (0.43, 0.0),
                    (0.50, -0.06),
                    (0.62, 0.07),
                    (0.68, 0.08),
                    (0.74, -0.13),
                    (0.81, 0.03),
                    (0.88, 0.0),
                    (1.0, 0.0),
                ],
            );
            let body = keys(
                p,
                &[
                    (0.0, [0.0, 0.05, 0.0]),
                    (0.18, [-0.07, -0.12, 0.13]),
                    (0.23, [-0.07, -0.14, 0.14]),
                    (0.30, [0.03, 0.12, -0.05]),
                    (0.43, [0.0, 0.04, 0.0]),
                    (0.62, [-0.03, -0.16, 0.05]),
                    (0.68, [-0.03, -0.19, 0.05]),
                    (0.74, [0.0, 0.42, 0.0]),
                    (0.80, [0.0, 0.36, 0.0]),
                    (0.90, [0.0, 0.34, 0.0]),
                    (1.0, [0.0, 0.05, 0.0]),
                ],
            );
            let tool = keys(
                p,
                &[
                    (0.0, [0.90, 0.46, 0.10]),
                    (0.20, [0.98, 0.44, -0.10]),
                    (0.30, [0.88, 0.47, 0.06]),
                    (0.45, [0.92, 0.46, 0.10]),
                    (0.62, [1.27, 0.50, -0.16]),
                    (0.68, [1.30, 0.50, -0.20]),
                    (0.74, [0.70, 0.60, 0.10]),
                    (0.90, [0.72, 0.60, 0.12]),
                    (1.0, [0.90, 0.46, 0.10]),
                ],
            );
            let shake = key(
                p,
                &[
                    (0.0, 0.0),
                    (0.735, 0.0),
                    (0.75, 1.0),
                    (0.90, 0.0),
                    (1.0, 0.0),
                ],
            ) * wave(t, 0.09, 0.0);
            s.shift.x = body[0];
            s.lean = vec3(body[1], -0.28, body[2]);
            s.stretch = 1.0 + squash;
            s.feet[0].at = vec3(0.02, 0.22 * knee, 0.16 * knee);
            s.feet[0].pitch = -0.35 * knee;
            s.tool = (
                vec3(-0.16, tool[0], tool[1]),
                vec3(tool[2], 0.0, 0.06 + 0.03 * shake),
                false,
            );
            s.hands = [on_pole(-0.13), on_pole(0.17)];
            s.elbows = [vec3(1.0, -0.4, -0.3); 2];
            s.head = vec3(0.12 - 0.5 * body[1], 0.20, 0.04 * shake);
            s.lids = 0.10
                + key(
                    p,
                    &[
                        (0.0, 0.0),
                        (0.25, 0.0),
                        (0.29, 0.5),
                        (0.36, 0.0),
                        (0.70, 0.0),
                        (0.745, 0.7),
                        (0.80, 0.1),
                        (1.0, 0.0),
                    ],
                );
            s.mouth = vec3(
                1.0,
                1.0 + key(
                    p,
                    &[
                        (0.0, 0.0),
                        (0.50, 0.0),
                        (0.62, 1.2),
                        (0.72, 1.4),
                        (0.80, 0.0),
                        (1.0, 0.0),
                    ],
                ),
                1.0,
            );
            s.extra = tilt(-0.012 + 0.02 * squash, 0.0);
        }
        Action::Panic => {
            flee(&mut s, rig, t, 0.46, 0.20);
            let w = wave(t, 0.92, 0.0);
            s.tool = (
                vec3(-0.54, 1.52 + 0.05 * wave(t, 0.23, 0.0), 0.10),
                vec3(0.30 * w, 0.0, PI + 0.45 + 0.30 * wave(t, 0.46, 0.1)),
                true,
            );
            // Blade in the air, like a flag.
            s.hands[1] = Hand::Tool {
                at: Vec3::Y * -0.05,
                grip: Vec3::NEG_Y,
            };
            s.extra = tilt(0.04, 0.10 * w);
        }
        Action::WindUp => {
            let up = ready(t);
            shovel(&mut s, up, 0.0, up * wave(t, 0.11, 0.0));
            s.lids = -0.35;
            s.mouth = vec3(1.1, 1.0 + 0.9 * up.max(0.0), 1.0);
            s.extra = tilt(0.03 * up, 0.0);
        }
        Action::Strike => {
            let t = t.max(0.0);
            let slam = key(
                t,
                &[(0.0, 0.0), (0.16, 1.0), (0.70, 1.0), (1.2, 0.0), (1e6, 0.0)],
            );
            let lift = key(t, &[(0.0, 1.0), (0.3, 1.0), (0.31, 0.0), (1e6, 0.0)]);
            let shake = key(t, &[(0.0, 1.0), (0.16, 3.0), (0.5, 0.0), (1e6, 0.0)]);
            // On the way back the blade goes down past the knees.
            if t > 0.3 {
                shovel(&mut s, 0.0, 1.0, shake * wave(t, 0.09, 0.0));
                let back = 1.0 - slam;
                let (at, turn, on) = s.tool;
                s.tool = (
                    at.lerp(vec3(-0.12, 0.98, 0.50), back),
                    vec3(turn.x - TAU, 0.0, 0.0).lerp(vec3(-0.6, 0.0, 0.0), back),
                    on,
                );
                s.lean.x *= slam;
                s.stretch = 1.0 + (s.stretch - 1.0) * slam;
                s.shift *= slam;
                s.head *= slam;
            } else {
                shovel(&mut s, lift, slam, shake * wave(t, 0.09, 0.0));
            }
            s.lids = 0.5 * slam;
            s.extra = tilt(-0.015 * slam, 0.0);
        }
        Action::Point => {
            s.tool = (vec3(-0.64, 0.86, 0.26), vec3(0.06, 0.2, 0.05), false);
            s.hands[1] = on_pole(0.16);
            point(&mut s, rig, t);
            s.elbows[1] = vec3(1.0, -0.5, -0.6);
        }
        Action::Dazed => {
            reel(&mut s, rig, t);
            s.tool = (
                vec3(-0.62, 0.86, 0.26),
                vec3(0.08, 0.2, 0.10 + 0.06 * wave(t, 1.3, 0.2)),
                false,
            );
            s.hands[1] = on_pole(0.16);
            s.elbows[1] = vec3(1.0, -0.5, -0.6);
        }
    }
    blinks(&mut s, action, t + 1.9);
    s.sway = gown_lag(action, t, &s);
    solve(rig, &s)
}

/// The skirt of the gown trails the body and lifts when it drops.
fn gown_lag(action: Action, t: f32, s: &Stance) -> Turn {
    let (beat, big) = match action {
        Action::Idle => (5.2, 0.02),
        Action::Walk => (0.94, 0.06),
        Action::Panic => (0.46, 0.07),
        _ => (1.15, 0.025),
    };
    let flare = 1.0 + 0.6 * (1.0 - s.stretch).clamp(-0.05, 0.12);
    Turn {
        rot: euler(vec3(
            -0.6 * s.lean.x.clamp(-0.2, 0.2) + 0.3 * big * wave(t, beat * 0.5, 0.12),
            big * wave(t, beat, 0.10),
            big * wave(t, beat, 0.16),
        )),
        scale: vec3(flare, 1.0, flare),
        ..Turn::default()
    }
}

fn gardener(action: Action, t: f32) -> [Turn; MAX_JOINTS] {
    let rig = &GARDENER;
    let mut s = stand(rig);
    let gun = Hand::Tool {
        at: vec3(0.0, -0.01, -0.005),
        grip: vec3(0.0, 1.0, 0.25),
    };
    s.hands[1] = gun;
    s.elbows = [vec3(0.9, -0.3, -0.8); 2];
    let hip = |s: &mut Stance| {
        s.hands[0] = free(0, [0.235, 0.86, 0.02], vec3(0.0, -0.35, 1.0));
        s.elbows[0] = vec3(1.0, 0.1, -0.7);
    };
    let brim;
    match action {
        Action::Idle => {
            hip(&mut s);
            let sag = wave(t, 3.4, 0.0);
            let look = key(
                phase(t, 6.0),
                &[
                    (0.0, 0.0),
                    (0.25, 0.0),
                    (0.31, 0.5),
                    (0.55, 0.45),
                    (0.62, -0.25),
                    (0.85, -0.2),
                    (0.92, 0.0),
                    (1.0, 0.0),
                ],
            );
            s.shift.x = 0.035;
            s.lean = vec3(0.03 + 0.012 * sag, 0.0, -0.06);
            s.stretch = 1.0 + 0.006 * sag;
            s.head = vec3(0.05, look, 0.07 + 0.04 * wave(t, 6.8, 0.0));
            s.feet[1].out = 0.45;
            s.feet[1].at = vec3(-0.05, 0.0, 0.05);
            s.tool = (
                vec3(-0.34, 0.86 + 0.008 * sag, 0.30),
                vec3(0.75, 0.1, 0.0),
                true,
            );
            // Chewing the straw.
            s.mouth = vec3(
                1.0 + 0.08 * wave(t, 0.62, 0.0),
                1.0 + 0.35 * wave(t, 0.62, 0.15),
                1.0,
            );
            s.lids = 0.12;
            brim = 0.02 * wave(t, 3.4, 0.4);
        }
        Action::Walk => {
            let p = phase(t, 1.15);
            stroll(&mut s, p, 0.27, 0.12, 0.022, 0.07);
            s.lean.x = 0.05 + 0.03 * (2.0 * TAU * p).cos();
            s.head.x += 0.10 * (2.0 * TAU * p - 1.0).cos();
            s.head_shift.z = 0.02 * (2.0 * TAU * p - 0.6).cos();
            let a = (TAU * p).cos();
            s.hands[0] = free(0, [0.30, 0.74 + 0.05 * a.abs(), 0.02 + 0.20 * -a], Vec3::Z);
            s.tool = (
                vec3(
                    -0.30,
                    0.98 + 0.02 * (2.0 * TAU * p - 1.2).cos(),
                    0.36 + 0.04 * a,
                ),
                vec3(-0.1, 0.0, 0.0),
                true,
            );
            brim = 0.09 * (2.0 * TAU * p - 2.0).cos();
        }
        Action::Alert => {
            let look = listen(&mut s, t);
            s.lean.x = 0.20;
            s.head.x = -0.16;
            s.tool = (
                vec3(-0.20 + 0.10 * look, 1.12, 0.46),
                vec3(-0.15, 0.55 * look, 0.0),
                true,
            );
            s.hands[0] = free(0, [0.20, 1.66, 0.30], vec3(-0.5, 0.0, 1.0));
            s.elbows[0] = vec3(1.0, -0.3, 0.2);
            s.feet[0].at.z = 0.16;
            s.feet[1].at.z = -0.10;
            brim = 0.03 * wave(t, 0.8, 0.0);
        }
        Action::Work => {
            // Sweeping the jet from side to side, fighting the recoil.
            let p = phase(t, 2.8);
            let aim = key(
                p,
                &[
                    (0.0, -0.62),
                    (0.06, -0.66),
                    (0.42, 0.66),
                    (0.50, 0.60),
                    (0.56, 0.66),
                    (0.92, -0.66),
                    (1.0, -0.62),
                ],
            );
            let late = key(
                (p - 0.045).rem_euclid(1.0),
                &[
                    (0.0, -0.62),
                    (0.06, -0.66),
                    (0.42, 0.66),
                    (0.50, 0.60),
                    (0.56, 0.66),
                    (0.92, -0.66),
                    (1.0, -0.62),
                ],
            );
            let kick = wave(t, 0.13, 0.0);
            s.lean = vec3(-0.10 + 0.012 * kick, 0.65 * aim, -0.10 * aim);
            s.shift = vec3(0.05 * aim, -0.03, -0.02);
            s.head = vec3(0.24, 0.35 * late, 0.08 * late);
            s.feet[0].at = vec3(0.06, 0.0, 0.12);
            s.feet[1].at = vec3(-0.06, 0.0, -0.08);
            s.tool = (
                vec3(-0.06, 1.05 + 0.006 * kick, 0.50 - 0.012 * kick),
                vec3(0.42 + 0.03 * kick, 0.45 * aim, 0.0),
                true,
            );
            s.hands[0] = Hand::Tool {
                at: vec3(0.02, 0.095, 0.10),
                grip: vec3(0.0, 0.05, 1.0),
            };
            s.elbows[0] = vec3(1.0, -0.8, 0.0);
            s.lids = 0.22;
            s.mouth = vec3(0.9, 0.8, 1.0);
            brim = 0.05 * kick * 0.4 - 0.05 * (late - aim);
        }
        Action::Panic => {
            flee(&mut s, rig, t, 0.52, 0.18);
            // One hand clamps the hat on, the other flings the hose about.
            s.hands[1] = gun;
            s.hands[0] = free(0, [0.35, 1.84, 0.0], vec3(-0.6, 0.0, 1.0));
            s.tool = (
                vec3(-0.36 + 0.06 * wave(t, 0.52, 0.0), 1.55, 0.18),
                vec3(
                    -0.9 + 0.35 * wave(t, 0.52, 0.1),
                    0.3 * wave(t, 1.04, 0.0),
                    0.3,
                ),
                true,
            );
            brim = 0.16 * wave(t, 0.26, 0.08);
        }
        Action::WindUp | Action::Strike => {
            // Nozzle to the sky, the other hand on the tap at his hip.
            let up = ready(t);
            let shake = up * wave(t, 0.10, 0.0);
            hip(&mut s);
            s.lean = vec3(-0.16 * up, -0.25 * up, 0.0);
            s.stretch = 1.0 + 0.05 * up;
            s.head = vec3(0.14 * up, 0.2 * up, 0.0);
            s.tool = (
                vec3(-0.34, 1.05 + 0.60 * up + 0.008 * shake, 0.36 - 0.04 * up),
                vec3(0.3 - 1.5 * up + 0.04 * shake, 0.0, 0.0),
                true,
            );
            s.feet[0].at = vec3(0.06, 0.0, 0.12 * up);
            s.feet[1].at = vec3(-0.06, 0.0, -0.10 * up);
            s.lids = 0.25;
            s.mouth = vec3(1.15, 0.7, 1.0);
            brim = 0.05 * shake;
        }
        Action::Point => {
            point(&mut s, rig, t);
            s.tool = (vec3(-0.34, 0.90, 0.30), vec3(0.6, 0.1, 0.0), true);
            brim = 0.10 * wave(t, 0.36, 0.08);
        }
        Action::Dazed => {
            reel(&mut s, rig, t);
            s.tool = (vec3(-0.36, 0.84, 0.28), vec3(0.95, 0.1, 0.0), true);
            brim = 0.09 * wave(t, 1.3, 0.3);
        }
    }
    blinks(&mut s, action, t + 1.1);
    s.sway = Turn {
        shift: Vec3::Y * (0.12 * brim.abs()),
        ..swing(vec3(brim, 0.0, 0.5 * brim))
    };
    let mut out = solve(rig, &s);
    let from = moved(&out[BODY as usize], rig.waist, HOSE_FROM);
    let to = moved(
        &out[TOOL as usize],
        rig.tool,
        rig.tool + vec3(0.0, -0.10, -0.03),
    );
    let a0 = rig.extra.2;
    out[EXTRA as usize] = span(a0, a0 - Vec3::Y * HOSE_LONG, from, to, vec3(0.4, 1.0, -0.5));
    out
}

fn pest(action: Action, t: f32) -> [Turn; MAX_JOINTS] {
    let rig = &PEST;
    let mut s = stand(rig);
    let wand = Hand::Tool {
        at: Vec3::ZERO,
        grip: Vec3::Z,
    };
    s.hands[1] = wand;
    s.elbows = [vec3(1.0, 0.0, -0.8); 2];
    let puff = wave(t, 2.0, 0.0);
    s.mouth = Vec3::splat(1.0 + 0.04 * puff);
    let mut slosh = 0.02 * wave(t, 2.0, 0.3);
    match action {
        Action::Idle => {
            s.lean = vec3(-0.03, 0.0, 0.03 * wave(t, 4.0, 0.0));
            s.stretch = 1.0 + 0.015 * puff;
            let look = key(
                phase(t, 5.0),
                &[
                    (0.0, 0.0),
                    (0.3, 0.0),
                    (0.35, -0.45),
                    (0.6, -0.4),
                    (0.66, 0.3),
                    (0.85, 0.25),
                    (0.92, 0.0),
                    (1.0, 0.0),
                ],
            );
            s.head = vec3(0.10 - 0.2 * look.abs(), look, 0.0);
            s.tool = (
                vec3(-0.50, 0.62 + 0.012 * puff, 0.34),
                vec3(-0.10, 0.12, 0.0),
                false,
            );
            let pat = key(
                phase(t, 1.25),
                &[
                    (0.0, 0.0),
                    (0.3, 1.0),
                    (0.45, 0.0),
                    (0.6, 0.5),
                    (0.72, 0.0),
                    (1.0, 0.0),
                ],
            );
            s.hands[0] = free(0, [0.30 + 0.04 * pat, 0.68, 0.45 + 0.05 * pat], Vec3::Y);
            s.extra = tilt(0.01 * puff, 0.0);
        }
        Action::Walk => {
            // A proper waddle: roll first, step second.
            let p = phase(t, 0.72);
            stroll(&mut s, p, 0.12, 0.08, 0.022, 0.24);
            s.lean.x = 0.04;
            let a = TAU * p;
            s.hands[0] = free(
                0,
                [0.58, 0.62 + 0.05 * a.sin(), 0.08 - 0.12 * a.cos()],
                Vec3::Z,
            );
            s.tool = (
                vec3(-0.44, 0.66 + 0.02 * (2.0 * a).cos(), 0.42),
                vec3(-0.30, 0.15 * a.sin(), 0.0),
                false,
            );
            slosh = 0.07 * (a - 0.7).sin();
        }
        Action::Alert => {
            let look = listen(&mut s, t);
            s.tool = (
                vec3(-0.46, 0.80, 0.42),
                vec3(-0.75, 0.35 * look, 0.0),
                false,
            );
            s.hands[0] = free(0, [0.36, 1.26, 0.16], vec3(0.0, 0.3, 1.0));
            s.elbows[0] = vec3(1.0, -0.2, -0.2);
            let sniff = wave(t, 0.4, 0.0);
            s.mouth = vec3(1.0, 1.0 - 0.03 * sniff, 1.12 + 0.12 * sniff);
            s.extra = tilt(0.022, 0.15 * look);
        }
        Action::Work => {
            let p = phase(t, 2.4);
            let a = TAU * p;
            let sweep = 0.75 * a.sin();
            // Feet patter while the dish draws arcs just above the ground.
            let q = phase(t, 0.6);
            s.feet = [trot(q, 0.06), trot((q + 0.5).fract(), 0.06)];
            for f in &mut s.feet {
                f.at.z *= 0.3;
            }
            s.lean = vec3(0.20, 0.42 * sweep, 0.13 * (TAU * q).sin());
            s.shift = vec3(0.02 * (TAU * q).sin(), 0.012 * (2.0 * TAU * q).cos(), 0.0);
            s.head = vec3(0.18, 0.35 * (a - 0.5).sin(), 0.0);
            let yaw = 0.62 * sweep - 0.10;
            let grip = Quat::from_rotation_y(yaw) * vec3(-0.18, 0.0, 0.58);
            let dish = -DISH.y * 0.10f32.cos() + DISH.z * 0.10f32.sin();
            s.tool = (
                vec3(grip.x, dish + 0.085 + 0.015 * wave(t, 0.6, 0.1), grip.z),
                vec3(0.10, 0.9 * sweep, 0.0),
                false,
            );
            s.hands[0] = free(
                0,
                [0.60, 0.80 + 0.05 * (a - 0.6).sin(), 0.14],
                vec3(0.0, -0.4, 1.0),
            );
            s.lids = 0.08;
            slosh = 0.06 * (a - 0.9).sin();
            s.extra = tilt(-0.01, 0.06 * (a - 0.3).sin());
        }
        Action::Panic => {
            flee(&mut s, rig, t, 0.42, 0.13);
            s.hands[1] = wand;
            s.lean.z *= 1.7;
            s.tool = (
                vec3(-0.56, 1.28, 0.12),
                vec3(
                    -2.0 + 0.3 * wave(t, 0.42, 0.0),
                    0.4 * wave(t, 0.84, 0.0),
                    0.0,
                ),
                true,
            );
            s.mouth = vec3(1.0, 1.0, 1.15 + 0.22 * wave(t, 0.21, 0.0));
            slosh = 0.10 * wave(t, 0.42, 0.08);
            s.extra = tilt(0.028, 0.0);
        }
        Action::WindUp | Action::Strike => {
            // The dish goes up and spins round while the tank rumbles.
            let up = ready(t);
            let shake = up * wave(t, 0.08, 0.0);
            s.lean = vec3(-0.14 * up, 0.0, 0.02 * shake);
            s.stretch = 1.0 + 0.06 * up + 0.01 * shake;
            s.head = vec3(-0.10 * up, 0.0, 0.0);
            s.tool = (
                vec3(-0.46, 0.80 + 0.52 * up, 0.40 - 0.06 * up),
                vec3(-0.3 - 1.7 * up, 0.35 * up * wave(t, 0.5, 0.0), 0.0),
                true,
            );
            s.hands[0] = free(0, [0.55, 0.75 + 0.50 * up, 0.12], Vec3::Z);
            s.elbows[0] = vec3(1.0, -0.3, 0.0);
            s.mouth = vec3(1.0, 1.0, 1.0 + 0.2 * up);
            slosh = 0.08 * shake;
            s.extra = tilt(0.02 * up, 0.0);
        }
        Action::Point => {
            point(&mut s, rig, t);
            s.tool = (vec3(-0.50, 0.66, 0.34), vec3(-0.10, 0.12, 0.0), false);
            slosh = 0.09 * wave(t, 0.36, 0.08);
        }
        Action::Dazed => {
            reel(&mut s, rig, t);
            s.tool = (vec3(-0.50, 0.62, 0.34), vec3(-0.10, 0.12, 0.0), false);
            slosh = 0.10 * wave(t, 1.3, 0.2);
        }
    }
    blinks(&mut s, action, t + 0.3);
    s.sway = swing(vec3(0.4 * slosh, 0.0, slosh));
    solve(rig, &s)
}

fn tall(action: Action, t: f32) -> [Turn; MAX_JOINTS] {
    let rig = &TALL;
    let mut s = stand(rig);
    let sigh = wave(t, 3.8, 0.0);
    let bun;
    match action {
        Action::Idle => {
            // Half asleep: drifts off, chin drops, jerks awake.
            let p = phase(t, 5.6);
            let nod = key(
                p,
                &[
                    (0.0, 0.0),
                    (0.15, 0.0),
                    (0.62, 0.52),
                    (0.70, 0.56),
                    (0.735, -0.14),
                    (0.79, 0.05),
                    (0.86, 0.0),
                    (1.0, 0.0),
                ],
            );
            s.head = vec3(nod, 0.05 * sigh, 0.22 * nod);
            s.lean = vec3(0.06 + 0.20 * nod, 0.0, 0.03 * sigh);
            s.stretch = 1.0 + 0.008 * sigh - 0.05 * nod;
            s.lids = key(
                p,
                &[
                    (0.0, 0.25),
                    (0.15, 0.25),
                    (0.45, 0.9),
                    (0.70, 0.95),
                    (0.735, -0.45),
                    (0.86, -0.1),
                    (1.0, 0.25),
                ],
            );
            s.hands[0] = free(0, [0.27, 0.62, 0.10 + 0.12 * nod], Vec3::Z);
            s.hands[1] = free(1, [0.27, 0.62, 0.10 + 0.12 * nod], Vec3::Z);
            s.mouth = vec3(0.8, 1.0 + 1.1 * nod, 1.0);
            bun = 0.35
                * key(
                    (p - 0.03).rem_euclid(1.0),
                    &[
                        (0.0, 0.0),
                        (0.62, 0.3),
                        (0.70, 0.3),
                        (0.74, -1.0),
                        (0.79, 0.6),
                        (0.84, -0.3),
                        (0.90, 0.0),
                        (1.0, 0.0),
                    ],
                );
            s.extra = tilt(-0.012 * nod, 0.0);
        }
        Action::Walk => {
            let p = phase(t, 1.05);
            stroll(&mut s, p, 0.19, 0.08, 0.018, 0.10);
            s.lean.x = 0.12;
            let a = TAU * p;
            // Sleepwalker arms, drooping at the wrist.
            for i in 0..2 {
                let k = (2.0 * a - 1.0 - i as f32).sin();
                s.hands[i] = free(i, [0.17, 1.05 + 0.03 * k, 0.46], vec3(-1.0, 0.0, 0.0));
                s.elbows[i] = vec3(0.7, -1.0, 0.0);
            }
            s.lids = 0.30;
            bun = 0.16 * (2.0 * a - 1.4).sin();
        }
        Action::Alert | Action::WindUp | Action::Strike | Action::Point | Action::Dazed => {
            let look = listen(&mut s, t);
            for i in 0..2 {
                s.hands[i] = free(i, [0.07, 1.16, 0.27], vec3(-0.35, 1.0, 0.0));
                s.elbows[i] = vec3(1.0, -0.6, 0.0);
            }
            bun = -0.14 * look;
            s.extra = tilt(0.03, 0.10 * look);
        }
        Action::Work => {
            // Wringing hands, with two anxious bows.
            let p = phase(t, 3.0);
            let bow = key(
                p,
                &[
                    (0.0, 0.0),
                    (0.06, -0.08),
                    (0.20, 0.55),
                    (0.28, 0.50),
                    (0.36, 0.20),
                    (0.48, 0.60),
                    (0.56, 0.55),
                    (0.72, -0.05),
                    (0.80, 0.0),
                    (1.0, 0.0),
                ],
            );
            let rub = wave(t, 0.5, 0.0);
            s.lean = vec3(0.05 + bow, 0.04 * wave(t, 1.0, 0.0), 0.0);
            s.shift.z = -0.10 * bow;
            s.head = vec3(-0.45 * bow, 0.0, 0.10 * wave(t, 1.5, 0.0));
            for i in 0..2 {
                let k = side(i) * rub;
                s.hands[i] = free(
                    i,
                    [0.045 - 0.008 * k, 0.88 + 0.035 * k, 0.33 + 0.015 * k],
                    vec3(-0.5, 0.9, 0.35),
                );
                s.elbows[i] = vec3(1.0, -0.4, -0.2);
            }
            s.lids = -0.1 + 0.4 * bow.max(0.0);
            s.mouth = vec3(0.9 + 0.1 * rub, 1.0 + 0.4 * wave(t, 0.36, 0.0), 1.0);
            bun = 0.30
                * key(
                    (p - 0.05).rem_euclid(1.0),
                    &[
                        (0.0, 0.0),
                        (0.06, -0.3),
                        (0.20, 1.0),
                        (0.28, 0.4),
                        (0.36, 0.2),
                        (0.48, 1.0),
                        (0.56, 0.5),
                        (0.72, -0.5),
                        (0.80, 0.2),
                        (0.88, 0.0),
                        (1.0, 0.0),
                    ],
                );
            s.extra = tilt(0.012, 0.0);
        }
        Action::Panic => {
            flee(&mut s, rig, t, 0.44, 0.17);
            bun = 0.35 * wave(t, 0.44, 0.08);
            s.extra = tilt(0.035, 0.0);
        }
    }
    blinks(&mut s, action, t + 0.7);
    s.sway = swing(vec3(bun, 0.0, 0.6 * bun));
    solve(rig, &s)
}

fn small(action: Action, t: f32) -> [Turn; MAX_JOINTS] {
    let rig = &SMALL;
    let mut s = stand(rig);
    // The bear is hugged in the left arm unless something else is going on.
    s.tool = (vec3(0.055, 0.39, 0.215), vec3(0.0, 0.1, -0.12), true);
    s.hands[0] = Hand::Tool {
        at: vec3(0.0, -0.035, 0.062),
        grip: vec3(0.15, 1.0, 0.0),
    };
    s.elbows = [vec3(1.0, -0.4, -0.5); 2];
    let mut flop = [0.05 * wave(t, 2.4, 0.2), 0.10 * wave(t, 2.4, 0.45)];
    match action {
        Action::Idle => {
            let rock = wave(t, 2.4, 0.0);
            s.lean = vec3(0.0, 0.12 * rock, 0.05 * rock);
            s.shift.x = -0.012 * rock;
            let look = key(
                phase(t, 6.4),
                &[
                    (0.0, 0.0),
                    (0.2, 0.0),
                    (0.25, 0.4),
                    (0.45, 0.4),
                    (0.52, -0.35),
                    (0.75, -0.3),
                    (0.82, 0.0),
                    (1.0, 0.0),
                ],
            );
            s.head = vec3(-0.10, look, -0.06 * rock);
            s.stretch = 1.0 + 0.012 * wave(t, 1.9, 0.0);
            // Rubbing one eye with the free fist now and then.
            let rub = key(
                phase(t, 6.4),
                &[
                    (0.0, 0.0),
                    (0.78, 0.0),
                    (0.84, 1.0),
                    (0.95, 1.0),
                    (1.0, 0.0),
                ],
            );
            let w = wave(t, 0.3, 0.0) * rub;
            let (a, b) = (
                vec3(0.19, 0.27, 0.05),
                vec3(0.115 + 0.008 * w, 0.735, 0.245),
            );
            s.hands[1] = free(
                1,
                a.lerp(b, rub).to_array(),
                Vec3::Z.lerp(vec3(-0.3, 1.0, 0.0), rub),
            );
            s.elbows[1] = vec3(1.0, -0.6, 0.1);
            s.feet[1].pitch = 0.5
                * key(
                    phase(t, 4.8),
                    &[
                        (0.0, 0.0),
                        (0.4, 0.0),
                        (0.5, 1.0),
                        (0.8, 1.0),
                        (0.9, 0.0),
                        (1.0, 0.0),
                    ],
                );
        }
        Action::Walk => {
            let p = phase(t, 0.62);
            stroll(&mut s, p, 0.085, 0.06, 0.016, 0.18);
            let a = TAU * p;
            s.hands[1] = free(
                1,
                [0.22, 0.33 + 0.02 * a.sin(), 0.04 + 0.10 * a.cos()],
                Vec3::Z,
            );
            s.tool.1.z = -0.12 + 0.12 * (a - 0.6).sin();
            flop = [0.10 * (a - 0.8).sin(), 0.35 * (a - 1.6).sin()];
        }
        Action::Alert | Action::WindUp | Action::Strike | Action::Point | Action::Dazed => {
            let look = listen(&mut s, t);
            s.lean.x = -0.05;
            s.tool.0.y = 0.44;
            s.hands[1] = Hand::Tool {
                at: vec3(-0.02, 0.01, 0.062),
                grip: vec3(-0.2, 1.0, 0.0),
            };
            flop = [-0.08 * look, -0.25 * look + 0.03 * wave(t, 0.5, 0.0)];
        }
        Action::Work => {
            // Rocks the bear hard, then makes a wobbly bow.
            let p = phase(t, 2.6);
            let bow = key(
                p,
                &[
                    (0.0, 0.0),
                    (0.50, 0.0),
                    (0.56, -0.12),
                    (0.68, 0.62),
                    (0.78, 0.55),
                    (0.90, -0.06),
                    (0.95, 0.0),
                    (1.0, 0.0),
                ],
            );
            let rock = wave(t, 0.65, 0.0) * (1.0 - bow.abs().min(0.5) * 2.0);
            s.lean = vec3(bow, 0.30 * rock, 0.05 * rock);
            s.shift.z = -0.04 * bow;
            s.head = vec3(-0.35 * bow, -0.20 * rock, 0.12 * rock);
            s.hands[1] = Hand::Tool {
                at: vec3(-0.02, 0.02, 0.062),
                grip: vec3(-0.2, 1.0, 0.0),
            };
            s.tool.1.z = 0.15 * rock;
            s.lids = 0.3 * bow.max(0.0);
            flop = [
                0.12 * wave(t, 0.65, 0.1) * (1.0 - bow.abs().min(0.5) * 2.0),
                0.30 * wave(t, 0.65, 0.2) * (1.0 - bow.abs().min(0.5) * 2.0) + 0.35 * bow,
            ];
        }
        Action::Panic => {
            flee(&mut s, rig, t, 0.36, 0.10);
            // The bear is waved about by its middle.
            s.tool = (
                vec3(0.285 + 0.03 * wave(t, 0.36, 0.0), 0.86, 0.06),
                vec3(0.3, 0.0, 0.5 * wave(t, 0.36, 0.06)),
                true,
            );
            s.hands[0] = Hand::Tool {
                at: vec3(0.0, -0.05, -0.03),
                grip: vec3(-1.0, 0.0, 0.2),
            };
            s.elbows[0] = vec3(1.0, -0.2, 0.1);
            flop = [0.16 * wave(t, 0.36, 0.05), 0.55 * wave(t, 0.36, 0.10)];
        }
    }
    blinks(&mut s, action, t);
    s.sway = swing(vec3(0.4 * flop[0], 0.0, flop[0]));
    s.extra = swing(vec3(0.5 * flop[1], 0.0, flop[1]));
    solve(rig, &s)
}
