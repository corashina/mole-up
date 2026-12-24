//! Turns held keys and mouse movement into what you do. Which key does what, and how fast the mouse
//! turns, is up to the settings in `wars_ui`. It knows nothing about the browser, so it is tested
//! without one.

use std::f32::consts::{PI, TAU};

use wars_tools::{Kit, Tool};
use wars_ui::GameAction;

/// Just short of straight up and down, where the view would flip over.
const STEEPEST_LOOK: f32 = 1.5;

/// What the player wants to do in one simulation step.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Intent {
    /// From -1 (back) to 1 (forward).
    pub forward: f32,
    /// From -1 (left) to 1 (right).
    pub right: f32,
    /// 0 looks along negative z, at the neighbour. Turning right makes it larger.
    pub yaw: f32,
    /// 0 looks at the horizon. Looking up makes it larger.
    pub pitch: f32,
    pub jump: bool,
    /// What is in the hand.
    pub tool: Tool,
    /// Throw, shoot or call. A longer hold throws farther.
    pub fire: bool,
    /// Take hold of a machine, take planks, or repair.
    pub act: bool,
}

impl Intent {
    /// The part that the simulation knows about.
    #[must_use]
    pub fn walk(&self) -> wars_sim::Intent {
        wars_sim::Intent {
            forward: self.forward,
            right: self.right,
            yaw: self.yaw,
            pitch: self.pitch,
            jump: self.jump,
        }
    }

    /// The part that the tools know about.
    #[must_use]
    pub fn tools(&self) -> wars_tools::Intent {
        wars_tools::Intent {
            yaw: self.yaw,
            pitch: self.pitch,
            tool: self.tool,
            fire: self.fire,
            act: self.act,
            lifts: true,
        }
    }
}

/// The way the player looks, what is in the hand, and what they were last asked to do.
#[derive(Debug, Default)]
pub struct Controls {
    intent: Intent,
}

impl Controls {
    /// Looks this way at the start, with rocks in the hand.
    #[must_use]
    pub fn facing(yaw: f32) -> Self {
        let mut controls = Self::default();
        controls.intent.yaw = yaw;
        controls
    }

    /// Looks over the fence, where everything important is.
    pub fn look_ahead(&mut self) {
        (self.intent.yaw, self.intent.pitch) = (0.0, 0.0);
    }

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
            jump: held(GameAction::Jump),
            fire: held(GameAction::Use),
            act: held(GameAction::Interact),
            ..self.intent
        };
    }

    /// Takes the tool in the hand whose key was `pressed`. `kit` is what the player has with them.
    pub fn choose(&mut self, kit: &Kit, pressed: impl Fn(GameAction) -> bool) {
        // It may still hold something from the last fight.
        if kit.carried().all(|tool| tool != self.intent.tool) {
            self.intent.tool = Tool::Rocks;
        }
        for (key, tool) in GameAction::TOOLS.into_iter().zip(kit.carried()) {
            if pressed(key) {
                self.intent.tool = tool;
            }
        }
    }

    /// Takes this tool in the hand. What the player does not have turns into rocks in the next
    /// [`Self::choose`].
    pub fn take(&mut self, tool: Tool) {
        self.intent.tool = tool;
    }

    /// Lets go of everything. The view and the tool stay.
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
        let mut controls = holding(&[GameAction::Right, GameAction::Use]);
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
    fn a_number_key_takes_a_tool_and_it_stays_in_the_hand() {
        let mut controls = Controls::default();
        assert_eq!(controls.intent().tool, Tool::Rocks);
        controls.choose(&Kit::default(), |key| key == GameAction::Tool2);
        controls.choose(&Kit::default(), |_| false);
        controls.release_all();
        assert_eq!(controls.intent().tool, Tool::PLANE);
    }

    #[test]
    fn a_tool_from_the_arsenal_stays_in_the_hand_if_the_player_has_it() {
        let mut controls = Controls::default();
        controls.take(Tool::PLANE);
        controls.choose(&Kit::default(), |_| false);
        assert_eq!(controls.intent().tool, Tool::PLANE);
        controls.choose(&Kit::new([]), |_| false);
        assert_eq!(controls.intent().tool, Tool::Rocks);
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
