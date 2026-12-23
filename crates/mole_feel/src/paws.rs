//! The rhythm of the mole's own paws, so that they move together with the soil and the sound.

/// Seconds of `Action::Work` between a scoop of one hand and one of the other.
const SCOOP: f32 = 0.45;
/// The first scoop bites this far into the animation.
const BITE: f32 = 0.34;
/// A new dig starts just before a bite, so the paws answer the mouse at once.
const START: f32 = 0.24;
/// The simulation scrapes about every 0.167 s, and each paw takes every second scrape.
const PACE: f32 = SCOOP / 0.333;
/// `Action::Walk` takes this long for both paws, during which the mole gets this far.
const PADDLE: f32 = 0.72;
const PADDLE_METRES: f32 = 1.3;

/// What the renderer needs to pose the paws.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Paws {
    /// Whether the mole digs.
    pub digging: bool,
    /// Seconds into `Action::Work`.
    pub scoop: f32,
    /// 0 stands still, 1 paddles along at full strength.
    pub walking: f32,
    /// Seconds into `Action::Walk`.
    pub stride: f32,
}

impl Paws {
    /// Moves on by one step in which the mole went some `metres` at some speed.
    pub(crate) fn step(&mut self, digging: bool, metres: f32, seconds: f32) {
        if digging && !self.digging {
            // Keep the hand whose turn it is.
            self.scoop = (self.scoop / SCOOP).floor() * SCOOP + START;
        }
        self.digging = digging;
        if digging {
            self.scoop = (self.scoop + PACE * seconds) % (2.0 * SCOOP);
        }
        let pace = (metres / seconds / 3.0).min(1.0);
        let wanted = if digging || pace < 0.1 { 0.0 } else { pace };
        self.walking += (wanted - self.walking) * 0.15;
        self.stride = (self.stride + metres * PADDLE / PADDLE_METRES) % PADDLE;
    }

    /// Whether this scrape is the bite of a paw. The other scrapes are soil that crumbles after.
    pub(crate) fn scrape(&mut self) -> bool {
        // From -0.5, long before the bite, to 0.5, long after it.
        let late = ((self.scoop - BITE) / SCOOP + 0.5).rem_euclid(1.0) - 0.5;
        let bites = late.abs() <= 0.25;
        if bites {
            // Pull the paws towards the sound without a visible jump.
            self.scoop = (self.scoop - 0.4 * late * SCOOP).rem_euclid(2.0 * SCOOP);
        }
        bites
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const STEP: f32 = 1.0 / 60.0;

    #[test]
    fn every_second_scrape_is_a_bite() {
        let mut paws = Paws::default();
        let mut bites = Vec::new();
        for step in 0..200 {
            paws.step(true, 0.03, STEP);
            if step % 10 == 0 {
                bites.push(paws.scrape());
            }
        }
        assert!(bites[0], "the first scrape answers the mouse");
        for pair in bites[2..].windows(2) {
            assert_ne!(pair[0], pair[1], "{bites:?}");
        }
    }

    #[test]
    fn paws_paddle_only_while_the_mole_moves_without_digging() {
        let mut paws = Paws::default();
        for _ in 0..60 {
            paws.step(false, 3.4 * STEP, STEP);
        }
        assert!(paws.walking > 0.95);
        for _ in 0..60 {
            paws.step(true, 2.3 * STEP, STEP);
        }
        assert!(paws.walking < 0.01);
    }
}
