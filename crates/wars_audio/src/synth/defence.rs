//! Tools that stop an attack, and the sign that tells the right moment to click.

use super::fight::{mode, sproing, whoosh};
use super::loops::turning;
use super::machines::slide;
use crate::dsp::*;
use std::f32::consts::TAU;

/// The right moment comes closer: soft, even taps on a glass bell. The director plays it faster and
/// higher, up to twice as much. What comes down whistles from high to low at the same time, so this
/// one starts in the middle and goes up. Loops.
pub fn cue_rises(_rng: &mut Rng) -> Vec<f32> {
    const HZ: f32 = 660.0;
    const TAPS: f32 = 5.0;
    turning(1.0, |t| {
        let since = (t * TAPS).fract() / TAPS;
        // Never quite silent in between, or it would sound like a clock.
        let tap = 0.12 + 0.88 * hit(since, 0.006, 0.3);
        let turn = TAU * HZ * t;
        (turn.sin() + 0.35 * (turn * 2.0).sin() + 0.12 * (turn * 3.0).sin()) * tap
    })
}

/// Click now: one small, hard "tink", an octave above the last of the taps.
pub fn cue_tick(rng: &mut Rng) -> Vec<f32> {
    let mut b = silence(0.24);
    let glass = [
        mode(2640.0, 0.2, 1.0),
        mode(1320.0, 0.12, 0.5),
        mode(5920.0, 0.03, 0.35),
    ];
    strike(&mut b, 0.0, &glass, 0.8);
    puff(
        &mut b,
        rng,
        0.0,
        Biquad::high_pass(3500.0, 0.7),
        0.0004,
        0.006,
        0.5,
    );
    b
}

/// Long springs shoot up: "fwEEENG". It ends before the cloth meets anything.
pub fn springs_shoot(rng: &mut Rng) -> Vec<f32> {
    let mut b = silence(0.42);
    let air = whoosh(rng, 0.32, 600.0, 3000.0);
    mix(&mut b, &air, 0.0, 0.8);
    let from = rng.range(150.0, 170.0);
    slide(
        &mut b,
        0.0,
        0.3,
        (from, from * 4.2),
        &[1.0, 0.5, 0.4, 0.25, 0.15],
        // The coils rattle as they open.
        |k| (0.65 + 0.35 * (TAU * 9.0 * k).cos()) * (1.0 - k).powf(0.6),
    );
    // The latch.
    strike(
        &mut b,
        0.0,
        &[mode(1450.0, 0.03, 1.0), mode(3300.0, 0.02, 0.6)],
        0.6,
    );
    b
}

/// The voice of a springy cloth. `mouth` opens and shuts with the swing, which makes it say
/// "boy-oy-oy-oing".
fn boing(
    b: &mut [f32],
    (from, to): (f32, f32),
    length: f32,
    swing: f32,
    mouth: (f32, f32),
    gain: f32,
) {
    let mut lips = Biquad::low_pass(mouth.0, 2.2);
    let (mut phase, mut turn) = (0.0_f32, 0.0_f32);
    for (i, s) in b.iter_mut().enumerate().take(samples(length)) {
        let t = i as f32 / SR;
        let k = t / length;
        // Smaller and quicker, like everything that bounces to a stop.
        turn += (7.0 + 6.0 * k) / SR;
        let sway = (TAU * turn).sin() * (1.0 - k).powf(0.8);
        let hz = from * (to / from).powf(k) * (1.0 + swing * sway);
        phase = (phase + hz / SR).fract();
        if i % 32 == 0 {
            let open = 0.5 + 0.5 * sway;
            lips.set_low_pass(mouth.0 * (mouth.1 / mouth.0).powf(open), 2.2);
        }
        *s += lips.tick(1.0 - 2.0 * phase) * hit(t, 0.003, length * 2.2) * (1.0 - k).sqrt() * gain;
    }
}

/// A perfect block: a big, happy "BOY-oy-oy-oing" that goes up at the end.
pub fn boing_big(rng: &mut Rng) -> Vec<f32> {
    let mut b = silence(1.25);
    thump(&mut b, 0.0, 260.0, 95.0, 0.16, 1.1);
    let hz = rng.range(158.0, 172.0);
    boing(&mut b, (hz, hz * 1.9), 1.15, 0.3, (420.0, 2600.0), 0.8);
    sproing(&mut b, 0.02, hz * 3.0, 0.8, 0.22);
    // A small major chord on top, one note after the other.
    for (i, k) in [6.0, 7.5, 9.0].into_iter().enumerate() {
        let bell = [mode(hz * k, 0.45, 1.0), mode(hz * k * 2.76, 0.15, 0.3)];
        strike(&mut b, 0.1 + 0.075 * i as f32, &bell, 0.18);
    }
    fade_out(&mut b, 0.2);
    b
}

/// It was a little early or late: a slack "bwomp" that sinks.
pub fn boing_dull(rng: &mut Rng) -> Vec<f32> {
    let mut b = silence(0.7);
    thump(&mut b, 0.0, 190.0, 70.0, 0.2, 1.2);
    puff(
        &mut b,
        rng,
        0.0,
        Biquad::low_pass(700.0, 0.7),
        0.003,
        0.08,
        0.9,
    );
    boing(&mut b, (150.0, 88.0), 0.6, 0.16, (320.0, 850.0), 0.9);
    b
}
