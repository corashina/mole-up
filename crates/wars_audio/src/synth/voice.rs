//! Cartoon voices: the tune of speech without any words, so they need no translation.

use crate::dsp::{Biquad, Rng, SR, samples, silence};
use std::f32::consts::TAU;

/// Vowels as three resonances of the throat, in hertz.
pub(super) const AH: [f32; 3] = [730.0, 1090.0, 2440.0];
pub(super) const OO: [f32; 3] = [320.0, 870.0, 2240.0];
pub(super) const EH: [f32; 3] = [530.0, 1840.0, 2480.0];
pub(super) const EE: [f32; 3] = [290.0, 2250.0, 3000.0];
pub(super) const MM: [f32; 3] = [250.0, 1050.0, 2100.0];

pub(super) struct Syllable {
    length: f32,
    from: [f32; 3],
    to: [f32; 3],
    /// Pitch at the start and end, relative to the speaker.
    pitch: (f32, f32),
}

pub(super) const fn syllable(
    length: f32,
    from: [f32; 3],
    to: [f32; 3],
    pitch: (f32, f32),
) -> Syllable {
    Syllable {
        length,
        from,
        to,
        pitch,
    }
}

/// Cartoon mumbling: the tune of speech without any words, so it needs no translation.
pub(super) fn mumble(
    rng: &mut Rng,
    hz: f32,
    size: f32,
    breath: f32,
    words: &[Syllable],
) -> Vec<f32> {
    let gap = 0.025;
    let total: f32 = words.iter().map(|w| w.length + gap).sum();
    let mut b = silence(total + 0.08);
    let mut at = 0.0;
    let mut phase = 0.0_f32;
    for word in words {
        let mut throat = word.from.map(|f| Biquad::band_pass(f * size, 7.0));
        let start = samples(at);
        for (i, s) in b[start..].iter_mut().enumerate() {
            let t = i as f32 / SR;
            if t >= word.length {
                break;
            }
            let k = t / word.length;
            if i % 32 == 0 {
                for (f, (a, z)) in throat.iter_mut().zip(word.from.iter().zip(word.to)) {
                    f.set_band_pass((a + (z - a) * k) * size, 7.0);
                }
            }
            let wobble = 1.0 + 0.015 * (TAU * 5.5 * t).sin();
            let pitch = hz * (word.pitch.0 + (word.pitch.1 - word.pitch.0) * k) * wobble;
            phase = (phase + pitch / SR).fract();
            // Rounded saw: close to what vocal cords make.
            let cords = (1.0 - phase).powi(2) * 2.0 - 0.66 + rng.noise() * breath;
            let env = (t / 0.018).min(1.0) * ((word.length - t) / 0.05).min(1.0);
            let mut v = 0.0;
            for (f, g) in throat.iter_mut().zip([1.0, 0.7, 0.4]) {
                v += f.tick(cords) * g;
            }
            *s += (v * 1.6 + cords * 0.05) * env;
        }
        at += word.length + gap;
    }
    b
}
