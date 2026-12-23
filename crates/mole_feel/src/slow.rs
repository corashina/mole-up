//! Slow motion while a large part of the house falls and the player can see it.

/// Speed of the world at the slowest.
const SLOWEST: f32 = 0.35;
/// Seconds of the player's time that it stays slow, and that it then takes to speed up again.
const HOLD: f32 = 0.9;
const RELEASE: f32 = 0.7;
/// Rooms often fall one after the other. Only the first one in this many seconds slows the world.
const REST: f32 = 15.0;

#[derive(Clone, Copy, Debug)]
pub struct Slow {
    /// Player's seconds since it began.
    since: f32,
}

impl Default for Slow {
    fn default() -> Self {
        Self { since: REST }
    }
}

impl Slow {
    pub fn begin(&mut self) {
        if self.since >= REST {
            self.since = 0.0;
        }
    }

    pub fn update(&mut self, dt: f32) {
        self.since += dt;
    }

    /// Speed of the world, where 1 is normal.
    pub fn pace(&self) -> f32 {
        let back = ((self.since - HOLD) / RELEASE).clamp(0.0, 1.0);
        let eased = back * back * (3.0 - 2.0 * back);
        SLOWEST + (1.0 - SLOWEST) * eased
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_world_slows_down_once_and_always_speeds_up_again() {
        let mut slow = Slow::default();
        assert_eq!(slow.pace(), 1.0);
        slow.begin();
        assert_eq!(slow.pace(), SLOWEST);
        // More parts fall while it is slow.
        for _ in 0..120 {
            slow.begin();
            slow.update(1.0 / 60.0);
        }
        assert_eq!(slow.pace(), 1.0);
        for _ in 0..840 {
            slow.update(1.0 / 60.0);
        }
        slow.begin();
        assert_eq!(slow.pace(), SLOWEST);
    }
}
