/// Speed of a rock that is thrown at once, and after the full wait, in metres per second.
const SLOWEST: f32 = 6.0;
const FASTEST: f32 = 15.5;
/// Seconds of holding the button until the throw has full power.
const FULL_AFTER: f32 = 0.9;
/// Seconds before the next throw can start.
const PAUSE: f32 = 0.35;

/// Throws rocks: hold the button for more power, let go to throw.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Arm {
    held: f32,
    pause: f32,
}

impl Arm {
    /// Call it once in every step. Returns the speed of the rock when one is thrown.
    pub fn step(&mut self, hold: bool, seconds: f32) -> Option<f32> {
        self.pause = (self.pause - seconds).max(0.0);
        if hold {
            if self.pause <= 0.0 {
                self.held += seconds;
            }
            return None;
        }
        if self.held <= 0.0 {
            return None;
        }
        let speed = SLOWEST + (FASTEST - SLOWEST) * self.power();
        self.let_go();
        Some(speed)
    }

    /// Forgets the throw, for example when the person falls over.
    pub fn let_go(&mut self) {
        self.held = 0.0;
        self.pause = PAUSE;
    }

    /// Power gathered so far, from 0 to 1.
    #[must_use]
    pub fn power(&self) -> f32 {
        (self.held / FULL_AFTER).min(1.0)
    }
}
