//! Turns keys and mouse movement into what the mole should do. It knows nothing about the browser,
//! so it is tested without one.

use std::f32::consts::{PI, TAU};

/// Radians for each pixel of mouse movement.
const MOUSE_SPEED: f32 = 0.0023;
/// Browsers sometimes report one huge jump when they capture the mouse.
const LARGEST_JUMP: f32 = 200.0;
/// Just short of straight up and down, where the view would flip over.
const STEEPEST_LOOK: f32 = 1.5;

/// A key is named by its place on the keyboard (`KeyboardEvent.code`), so the same fingers work on
/// every layout.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Action {
    Forward,
    Back,
    Left,
    Right,
    Surface,
    Dig,
}

const ACTIONS: usize = 6;

fn action_for(code: &str) -> Option<Action> {
    Some(match code {
        "KeyW" | "ArrowUp" => Action::Forward,
        "KeyS" | "ArrowDown" => Action::Back,
        "KeyA" | "ArrowLeft" => Action::Left,
        "KeyD" | "ArrowRight" => Action::Right,
        "Space" => Action::Surface,
        "KeyE" => Action::Dig,
        _ => return None,
    })
}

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
    /// Climb towards the lawn.
    pub surface: bool,
}

#[derive(Debug, Default)]
pub struct Controls {
    /// How many keys hold each action, because two keys can share one.
    held: [u8; ACTIONS],
    mouse_digs: bool,
    yaw: f32,
    pitch: f32,
}

impl Controls {
    /// Returns whether the game uses this key, so the page does not also scroll.
    pub fn key_down(&mut self, code: &str, repeat: bool) -> bool {
        let Some(action) = action_for(code) else {
            return false;
        };
        if !repeat {
            let held = &mut self.held[action as usize];
            *held = held.saturating_add(1);
        }
        true
    }

    pub fn key_up(&mut self, code: &str) {
        if let Some(action) = action_for(code) {
            let held = &mut self.held[action as usize];
            *held = held.saturating_sub(1);
        }
    }

    pub fn mouse_button(&mut self, down: bool) {
        self.mouse_digs = down;
    }

    pub fn mouse_moved(&mut self, right: f32, down: f32) {
        let turn = |pixels: f32| pixels.clamp(-LARGEST_JUMP, LARGEST_JUMP) * MOUSE_SPEED;
        self.yaw = (self.yaw + turn(right) + PI).rem_euclid(TAU) - PI;
        self.pitch = (self.pitch - turn(down)).clamp(-STEEPEST_LOOK, STEEPEST_LOOK);
    }

    /// Lets go of everything. The page gets no key-up while it is in the background, so without this
    /// the mole would walk on by itself.
    pub fn release_all(&mut self) {
        self.held = [0; ACTIONS];
        self.mouse_digs = false;
    }

    #[must_use]
    pub fn intent(&self) -> Intent {
        let held = |action: Action| self.held[action as usize] > 0;
        let axis = |plus, minus| f32::from(i8::from(held(plus)) - i8::from(held(minus)));
        Intent {
            forward: axis(Action::Forward, Action::Back),
            right: axis(Action::Right, Action::Left),
            yaw: self.yaw,
            pitch: self.pitch,
            dig: self.mouse_digs || held(Action::Dig),
            surface: held(Action::Surface),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn opposite_keys_cancel() {
        let mut controls = Controls::default();
        controls.key_down("KeyW", false);
        assert_eq!(controls.intent().forward, 1.0);
        controls.key_down("KeyS", false);
        assert_eq!(controls.intent().forward, 0.0);
    }

    #[test]
    fn two_keys_for_one_action_release_separately() {
        let mut controls = Controls::default();
        controls.key_down("KeyW", false);
        controls.key_down("ArrowUp", false);
        controls.key_up("KeyW");
        assert_eq!(controls.intent().forward, 1.0);
        controls.key_up("ArrowUp");
        assert_eq!(controls.intent().forward, 0.0);
    }

    #[test]
    fn key_repeat_does_not_make_a_key_stick() {
        let mut controls = Controls::default();
        controls.key_down("KeyE", false);
        for _ in 0..20 {
            controls.key_down("KeyE", true);
        }
        controls.key_up("KeyE");
        assert!(!controls.intent().dig);
    }

    #[test]
    fn leaving_the_page_releases_everything() {
        let mut controls = Controls::default();
        controls.key_down("KeyD", false);
        controls.mouse_button(true);
        controls.release_all();
        // The late key-up still arrives and must not matter.
        controls.key_up("KeyD");
        let intent = controls.intent();
        assert_eq!((intent.right, intent.dig), (0.0, false));
    }

    #[test]
    fn looking_never_flips_over() {
        let mut controls = Controls::default();
        for _ in 0..100 {
            controls.mouse_moved(0.0, -500.0);
        }
        assert_eq!(controls.intent().pitch, STEEPEST_LOOK);
    }

    #[test]
    fn turning_round_many_times_keeps_the_angle_small() {
        let mut controls = Controls::default();
        for _ in 0..10_000 {
            controls.mouse_moved(100.0, 0.0);
        }
        assert!(controls.intent().yaw.abs() <= PI);
    }

    #[test]
    fn keys_the_game_does_not_use_are_left_to_the_browser() {
        let mut controls = Controls::default();
        assert!(!controls.key_down("F5", false));
        assert!(!controls.key_down("Tab", false));
        assert!(controls.key_down("Space", false));
    }
}
