/// Turns uneven frame times into whole simulation steps of equal length.
///
/// The simulation gives the same result on every PC because its step never changes. When a frame
/// takes too long, the surplus time is dropped: the game slows down for a moment instead of
/// falling further and further behind.
#[derive(Debug, Clone)]
pub struct FixedStep {
    step: f64,
    max_steps: u32,
    pending: f64,
}

impl FixedStep {
    /// Runs `steps_per_second`, and at most `max_steps` in one frame.
    ///
    /// # Panics
    ///
    /// Panics if either argument is zero.
    #[must_use]
    pub fn new(steps_per_second: u32, max_steps: u32) -> Self {
        assert!(steps_per_second > 0, "steps_per_second must not be zero");
        assert!(max_steps > 0, "max_steps must not be zero");
        Self {
            step: 1.0 / f64::from(steps_per_second),
            max_steps,
            pending: 0.0,
        }
    }

    /// The length of one step, in seconds.
    #[must_use]
    pub fn step_seconds(&self) -> f64 {
        self.step
    }

    /// Adds the time since the last frame and returns how many steps to run now.
    pub fn advance(&mut self, frame_seconds: f64) -> u32 {
        // Browser clocks can stand still or jump, for example when a laptop wakes up.
        if frame_seconds.is_finite() && frame_seconds > 0.0 {
            self.pending += frame_seconds;
        }
        let limit = self.step * f64::from(self.max_steps);
        if self.pending >= limit {
            self.pending = 0.0;
            return self.max_steps;
        }
        let mut steps = 0;
        while self.pending >= self.step {
            self.pending -= self.step;
            steps += 1;
        }
        steps
    }

    /// How far the clock is between the last step and the next, from 0 to 1.
    /// Drawing uses it to blend the two, so motion looks smooth at any frame rate.
    #[must_use]
    pub fn blend(&self) -> f32 {
        (self.pending / self.step) as f32
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn steps_in_ten_seconds(frames_per_second: u32) -> u32 {
        let mut clock = FixedStep::new(60, 5);
        (0..frames_per_second * 10)
            .map(|_| clock.advance(1.0 / f64::from(frames_per_second)))
            .sum()
    }

    #[test]
    fn simulation_speed_does_not_depend_on_frame_rate() {
        for frames_per_second in [30, 60, 75, 144, 240] {
            let steps = steps_in_ten_seconds(frames_per_second);
            assert!(
                (599..=600).contains(&steps),
                "{steps} steps at {frames_per_second} FPS"
            );
        }
    }

    #[test]
    fn long_frame_is_capped_and_leaves_no_backlog() {
        let mut clock = FixedStep::new(60, 5);
        assert_eq!(clock.advance(3.0), 5);
        assert_eq!(clock.advance(0.0), 0);
    }

    #[test]
    fn bad_frame_times_are_ignored() {
        let mut clock = FixedStep::new(60, 5);
        for bad in [-1.0, f64::NAN, f64::INFINITY] {
            assert_eq!(clock.advance(bad), 0);
        }
        assert_eq!(clock.advance(0.02), 1);
    }

    #[test]
    fn blend_reports_the_leftover_part_of_a_step() {
        let mut clock = FixedStep::new(50, 5);
        assert_eq!(clock.advance(0.03), 1);
        assert!((clock.blend() - 0.5).abs() < 1e-4);
    }
}
