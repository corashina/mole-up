//! The player's own hands, seen in first person. The origin is the eye, which looks along -Z, so
//! the left hand is on -X.

use super::{cloth, v};
use crate::characters::shape::Sculpt;
use crate::mesh::{Material, Mesh, Surface};
use crate::palette;
use crate::shader::MAX_JOINTS;
use crate::things::ThingKind;
use glam::{EulerRot, Mat4, Quat, Vec3};
use std::f32::consts::{PI, TAU};

/// `-1` for the left hand, `+1` for the right.
const SIDE: [f32; 2] = [-1.0, 1.0];
/// Joints of one hand, after which those of the other follow.
const ARM: usize = 0;
const PALM: usize = 1;
const THUMB: usize = 2;
const THUMB_TIP: usize = 3;
const POINTER: usize = 4;
const POINTER_TIP: usize = 5;
const REST: usize = 6;
const REST_TIP: usize = 7;
const EACH: usize = 8;

/// From elbow to wrist.
const FOREARM: f32 = 0.34;
/// In hand space the wrist is the origin, fingers run along -Z and the back of the hand is +Y.
const KNUCKLE: f32 = -0.112;
const BONE: f32 = 0.054;
/// Across the hand, then thickness and length, from the pointer outwards.
const FINGERS: [(f32, f32, f32); 3] = [
    (-0.036, 0.0215, 1.0),
    (0.004, 0.0225, 1.08),
    (0.043, 0.0205, 0.92),
];
const THUMB_ROOT: Vec3 = v(-0.046, -0.012, -0.042);

fn mirrored(p: Vec3, i: usize) -> Vec3 {
    v(p.x * SIDE[i], p.y, p.z)
}

/// Direction of a stretched thumb of the right hand.
fn thumb() -> Vec3 {
    v(-0.62, -0.10, -0.78).normalize()
}

/// Both hands with checked sleeves. Each part is built around its own joint.
#[inline(never)]
pub fn build() -> Mesh {
    let mut m = Mesh::new();
    for i in 0..2 {
        let mut h = Mesh::new();
        one(&mut h);
        if i == 0 {
            watch(&mut h);
        } else {
            keepsakes(&mut h);
        }
        // Creases between the fingers.
        crate::ao::bake(&mut h, 0.010, 0.05, 0.32);
        if i == 0 {
            h.transform_from(0, glam::Affine3A::from_scale(v(-1.0, 1.0, 1.0)));
        } else {
            for p in &mut h.vertices {
                p.info[1] += EACH as u8;
            }
        }
        m.append(&h);
    }
    m
}

/// The right hand, with the joint numbers of the first one.
fn one(m: &mut Mesh) {
    let tone = palette::SKIN_PEACH;
    let skin = |j: usize| Surface::paint(tone).joint(j as u8);
    // Forearm with a rolled sleeve and freckles.
    let arm = v(0.0, 0.0, -FOREARM);
    m.limb(
        &[
            (arm * 0.35, 0.066),
            (arm * 0.62, 0.060),
            (arm * 0.85, 0.047),
            (arm * 1.0, 0.040),
            (arm * 1.1, 0.036),
        ],
        12,
        skin(ARM),
    );
    let sleeve = cloth(palette::WALL_TEAL).joint(ARM as u8);
    m.limb(
        &[(arm * -0.5, 0.115), (arm * 0.1, 0.100), (arm * 0.60, 0.078)],
        12,
        sleeve,
    );
    for (z, r) in [(0.58, 0.083), (0.645, 0.080)] {
        // Two soft folds of the rolled cuff.
        let ring: Vec<Vec3> = (0..14)
            .map(|q| {
                let (s, c) = (q as f32 * TAU / 14.0).sin_cos();
                arm * z + v(c * r * 0.90, s * r * 0.90, 0.004 * (q as f32 * 2.0).sin())
            })
            .collect();
        m.hoop(
            &ring,
            0.017,
            6,
            sleeve.color(palette::WALL_TEAL.shade(1.12)),
        );
    }
    for (turn, z) in [
        (-1.9, 0.74),
        (-1.3, 0.79),
        (-1.7, 0.83),
        (-0.9, 0.73),
        (1.5, 0.80),
    ] {
        let (s, c) = f32::sin_cos(turn);
        let r = 0.0545 - 0.085 * (z - 0.73);
        m.ball(
            arm * z + v(c * r, s * r, 0.0),
            Vec3::splat(0.0035),
            Quat::IDENTITY,
            3,
            skin(ARM).color(tone.mix(palette::HAIR_GINGER, 0.45)),
        );
    }
    // Palm: broad, with a heel and pads below.
    m.ball(
        v(0.002, 0.0, -0.066),
        v(0.060, 0.030, 0.066),
        Quat::IDENTITY,
        10,
        skin(PALM),
    );
    m.ball(
        v(-0.030, -0.014, -0.045),
        v(0.030, 0.026, 0.044),
        Quat::from_rotation_y(0.3),
        6,
        skin(PALM),
    );
    m.ball(
        v(0.030, -0.014, -0.050),
        v(0.026, 0.023, 0.046),
        Quat::IDENTITY,
        6,
        skin(PALM),
    );
    m.ball(
        v(0.0, 0.0, -0.008),
        v(0.042, 0.034, 0.030),
        Quat::IDENTITY,
        7,
        skin(PALM),
    );
    // Two lines across the palm.
    for (z, bow, ends) in [
        (-0.092, 0.012, (-0.030, 0.044)),
        (-0.070, -0.014, (-0.040, 0.030)),
    ] {
        let line: Vec<(Vec3, f32)> = (0..=6)
            .map(|q| {
                let t = q as f32 / 6.0;
                let x = ends.0 + (ends.1 - ends.0) * t;
                let z = z + bow * (2.0 * t - 1.0);
                (v(x, palm_y(x, z), z), 0.0022 * (0.4 + (t * PI).sin()))
            })
            .collect();
        m.tube(
            &line,
            4,
            skin(PALM).color(tone.mix(palette::HAIR_GINGER, 0.42)),
        );
    }
    let rosy = tone.mix(palette::BLUSH, 0.30);
    for (n, (x, r, long)) in FINGERS.into_iter().enumerate() {
        let (low, high) = if n == 0 {
            (POINTER, POINTER_TIP)
        } else {
            (REST, REST_TIP)
        };
        let out = Quat::from_rotation_y(-x * 2.4);
        let root = v(x, 0.004, KNUCKLE);
        let at = |t: f32| root + out * v(0.0, 0.0, -BONE * long * t);
        m.ball(
            root + v(0.0, 0.003, 0.008),
            v(r * 1.04, r * 0.92, r * 1.15),
            out,
            6,
            skin(PALM).color(tone.mix(palette::BLUSH, 0.16)),
        );
        m.limb(
            &[(at(-0.12), r), (at(0.5), r * 0.95), (at(1.0), r * 0.98)],
            9,
            skin(low),
        );
        m.limb(
            &[
                (at(1.0), r * 0.98),
                (at(1.45), r * 0.93),
                (at(1.82), r * 0.86),
            ],
            9,
            skin(high),
        );
        nail(
            m,
            at(1.80) + v(0.0, r * 0.62, 0.0),
            out,
            r,
            skin(high).color(rosy),
        );
    }
    let to = thumb();
    let turn = Quat::from_rotation_arc(Vec3::NEG_Z, to);
    let at = |t: f32| THUMB_ROOT + to * (t * 0.050);
    m.limb(
        &[(at(-0.3), 0.028), (at(0.4), 0.0265), (at(1.0), 0.0245)],
        9,
        skin(THUMB),
    );
    m.limb(
        &[(at(1.0), 0.0245), (at(1.5), 0.0245), (at(1.85), 0.021)],
        9,
        skin(THUMB_TIP),
    );
    nail(
        m,
        at(1.80) + turn * v(-0.004, 0.0195, 0.0),
        turn,
        0.0245,
        skin(THUMB_TIP).color(rosy),
    );
}

/// How low the palm of [`one`] is, seen from below.
fn palm_y(x: f32, z: f32) -> f32 {
    let pads = [
        (v(0.002, 0.0, -0.066), v(0.060, 0.030, 0.066)),
        (v(-0.030, -0.014, -0.045), v(0.029, 0.026, 0.040)),
        (v(0.030, -0.014, -0.050), v(0.026, 0.023, 0.046)),
    ];
    let low = pads.map(|(c, r)| {
        let (a, b) = ((x - c.x) / r.x, (z - c.z) / r.z);
        c.y - r.y * (1.0 - a * a - b * b).max(0.0).sqrt()
    });
    low.into_iter().fold(0.0, f32::min)
}

/// A round watch on a leather strap.
fn watch(m: &mut Mesh) {
    let at = v(0.0, 0.0, -FOREARM * 0.90);
    let leather = cloth(palette::WOOD_DARK).joint(ARM as u8);
    m.limb(
        &[
            (at + Vec3::Z * 0.016, 0.0470),
            (at - Vec3::Z * 0.016, 0.0435),
        ],
        14,
        leather,
    );
    let flat = Quat::from_rotation_x(-0.1);
    let top = at + Vec3::Y * 0.044;
    let mut disc = |up: f32, r: f32, h: f32, s: Surface| {
        m.ball(top + Vec3::Y * up, v(r, h, r), flat, 5, s.joint(ARM as u8));
    };
    disc(
        0.002,
        0.029,
        0.011,
        Surface::new(palette::MONEY, Material::Shiny),
    );
    disc(0.007, 0.024, 0.008, Surface::paint(palette::PAPER));
    let ink = Surface::paint(palette::INK).joint(ARM as u8);
    for (turn, long) in [(0.6f32, 0.013), (-1.4, 0.018)] {
        let to = flat * v(turn.sin(), 0.0, -turn.cos());
        let from = top + Vec3::Y * 0.0155;
        m.beam(from, from + to * long, (0.0035, 0.002), 0.6, 0.0, ink);
    }
}

/// A plaster on the pointer and a string of beads around the wrist.
fn keepsakes(m: &mut Mesh) {
    let (x, r, _) = FINGERS[0];
    let out = Quat::from_rotation_y(-x * 2.4);
    let at = |t: f32| v(x, 0.004, KNUCKLE) + out * v(0.0, 0.0, -BONE * t);
    let plaster = Surface::paint(palette::WALL_BUTTER).joint(POINTER as u8);
    m.limb(&[(at(0.30), r * 1.05), (at(0.66), r * 1.05)], 9, plaster);
    let beads = [
        palette::WALL_BUTTER,
        palette::DOOR_RED,
        palette::WALL_SKY,
        palette::PAPER,
    ];
    let n = 13;
    for q in 0..n {
        let (s, c) = (q as f32 * TAU / n as f32).sin_cos();
        m.ball(
            v(c * 0.0445, s * 0.0445, -FOREARM * 0.88 + 0.004 * c),
            Vec3::splat(0.0118),
            Quat::IDENTITY,
            3,
            Surface::new(beads[q % beads.len()], Material::Shiny).joint(ARM as u8),
        );
    }
}

fn nail(m: &mut Mesh, at: Vec3, turn: Quat, r: f32, s: Surface) {
    m.ball(
        at,
        v(r * 0.62, r * 0.20, r * 0.72),
        turn * Quat::from_rotation_x(-0.22),
        5,
        s,
    );
}

/// A rock is this much smaller in the hand than in flight, or it would hide the target.
const IN_HAND: f32 = 0.68;

/// The matrix for something in the right hand that will be thrown.
pub fn held_thing(kind: ThingKind, hands: &[Hand; 2], eye: Mat4) -> Mat4 {
    let hand = held(hands, 1, eye);
    // The palm looks up, and what has a head keeps it up.
    let upright = |at: Vec3, turn: Quat, size: f32| {
        let palm = hand.w_axis.truncate();
        let (_, eye, _) = eye.to_scale_rotation_translation();
        Mat4::from_scale_rotation_translation(Vec3::splat(size), eye * turn, palm + eye * at)
    };
    match kind {
        ThingKind::Gnome => upright(v(0.0, 0.085, -0.02), Quat::from_rotation_y(2.6), 0.62),
        ThingKind::BowlingBall => upright(v(0.0, 0.055, -0.02), Quat::from_rotation_y(2.4), 0.85),
        // The knot shows above the fingers.
        ThingKind::Balloon => upright(v(0.0, 0.055, -0.02), Quat::from_rotation_y(0.5), 0.70),
        // By its handle, with the egg towards you.
        ThingKind::FryingPan => upright(v(-0.02, 0.165, -0.10), Quat::from_rotation_x(1.05), 0.62),
        _ => hand * Mat4::from_scale(Vec3::splat(IN_HAND)),
    }
}

/// Where the grip of [`super::house::vacuum`] is, seen from the eye. Its foot ends 1.3 m ahead and
/// 0.45 m to the right, where the rules hold what it sucks in.
pub(super) fn vacuum_rest() -> Mat4 {
    let turn = Quat::from_rotation_y(-0.32) * Quat::from_rotation_x(-0.04);
    Mat4::from_rotation_translation(turn, VACUUM)
}
const VACUUM: Vec3 = v(0.180, -0.365, -0.500);

/// A trampoline is this much smaller in the hands, or it would hide the garden. It leans towards the
/// eye, so that one sees the mat.
const FLAT: f32 = 0.60;
const LEANS: f32 = 0.20;

/// The matrix for a tool in both hands. Its grip is in the right one and it looks ahead.
pub fn held_tool(kind: ThingKind, hands: &[Hand; 2], eye: Mat4) -> Mat4 {
    if kind == ThingKind::Trampoline {
        // By its rim, on the left and on the right.
        let [left, right] = [0, 1].map(|side| held(hands, side, eye).w_axis.truncate());
        let (_, eye, _) = eye.to_scale_rotation_translation();
        let turn = eye * Quat::from_rotation_x(LEANS);
        let middle = (left + right) * 0.5 + eye * v(0.0, 0.0, -0.05);
        return Mat4::from_scale_rotation_translation(Vec3::splat(FLAT), turn, middle);
    }
    if kind == ThingKind::Vacuum {
        // The model starts at the eye, and only follows how the hand moves.
        let hand = Hand::of(Hold::Tool { kind, on: 0.0 }, 1, 0.0, 0.0, 0.0);
        return eye * Mat4::from_translation(hands[1].wrist - hand.wrist);
    }
    let grip = held(hands, 1, eye).w_axis.truncate();
    let (_, eye, _) = eye.to_scale_rotation_translation();
    let turn = eye * Quat::from_rotation_y(0.10) * Quat::from_rotation_x(0.06);
    Mat4::from_rotation_translation(turn, grip)
}

/// The matrix for [`super::repair::plank`] in both hands.
pub fn held_plank(hands: &[Hand; 2], eye: Mat4) -> Mat4 {
    let [left, right] = [0, 1].map(|side| held(hands, side, eye).w_axis.truncate());
    let turn = Quat::from_mat4(&eye) * Quat::from_rotation_x(-0.5);
    Mat4::from_rotation_translation(turn, (left + right) * 0.5)
}

/// What a hand does.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Hold {
    /// Relaxed, low in the picture.
    #[default]
    Empty,
    /// A rock on the palm. `pull` goes from 0 to 1 while the player gets ready to throw.
    Rock { pull: f32 },
    /// Just after a throw, `since` seconds ago. It takes about 0.4 s.
    Thrown { since: f32 },
    /// The left hand shows the phone, and the right one types.
    Phone,
    /// Carries a plank with both hands.
    Plank,
    /// Swings a hammer once for each unit of `beat`.
    Hammer { beat: f32 },
    /// Holds a machine that the player aims.
    Machine,
    /// Something else on the palm, to be thrown like a rock.
    Thing { kind: ThingKind, pull: f32 },
    /// A tool for both hands, such as [`ThingKind::LeafBlower`]. It shakes while it works, with
    /// `on` from 0 to 1. A [`ThingKind::Trampoline`] has left the hands as soon as `on` is above 0,
    /// and they go up behind it.
    Tool { kind: ThingKind, on: f32 },
}

impl Hold {
    /// What lies on the palm, ready to be thrown.
    pub fn throws(self) -> Option<ThingKind> {
        match self {
            Self::Rock { .. } => Some(ThingKind::Rock),
            Self::Thing { kind, .. } => Some(kind),
            _ => None,
        }
    }
}

/// Place and shape of one hand, written for the right one.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hand {
    wrist: Vec3,
    turn: Quat,
    /// Bend at the roots of pointer, other fingers and thumb, then at their tips.
    bend: [f32; 6],
}

impl Hand {
    fn new(wrist: Vec3, turn: (f32, f32, f32), bend: [f32; 6]) -> Self {
        // Nose up, then the hand turns inwards, then the palm rolls inwards.
        let turn = Quat::from_euler(EulerRot::YXZ, turn.1, turn.0, turn.2);
        Self { wrist, turn, bend }
    }

    /// What a hand of `side` (0 is left) does. `t` is any clock in seconds. `stride` counts double
    /// steps, and `walk` tells how fast the player goes, 0 to 1.
    #[must_use]
    pub fn of(hold: Hold, side: usize, t: f32, stride: f32, walk: f32) -> Self {
        let right = side == 1;
        let mut hand = match hold {
            Hold::Thing { pull, .. } => Self::of(Hold::Rock { pull }, side, t, 0.0, 0.0),
            // One hand is enough for a hose.
            Hold::Tool {
                kind: ThingKind::Nozzle,
                ..
            } if !right => Self::of(Hold::Empty, side, t, 0.0, 0.0),
            Hold::Tool {
                kind: ThingKind::Vacuum,
                on,
            } => {
                let shake = v((t * 71.0).sin(), (t * 83.0).cos(), 0.0) * (0.004 * on);
                let mut hand = if right {
                    Self::new(
                        v(0.200, -0.370, -0.410),
                        (0.05, -0.28, -1.45),
                        [1.05, 1.3, 0.45, 1.2, 1.4, 0.8],
                    )
                } else {
                    Self::new(
                        v(-0.155, -0.410, -0.66),
                        (0.30, 0.55, 2.90),
                        [0.75, 0.75, 0.30, 0.9, 0.9, 0.5],
                    )
                };
                hand.wrist += shake + Vec3::Z * 0.03 * on;
                hand
            }
            Hold::Tool {
                kind: ThingKind::Trampoline,
                on,
            } => {
                let holds = Self::new(
                    v(0.330, -0.395, -0.500),
                    (0.15, 0.30, 2.75),
                    [0.85, 0.85, 0.35, 1.05, 1.05, 0.6],
                );
                let lets_go = Self::new(
                    v(0.340, -0.270, -0.480),
                    (0.95, 0.10, 2.95),
                    [0.12, 0.18, 0.0, 0.20, 0.25, 0.1],
                );
                holds.mix(&lets_go, on)
            }
            Hold::Tool { kind, on } => {
                let shake = v((t * 71.0).sin(), (t * 83.0).cos(), 0.0) * (0.0025 * on);
                let mut hand = if right {
                    // A fist around an upright grip.
                    let heavy = if kind == ThingKind::Nozzle {
                        0.0
                    } else {
                        0.055
                    };
                    Self::new(
                        v(0.19, -0.20 - heavy, -0.36 - 0.5 * heavy),
                        (0.10, 0.10, -1.45),
                        [1.05, 1.3, 0.45, 1.2, 1.4, 0.8],
                    )
                } else {
                    // This one carries from below.
                    Self::new(
                        v(-0.065, -0.315, -0.53),
                        (0.30, 0.55, 2.90),
                        [0.75, 0.75, 0.30, 0.9, 0.9, 0.5],
                    )
                };
                hand.wrist += shake + Vec3::Z * 0.02 * on;
                hand
            }
            Hold::Rock { pull } if right => {
                let ready = Self::new(
                    v(0.23, -0.235, -0.43),
                    (0.35, 0.25, 2.65),
                    [0.62, 0.62, 0.35, 0.72, 0.72, 0.45],
                );
                let back = Self::new(
                    v(0.33, 0.055, -0.25),
                    (0.95, 0.10, 2.95),
                    [0.66, 0.66, 0.40, 0.80, 0.80, 0.50],
                );
                let mut hand = ready.mix(&back, pull);
                // The arm trembles when it cannot go farther.
                let tense = (pull - 0.85).max(0.0) * 6.0;
                hand.wrist += v((t * 47.0).sin(), (t * 39.0).cos(), 0.0) * (0.003 * tense);
                hand
            }
            Hold::Rock { pull } => {
                // The free hand points at the target.
                let low = Self::of(Hold::Empty, side, t, 0.0, 0.0);
                let out = Self::new(
                    v(0.21, -0.17, -0.50),
                    (0.18, 0.12, -0.35),
                    [0.02, 0.34, 0.15, 0.05, 0.55, 0.2],
                );
                low.mix(&out, pull)
            }
            Hold::Thrown { since } if right => {
                let open = [0.05, 0.10, -0.05, 0.10, 0.15, 0.0];
                let top = Self::new(v(0.20, 0.03, -0.52), (0.35, 0.30, -0.25), open);
                let end = Self::new(v(0.02, -0.24, -0.50), (-0.75, 0.55, -0.55), open);
                let low = Self::of(Hold::Empty, side, t, 0.0, 0.0);
                if since < 0.07 {
                    let from = Self::of(Hold::Rock { pull: 1.0 }, side, t, 0.0, 0.0);
                    from.mix(&top, since / 0.07)
                } else if since < 0.17 {
                    top.mix(&end, (since - 0.07) / 0.10)
                } else {
                    end.mix(&low, (since - 0.17) / 0.25)
                }
            }
            Hold::Phone if right => {
                let tap = (t * 5.5).sin().max(0.0);
                Self::new(
                    v(0.125, -0.175 - 0.008 * tap, -0.36 - 0.022 * tap),
                    (0.25, 0.62, -0.30),
                    [0.10, 1.15, 0.35, 0.18, 1.35, 0.5],
                )
            }
            Hold::Phone => Self::new(
                v(0.085, -0.255, -0.42),
                (1.02, 0.15, 2.95),
                [0.22, 0.22, 0.25, 0.30, 0.30, 0.35],
            ),
            Hold::Plank => Self::new(
                v(0.27, -0.315, -0.49),
                (0.15, 0.35, 2.75),
                [0.85, 0.85, 0.35, 1.05, 1.05, 0.6],
            ),
            Hold::Hammer { beat } if right => {
                let p = beat.rem_euclid(1.0);
                // Slowly up, fast down, and a small bounce.
                let up = if p < 0.6 {
                    let k = p / 0.6;
                    k * k * (3.0 - 2.0 * k)
                } else {
                    let k = ((p - 0.6) / 0.13).min(1.0);
                    (1.0 - k * k) + 0.10 * ((p - 0.73).max(0.0) * 23.0).sin().max(0.0)
                };
                let grip = [1.25, 1.25, 0.55, 1.35, 1.35, 0.75];
                let hit = Self::new(v(0.13, -0.16, -0.50), (-0.40, 0.25, -1.30), grip);
                let high = Self::new(v(0.20, -0.07, -0.42), (0.70, 0.15, -1.40), grip);
                hit.mix(&high, up)
            }
            Hold::Hammer { .. } => Self::new(
                v(0.10, -0.21, -0.55),
                (0.55, 0.45, -0.45),
                [0.55, 0.60, 0.25, 0.75, 0.8, 0.55],
            ),
            Hold::Machine => Self::new(
                v(0.25, -0.24, -0.47),
                (0.20, 0.10, -0.75),
                [1.15, 1.2, 0.5, 1.3, 1.3, 0.7],
            ),
            _ => Self::new(
                v(0.285, -0.300, -0.40),
                (0.30, 0.30, -0.42),
                [0.28, 0.34, 0.12, 0.40, 0.46, 0.25],
            ),
        };
        let other = side as f32 * 0.5;
        let breath = (TAU * (t / 3.4 + 0.12 * other)).sin();
        let step = TAU * (stride + other);
        hand.wrist += v(0.0, 0.004 * breath, 0.0)
            + v(
                0.010 * step.cos(),
                0.012 * (2.0 * step).sin(),
                -0.030 * step.cos(),
            ) * walk;
        hand
    }

    /// Between two hands; `k` runs from 0 to 1.
    #[must_use]
    pub fn mix(&self, to: &Self, k: f32) -> Self {
        let k = k.clamp(0.0, 1.0);
        let k = k * k * (3.0 - 2.0 * k);
        Self {
            wrist: self.wrist.lerp(to.wrist, k),
            turn: self.turn.slerp(to.turn, k),
            bend: std::array::from_fn(|i| self.bend[i] + (to.bend[i] - self.bend[i]) * k),
        }
    }

    /// The hand in the picture, mirrored for the left.
    fn place(&self, i: usize) -> Mat4 {
        let (axis, angle) = self.turn.to_axis_angle();
        let turn = if i == 0 {
            // A mirrored turn goes the other way round, about the mirrored axis.
            Quat::from_axis_angle(v(-axis.x, axis.y, axis.z), -angle)
        } else {
            self.turn
        };
        Mat4::from_rotation_translation(turn, mirrored(self.wrist, i))
    }
}

/// Matrices for both hands, left first. `eye` is the place of the camera.
pub fn pose(hands: &[Hand; 2], eye: Mat4) -> [Mat4; MAX_JOINTS] {
    let mut out = [eye; MAX_JOINTS];
    for (i, hand) in hands.iter().enumerate() {
        let set = &mut out[i * EACH..(i + 1) * EACH];
        let palm = eye * hand.place(i);
        set[PALM] = palm;
        // The elbow stays near the body, below the picture.
        let shoulder = mirrored(v(0.30, -0.62, 0.02), i);
        let wrist = mirrored(hand.wrist, i);
        let along = (wrist - shoulder).normalize_or(Vec3::NEG_Z);
        set[ARM] = eye
            * Mat4::from_translation(wrist - along * FOREARM)
            * Mat4::from_quat(Quat::from_rotation_arc(Vec3::NEG_Z, along));
        // The model has its joints where the bones are, so each bend turns about them.
        let curl = |at: Vec3, axis: Vec3, a: f32| {
            let axis = v(axis.x, axis.y * SIDE[i], axis.z * SIDE[i]);
            super::about(mirrored(at, i), Quat::from_axis_angle(axis.normalize(), -a))
        };
        let knuckle = v(0.0, 0.0, KNUCKLE);
        let mid = knuckle - Vec3::Z * BONE;
        for (low, high, k) in [(POINTER, POINTER_TIP, 0), (REST, REST_TIP, 1)] {
            set[low] = palm * curl(knuckle, Vec3::X, hand.bend[k]);
            set[high] = set[low] * curl(mid, Vec3::X, hand.bend[k + 3]);
        }
        // The thumb closes across the palm.
        let across = v(0.55, 0.75, -0.35);
        set[THUMB] = palm * curl(THUMB_ROOT, across, hand.bend[2]);
        set[THUMB_TIP] = set[THUMB] * curl(THUMB_ROOT + thumb() * 0.05, across, hand.bend[5]);
    }
    out
}

/// Where a thing sits that the hand of `side` holds: between the palm and the bent fingers. Its Y
/// axis is the way that a handle runs, with the thumb on top, and -Z is where stretched fingers
/// point.
pub fn held(hands: &[Hand; 2], side: usize, eye: Mat4) -> Mat4 {
    let grip = mirrored(v(0.0, -0.042, -0.098), side);
    let turn = Quat::from_rotation_z(SIDE[side] * TAU * 0.25);
    eye * hands[side].place(side) * Mat4::from_translation(grip) * Mat4::from_quat(turn)
}
