//! Small signal-processing toolbox that every sound in the game is built from.
//!
//! All of it is mono `f32` at [`SAMPLE_RATE`]. Nothing here is real-time code: sounds are
//! rendered once at start-up and then played back by the platform's own mixer.

use std::f32::consts::TAU;

/// Sample rate of every generated sound. 32 kHz keeps everything up to 16 kHz, costs about a
/// quarter less memory and start-up time than 44.1 kHz, and browsers resample it for free.
pub const SAMPLE_RATE: u32 = 32_000;

/// [`SAMPLE_RATE`] as a float.
pub const SR: f32 = SAMPLE_RATE as f32;

/// Number of samples in `seconds`.
#[must_use]
pub fn samples(seconds: f32) -> usize {
    (seconds.max(0.0) * SR) as usize
}

/// A silent buffer that lasts `seconds`.
#[must_use]
pub fn silence(seconds: f32) -> Vec<f32> {
    vec![0.0; samples(seconds)]
}

/// Frequency in hertz of a MIDI note number. Fractions are allowed. 69 is A4, 440 Hz.
#[must_use]
pub fn midi_hz(note: f32) -> f32 {
    440.0 * ((note - 69.0) / 12.0).exp2()
}

/// Decibels to linear gain.
#[must_use]
pub fn db(decibels: f32) -> f32 {
    10.0_f32.powf(decibels / 20.0)
}

/// Seeded random numbers (xorshift). The same seed always gives the same sound.
#[derive(Clone, Debug)]
pub struct Rng(u32);

impl Rng {
    /// A generator for `seed`. Nearby seeds give unrelated sequences.
    #[must_use]
    pub fn new(seed: u32) -> Self {
        let mut x = seed.wrapping_add(0x9E37_79B9);
        x = (x ^ (x >> 16)).wrapping_mul(0x85EB_CA6B);
        x = (x ^ (x >> 13)).wrapping_mul(0xC2B2_AE35);
        Self((x ^ (x >> 16)) | 1)
    }

    /// Next raw 32-bit value.
    pub fn next_u32(&mut self) -> u32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        self.0
    }

    /// Uniform in `0.0..1.0`.
    pub fn unit(&mut self) -> f32 {
        (self.next_u32() >> 8) as f32 / 16_777_216.0
    }

    /// Uniform between `low` and `high`.
    pub fn range(&mut self, low: f32, high: f32) -> f32 {
        low + (high - low) * self.unit()
    }

    /// White noise sample in `-1.0..1.0`.
    pub fn noise(&mut self) -> f32 {
        self.unit() * 2.0 - 1.0
    }

    /// Uniform integer in `0..count`. Returns 0 for an empty range.
    pub fn below(&mut self, count: usize) -> usize {
        if count == 0 {
            0
        } else {
            self.next_u32() as usize % count
        }
    }

    /// True with the given probability.
    pub fn chance(&mut self, probability: f32) -> bool {
        self.unit() < probability
    }
}

/// Second-order filter (RBJ cookbook).
#[derive(Clone, Copy, Debug, Default)]
pub struct Biquad {
    b0: f32,
    b1: f32,
    b2: f32,
    a1: f32,
    a2: f32,
    z1: f32,
    z2: f32,
}

impl Biquad {
    fn design(hz: f32, q: f32) -> (f32, f32) {
        let w = TAU * hz.clamp(10.0, SR * 0.49) / SR;
        (w.cos(), w.sin() / (2.0 * q.max(0.05)))
    }

    /// Low-pass filter. A `q` of 0.707 is flat; higher values ring.
    #[must_use]
    pub fn low_pass(hz: f32, q: f32) -> Self {
        let mut f = Self::default();
        f.set_low_pass(hz, q);
        f
    }

    /// High-pass filter.
    #[must_use]
    pub fn high_pass(hz: f32, q: f32) -> Self {
        let (cos, alpha) = Self::design(hz, q);
        let a0 = 1.0 + alpha;
        Self {
            b0: (1.0 + cos) / 2.0 / a0,
            b1: -(1.0 + cos) / a0,
            b2: (1.0 + cos) / 2.0 / a0,
            a1: -2.0 * cos / a0,
            a2: (1.0 - alpha) / a0,
            ..Self::default()
        }
    }

    /// Band-pass filter with unit gain at its centre.
    #[must_use]
    pub fn band_pass(hz: f32, q: f32) -> Self {
        let mut f = Self::default();
        f.set_band_pass(hz, q);
        f
    }

    /// Moves a low-pass filter without clearing its memory, for sweeps.
    pub fn set_low_pass(&mut self, hz: f32, q: f32) {
        let (cos, alpha) = Self::design(hz, q);
        let a0 = 1.0 + alpha;
        self.b0 = (1.0 - cos) / 2.0 / a0;
        self.b1 = (1.0 - cos) / a0;
        self.b2 = self.b0;
        self.a1 = -2.0 * cos / a0;
        self.a2 = (1.0 - alpha) / a0;
    }

    /// Moves a band-pass filter without clearing its memory, for sweeps.
    pub fn set_band_pass(&mut self, hz: f32, q: f32) {
        let (cos, alpha) = Self::design(hz, q);
        let a0 = 1.0 + alpha;
        self.b0 = alpha / a0;
        self.b1 = 0.0;
        self.b2 = -alpha / a0;
        self.a1 = -2.0 * cos / a0;
        self.a2 = (1.0 - alpha) / a0;
    }

    /// Filters one sample.
    pub fn tick(&mut self, x: f32) -> f32 {
        let y = self.b0 * x + self.z1;
        self.z1 = self.b1 * x - self.a1 * y + self.z2;
        self.z2 = self.b2 * x - self.a2 * y;
        y
    }

    /// Filters a whole buffer in place.
    pub fn run(mut self, buffer: &mut [f32]) {
        for s in buffer {
            *s = self.tick(*s);
        }
    }
}

/// Attack then exponential decay. `t` is the time since the start; `decay` is the time to fall
/// by 60 dB.
#[must_use]
pub fn hit(t: f32, attack: f32, decay: f32) -> f32 {
    if t < 0.0 {
        0.0
    } else if t < attack {
        t / attack
    } else {
        (-6.9 * (t - attack) / decay.max(0.001)).exp()
    }
}

/// Smooth bump: 0 at both ends of `0..length`, 1 in the middle.
#[must_use]
pub fn swell(t: f32, length: f32) -> f32 {
    if t <= 0.0 || t >= length {
        0.0
    } else {
        let s = (std::f32::consts::PI * t / length).sin();
        s * s
    }
}

/// Soft clipping. Quiet signals pass through, loud ones round off instead of crackling.
#[must_use]
pub fn soft(x: f32) -> f32 {
    x.tanh()
}

/// Adds `source` into `target` starting at `at` seconds. Anything past the end is dropped.
pub fn mix(target: &mut [f32], source: &[f32], at: f32, gain: f32) {
    let start = samples(at);
    if start < target.len() {
        for (t, s) in target[start..].iter_mut().zip(source) {
            *t += s * gain;
        }
    }
}

/// One ringing mode of a struck object.
#[derive(Clone, Copy, Debug)]
pub struct Mode {
    /// Frequency in hertz.
    pub hz: f32,
    /// Seconds to fall by 60 dB.
    pub decay: f32,
    /// Relative loudness.
    pub gain: f32,
}

/// Adds a struck object: a sum of decaying sines, starting at `at` seconds.
pub fn strike(target: &mut [f32], at: f32, modes: &[Mode], gain: f32) {
    let start = samples(at);
    if start >= target.len() {
        return;
    }
    for mode in modes {
        if mode.hz >= SR * 0.47 {
            continue;
        }
        // Rotating a 2D vector is a cheap, stable sine.
        let (sin, cos) = (TAU * mode.hz / SR).sin_cos();
        let shrink = (-6.9 / (mode.decay.max(0.002) * SR)).exp();
        let (mut x, mut y) = (mode.gain * gain, 0.0_f32);
        let len = samples(mode.decay * 1.2).min(target.len() - start);
        for s in &mut target[start..start + len] {
            *s += y;
            let nx = (x * cos - y * sin) * shrink;
            y = (x * sin + y * cos) * shrink;
            x = nx;
        }
    }
}

/// Adds a sine that glides from `from_hz` to `to_hz` and dies away: the body of a thud.
pub fn thump(target: &mut [f32], at: f32, from_hz: f32, to_hz: f32, decay: f32, gain: f32) {
    let start = samples(at);
    if start >= target.len() {
        return;
    }
    let mut phase = 0.0_f32;
    for (i, s) in target[start..].iter_mut().enumerate() {
        let t = i as f32 / SR;
        if t > decay * 1.2 {
            break;
        }
        let hz = to_hz + (from_hz - to_hz) * (-t * 9.0 / decay).exp();
        phase = (phase + hz / SR).fract();
        *s += (TAU * phase).sin() * hit(t, 0.002, decay) * gain;
    }
}

/// Adds a burst of filtered noise that starts at `at` seconds.
pub fn puff(
    target: &mut [f32],
    rng: &mut Rng,
    at: f32,
    mut filter: Biquad,
    attack: f32,
    decay: f32,
    gain: f32,
) {
    let start = samples(at);
    if start >= target.len() {
        return;
    }
    for (i, s) in target[start..].iter_mut().enumerate() {
        let t = i as f32 / SR;
        if t > attack + decay * 1.2 {
            break;
        }
        *s += filter.tick(rng.noise()) * hit(t, attack, decay) * gain;
    }
}

/// Scales a buffer so its loudest sample is `peak`. Silence stays silent.
pub fn normalize(buffer: &mut [f32], peak: f32) {
    let max = buffer.iter().fold(0.0_f32, |m, s| m.max(s.abs()));
    if max > 1e-6 {
        let k = peak / max;
        buffer.iter_mut().for_each(|s| *s *= k);
    }
}

/// Fades the last `seconds` of a buffer to zero, so that it never ends in a click.
pub fn fade_out(buffer: &mut [f32], seconds: f32) {
    let n = samples(seconds).min(buffer.len());
    let start = buffer.len() - n;
    for (i, s) in buffer[start..].iter_mut().enumerate() {
        *s *= 1.0 - (i + 1) as f32 / n as f32;
    }
}

/// Turns a buffer into a seamless loop by cross-fading its last `seconds` into its start. The
/// result is that much shorter.
#[must_use]
pub fn make_loop(mut buffer: Vec<f32>, seconds: f32) -> Vec<f32> {
    let n = samples(seconds).min(buffer.len() / 2);
    let body = buffer.len() - n;
    for i in 0..n {
        let k = i as f32 / n as f32;
        // Equal power, because the two ends are unrelated noise.
        let (tail, head) = (buffer[body + i], buffer[i]);
        buffer[i] = head * k.sqrt() + tail * (1.0 - k).sqrt();
    }
    buffer.truncate(body);
    buffer
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rms(b: &[f32]) -> f32 {
        (b.iter().map(|s| s * s).sum::<f32>() / b.len() as f32).sqrt()
    }

    #[test]
    fn low_pass_removes_highs_and_keeps_lows() {
        let tone = |hz: f32| -> Vec<f32> {
            (0..SAMPLE_RATE)
                .map(|i| (TAU * hz * i as f32 / SR).sin())
                .collect()
        };
        let (mut low, mut high) = (tone(100.0), tone(8000.0));
        Biquad::low_pass(500.0, 0.707).run(&mut low);
        Biquad::low_pass(500.0, 0.707).run(&mut high);
        assert!(rms(&low) > 0.65);
        assert!(rms(&high) < 0.01);
    }

    #[test]
    fn random_numbers_repeat_and_stay_in_range() {
        let (mut a, mut b) = (Rng::new(7), Rng::new(7));
        for _ in 0..10_000 {
            let v = a.unit();
            assert_eq!(v, b.unit());
            assert!((0.0..1.0).contains(&v));
        }
    }

    #[test]
    fn loops_join_without_a_click() {
        let mut rng = Rng::new(1);
        let mut noise = silence(2.0);
        let mut f = Biquad::low_pass(200.0, 0.707);
        noise.iter_mut().for_each(|s| *s = f.tick(rng.noise()));
        let step = noise
            .windows(2)
            .map(|w| (w[1] - w[0]).abs())
            .fold(0.0, f32::max);
        let looped = make_loop(noise, 0.3);
        let seam = (looped[0] - looped[looped.len() - 1]).abs();
        assert!(
            seam <= step * 1.5,
            "seam {seam}, largest normal step {step}"
        );
    }
}
