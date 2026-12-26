//! How a neighbour fights. These moves work for everybody on two legs, because all places come from
//! the measurements of the [`Rig`].

use super::motion::{free, key, keys, phase, ready, stand, stroll, wave};
use super::rig::{Hand, Rig, Stance, euler};
use super::{Action, Carried, Turn};
use crate::tools::guard::{FOLDED, HANDLE, ROLL};
use crate::tools::support::{GRILL_GRIP, REMOTE_GRIP, SPEAKER};
use glam::{Vec3, vec3};
use std::f32::consts::PI;

/// Seconds that [`Action::Fall`] takes, from the hit until they stand again.
pub const FALL_SECONDS: f32 = 3.0;
/// The rock leaves the hand this long after [`Action::Throw`] began, in seconds.
pub const RELEASE_SECONDS: f32 = 0.07;
/// Seconds between two beats of [`Action::Dance`]. That is 100 beats a minute.
pub const BEAT_SECONDS: f32 = 0.6;
/// Seconds from the start of a phone call until the phone is at the ear.
const DIAL: f32 = 0.9;

/// Puts the right hand and what it holds at a place in body space. `grip` points from the little
/// finger to the pointer, in the space of the thing.
pub fn carry(s: &mut Stance, at: Vec3, turn: Vec3, grip: Vec3) {
    s.tool = (at, turn, true);
    s.hands[1] = Hand::Tool {
        at: Vec3::ZERO,
        grip,
    };
}

/// A stance for one of the moves of a fight, and how the whole body turns about the feet.
/// `None` for every other action.
pub fn stance(rig: &Rig, action: Action, t: f32) -> Option<(Stance, Turn)> {
    let mut s = stand(rig);
    let mut root = Turn::default();
    let (x, y, l) = (rig.shoulder.x, rig.shoulder.y, rig.arm.0 + rig.arm.1);
    // Places are measured from the shoulders. The ones on the head take this off again.
    let z = rig.shoulder.z;
    let ahead = |k: f32| (k * l).max(rig.belly);
    match action {
        Action::Run => run(&mut s, rig, t),
        Action::Aim => {
            let up = ready(t);
            let tense = (t * 0.6).clamp(0.0, 1.0);
            let shake = tense * wave(t, 0.09, 0.0);
            let rest = vec3(-x - 0.05, y - 0.55 * l, 0.45 * l);
            let back = behind(rig);
            // Wide around the shoulder, or the elbow turns over.
            let round = vec3(-0.45 * l, 0.0, 0.0) * (4.0 * up * (1.0 - up)).max(0.0);
            carry(
                &mut s,
                rest.lerp(back, up) + vec3(0.004, 0.006, 0.0) * shake + round,
                vec3(-0.5 * up, 0.0, 0.0),
                Vec3::Y,
            );
            s.elbows[1] = vec3(1.0, 0.1, -0.5);
            // The free arm points at the target.
            s.hands[0] = free(0, [0.7 * x, y + 0.10 * l * up, 0.95 * l], Vec3::Y);
            s.elbows[0] = vec3(1.0, -0.6, 0.0);
            s.lean = vec3(-0.16 * up, -0.55 * up, 0.0);
            s.head = vec3(0.10 * up, 0.50 * up, 0.0);
            s.stretch = 1.0 + 0.04 * up;
            s.feet[0].at.z = 0.17 * up.max(0.0);
            s.feet[1].at.z = -0.12 * up.max(0.0);
            s.lids = 0.12 + 0.10 * tense;
        }
        Action::Throw => throw(&mut s, rig, t.max(0.0)),
        Action::Phone => phone(&mut s, rig, t.max(0.0)),
        Action::Repair => {
            let p = phase(t, 0.62);
            // Slowly up and fast down.
            let up = key(
                p,
                &[
                    (0.0, 0.0),
                    (0.12, 0.05),
                    (0.62, 1.0),
                    (0.8, 0.0),
                    (1.0, 0.0),
                ],
            );
            let hit = vec3(-(0.75 * x).max(0.95 * rig.clear), y + 0.05 * l, ahead(0.85));
            let back = vec3(-(1.05 * x).max(rig.clear), y + 0.55 * l, 0.12 * l);
            carry(
                &mut s,
                hit.lerp(back, up),
                vec3(-0.25 + 1.05 * up, PI, 0.0),
                Vec3::Y,
            );
            s.elbows[1] = vec3(1.0, -0.4, -0.3);
            s.hands[0] = free(0, [0.55 * x, y - 0.12 * l, ahead(0.90)], Vec3::Y);
            s.elbows[0] = vec3(1.0, -0.5, 0.0);
            s.lean = vec3(0.14 - 0.12 * up, 0.12 - 0.22 * up, 0.0);
            s.stretch = 0.99 + 0.03 * up;
            s.head = vec3(0.02 + 0.10 * up, -0.05, 0.10);
            s.lids = 0.45 * (1.0 - up) * f32::from(u8::from(p > 0.7));
            s.feet[0].at.z = 0.10;
            s.feet[1].at.z = -0.06;
        }
        Action::Operate => {
            // Cranks and peers over the machine.
            let (a, b) = (wave(t, 1.2, 0.0), wave(t, 1.2, 0.3));
            let round = vec3(0.0, 0.16 * l * a, 0.16 * l * b);
            carry(
                &mut s,
                vec3(-0.55 * x, y - 0.45 * l, ahead(0.80)) + round,
                Vec3::ZERO,
                Vec3::X,
            );
            s.hands[0] = free(0, [0.55 * x, y - 0.25 * l, ahead(0.85)], Vec3::NEG_X);
            s.elbows = [vec3(1.0, -0.3, -0.4); 2];
            s.lean = vec3(0.26 + 0.05 * b, 0.05 * a, 0.0);
            s.head = vec3(-0.30, 0.18 * wave(t, 3.7, 0.0), 0.06 * a);
            s.shift.y = -0.02 + 0.015 * a;
            s.lids = 0.15;
            s.feet[0].at.z = 0.12;
            s.feet[1].at.z = -0.10;
        }
        Action::Hide => {
            let down = ready(t * 2.0);
            let shake = 0.006 * wave(t, 0.11, 0.0);
            s.shift = vec3(shake, -0.42 * rig.hip.y * down, 0.0);
            s.stretch = 1.0 - 0.13 * down;
            s.lean = vec3(0.42 * down, 0.0, 0.0);
            s.head = vec3(0.12 * down, 0.35 * wave(t, 2.9, 0.0), 0.0);
            let top = rig.crown - Vec3::Z * z;
            let at = |side: f32| vec3(side * top.x, top.y, top.z);
            carry(&mut s, at(-1.0), Vec3::ZERO, vec3(-1.0, 0.0, 0.3));
            s.hands[0] = free(0, at(1.0).to_array(), vec3(1.0, 0.0, 0.3));
            s.elbows = [vec3(1.0, 0.0, 0.2); 2];
            s.lids = 0.75
                - 0.9
                    * key(
                        phase(t, 2.9),
                        &[(0.0, 0.0), (0.2, 1.0), (0.4, 0.0), (1.0, 0.0)],
                    );
            s.mouth = vec3(1.1, 0.6 + 0.3 * wave(t, 0.13, 0.0), 1.0);
            s.feet[0].at.x = 0.05;
            s.feet[1].at.x = -0.05;
        }
        Action::Gloat => {
            // Shakes their hips, and pumps one fist after the other.
            let (a, b) = (wave(t, 0.9, 0.0), wave(t, 0.45, 0.1));
            s.shift = vec3(0.07 * a, 0.03 * b.max(0.0), 0.0);
            s.lean = vec3(-0.08, 0.10 * a, -0.14 * a);
            s.stretch = 1.02 + 0.04 * b;
            s.head = vec3(-0.12 + 0.06 * b, 0.0, 0.16 * a);
            let fist = |up: f32| y + (0.10 + 0.62 * up) * l;
            let (left, right) = (0.5 + 0.5 * a, 0.5 - 0.5 * a);
            let out = (x + 0.12).max(rig.clear);
            s.hands[0] = free(0, [out, fist(left), 0.25 * l], Vec3::NEG_X);
            carry(
                &mut s,
                vec3(-out, fist(right), 0.25 * l),
                Vec3::ZERO,
                Vec3::X,
            );
            s.elbows = [vec3(1.0, -0.5, -0.1); 2];
            s.lids = 0.25;
            s.mouth = vec3(1.15, 2.0 + 0.5 * wave(t, 0.22, 0.0), 1.0);
            s.feet[0].pitch = 0.35 * (-a).max(0.0);
            s.feet[1].pitch = 0.35 * a.max(0.0);
        }
        Action::Dance => dance(&mut s, rig, t),
        Action::Carry { what, runs } => {
            hold(&mut s, rig, what, runs, t);
            return Some((s, root));
        }
        Action::Fall => root = fall(&mut s, rig, t.clamp(0.0, FALL_SECONDS)),
        _ => return None,
    }
    s.tool.0.z += z;
    if let Hand::Free { at, .. } = &mut s.hands[0] {
        at.z += z;
    }
    Some((s, root))
}

/// Where somebody has what they carry: its origin from their feet, and its turn. Its front is -Z, and
/// they look along +Z.
pub fn carried(rig: &Rig, what: Carried) -> (Vec3, Vec3) {
    let (x, y, l) = (rig.shoulder.x, rig.shoulder.y, rig.arm.0 + rig.arm.1);
    let ahead = |k: f32| (k * l).max(rig.belly) + rig.shoulder.z;
    match what {
        // Its handle goes across the belly, from the left hip to the front on the right.
        Carried::Net => {
            let turn = vec3(0.32, PI - 0.90, 0.0);
            let right = vec3(-0.55 * x, y - 0.24 * l, ahead(0.62) + 0.12);
            (right - euler(turn) * Vec3::Z * POLE[0], turn)
        }
        Carried::Rug => (
            vec3(0.0, y - 0.42 * l, ahead(0.45) + 0.75 * ROLL[1]),
            vec3(0.0, PI, 0.05),
        ),
        Carried::Cardboard => (
            vec3(
                0.0,
                (y - 0.55 * l).max(0.5 * FOLDED.y + 0.10),
                ahead(0.45) + 0.07,
            ),
            vec3(-0.06, PI, -0.05),
        ),
        Carried::Cord => (vec3(0.06, y - 0.36 * l, ahead(0.85)), Vec3::ZERO),
        Carried::Grill => (
            vec3(0.0, y - 0.45 * l, ahead(0.40) + 0.30),
            vec3(0.0, PI, 0.04),
        ),
        // One sees its levers from above.
        Carried::Remote => (
            vec3(0.0, y - 0.30 * l, ahead(0.62) + 0.08),
            vec3(0.45, PI, 0.0),
        ),
        // On the right shoulder, beside the head. It looks ahead and a little to the side.
        Carried::Speaker => {
            let turn = vec3(0.0, PI - SPEAKER_TURN, 0.06);
            let (sin, cos) = SPEAKER_TURN.sin_cos();
            let wide = 0.5 * (SPEAKER.x * cos + SPEAKER.z * sin);
            let out = rig.clear.max(rig.ear.x + 0.03) + wide;
            (vec3(-out, y + 0.07, rig.shoulder.z), turn)
        }
    }
}

/// Where the right and the left hand are on the handle of a net.
const POLE: [f32; 2] = [HANDLE - 0.42, HANDLE - 0.10];

/// How far the speaker on a shoulder looks to the side.
const SPEAKER_TURN: f32 = 0.45;

/// Holds something with both hands. It stays where [`carried`] says, whatever the body does.
fn hold(s: &mut Stance, rig: &Rig, what: Carried, runs: bool, t: f32) {
    if runs {
        run(s, rig, t);
        s.lean *= 0.4;
    } else {
        s.feet[0].at.z = 0.12;
        s.feet[1].at.z = -0.10;
        s.shift.y = -0.02 + 0.010 * wave(t, 1.9, 0.0);
        s.head = vec3(0.0, 0.14 * wave(t, 3.1, 0.0), 0.0);
        s.lids = 0.15;
    }
    let (at, turn) = carried(rig, what);
    s.tool = (at, turn, false);
    let hand = |at, grip| Hand::Tool { at, grip };
    s.elbows = [vec3(1.0, -0.5, -0.2); 2];
    s.hands = match what {
        Carried::Net => {
            // The left shoulder comes forward.
            s.lean.y -= 0.45;
            s.head.y += 0.35;
            [1, 0].map(|i| hand(Vec3::Z * POLE[i], Vec3::NEG_Z))
        }
        // From below and from the front, like firewood.
        Carried::Rug => {
            s.lean.x -= 0.10;
            [-1.0, 1.0].map(|side| {
                let below = vec3(0.20 * side, -0.95 * ROLL[1], -0.30 * ROLL[1]);
                hand(below, Vec3::X * side)
            })
        }
        Carried::Cardboard => {
            s.lean.x -= 0.06;
            [-1.0, 1.0].map(|side| hand(vec3(0.49 * FOLDED.x * side, -0.10, 0.0), Vec3::Y))
        }
        Carried::Cord => {
            s.lean.x -= 0.16;
            let back = vec3(-0.10, -0.03, -0.24);
            [Vec3::ZERO, back].map(|at| hand(at, vec3(0.3, -0.4, 1.0)))
        }
        // By its handles.
        Carried::Grill => {
            s.lean.x -= 0.12;
            [-1.0, 1.0].map(|side| hand(vec3(GRILL_GRIP * side, 0.0, 0.0), Vec3::NEG_Z))
        }
        Carried::Remote => {
            s.head.x += 0.10;
            let [out, back] = REMOTE_GRIP;
            [-1.0, 1.0].map(|side| hand(vec3((out + 0.03) * side, -0.02, back), Vec3::Y))
        }
        Carried::Speaker => {
            s.lean.z -= 0.05;
            s.head.z += 0.10;
            s.elbows[1] = vec3(1.0, -0.6, 0.3);
            // The right hand is below the outer corner, and the left one snaps its fingers.
            let below = vec3(0.30 * SPEAKER.x, 0.02, -0.5 * SPEAKER.z);
            let (x, y, l) = (rig.shoulder.x, rig.shoulder.y, rig.arm.0 + rig.arm.1);
            let snap = 0.08 * l * wave(t, BEAT_SECONDS, 0.0);
            let at = [x + 0.25 * l, y - 0.35 * l + snap, rig.shoulder.z + 0.45 * l];
            [free(0, at, Vec3::Y), hand(below, Vec3::X)]
        }
    };
}

/// Hips to one side and an arm up on every beat, and then the other way round.
fn dance(s: &mut Stance, rig: &Rig, t: f32) {
    let (x, y, l) = (rig.shoulder.x, rig.shoulder.y, rig.arm.0 + rig.arm.1);
    let turn = PI * t / BEAT_SECONDS;
    // To the left on every even beat. They stay there for a moment.
    let swing = turn.cos();
    let side = swing * (1.6 - 0.6 * swing * swing);
    // Down on the beat and up between two.
    let up = turn.sin().powi(2);
    s.shift = vec3(0.13 * side, 0.060 * up - 0.03, 0.0);
    s.stretch = 0.96 + 0.08 * up;
    s.lean = vec3(-0.06, 0.24 * side, -0.20 * side);
    s.head = vec3(0.12 - 0.20 * up, -0.20 * side, 0.26 * side);
    let out = (x + 0.10).max(rig.clear);
    for i in 0..2 {
        let own = if i == 0 { side } else { -side };
        let high = 0.5 + 0.5 * own;
        // The arm goes up outside of the hat, and the other fist comes to the chest.
        let low = vec3(0.85 * x + 0.10, y - 0.45 * l, (0.55 * l).max(rig.belly));
        let top = vec3(out, y + 1.20 * l, 0.12 * l);
        let round = vec3(0.22 * l, 0.0, 0.0) * (4.0 * high * (1.0 - high));
        s.hands[i] = free(i, (low.lerp(top, high) + round).to_array(), Vec3::Y);
        s.elbows[i] = vec3(1.0, -0.5, -0.2);
        // The leg without weight comes up on its toes.
        let light = (-own).max(0.0);
        s.feet[i].at.x = if i == 0 { 0.05 } else { -0.05 };
        s.feet[i].pitch = 0.55 * light;
        s.feet[i].out = 0.35;
    }
    if let Hand::Free { at, grip } = s.hands[1] {
        carry(s, at, Vec3::ZERO, grip);
    }
    // They did not ask for this.
    s.lids = -0.25;
    s.mouth = vec3(1.05, 1.6 + 0.7 * up, 1.0);
}

/// Where the hand holds a rock before a throw.
fn behind(rig: &Rig) -> Vec3 {
    let (x, y, l) = (rig.shoulder.x, rig.shoulder.y, rig.arm.0 + rig.arm.1);
    vec3(-(x + 0.18 * l).max(rig.clear), y + 0.75 * l, -0.50 * l)
}

/// Long steps with bent, pumping arms.
fn run(s: &mut Stance, rig: &Rig, t: f32) {
    let p = phase(t, 0.5);
    let (x, y, l) = (rig.shoulder.x, rig.shoulder.y, rig.arm.0 + rig.arm.1);
    // Long legs take long steps.
    let long = rig.hip.y / 0.46;
    let (stride, lift) = (0.27 * long.clamp(0.7, 1.5), 0.20 * long.min(1.0));
    stroll(s, p, stride, lift, 0.045, 0.10);
    s.lean.x += 0.26;
    s.head.x -= 0.18;
    let swing = wave(t, 0.5, 0.08);
    s.hands[0] = free(
        0,
        [
            x + 0.02,
            y - 0.50 * l + 0.10 * swing.abs(),
            0.20 * l - 0.55 * l * swing,
        ],
        Vec3::Y,
    );
    carry(
        s,
        vec3(
            -x - 0.02,
            y - 0.50 * l + 0.10 * swing.abs(),
            0.20 * l + 0.55 * l * swing,
        ),
        Vec3::ZERO,
        Vec3::Y,
    );
    s.elbows = [vec3(0.5, -0.4, -1.0); 2];
    s.mouth = vec3(0.9, 1.6 + 0.3 * wave(t, 0.25, 0.0), 1.0);
    s.lids = -0.2;
}

fn throw(s: &mut Stance, rig: &Rig, t: f32) {
    let (x, y, l) = (rig.shoulder.x, rig.shoulder.y, rig.arm.0 + rig.arm.1);
    // Hand, lean forward, turn, and how much of the throw is left in the body.
    let from = behind(rig);
    // Below the belly there is more room.
    let low = rig.belly - 0.08;
    let across = (0.25 * x).min(0.91 * l - x);
    let k = keys(
        t,
        &[
            (0.0, [from.x, from.y, from.z, -0.16, -0.55, 1.0]),
            (
                RELEASE_SECONDS,
                [-0.7 * x, y + 0.45 * l, 0.85 * l, 0.22, 0.20, 1.0],
            ),
            (
                0.17,
                [across, y - 0.55 * l, low.max(0.72 * l), 0.42, 0.55, 1.0],
            ),
            (
                0.36,
                [
                    0.80 * across,
                    y - 0.60 * l,
                    low.max(0.65 * l),
                    0.38,
                    0.50,
                    1.0,
                ],
            ),
            (0.80, [-x * 1.12, y - 0.90 * l, 0.12, 0.0, 0.0, 0.0]),
            (1e6, [-x * 1.12, y - 0.90 * l, 0.12, 0.0, 0.0, 0.0]),
        ],
    );
    let left = k[5];
    let pull = key(t, &[(0.0, 1.0), (0.15, 0.0), (1e6, 0.0)]);
    let at = vec3(k[0], k[1], k[2]);
    carry(s, at, vec3(-0.5 * pull, 0.0, 0.0), Vec3::Y);
    s.elbows[1] = vec3(1.0, 0.1, -0.5);
    let Hand::Free { at, .. } = s.hands[0] else {
        return;
    };
    s.hands[0] = Hand::Free {
        at: at.lerp(vec3(0.7 * x, y + 0.10 * l, 0.95 * l), pull),
        grip: Vec3::Y,
    };
    s.elbows[0] = s.elbows[0].lerp(vec3(1.0, -0.6, 0.0), pull);
    s.lean = vec3(k[3], k[4], 0.0);
    s.head = vec3(-0.6 * k[3], -0.8 * k[4], 0.0);
    s.stretch = 1.0 + 0.04 * left * pull - 0.05 * left * (1.0 - pull);
    s.feet[0].at.z = 0.17 * left;
    s.feet[1].at.z = -0.12 * left;
    s.feet[1].pitch = 0.45 * left * (1.0 - pull);
    s.mouth = vec3(1.0, 1.0 + 1.1 * left, 1.0);
}

/// Dials, then shouts into the phone and waves the plane in.
fn phone(s: &mut Stance, rig: &Rig, t: f32) {
    let (x, y, l) = (rig.shoulder.x, rig.shoulder.y, rig.arm.0 + rig.arm.1);
    let ear = key(t, &[(0.0, 0.0), (DIAL, 0.0), (DIAL + 0.3, 1.0), (1e6, 1.0)]);
    let tap = wave(t, 0.24, 0.0).max(0.0);
    let front = vec3(-0.30 * x, y - 0.22 * l, (0.82 * l).max(rig.belly));
    let side = vec3(
        -0.05 - rig.ear.x,
        rig.ear.y - 0.05,
        rig.ear.z - rig.shoulder.z + 0.08,
    );
    // The screen looks at the face first, and at the ear afterwards.
    let turn = vec3(0.35, PI, 0.0).lerp(vec3(0.0, 0.5 * PI, -0.15), ear);
    carry(s, front.lerp(side, ear), turn, Vec3::X);
    s.elbows[1] = vec3(1.0, -0.7, 0.3);
    let poke = vec3(0.10, y - 0.24 * l, front.z - 0.12 * l + 0.03 * tap);
    let call = vec3(
        (x + 0.25 * l).max(rig.clear),
        y + (0.55 + 0.12 * wave(t, 0.7, 0.0)) * l,
        0.45 * l + 0.15 * l * wave(t, 0.7, 0.17),
    );
    s.hands[0] = free(0, poke.lerp(call, ear).to_array(), Vec3::Y);
    s.elbows[0] = vec3(1.0, -0.5, -0.2);
    s.head = vec3(0.30, 0.0, 0.0).lerp(vec3(-0.22, 0.30 * wave(t, 2.6, 0.0), -0.16), ear);
    s.lean = vec3(0.05 - 0.10 * ear, 0.10 * ear * wave(t, 2.6, 0.2), 0.0);
    s.lids = 0.15 * (1.0 - ear);
    let talk = (wave(t, 0.23, 0.0) + wave(t, 0.37, 0.1)).max(-0.8);
    s.mouth = vec3(1.0, 1.0 + ear * (0.9 + 0.8 * talk), 1.0);
}

/// Topples backwards, lies with legs in the air, sees stars, and gets up again.
fn fall(s: &mut Stance, rig: &Rig, t: f32) -> Turn {
    let (x, y, l) = (rig.shoulder.x, rig.shoulder.y, rig.arm.0 + rig.arm.1);
    let k = keys(
        t,
        &[
            // Turn, height, legs up, and how dizzy they are.
            (0.0, [0.0, 0.0, 0.0, 0.0]),
            (0.36, [-1.52, 0.47, 0.30, 0.5]),
            (0.48, [-1.38, 0.52, 0.42, 1.0]),
            (0.62, [-1.52, 0.44, 0.30, 1.0]),
            (0.95, [-1.50, 0.44, 0.05, 1.0]),
            (2.15, [-1.50, 0.44, 0.03, 1.0]),
            (2.62, [-0.50, 0.12, 0.24, 0.5]),
            (FALL_SECONDS, [0.0, 0.0, 0.0, 0.0]),
        ],
    );
    let [turn, height, legs, dizzy] = k;
    // The heights above are for the homeowner.
    let height = height * rig.back / 0.44;
    let (a, b) = (wave(t, 0.9, 0.0), wave(t, 0.9, 0.225));
    for i in 0..2 {
        let kick = if i == 0 { a } else { -a };
        s.feet[i].at.z = legs * (1.0 + 0.3 * kick) + 0.02 * dizzy * kick;
        s.feet[i].out = 0.2 + 0.35 * dizzy;
    }
    let spread = key(
        t,
        &[
            (0.0, 0.0),
            (0.2, 1.0),
            (2.1, 1.0),
            (2.7, 0.0),
            (FALL_SECONDS, 0.0),
        ],
    );
    let rest = vec3(1.12 * x, y - 0.90 * l, 0.12);
    // Tall people fling their arms less high, or the hands go too fast.
    let high = 0.25 - 1.5 * (y - 1.07).max(0.0);
    let wide = vec3(x + 0.72 * l, y + (high + 0.10 * a) * l, 0.05);
    let at = rest.lerp(wide, spread);
    s.hands[0] = free(0, at.to_array(), Vec3::Z);
    carry(s, vec3(-at.x, at.y, at.z), Vec3::ZERO, Vec3::Z);
    s.elbows = [vec3(0.6, -0.3, -0.6); 2];
    s.head = vec3(0.10 * b, 0.12 * a, 0.22 * b) * dizzy;
    s.stretch = 1.0
        + 0.05
            * key(
                t,
                &[
                    (0.0, 0.0),
                    (0.2, 1.0),
                    (0.4, -1.4),
                    (0.6, 0.0),
                    (FALL_SECONDS, 0.0),
                ],
            );
    s.lids = 0.62 * dizzy;
    s.mouth = vec3(0.9, 1.0 + 0.9 * dizzy, 1.0);
    Turn {
        rot: euler(vec3(turn, 0.0, 0.0)),
        shift: Vec3::Y * height,
        ..Turn::default()
    }
}
