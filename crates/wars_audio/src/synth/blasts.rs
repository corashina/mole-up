//! What goes off, one sound for each kind. The thing that lands is heard at the same moment and has
//! the crash already, so these leave it out and only say what was inside.

use super::fight::{bubble, mode};
use super::house;
use super::loops::air;
use super::voice::{AH, EE, EH, mumble, syllable};
use crate::dsp::*;
use std::f32::consts::TAU;

/// A gnome comes apart in the air: a cork, and somebody very small who enjoys it.
pub fn pop(rng: &mut Rng) -> Vec<f32> {
    let mut b = silence(0.75);
    // A cork glides up, and everything that breaks glides down.
    let (mut phase, low) = (0.0_f32, rng.range(330.0, 400.0));
    for (i, s) in b.iter_mut().enumerate().take(samples(0.09)) {
        let t = i as f32 / SR;
        phase = (phase + low * (1.0 + 26.0 * t) / SR).fract();
        *s = (TAU * phase).sin() * hit(t, 0.001, 0.07) * 1.6;
    }
    puff(
        &mut b,
        rng,
        0.0,
        Biquad::band_pass(1500.0, 0.8),
        0.0005,
        0.025,
        1.2,
    );
    let mut giggle = Vec::new();
    for i in 0..5 {
        let top = 1.25 - 0.07 * i as f32 + rng.range(-0.04, 0.04);
        giggle.push(syllable(0.062, EE, EH, (top, top * 0.86)));
    }
    let giggle = mumble(rng, 560.0, 1.55, 0.2, &giggle);
    mix(&mut b, &giggle, 0.13, 0.55);
    b
}

/// A little gnome goes off: a small, high firecracker. Several of them come within a second.
pub fn little_gnome(rng: &mut Rng) -> Vec<f32> {
    let mut b = silence(0.32);
    let hz = rng.range(2300.0, 3000.0);
    puff(
        &mut b,
        rng,
        0.0,
        Biquad::band_pass(hz, 0.6),
        0.0004,
        0.05,
        2.2,
    );
    thump(&mut b, 0.0, 950.0, 260.0, 0.07, 1.0);
    // Paper and clay. Crumbs that land later are smaller.
    for _ in 0..7 {
        let k = rng.unit();
        puff(
            &mut b,
            rng,
            0.04 + 0.22 * k,
            Biquad::band_pass(3200.0 + 3400.0 * k, 2.5),
            0.0004,
            0.009,
            0.6 * (1.1 - k),
        );
    }
    b
}

/// The bowling ball goes off, and ten pins fall over.
pub fn strike_out(rng: &mut Rng) -> Vec<f32> {
    let mut b = silence(1.45);
    thump(&mut b, 0.0, 330.0, 52.0, 0.42, 1.7);
    puff(
        &mut b,
        rng,
        0.0,
        Biquad::low_pass(1900.0, 0.6),
        0.0006,
        0.26,
        1.9,
    );
    // The first pins fly together, and the last ones only fall over.
    let mut at = 0.05;
    for i in 0..10 {
        let k = i as f32 / 10.0;
        let hz = rng.range(780.0, 1250.0);
        let wood = [
            mode(hz, 0.11, 1.0),
            mode(hz * 2.63, 0.06, 0.6),
            mode(hz * 4.9, 0.03, 0.35),
        ];
        strike(&mut b, at, &wood, 1.1 - 0.55 * k);
        // It knocks once more as it rolls.
        strike(&mut b, at + rng.range(0.09, 0.17), &wood, 0.35 * (1.1 - k));
        at += 0.025 + 0.13 * k * k + rng.range(0.0, 0.035);
    }
    b.iter_mut().for_each(|s| *s = soft(*s));
    fade_out(&mut b, 0.1);
    b
}

/// A deep gong. The strike is soft, and the shimmer above it comes only after a moment.
pub fn gong(rng: &mut Rng) -> Vec<f32> {
    let mut b = silence(1.5);
    let hz = rng.range(128.0, 138.0);
    let low = [
        mode(hz, 1.9, 0.9),
        // Two that are nearly the same beat against each other: "wowowow".
        mode(hz * 1.52, 1.7, 0.8),
        mode(hz * 1.555, 1.7, 0.7),
        mode(hz * 2.33, 1.4, 0.7),
    ];
    let high = [
        mode(hz * 3.41, 1.3, 0.8),
        mode(hz * 3.47, 1.3, 0.75),
        mode(hz * 5.18, 1.1, 0.7),
        mode(hz * 7.36, 0.9, 0.55),
        mode(hz * 9.9, 0.7, 0.4),
    ];
    let mut shimmer = silence(1.5);
    strike(&mut shimmer, 0.0, &high, 1.0);
    for (i, s) in shimmer.iter_mut().enumerate() {
        *s *= (i as f32 / SR / 0.13).min(1.0);
    }
    strike(&mut b, 0.0, &low, 0.8);
    mix(&mut b, &shimmer, 0.0, 1.0);
    puff(
        &mut b,
        rng,
        0.0,
        Biquad::band_pass(420.0, 0.8),
        0.002,
        0.05,
        1.2,
    );
    fade_out(&mut b, 0.5);
    b
}

/// A flower pot full of pollen: a soft poof, and a sneeze.
pub fn pollen(rng: &mut Rng) -> Vec<f32> {
    let mut b = silence(1.2);
    puff(
        &mut b,
        rng,
        0.0,
        Biquad::band_pass(620.0, 0.5),
        0.014,
        0.3,
        1.5,
    );
    puff(
        &mut b,
        rng,
        0.02,
        Biquad::band_pass(2600.0, 0.6),
        0.05,
        0.35,
        0.5,
    );
    let hz = rng.range(290.0, 330.0);
    let words = [
        syllable(0.17, EH, AH, (0.85, 1.25)),
        syllable(0.05, EE, EE, (1.75, 1.6)),
    ];
    let voice = mumble(rng, hz, 1.25, 0.25, &words);
    mix(&mut b, &voice, 0.42, 0.75);
    // "Tshoo!"
    puff(
        &mut b,
        rng,
        0.61,
        Biquad::band_pass(3300.0, 0.9),
        0.012,
        0.17,
        1.4,
    );
    let end = mumble(rng, hz, 1.25, 0.4, &[syllable(0.16, EE, AH, (1.6, 0.8))]);
    mix(&mut b, &end, 0.68, 0.7);
    b
}

/// The ground shakes: a very low push, and everything on the shelves rattles.
pub fn thud(rng: &mut Rng) -> Vec<f32> {
    let mut b = silence(1.2);
    thump(&mut b, 0.0, 150.0, 46.0, 0.7, 1.0);
    let mut soil = Biquad::low_pass(330.0, 0.8);
    for (i, s) in b.iter_mut().enumerate() {
        let t = i as f32 / SR;
        let shakes = 0.55 + 0.45 * (TAU * 13.0 * t).cos();
        *s += soil.tick(rng.noise()) * hit(t, 0.006, 1.1) * shakes * 2.6;
    }
    // Small speakers play only this part.
    for i in 0..12 {
        let k = i as f32 / 12.0;
        let hz = rng.range(520.0, 1400.0);
        strike(
            &mut b,
            0.03 + i as f32 / 13.0,
            &[mode(hz, 0.05, 1.0), mode(hz * 2.7, 0.03, 0.5)],
            0.95 * (1.0 - k).powf(1.2),
        );
    }
    b.iter_mut().for_each(|s| *s = soft(*s));
    fade_out(&mut b, 0.15);
    b
}

/// The last chord of a piano, very serious and with one wrong note. The crash of the piano is every
/// string at once, so this one is played properly: from the lowest key to the highest.
pub fn chord(rng: &mut Rng) -> Vec<f32> {
    let mut b = silence(1.5);
    for (i, note) in [36.0, 43.0, 48.0, 51.0, 55.0, 60.0, 63.0, 66.0]
        .into_iter()
        .enumerate()
    {
        let at = 0.028 * i as f32;
        let decay = 2.4 - 0.15 * i as f32;
        // Two strings for each key, and they do not agree any more.
        for bend in [-1.0, 1.0] {
            let hz = midi_hz(note + bend * rng.range(0.06, 0.16));
            let modes = [
                mode(hz, decay, 0.3),
                mode(hz * 2.0, decay * 0.75, 0.24),
                mode(hz * 3.01, decay * 0.55, 0.17),
                mode(hz * 4.03, decay * 0.4, 0.11),
                mode(hz * 6.08, decay * 0.25, 0.07),
            ];
            strike(&mut b, at, &modes, 1.0);
        }
        // The hammer.
        strike(&mut b, at, &[mode(1100.0, 0.02, 0.35)], 1.0);
    }
    // One string gives up.
    let (mut phase, top) = (0.0_f32, rng.range(780.0, 900.0));
    let start = samples(0.8);
    for (i, s) in b[start..].iter_mut().enumerate() {
        let t = i as f32 / SR;
        phase = (phase + top * (0.45 + 0.55 * (-t * 7.0).exp()) / SR).fract();
        let string = (TAU * phase).sin() + 0.4 * (TAU * 2.0 * phase).sin();
        *s += string * hit(t, 0.001, 0.4) * 0.6;
    }
    b.iter_mut().for_each(|s| *s = soft(*s * 0.8));
    fade_out(&mut b, 0.5);
    b
}

/// A bathtub full of water arrives: "spa-LOOSH", and then it rains.
pub fn splash(rng: &mut Rng) -> Vec<f32> {
    let mut b = silence(1.4);
    thump(&mut b, 0.0, 240.0, 70.0, 0.2, 1.0);
    let mut wave = Biquad::band_pass(500.0, 0.6);
    for (i, s) in b.iter_mut().enumerate() {
        let t = i as f32 / SR;
        if i % 32 == 0 {
            // It opens as the water rises, and closes as it falls back.
            wave.set_band_pass(450.0 + 1900.0 * swell(t + 0.05, 0.6), 0.6);
        }
        let body = hit(t, 0.004, 0.3) + 0.9 * hit(t - 0.09, 0.07, 0.75);
        *s += wave.tick(rng.noise()) * body * 1.8;
    }
    for _ in 0..46 {
        let k = rng.unit();
        bubble(
            &mut b,
            0.12 + 1.15 * k,
            rng.range(450.0, 1900.0),
            0.045,
            rng.range(0.2, 0.6) * (1.15 - k),
        );
    }
    fade_out(&mut b, 0.15);
    b
}

/// A rotten potato lets its gas out: a raspberry. Nobody is above that.
pub fn stink(rng: &mut Rng) -> Vec<f32> {
    let length = rng.range(0.6, 0.72);
    let mut b = silence(length + 0.3);
    let from = rng.range(84.0, 98.0);
    let mut mouth = [
        Biquad::band_pass(330.0, 1.6),
        Biquad::band_pass(860.0, 2.0),
        Biquad::band_pass(1900.0, 1.6),
    ];
    let mut slack = Biquad::low_pass(16.0, 0.7);
    let mut phase = 0.0_f32;
    for (i, s) in b.iter_mut().enumerate().take(samples(length)) {
        let t = i as f32 / SR;
        let k = t / length;
        // It sinks, stumbles, and squeaks up at the very end.
        let tune = 1.0 - 0.45 * k + 1.1 * (k - 0.78).max(0.0) * 4.0 * k;
        let stumble = 1.0 + slack.tick(rng.noise()) * 5.0;
        phase = (phase + from * tune * stumble.clamp(0.6, 1.5) / SR).fract();
        // Lips that slap shut.
        let lips = (1.0 - phase).powi(4) * 2.2 - 0.44;
        let push = lips * (1.0 + 0.35 * rng.noise());
        let edge = (t / 0.008).min(1.0) * ((length - t) / 0.05).min(1.0);
        let gains = [1.3, 1.0, 0.45];
        let voice: f32 = mouth
            .iter_mut()
            .zip(gains)
            .map(|(f, g)| f.tick(push) * g)
            .sum();
        *s = soft(voice * 2.2) * edge;
    }
    puff(
        &mut b,
        rng,
        0.03,
        Biquad::band_pass(4300.0, 0.7),
        0.08,
        0.8,
        0.3,
    );
    b
}

/// The mower's engine has had enough: a shot out of the exhaust, two small ones, and a part of it
/// lands somewhere.
pub fn backfire(rng: &mut Rng) -> Vec<f32> {
    let mut b = silence(1.2);
    for (at, gain) in [(0.0, 1.0), (0.24, 0.45), (0.35, 0.3)] {
        thump(&mut b, at, 420.0, 80.0, 0.2, 1.4 * gain);
        puff(
            &mut b,
            rng,
            at,
            Biquad::band_pass(1000.0, 0.5),
            0.0004,
            0.09,
            2.4 * gain,
        );
        // The pipe rings along.
        let pipe = [mode(310.0, 0.16, 1.0), mode(655.0, 0.11, 0.7)];
        strike(&mut b, at, &pipe, 0.9 * gain);
    }
    let part = house::metal(rng);
    mix(&mut b, &part, 0.62, 0.6);
    b.iter_mut().for_each(|s| *s = soft(*s));
    fade_out(&mut b, 0.1);
    b
}

/// Too much washing powder: a wet "bloomp", and then a thousand bubbles burst.
pub fn foam(rng: &mut Rng) -> Vec<f32> {
    let mut b = silence(1.4);
    bubble(&mut b, 0.0, 170.0, 0.2, 1.5);
    bubble(&mut b, 0.06, 260.0, 0.16, 1.0);
    let mut fizz = Biquad::high_pass(4200.0, 0.7);
    for (i, s) in b.iter_mut().enumerate() {
        let t = i as f32 / SR;
        *s += fizz.tick(rng.noise()) * swell((t / 1.4).sqrt(), 1.0) * 0.28;
    }
    for _ in 0..110 {
        let k = rng.unit();
        let gain = rng.range(0.15, 0.6) * (1.1 - k);
        // Large ones first.
        let hz = rng.range(500.0, 1200.0) * (1.0 + 1.6 * k);
        bubble(&mut b, 0.05 + 1.25 * k, hz, 0.03, gain);
    }
    fade_out(&mut b, 0.2);
    b
}

/// Lightning from a magnet: a whip, and electricity that stumbles after it: "TZZAPzz-zt-zzt".
pub fn lightning(rng: &mut Rng) -> Vec<f32> {
    let length = 0.75;
    let mut b = silence(length);
    puff(
        &mut b,
        rng,
        0.0,
        Biquad::high_pass(2200.0, 0.7),
        0.0003,
        0.05,
        1.7,
    );
    thump(&mut b, 0.0, 1900.0, 180.0, 0.12, 1.0);
    let mut arc = [
        Biquad::band_pass(1700.0, 1.2),
        Biquad::band_pass(4100.0, 1.5),
    ];
    let (mut phase, mut hz, mut on) = (0.0_f32, 120.0, 1.0);
    for (i, s) in b.iter_mut().enumerate() {
        let t = i as f32 / SR;
        if i % samples(0.022) == 0 {
            hz = rng.range(95.0, 260.0);
            // It holds at first, and then breaks off more and more often.
            on = f32::from(u8::from(rng.chance(1.15 - t / length)));
        }
        phase = (phase + hz / SR).fract();
        let buzz = 1.0 - 2.0 * phase + 0.6 * rng.noise();
        let sparks = arc[0].tick(buzz * on) * 1.5 + arc[1].tick(buzz * on) * 1.2;
        *s += soft(sparks * 1.6) * (1.0 - 0.75 * t / length);
    }
    fade_out(&mut b, 0.06);
    b
}

/// The bag of a vacuum cleaner bursts: a dull "whump", and fluff that takes its time.
pub fn dust_bag(rng: &mut Rng) -> Vec<f32> {
    let mut b = silence(1.0);
    thump(&mut b, 0.0, 190.0, 62.0, 0.28, 1.3);
    let mut cloud = Biquad::low_pass(1500.0, 0.6);
    for (i, s) in b.iter_mut().enumerate() {
        let t = i as f32 / SR;
        if i % 32 == 0 {
            cloud.set_low_pass(320.0 + 1700.0 * (-t * 7.0).exp(), 0.6);
        }
        *s += cloud.tick(rng.noise()) * hit(t, 0.012, 0.8) * 2.4;
    }
    let crumbs = house::dust(rng);
    mix(&mut b, &crumbs, 0.15, 0.5);
    fade_out(&mut b, 0.2);
    b
}

/// A balloon full of paint: the rubber snaps, and then it is very wet. "Pock-sploosh".
pub fn paint(rng: &mut Rng) -> Vec<f32> {
    let mut b = silence(0.6);
    puff(
        &mut b,
        rng,
        0.0,
        Biquad::high_pass(2400.0, 0.7),
        0.0003,
        0.014,
        1.3,
    );
    thump(&mut b, 0.0, 1150.0, 300.0, 0.06, 1.3);
    // The slap, whose colour sinks as the paint spreads.
    let mut slap = Biquad::band_pass(1800.0, 0.7);
    for (i, s) in b.iter_mut().enumerate() {
        let t = i as f32 / SR;
        if i % 32 == 0 {
            slap.set_band_pass(480.0 + 1500.0 * (-t * 16.0).exp(), 0.7);
        }
        *s += slap.tick(rng.noise()) * hit(t - 0.018, 0.006, 0.2) * 1.9;
    }
    bubble(&mut b, 0.03, rng.range(210.0, 260.0), 0.13, 0.9);
    for _ in 0..11 {
        let k = rng.unit();
        let hz = rng.range(480.0, 1500.0);
        bubble(&mut b, 0.07 + 0.42 * k, hz, 0.04, 0.5 * (1.1 - k));
    }
    b
}

/// Pickle juice eats a wall: a fine fizz with small bubbles in it. Played slower, it is gas that
/// leaks out. Loops.
pub fn acid_fizzes(rng: &mut Rng) -> Vec<f32> {
    let mut b = air(
        rng,
        1.5,
        [
            (Biquad::band_pass(5600.0, 0.8), 0.7),
            (Biquad::band_pass(2100.0, 0.8), 0.25),
        ],
    );
    // They stay away from the ends, so that none is cut in half.
    for _ in 0..60 {
        let (at, hz) = (rng.range(0.0, 1.44), rng.range(900.0, 2600.0));
        bubble(&mut b, at, hz, 0.03, rng.range(0.1, 0.4));
    }
    b
}
