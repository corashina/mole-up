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

#[cfg(test)]
mod tests {
    use super::*;

    const STEP: f32 = 1.0 / 60.0;

    fn throw(arm: &mut Arm, steps: u32) -> Option<f32> {
        for _ in 0..steps {
            assert_eq!(arm.step(true, STEP), None);
        }
        arm.step(false, STEP)
    }

    #[test]
    fn a_longer_hold_throws_faster() {
        let mut arm = Arm::default();
        assert_eq!(arm.step(false, STEP), None);
        let quick = throw(&mut arm, 1).expect("a throw");
        assert!((SLOWEST..SLOWEST + 0.5).contains(&quick), "{quick}");
        assert_eq!(throw(&mut Arm::default(), 120), Some(FASTEST));
    }

    #[test]
    fn there_is_a_pause_after_a_throw() {
        let mut arm = Arm::default();
        throw(&mut arm, 10);
        assert_eq!(throw(&mut arm, 10), None);
        assert!(throw(&mut arm, 20).is_some());
    }

    #[test]
    fn a_dropped_rock_is_not_thrown() {
        let mut arm = Arm::default();
        arm.step(true, STEP);
        arm.let_go();
        assert_eq!(arm.step(false, STEP), None);
    }
}
