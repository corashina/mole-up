/// Shares of the full width and height to draw at, best first. The first has small shapes near the
/// player and the extras, and the second only the extras.
const SCALES: [f32; 7] = [1.0, 1.0, 1.0, 0.85, 0.7, 0.6, 0.5];
/// The first is not tried again once it was too much this often.
const TRIES: u32 = 2;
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
    /// How often the first level was too much.
    too_much: u32,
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
            too_much: 0,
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
        self.level <= 1
    }

    /// Whether there is time for grass, leaves and small parts of the houses near the player. They
    /// go first.
    #[must_use]
    pub fn shapes(&self) -> bool {
        self.level == 0
    }

    /// Lets the small shapes try again, because another fight may cost less.
    pub fn new_fight(&mut self) {
        self.too_much = 0;
    }

    fn best(&self) -> usize {
        usize::from(self.too_much >= TRIES)
    }

    /// How much time there is for work that no picture has to wait for, from 1 down to 0.
    #[must_use]
    pub fn spare(&self) -> f32 {
        1.0 - self.level as f32 / (SCALES.len() - 1) as f32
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
            if self.level > self.best() && self.smooth_for >= self.retry_after {
                self.level -= 1;
                self.smooth_for = 0.0;
                self.just_raised = true;
            }
        }
    }

    fn lower(&mut self, average: f64) {
        self.smooth_for = 0.0;
        self.too_much += u32::from(self.level == 0);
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
            self.level = self.best();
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
    fn slow_graphics_get_the_sharpest_picture_that_is_smooth() {
        let mut auto = AutoResolution::default();
        play(&mut auto, 5.0, 0.030, 0.004);
        // 30 ms at full size is 21.7 ms at 0.85 and 14.7 ms at 0.7.
        assert_eq!(auto.scale(), 0.7);
    }

    #[test]
    fn small_shapes_stay_away_once_they_were_too_much_twice() {
        let mut auto = AutoResolution::default();
        let mut times = 0;
        for _ in 0..600 {
            // Only the shapes are too much.
            let gpu = if auto.shapes() { 0.025 } else { 0.012 };
            let before = auto.shapes();
            play(&mut auto, 0.5, gpu, 0.004);
            times += u32::from(auto.shapes() && !before);
            assert!(auto.extras() && auto.scale() == 1.0);
        }
        assert!(!auto.shapes() && times <= 2, "{times}");
        auto.new_fight();
        play(&mut auto, 200.0, 0.012, 0.004);
        assert!(auto.shapes());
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
}
