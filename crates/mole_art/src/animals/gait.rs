//! How the animals with four legs move. The dog's own moves are in [`dog`].

use super::{AnimalAction, STARTLED_SECONDS};
use crate::characters::Action;
use crate::characters::dog::{self, Pose};
use crate::characters::motion::{key, phase, tread, wave};
use glam::{Vec3, vec3};
use std::f32::consts::TAU;

pub fn dog(action: AnimalAction, t: f32) -> Pose {
    match action {
        AnimalAction::Idle => dog::pose(Action::Idle, t),
        AnimalAction::Walk => dog::pose(Action::Walk, t),
        AnimalAction::Eat | AnimalAction::Dig => dog::pose(Action::Work, t),
        AnimalAction::Peek => dog::pose(Action::Alert, t),
        AnimalAction::Run => gallop(t, 0.40, 1.0),
        AnimalAction::Jump => leap(t),
        AnimalAction::Startled => startled(t),
    }
}

pub fn goat(action: AnimalAction, t: f32) -> Pose {
    match action {
        AnimalAction::Idle => {
            let mut s = Pose::stand(t);
            chew(&mut s, t);
            s.head += vec3(0.05, 0.35 * wave(t, 6.0, 0.0), 0.08 * wave(t, 4.1, 0.0));
            s.shift.y = 0.004 * wave(t, 2.3, 0.0);
            s.tail.z = 0.5
                * wave(t, 0.3, 0.0)
                * key(
                    phase(t, 2.2),
                    &[(0.0, 0.0), (0.6, 0.0), (0.7, 1.0), (1.0, 0.0)],
                );
            s
        }
        AnimalAction::Walk => {
            // A proud trot with a nod in each step.
            let mut s = Pose::stand(t);
            let p = phase(t, 0.55);
            let a = TAU * p;
            for (i, d) in [0.0f32, 0.5, 0.5, 0.0].into_iter().enumerate() {
                s.feet[i] = tread((p + d).fract(), 0.12, 0.09);
                s.feet[i].out = 0.0;
            }
            s.shift.y = 0.02 * (2.0 * a).sin();
            s.lean = vec3(0.03 * (2.0 * a).sin(), 0.03 * a.cos(), -0.05 * a.sin());
            s.head = vec3(-0.08 + 0.13 * (2.0 * a - 1.0).sin(), 0.0, 0.05 * a.sin());
            s.ears = [(0.25 * (2.0 * a - 1.8).sin(), 0.0); 2];
            s.tail.z = 0.3 * a.sin();
            chew(&mut s, t);
            s
        }
        AnimalAction::Run => gallop(t, 0.44, 0.9),
        AnimalAction::Jump => leap(t),
        AnimalAction::Eat => {
            // Bites, pulls with the whole body until it comes off, and chews with pleasure.
            let p = phase(t, 2.6);
            let pull = key(
                p,
                &[
                    (0.0, 0.0),
                    (0.10, 0.3),
                    (0.34, 1.0),
                    (0.38, -0.15),
                    (0.46, 0.0),
                    (1.0, 0.0),
                ],
            );
            let shake = pull.max(0.0) * wave(t, 0.13, 0.0);
            let mut s = Pose::stand(t);
            let up = key(
                p,
                &[(0.0, 0.0), (0.38, 0.0), (0.5, 1.0), (0.9, 1.0), (1.0, 0.0)],
            );
            s.shift = vec3(0.0, -0.05 * pull.max(0.0), 0.05 - 0.13 * pull);
            s.lean = vec3(-0.10 * pull, 0.05 * shake, 0.04 * shake);
            s.head = vec3(
                0.10 - 0.25 * pull - 0.22 * up,
                0.10 * shake + 0.15 * up * wave(t, 1.3, 0.0),
                0.16 * shake,
            );
            s.head_shift.z = 0.05 * (1.0 - up);
            s.jaw = 0.12 * (1.0 - up);
            for f in &mut s.feet {
                f.at.z = 0.06 * pull.max(0.0);
            }
            s.ears = [(0.3 * up - 0.4 * pull, 0.0), (0.2 * up - 0.4 * pull, 0.0)];
            s.tail.z = 0.6 * wave(t, 0.26, 0.0) * up;
            s.lids = s.lids.max(0.45 * up) - 0.2 * pull;
            if up > 0.5 {
                chew(&mut s, t);
            }
            s
        }
        AnimalAction::Dig => dog::pose(Action::Work, t),
        AnimalAction::Peek => {
            let mut s = Pose::stand(t);
            s.head = vec3(-0.12, 0.5 * wave(t, 2.8, 0.0), 0.2 * wave(t, 2.8, 0.2));
            s.head_shift.y = 0.03;
            s.ears = [(0.5, 0.3), (0.45, 0.3)];
            s.lids = -0.5;
            s
        }
        AnimalAction::Startled => startled(t),
    }
}

/// The jaw goes round, as with real goats.
fn chew(s: &mut Pose, t: f32) {
    s.jaw = 0.07 + 0.07 * wave(t, 0.36, 0.0);
    s.head.z += 0.035 * wave(t, 0.36, 0.09);
}

/// Both hind legs push, both front legs reach, and the back bends in between.
fn gallop(t: f32, period: f32, flap: f32) -> Pose {
    let mut s = Pose::stand(t);
    let a = TAU * phase(t, period);
    for (i, late) in [0.0f32, 0.10, 0.50, 0.58].into_iter().enumerate() {
        let b = a - TAU * late;
        let up = b.sin().max(0.0);
        // Fast forward through the air, slower back on the ground.
        s.feet[i].at = vec3(0.0, 0.17 * up, -0.21 * b.cos());
        s.feet[i].pitch = 0.9 * up * (b + 0.6).cos().max(-0.4);
    }
    let long = (a - 0.4).sin();
    s.shift.y = 0.035 + 0.045 * (a + 0.9).sin();
    s.lean.x = 0.15 * (a + 2.2).cos();
    s.stretch = 1.0 - 0.05 * long;
    s.head = vec3(0.10 - 0.16 * (a + 1.7).cos(), 0.0, 0.0);
    s.head_shift.z = 0.02;
    s.jaw = 0.20 + 0.08 * a.sin();
    for (i, e) in s.ears.iter_mut().enumerate() {
        *e = (
            flap * (0.55 + 0.5 * (a - 1.3 - 0.4 * i as f32).sin()),
            -0.35 * flap,
        );
    }
    s.tail = vec3(-0.5 + 0.3 * a.sin(), 0.0, 0.25 * wave(t, period * 2.0, 0.0));
    s.lids = -0.35;
    s
}

/// Nose up, legs under the belly, then nose down with the front legs out.
fn leap(t: f32) -> Pose {
    let mut s = Pose::stand(0.0);
    let k = |keys: [f32; 4]| {
        let at = [0.0, 0.2, 0.5, 0.7];
        let all: [(f32, f32); 5] = std::array::from_fn(|i| {
            if i < 4 {
                (at[i], keys[i])
            } else {
                (1e6, keys[3])
            }
        });
        key(t.max(0.0), &all)
    };
    s.lean.x = k([-0.40, -0.30, 0.18, 0.34]);
    s.head.x = k([0.20, 0.10, -0.15, -0.32]);
    s.stretch = k([1.06, 1.02, 1.0, 1.04]);
    let front = [k([0.10, 0.20, 0.18, 0.02]), k([0.12, 0.10, 0.20, 0.20])];
    let back = [k([0.0, 0.16, 0.26, 0.16]), k([-0.16, -0.20, -0.06, 0.0])];
    for i in 0..4 {
        let [up, ahead] = if i < 2 { front } else { back };
        let other = if i % 2 == 0 { 0.02 } else { -0.02 };
        s.feet[i].at = vec3(0.0, (up + other).max(0.0), ahead + other);
        s.feet[i].pitch = if i < 2 {
            k([0.6, 0.9, 0.1, -0.2])
        } else {
            k([0.5, 1.0, 0.8, 0.2])
        };
    }
    s.ears = [(k([-0.2, 0.3, 1.3, 1.1]), -0.3); 2];
    s.tail.x = k([-0.6, -0.8, 0.2, 0.4]);
    s.jaw = 0.18;
    s.lids = -0.45;
    s
}

fn startled(t: f32) -> Pose {
    let mut s = Pose::stand(0.0);
    let t = t.max(0.0);
    let up = key(
        t,
        &[
            (0.0, 0.0),
            (0.05, 0.0),
            (0.20, 1.0),
            (0.38, 0.0),
            (1e6, 0.0),
        ],
    );
    let squash = key(
        t,
        &[
            (0.0, 0.0),
            (0.05, -0.12),
            (0.18, 0.10),
            (0.38, -0.10),
            (0.5, 0.0),
            (1e6, 0.0),
        ],
    );
    let calm = (1.0 - (t - STARTLED_SECONDS).max(0.0) * 0.5).max(0.4);
    let shiver = 0.012 * wave(t, 0.06, 0.0) * calm;
    s.shift = Vec3::Y * 0.30 * up + Vec3::X * shiver;
    s.stretch = 1.0 + squash;
    s.lean.x = -0.14 * up - 0.05;
    s.head = vec3(-0.22, 0.0, 0.0);
    s.head_shift.y = 0.03;
    s.jaw = 0.35 * calm;
    s.ears = [(1.7 * calm, 0.2); 2];
    s.tail = vec3(0.7, 0.0, 0.2 * wave(t, 0.09, 0.0));
    s.lids = -0.55;
    for (i, f) in s.feet.iter_mut().enumerate() {
        let (left, front) = (1.0 - 2.0 * (i % 2) as f32, 1.0 - 2.0 * (i / 2) as f32);
        f.at = vec3(0.06 * left, 0.0, 0.05 * front) * (0.5 + 0.8 * up) + Vec3::Y * 0.26 * up;
        f.out = 0.3;
        f.pitch = -0.5 * up * front;
    }
    s
}
