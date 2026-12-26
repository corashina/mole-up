//! Turns held keys and mouse movement into what you do. Which key does what, and how fast the mouse
//! turns, is up to the settings in `wars_ui`. It knows nothing about the browser, so it is tested
//! without one.

use std::f32::consts::{PI, TAU};

use wars_tools::{Item, Kit, Tool};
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
            leaves: false,
            steer: [self.forward, self.right],
        }
    }
}

/// The way the player looks, what is in the hand, and what they were last asked to do.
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
            jump: held(GameAction::Jump),
            fire: held(GameAction::Use),
            act: held(GameAction::Interact),
            ..self.intent
        };
    }

    /// Takes the tool in the hand whose key was `pressed`. `kit` is what the player has with them.
    /// Returns the tool if it stands in the garden, for the way there. The hand then keeps what it
    /// has.
    pub fn choose(&mut self, kit: &Kit, pressed: impl Fn(GameAction) -> bool) -> Option<Item> {
        // It may still hold something from the last fight.
        if !kit.can_hold(self.intent.tool) {
            self.intent.tool = Tool::Rocks;
        }
        if pressed(GameAction::Rocks) {
            self.intent.tool = Tool::Rocks;
        }
        let mut stands = None;
        for (key, item) in GameAction::TOOLS.into_iter().zip(kit.items()) {
            if pressed(key) {
                match item.held() {
                    Some(tool) => self.intent.tool = tool,
                    None => stands = Some(item),
                }
            }
        }
        stands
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

    #[test]
    fn a_number_key_takes_a_tool_and_it_stays_in_the_hand() {
        let mut controls = Controls::default();
        assert_eq!(controls.intent().tool, Tool::Rocks);
        let mut press = |pressed| controls.choose(&Kit::default(), |key| Some(key) == pressed);
        press(Some(GameAction::Tool2));
        press(None);
        assert_eq!(press(Some(GameAction::Tool1)), Some(Item::Catapult));
        controls.release_all();
        assert_eq!(controls.intent().tool, Tool::PLANE);
    }
}
