//! The player's own hands, seen in first person. The origin is the eye, which looks along -Z, so
//! the left hand is on -X.

mod skin;

use super::repair::PLANK;
use super::{cloth, v};
use crate::characters::shape::Sculpt;
use crate::mesh::{Material, Mesh, Surface};
use crate::palette;
use crate::shader::MAX_JOINTS;
use crate::things::ThingKind;
use glam::{EulerRot, Mat4, Quat, Vec3};
use skin::{ARM, FINGER, PALM, THUMB};
use std::f32::consts::TAU;

/// `-1` for the left hand, `+1` for the right.
const SIDE: [f32; 2] = [-1.0, 1.0];

fn mirrored(p: Vec3, i: usize) -> Vec3 {
    v(p.x * SIDE[i], p.y, p.z)
}

/// One hand with its sleeve, 0 for the left. The wrist is the origin, and the fingers run along -Z.
#[inline(never)]
pub fn build(side: usize) -> Mesh {
    let mut m = Mesh::new();
    skin::build(&mut m);
    sleeve(&mut m);
    if side == 0 {
        watch(&mut m);
        m.transform_from(0, glam::Affine3A::from_scale(v(-1.0, 1.0, 1.0)));
    }
    // Creases between the fingers.
    crate::ao::bake(&mut m, 0.006, 0.05, 0.50);
    even_out(&mut m);
    m
}

/// Spreads the shade of each corner over its neighbours. The bake counts in cells, which would show
/// as steps this close to the eye.
fn even_out(m: &mut Mesh) {
    for _ in 0..3 {
        let mut sums = vec![(0u32, 0u32); m.vertices.len()];
        for t in m.indices.chunks_exact(3) {
            let all: u32 = t
                .iter()
                .map(|&i| u32::from(m.vertices[i as usize].color[3]))
                .sum();
            for &i in t {
                sums[i as usize].0 += all;
                sums[i as usize].1 += 3;
            }
        }
        for (p, (sum, n)) in m.vertices.iter_mut().zip(sums) {
            p.color[3] = (sum / n.max(1)) as u8;
        }
    }
}

/// A rolled sleeve around the forearm, which runs along +Z.
#[inline(never)]
fn sleeve(m: &mut Mesh) {
    let s = cloth(palette::WALL_TEAL).joint(ARM as u8);
    let at = |z: f32| v(0.0, 0.0, z);
    // The cuff turns inwards, so nobody looks into the sleeve.
    m.limb(
        &[(at(0.42), 0.072), (at(0.20), 0.061), (at(0.125), 0.056)],
        12,
        s,
    );
    let ring: Vec<Vec3> = (0..12)
        .map(|q| {
            let (sin, cos) = (q as f32 * TAU / 12.0).sin_cos();
            v(
                cos * 0.0505,
                sin * 0.0505,
                0.112 + 0.003 * (q as f32 * 2.0).sin(),
            )
        })
        .collect();
    m.hoop(&ring, 0.014, 6, s.color(palette::WALL_TEAL.shade(1.12)));
}

/// A round watch on a leather strap.
fn watch(m: &mut Mesh) {
    let at = v(0.0, 0.0, 0.040);
    let leather = cloth(palette::WOOD_DARK).joint(ARM as u8);
    let strap: Vec<Vec3> = (0..14)
        .map(|q| {
            let (s, c) = (q as f32 * TAU / 14.0).sin_cos();
            // As flat as the wrist.
            at + v(c * 0.0365, s.abs().powf(0.7).copysign(s) * 0.0275, 0.0)
        })
        .collect();
    m.hoop(&strap, 0.0085, 4, leather);
    let top = at + Vec3::Y * 0.0325;
    let mut disc = |up: f32, r: f32, h: f32, s: Surface| {
        m.ball(
            top + Vec3::Y * up,
            v(r, h, r),
            Quat::IDENTITY,
            4,
            s.joint(ARM as u8),
        );
    };
    disc(
        0.002,
        0.0215,
        0.0085,
        Surface::new(palette::MONEY, Material::Shiny),
    );
    disc(0.0055, 0.0178, 0.0062, Surface::paint(palette::PAPER));
    let ink = Surface::paint(palette::INK).joint(ARM as u8);
    for (turn, long) in [(0.6f32, 0.0095), (-1.4, 0.013)] {
        let to = v(turn.sin(), 0.0, -turn.cos());
        let from = top + Vec3::Y * 0.0118;
        m.beam(from, from + to * long, (0.0026, 0.0015), 0.6, 0.0, ink);
    }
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
        ThingKind::FryingPan => {
            let handle = v(0.0, 0.044, 0.225);
            hand * Mat4::from_rotation_x(TAU * 0.25)
                * Mat4::from_scale(Vec3::splat(0.54))
                * Mat4::from_translation(-handle)
        }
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
    let turn = Quat::from_mat4(&eye) * Quat::from_rotation_x(-0.35);
    // Its lower edge lies on the palms.
    let up = turn * v(0.0, PLANK.y * 0.5 - 0.016, 0.014);
    Mat4::from_rotation_translation(turn, (left + right) * 0.5 + up)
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

/// How far the fingers are closed, in radians. All zero is a flat hand.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Grip {
    /// Knuckle and middle joint of each finger, from the pointer outwards. The last joint follows
    /// the middle one, as in a real hand.
    fingers: [[f32; 2]; 4],
    /// Turns the fingers apart, or together below zero.
    spread: f32,
    /// The thumb at its root: down from the palm, forward to the pointer, rolled below the hand, and
    /// twisted until its pad looks at the fingers. Then the bend of its middle and last joint.
    thumb: [f32; 6],
}

impl Grip {
    const fn new(fingers: [[f32; 2]; 4], spread: f32, thumb: [f32; 6]) -> Self {
        Self {
            fingers,
            spread,
            thumb,
        }
    }

    fn mix(&self, to: &Self, k: f32) -> Self {
        let mix = |a: f32, b: f32| a + (b - a) * k;
        Self {
            fingers: std::array::from_fn(|i| {
                std::array::from_fn(|j| mix(self.fingers[i][j], to.fingers[i][j]))
            }),
            spread: mix(self.spread, to.spread),
            thumb: std::array::from_fn(|i| mix(self.thumb[i], to.thumb[i])),
        }
    }
}

/// A hand that does nothing. Fingers curl more towards the little one.
const LOOSE: Grip = Grip::new(
    [[0.22, 0.38], [0.32, 0.48], [0.40, 0.56], [0.46, 0.60]],
    0.0,
    [0.05, 0.20, 0.10, 0.15, 0.20, 0.25],
);
/// Around a handle as thick as that of a hammer.
const FIST: Grip = Grip::new(
    [[1.10, 1.45], [1.20, 1.50], [1.25, 1.50], [1.30, 1.45]],
    -0.03,
    [0.32, 0.50, 0.22, 0.12, 0.65, 0.75],
);
/// Closed around nothing much, such as a thin lever.
const CLOSED: Grip = Grip::new(
    [[1.25, 1.65], [1.30, 1.70], [1.35, 1.70], [1.40, 1.65]],
    -0.03,
    [0.10, 0.15, 0.35, 0.85, 0.80, 0.70],
);
/// Below something round.
const CUP: Grip = Grip::new(
    [[0.45, 0.65], [0.40, 0.70], [0.45, 0.70], [0.55, 0.70]],
    0.06,
    [0.10, -0.15, 0.55, 0.0, 0.25, 0.35],
);
/// Below something flat, with a finger around its side.
const FLAT: Grip = Grip::new(
    [[0.12, 0.30], [0.10, 0.28], [0.30, 0.60], [0.50, 0.80]],
    0.02,
    [0.10, -0.10, 0.60, 0.0, 0.20, 0.30],
);
/// Below the edge of a board, with the fingers behind it and the thumb in front.
const EDGE: Grip = Grip::new(
    [[1.05, 0.35], [1.05, 0.40], [1.05, 0.40], [1.05, 0.45]],
    0.04,
    [0.70, -0.50, 0.30, 0.0, 0.10, 0.10],
);
/// Lets go of something, with all fingers stretched.
const OPEN: Grip = Grip::new(
    [[0.02, 0.10], [0.05, 0.12], [0.08, 0.15], [0.10, 0.20]],
    0.07,
    [-0.05, -0.10, 0.0, 0.0, 0.05, 0.05],
);
/// Shows or presses something with the pointer.
const POINT: Grip = Grip::new(
    [[0.10, 0.18], [1.00, 1.35], [1.15, 1.45], [1.20, 1.45]],
    0.0,
    [0.10, 0.20, 0.35, 0.80, 0.70, 0.60],
);

/// Place and shape of one hand, written for the right one.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hand {
    wrist: Vec3,
    turn: Quat,
    grip: Grip,
}

impl Hand {
    fn new(wrist: Vec3, turn: (f32, f32, f32), grip: Grip) -> Self {
        // Nose up, then the hand turns inwards, then the palm rolls inwards.
        let turn = Quat::from_euler(EulerRot::YXZ, turn.1, turn.0, turn.2);
        Self { wrist, turn, grip }
    }

    /// What a hand of `side` (0 is left) does. `t` is any clock in seconds. `stride` counts double
    /// steps, and `walk` tells how fast the player goes, 0 to 1.
    #[must_use]
    pub fn of(hold: Hold, side: usize, t: f32, stride: f32, walk: f32) -> Self {
        let right = side == 1;
        let mut hand = match hold {
            Hold::Thing {
                kind: ThingKind::FryingPan,
                pull,
            } if right => {
                let ready = Self::new(v(0.215, -0.235, -0.43), (0.15, 0.15, -1.35), FIST);
                let back = Self::new(v(0.33, 0.055, -0.25), (0.95, 0.10, -1.45), FIST);
                ready.mix(&back, pull)
            }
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
                    Self::new(v(0.200, -0.370, -0.410), (0.05, -0.28, -1.45), FIST)
                } else {
                    Self::new(v(-0.155, -0.410, -0.66), (0.30, 0.55, 2.90), CUP)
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
                        FIST,
                    )
                } else {
                    // This one carries from below.
                    Self::new(v(-0.065, -0.315, -0.53), (0.30, 0.55, 2.90), CUP)
                };
                hand.wrist += shake + Vec3::Z * 0.02 * on;
                hand
            }
            Hold::Rock { pull } if right => {
                let ready = Self::new(v(0.23, -0.235, -0.43), (0.35, 0.25, 2.65), CUP);
                let back = Self::new(v(0.33, 0.055, -0.25), (0.95, 0.10, 2.95), CUP);
                let mut hand = ready.mix(&back, pull);
                // The arm trembles when it cannot go farther.
                let tense = (pull - 0.85).max(0.0) * 6.0;
                hand.wrist += v((t * 47.0).sin(), (t * 39.0).cos(), 0.0) * (0.003 * tense);
                hand
            }
            Hold::Rock { pull } => {
                // The free hand points at the target.
                let low = Self::of(Hold::Empty, side, t, 0.0, 0.0);
                let out = Self::new(v(0.21, -0.17, -0.50), (0.18, 0.12, -0.35), POINT);
                low.mix(&out, pull)
            }
            Hold::Thrown { since } if right => {
                let top = Self::new(v(0.20, 0.03, -0.52), (0.35, 0.30, -0.25), OPEN);
                let end = Self::new(v(0.02, -0.24, -0.50), (-0.75, 0.55, -0.55), OPEN);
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
                    v(0.050, -0.216 - 0.008 * tap, -0.281 - 0.022 * tap),
                    (0.25, 0.62, -0.30),
                    POINT,
                )
            }
            Hold::Phone => Self::new(v(0.085, -0.270, -0.480), (1.02, 0.15, 2.95), FLAT),
            Hold::Plank => Self::new(v(0.26, -0.375, -0.47), (0.25, 0.20, 2.95), EDGE),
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
                let hit = Self::new(v(0.13, -0.16, -0.50), (-0.40, 0.25, -1.30), FIST);
                let high = Self::new(v(0.20, -0.07, -0.42), (0.70, 0.15, -1.40), FIST);
                hit.mix(&high, up)
            }
            Hold::Hammer { .. } => Self::new(v(0.10, -0.21, -0.55), (0.55, 0.45, -0.45), CUP),
            Hold::Machine => Self::new(v(0.25, -0.24, -0.47), (0.20, 0.10, -0.75), CLOSED),
            _ => Self::new(v(0.275, -0.325, -0.42), (0.12, 0.16, -0.80), LOOSE),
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
            grip: self.grip.mix(&to.grip, k),
        }
    }

    /// The hand in the picture, mirrored for the left.
    fn place(&self, i: usize) -> Mat4 {
        let turn = if i == 0 {
            flipped(self.turn)
        } else {
            self.turn
        };
        Mat4::from_rotation_translation(turn, mirrored(self.wrist, i))
    }
}

/// Matrices for the hand of `side`, 0 for the left. `eye` is the place of the camera.
pub fn pose(hands: &[Hand; 2], side: usize, eye: Mat4) -> [Mat4; MAX_JOINTS] {
    let hand = &hands[side];
    let palm = hand.place(side);
    let mut out = [eye; MAX_JOINTS];
    // The elbow stays near the body, below the picture. The arm rolls with the hand, as it does
    // from the elbow on, so the wrist only bends.
    let along = (hand.wrist - ELBOW).normalize_or(Vec3::NEG_Z);
    let along = mirrored(along, side);
    let ahead = palm.transform_vector3(Vec3::NEG_Z);
    let swing = Quat::from_rotation_arc(ahead, along);
    let wrist = palm.w_axis.truncate();
    let arm = Mat4::from_translation(wrist) * Mat4::from_quat(swing);
    out[ARM] = eye * arm * Mat4::from_translation(-wrist) * palm;
    let palm = eye * palm;
    out[PALM] = palm;

    // Turns are written for the right hand. The model of the left one is mirrored.
    let about = |at: Vec3, turn: Quat| {
        let turn = if side == 0 { flipped(turn) } else { turn };
        super::about(mirrored(at, side), turn)
    };
    let bones: [skin::Bones; 4] = std::array::from_fn(skin::finger);
    for (i, bone) in bones.iter().enumerate() {
        let [root, middle] = hand.grip.fingers[i];
        let aside = [1.5, 0.35, -0.7, -1.8][i] * hand.grip.spread;
        let bends = [root, middle, middle * 0.62];
        let mut m = palm * about(bone.at[0], Quat::from_rotation_y(aside));
        for (k, bend) in bends.into_iter().enumerate() {
            m *= about(
                bone.at[k],
                Quat::from_axis_angle(bone.axis, bend - bone.rest[k]),
            );
            out[FINGER[i] + k] = m;
        }
    }
    let bone = skin::thumb();
    let [down, forward, roll, twist, middle, last] = hand.grip.thumb;
    let root = Quat::from_rotation_z(roll)
        * Quat::from_rotation_y(-forward)
        * Quat::from_axis_angle(bone.axis, down)
        * Quat::from_axis_angle((bone.at[0] - bone.at[1]).normalize(), twist);
    let mut m = palm;
    for (k, turn) in [
        root,
        Quat::from_axis_angle(bone.axis, middle - bone.rest[1]),
        Quat::from_axis_angle(bone.axis, last - bone.rest[2]),
    ]
    .into_iter()
    .enumerate()
    {
        m *= about(bone.at[k], turn);
        out[THUMB + k] = m;
    }
    out
}

/// Where the arm of the right hand comes from.
const ELBOW: Vec3 = v(0.30, -0.62, 0.02);

/// The same turn in a mirror that stands across X.
fn flipped(turn: Quat) -> Quat {
    Quat::from_xyzw(turn.x, -turn.y, -turn.z, turn.w)
}

/// Where a thing sits that the hand of `side` holds: between the palm and the bent fingers. Its Y
/// axis is the way that a handle runs, with the thumb on top, and -Z is where stretched fingers
/// point.
pub fn held(hands: &[Hand; 2], side: usize, eye: Mat4) -> Mat4 {
    let grip = mirrored(GRIP, side);
    let turn = Quat::from_rotation_z(SIDE[side] * TAU * 0.25);
    eye * hands[side].place(side) * Mat4::from_translation(grip) * Mat4::from_quat(turn)
}
const GRIP: Vec3 = v(0.0, -0.040, -0.092);
