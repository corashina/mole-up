/// Shares of the full width and height to draw at, best first. Only the first one has the extras.
const SCALES: [f32; 6] = [1.0, 1.0, 0.85, 0.7, 0.6, 0.5];
/// Frames are judged by their average over this many seconds.
const WINDOW: f64 = 0.5;
/// A little slower than 60 FPS, so normal unevenness does not count as slow.
const SLOW_FRAME: f64 = 1.0 / 55.0;
/// Share of the frame time that lowering must save to be worth the blur.
const WORTHWHILE: f64 = 0.1;
/// Longer frames are a hidden tab or a pause, not slow drawing.
const LONGEST_FRAME: f64 = 0.25;
/// Seconds of smooth play before a sharper picture is tried again.
const FIRST_RETRY: f64 = 10.0;
const LONGEST_RETRY: f64 = 160.0;
/// Seconds to leave the resolution alone after lowering it did not help.
const GIVE_UP: f64 = 60.0;

/// Draws at a lower resolution when the PC cannot keep up, and goes back when it can.
///
/// If a lower resolution does not make frames faster, drawing was not the cause. It then returns to
/// the full picture instead of blurring it for nothing.
#[derive(Debug, Clone)]
pub struct AutoResolution {
    level: usize,
    time: f64,
    frames: u32,
    /// The average frame before the first step down, while still looking for a fast enough level.
    slow_at_full: Option<f64>,
    smooth_for: f64,
    retry_after: f64,
    resting: f64,
    just_raised: bool,
}

impl Default for AutoResolution {
    fn default() -> Self {
        Self {
            level: 0,
            time: 0.0,
            frames: 0,
            slow_at_full: None,
            smooth_for: 0.0,
            retry_after: FIRST_RETRY,
            resting: 0.0,
            just_raised: false,
        }
    }
}

impl AutoResolution {
    /// The share of the full width and height to draw at now.
    #[must_use]
    pub fn scale(&self) -> f32 {
        SCALES[self.level]
    }

    /// Whether there is time for effects that only make the picture richer. They go before the
    /// picture gets less sharp.
    #[must_use]
    pub fn extras(&self) -> bool {
        self.level == 0
    }

    /// Adds the time since the last frame. `simulation` is the part of it that the
    /// simulation took. If that alone makes a frame slow, a smaller picture would not help.
    pub fn frame(&mut self, seconds: f64, simulation: f64) {
        if !(0.0..LONGEST_FRAME).contains(&seconds) || simulation > SLOW_FRAME {
            return;
        }
        self.time += seconds;
        self.frames += 1;
        if self.time >= WINDOW {
            let average = self.time / f64::from(self.frames);
            let window = self.time;
            self.time = 0.0;
            self.frames = 0;
            self.judge(average, window);
        }
    }

    fn judge(&mut self, average: f64, window: f64) {
        if self.resting > 0.0 {
            self.resting -= window;
        } else if average > SLOW_FRAME {
            self.lower(average);
        } else {
            self.slow_at_full = None;
            self.just_raised = false;
            self.smooth_for += window;
            if self.level > 0 && self.smooth_for >= self.retry_after {
                self.level -= 1;
                self.smooth_for = 0.0;
                self.just_raised = true;
            }
        }
    }

    fn lower(&mut self, average: f64) {
        self.smooth_for = 0.0;
        if self.just_raised {
            // The sharper picture was too much. Wait longer before the next try.
            self.just_raised = false;
            self.level += 1;
            self.retry_after = (self.retry_after * 2.0).min(LONGEST_RETRY);
            return;
        }
        let before = *self.slow_at_full.get_or_insert(average);
        if self.level + 1 < SCALES.len() {
            self.level += 1;
        } else if average > before * (1.0 - WORTHWHILE) {
            self.level = 0;
            self.slow_at_full = None;
            self.resting = GIVE_UP;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Plays on a PC whose drawing takes `gpu` seconds at full size and whose own work takes `cpu`.
    fn play(auto: &mut AutoResolution, seconds: f64, gpu: f64, cpu: f64) {
        let mut time = 0.0;
        while time < seconds {
            let scale = f64::from(auto.scale());
            let frame = (gpu * scale * scale).max(cpu).max(1.0 / 60.0);
            auto.frame(frame, cpu);
            time += frame;
        }
    }

    #[test]
    fn fast_pc_keeps_the_full_picture() {
        let mut auto = AutoResolution::default();
        play(&mut auto, 60.0, 0.010, 0.004);
        assert_eq!(auto.scale(), 1.0);
    }

    #[test]
    fn slow_graphics_get_the_sharpest_picture_that_is_smooth() {
        let mut auto = AutoResolution::default();
        play(&mut auto, 5.0, 0.030, 0.004);
        // 30 ms at full size is 21.7 ms at 0.85 and 14.7 ms at 0.7.
        assert_eq!(auto.scale(), 0.7);
    }

    #[test]
    fn slow_processor_does_not_blur_the_picture() {
        let mut auto = AutoResolution::default();
        play(&mut auto, 5.0, 0.008, 0.030);
        assert_eq!(auto.scale(), 1.0);
        play(&mut auto, 30.0, 0.008, 0.030);
        assert_eq!(auto.scale(), 1.0, "it must not keep trying");
    }

    #[test]
    fn a_heavy_collapse_does_not_blur_the_picture_even_for_a_moment() {
        let mut auto = AutoResolution::default();
        let mut time = 0.0;
        while time < 5.0 {
            auto.frame(0.030, 0.026);
            assert_eq!(auto.scale(), 1.0);
            time += 0.030;
        }
    }

    #[test]
    fn waiting_for_something_else_does_not_blur_the_picture_for_long() {
        let mut auto = AutoResolution::default();
        for _ in 0..1000 {
            auto.frame(0.030, 0.002);
        }
        assert_eq!(auto.scale(), 1.0);
    }

    #[test]
    fn full_picture_returns_after_a_heavy_moment() {
        let mut auto = AutoResolution::default();
        play(&mut auto, 3.0, 0.030, 0.004);
        assert!(auto.scale() < 1.0);
        play(&mut auto, 60.0, 0.010, 0.004);
        assert_eq!(auto.scale(), 1.0);
    }

    #[test]
    fn steady_load_does_not_make_the_picture_flicker() {
        let mut auto = AutoResolution::default();
        let mut changes = 0;
        let mut last = auto.scale();
        for _ in 0..600 {
            play(&mut auto, 0.5, 0.030, 0.004);
            changes += u32::from(auto.scale() != last);
            last = auto.scale();
        }
        assert!(changes <= 14, "{changes} changes in five minutes");
    }

    #[test]
    fn hidden_tab_changes_nothing() {
        let mut auto = AutoResolution::default();
        for _ in 0..100 {
            auto.frame(1.0, 0.0);
            auto.frame(f64::NAN, 0.0);
        }
        assert_eq!(auto.scale(), 1.0);
    }
}
