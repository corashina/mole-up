//! Small movements of the view. They never tilt the horizon, and they are always limited.

use std::f32::consts::TAU;

/// Seconds that the strongest shake lasts.
const SHAKE_SECONDS: f32 = 0.9;
/// The strongest shake turns the view this far, in radians. It is about one degree.
const SHAKE_TURN: f32 = 0.018;
/// And moves it this far, in metres.
const SHAKE_SHIFT: f32 = 0.03;
/// No sum of kicks moves the view further than this, in metres and in radians.
const MOST_SHIFT: f32 = 0.16;
const MOST_NOD: f32 = 0.07;
/// The springs come to rest about a quarter of a second after a kick.
const STIFFNESS: f32 = 26.0;

/// How the view differs from where the mole really looks from.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Sway {
    /// Metres to the right, up and forward.
    pub right: f32,
    pub up: f32,
    pub forward: f32,
    /// Radians to the right and up.
    pub yaw: f32,
    pub pitch: f32,
}

/// Returns to 0 as fast as possible without swinging past it.
#[derive(Clone, Copy, Debug, Default)]
struct Spring {
    at: f32,
    speed: f32,
}

impl Spring {
    /// Pushes so hard that it gets this far before it comes back.
    fn kick(&mut self, far: f32) {
        // The furthest point of a critically damped spring is speed / (stiffness * e).
        self.speed += far * STIFFNESS * std::f32::consts::E;
    }

    /// The exact solution, so it feels the same at every frame rate.
    fn update(&mut self, dt: f32) {
        let fade = (-STIFFNESS * dt).exp();
        let drift = self.speed + STIFFNESS * self.at;
        self.at = (self.at + drift * dt) * fade;
        self.speed = (self.speed - STIFFNESS * drift * dt) * fade;
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Camera {
    /// From 0 to 1. Its square is the strength.
    shake: f32,
    clock: f32,
    lift: Spring,
    lunge: Spring,
    nod: Spring,
    /// Metres walked, and how much of the bobbing shows.
    walked: f32,
    bob: f32,
}

impl Camera {
    /// Shakes at least this much, from 0 to 1. Many small shakes never add up to a large one.
    pub fn shake(&mut self, amount: f32) {
        self.shake = self.shake.max(amount.clamp(0.0, 1.0));
    }

    /// Metres up.
    pub fn lift(&mut self, far: f32) {
        self.lift.kick(far);
    }

    /// Metres forward.
    pub fn lunge(&mut self, far: f32) {
        self.lunge.kick(far);
    }

    /// Radians up.
    pub fn nod(&mut self, far: f32) {
        self.nod.kick(far);
    }

    /// Bobs with the steps of the mole. `height` is in metres, for the pace it moves at now.
    pub fn walk(&mut self, metres: f32, height: f32) {
        self.walked += metres;
        self.bob += (height - self.bob) * 0.15;
    }

    /// Moves on by `dt` seconds of the player's time, also in slow motion.
    pub fn update(&mut self, dt: f32) {
        self.clock += dt;
        self.shake = (self.shake - dt / SHAKE_SECONDS).max(0.0);
        for spring in [&mut self.lift, &mut self.lunge, &mut self.nod] {
            spring.update(dt);
        }
    }

    #[must_use]
    pub fn sway(&self) -> Sway {
        const STRIDE: f32 = 1.3;
        let shake = self.shake * self.shake;
        // Sums of waves look like rumbling. Random numbers would look like noise.
        let wave = |fast: f32, slow: f32| {
            ((self.clock * fast).sin() + 0.6 * (self.clock * slow).sin()) / 1.6
        };
        let step = self.walked / STRIDE * TAU;
        Sway {
            right: 0.5 * self.bob * step.sin() + SHAKE_SHIFT * shake * wave(47.0, 31.0),
            up: self.lift.at.clamp(-MOST_SHIFT, MOST_SHIFT)
                + self.bob * (2.0 * step).cos()
                + SHAKE_SHIFT * shake * wave(53.0, 37.0),
            forward: self.lunge.at.clamp(-MOST_SHIFT, MOST_SHIFT),
            yaw: SHAKE_TURN * shake * wave(41.0, 29.0),
            pitch: self.nod.at.clamp(-MOST_NOD, MOST_NOD) + SHAKE_TURN * shake * wave(59.0, 34.0),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn after(mut camera: Camera, seconds: f32, frame: f32) -> Sway {
        for _ in 0..(seconds / frame).round() as usize {
            camera.update(frame);
        }
        camera.sway()
    }

    #[test]
    fn a_kick_reaches_its_distance_and_comes_back() {
        let mut camera = Camera::default();
        camera.lunge(0.05);
        let highest = (1..60)
            .map(|i| after(camera, i as f32 * 0.005, 0.005).forward)
            .fold(0.0, f32::max);
        assert!((highest - 0.05).abs() < 0.001, "{highest}");
        assert!(after(camera, 0.5, 0.005).forward.abs() < 0.001);
    }

    #[test]
    fn it_feels_the_same_at_every_frame_rate() {
        let mut camera = Camera::default();
        camera.lift(-0.1);
        camera.shake(0.8);
        let (slow, fast) = (after(camera, 0.1, 0.02), after(camera, 0.1, 0.005));
        assert!((slow.up - fast.up).abs() < 1e-4, "{slow:?} {fast:?}");
        assert!((slow.yaw - fast.yaw).abs() < 1e-4);
    }

    #[test]
    fn shaking_all_the_time_stays_small_and_ends() {
        let mut camera = Camera::default();
        for _ in 0..600 {
            camera.shake(1.0);
            camera.lift(-0.5);
            camera.nod(0.5);
            camera.lunge(0.5);
            camera.update(1.0 / 60.0);
            let sway = camera.sway();
            assert!(
                sway.yaw.abs() <= 0.02 && sway.pitch.abs() <= 0.09,
                "{sway:?}"
            );
            assert!(
                sway.up.abs() <= 0.2 && sway.forward.abs() <= 0.2,
                "{sway:?}"
            );
        }
        let end = after(camera, 2.0, 1.0 / 60.0);
        assert!(end.up.abs() + end.forward.abs() + end.yaw.abs() + end.pitch.abs() < 1e-4);
    }
}
