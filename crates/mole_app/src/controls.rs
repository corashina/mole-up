//! Turns held keys and mouse movement into what the mole should do. Which key does what, and how
//! fast the mouse turns, is up to the settings in `mole_ui`. It knows nothing about the browser, so
//! it is tested without one.

use std::f32::consts::{PI, TAU};

use mole_ui::GameAction;

/// Just short of straight up and down, where the view would flip over.
const STEEPEST_LOOK: f32 = 1.5;

/// What the player wants the mole to do in one simulation step.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Intent {
    /// From -1 (back) to 1 (forward).
    pub forward: f32,
    /// From -1 (left) to 1 (right).
    pub right: f32,
    /// 0 looks along negative z. Turning right makes it larger.
    pub yaw: f32,
    /// 0 looks at the horizon. Looking up makes it larger.
    pub pitch: f32,
    pub dig: bool,
    /// Climb in a tunnel, jump on the lawn.
    pub climb: bool,
    /// Run to the nearest open hole, to watch the house fall.
    pub surface: bool,
    /// Run straight to this point. No key does this, only the run to a hole.
    pub through: Option<mole_sim::Vector>,
}

impl Intent {
    /// The part that the simulation knows about.
    #[must_use]
    pub fn for_sim(&self) -> mole_sim::Intent {
        mole_sim::Intent {
            forward: self.forward,
            right: self.right,
            yaw: self.yaw,
            pitch: self.pitch,
            dig: self.dig,
            up: self.climb,
            through: self.through,
        }
    }
}

/// The way the mole looks, and what it was last asked to do.
#[derive(Debug, Default)]
pub struct Controls {
    intent: Intent,
}

impl Controls {
    /// Turns the view, in radians right and up.
    pub fn turn(&mut self, [right, up]: [f32; 2]) {
        let Intent { yaw, pitch, .. } = &mut self.intent;
        *yaw = (*yaw + right + PI).rem_euclid(TAU) - PI;
        *pitch = (*pitch + up).clamp(-STEEPEST_LOOK, STEEPEST_LOOK);
    }

    /// Reads which actions are held down now.
    pub fn read(&mut self, held: impl Fn(GameAction) -> bool) {
        let axis = |plus, minus| f32::from(i8::from(held(plus)) - i8::from(held(minus)));
        self.intent = Intent {
            forward: axis(GameAction::Forward, GameAction::Back),
            right: axis(GameAction::Right, GameAction::Left),
            dig: held(GameAction::Dig),
            climb: held(GameAction::Up),
            surface: held(GameAction::Surface),
            ..self.intent
        };
    }

    /// Lets go of everything. The view stays where it is.
    pub fn release_all(&mut self) {
        self.read(|_| false);
    }

    #[must_use]
    pub fn intent(&self) -> Intent {
        self.intent
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn holding(actions: &[GameAction]) -> Controls {
        let mut controls = Controls::default();
        controls.read(|action| actions.contains(&action));
        controls
    }

    #[test]
    fn opposite_keys_cancel() {
        let one = holding(&[GameAction::Forward]);
        assert_eq!(one.intent().forward, 1.0);
        let both = holding(&[GameAction::Forward, GameAction::Back]);
        assert_eq!(both.intent().forward, 0.0);
    }

    #[test]
    fn letting_go_keeps_the_view() {
        let mut controls = holding(&[GameAction::Right, GameAction::Dig]);
        controls.turn([0.5, 0.2]);
        controls.release_all();
        let still = Intent {
            yaw: controls.intent().yaw,
            pitch: 0.2,
            ..Intent::default()
        };
        assert_eq!(controls.intent(), still);
        assert!((still.yaw - 0.5).abs() < 1e-5);
    }

    #[test]
    fn looking_never_flips_over() {
        let mut controls = Controls::default();
        for _ in 0..100 {
            controls.turn([0.0, 1.0]);
        }
        assert_eq!(controls.intent().pitch, STEEPEST_LOOK);
    }

    #[test]
    fn turning_round_many_times_keeps_the_angle_small() {
        let mut controls = Controls::default();
        for _ in 0..10_000 {
            controls.turn([0.23, 0.0]);
        }
        assert!(controls.intent().yaw.abs() <= PI);
    }
}
