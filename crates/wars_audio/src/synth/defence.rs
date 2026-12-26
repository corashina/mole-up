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

/// Loose cloth that beats against the air, `from` times a second and `to` times at the end.
fn flutter(rng: &mut Rng, length: f32, mut cloth: Biquad, (from, to): (f32, f32)) -> Vec<f32> {
    let mut b = silence(length);
    let mut turn = 0.0_f32;
    for (i, s) in b.iter_mut().enumerate() {
        let k = i as f32 / SR / length;
        turn += (from + (to - from) * k) / SR;
        let beat = 0.5 - 0.5 * (TAU * turn).cos();
        *s = cloth.tick(rng.noise()) * (0.12 + 0.88 * beat * beat) * swell(k.powf(0.7), 1.0);
    }
    b
}

/// A heavy cloth is jerked straight: "fwap". The snap is round, so that it does not click.
fn cloth_cracks(b: &mut [f32], rng: &mut Rng, at: f32, gain: f32) {
    let air = whoosh(rng, 0.12, 500.0, 2200.0);
    mix(b, &air, at, 0.7 * gain);
    let snap = at + 0.06;
    for (hz, attack, decay, level) in [(1900.0, 0.005, 0.055, 1.2), (750.0, 0.006, 0.14, 1.2)] {
        let cloth = Biquad::band_pass(hz, 0.8);
        puff(b, rng, snap, cloth, attack, decay, level * gain);
    }
    thump(b, snap, 270.0, 120.0, 0.09, 0.45 * gain);
}

/// A net of thin cloth is swung: "fffwoosh", wide and airy.
pub fn net_swings(rng: &mut Rng) -> Vec<f32> {
    let mut b = silence(0.45);
    let high = rng.range(3300.0, 3900.0);
    let air = whoosh(rng, 0.42, 1000.0, high);
    mix(&mut b, &air, 0.0, 0.7);
    let gauze = flutter(rng, 0.4, Biquad::band_pass(2400.0, 0.8), (44.0, 28.0));
    mix(&mut b, &gauze, 0.03, 0.9);
    b
}

/// Something small drops into the bag: "plop".
pub fn net_catches(rng: &mut Rng) -> Vec<f32> {
    let mut b = silence(0.32);
    let hz = rng.range(230.0, 260.0);
    slide(&mut b, 0.0, 0.085, (hz, hz * 2.6), &[1.0, 0.18], |k| {
        1.0 - 0.6 * k
    });
    let bag = Biquad::low_pass(900.0, 0.7);
    puff(&mut b, rng, 0.0, bag, 0.004, 0.07, 0.7);
    // The bag swings once more under the weight.
    let sag = Biquad::band_pass(650.0, 0.8);
    puff(&mut b, rng, 0.13, sag, 0.03, 0.1, 0.45);
    b
}

/// The net only knocks it down: a slack "flup", and a small thud at the feet.
pub fn net_flaps(rng: &mut Rng) -> Vec<f32> {
    let mut b = silence(0.42);
    for (at, hz, gain) in [(0.0, 900.0, 1.0), (0.085, 650.0, 0.6)] {
        let cloth = Biquad::low_pass(hz, 0.8);
        puff(&mut b, rng, at, cloth, 0.008, 0.09, 1.8 * gain);
    }
    thump(&mut b, 0.2, 170.0, 85.0, 0.1, 0.4);
    let grass = Biquad::band_pass(900.0, 0.7);
    puff(&mut b, rng, 0.2, grass, 0.003, 0.05, 0.35);
    b
}

/// The net flicks something away: "fwip!".
pub fn net_throws(rng: &mut Rng) -> Vec<f32> {
    let mut b = silence(0.26);
    let air = whoosh(rng, 0.17, 1100.0, 5200.0);
    mix(&mut b, &air, 0.0, 1.0);
    slide(&mut b, 0.02, 0.11, (420.0, 1250.0), &[1.0, 0.2], |k| {
        0.3 * k * (1.0 - k) * 4.0
    });
    let tip = Biquad::band_pass(2900.0, 1.2);
    puff(&mut b, rng, 0.11, tip, 0.002, 0.035, 0.7);
    b
}

/// A rug rolls out over the grass: a soft thump, a flutter that slows down, and the far end flops.
pub fn rug_rolls(rng: &mut Rng) -> Vec<f32> {
    let mut b = silence(0.65);
    thump(&mut b, 0.0, 165.0, 80.0, 0.13, 0.9);
    let wool = flutter(rng, 0.4, Biquad::low_pass(850.0, 0.7), (24.0, 13.0));
    mix(&mut b, &wool, 0.02, 1.5);
    let grass = flutter(rng, 0.4, Biquad::band_pass(3000.0, 0.7), (24.0, 13.0));
    mix(&mut b, &grass, 0.02, 0.35);
    let end = Biquad::low_pass(700.0, 0.7);
    puff(&mut b, rng, 0.38, end, 0.006, 0.12, 1.2);
    thump(&mut b, 0.38, 140.0, 75.0, 0.12, 0.6);
    b
}

/// A perfect pull: the cloth cracks, and a slide whistle goes up with whatever flies away.
pub fn rug_flips(rng: &mut Rng) -> Vec<f32> {
    let mut b = silence(0.95);
    cloth_cracks(&mut b, rng, 0.0, 1.0);
    let (from, length) = (0.1, 0.72);
    // A stopped pipe has only the odd overtones.
    let hz = rng.range(430.0, 460.0);
    let mut phase = 0.0_f32;
    let mut breath = Biquad::band_pass(hz, 3.0);
    let start = samples(from);
    for (i, s) in b[start..start + samples(length)].iter_mut().enumerate() {
        let t = i as f32 / SR;
        let k = t / length;
        // Fast at first and slower near the top, like the throw itself. The hand trembles there.
        let up = 1.0 - (1.0 - k).powf(1.7);
        let now = hz * 4.2_f32.powf(up) * (1.0 + 0.022 * k * (TAU * 8.0 * t).sin());
        phase = (phase + now / SR).fract();
        if i % 32 == 0 {
            breath.set_band_pass(now, 3.0);
        }
        let tone = (TAU * phase).sin() + 0.14 * (TAU * phase * 3.0).sin();
        let shape = (t / 0.03).min(1.0) * ((1.0 - k) / 0.3).min(1.0);
        *s += (tone * 0.55 + breath.tick(rng.noise()) * 0.35) * shape;
    }
    b
}

/// The pull was early or late: the rug slips, and something heavy tips over and rocks to rest.
pub fn rug_trips(rng: &mut Rng) -> Vec<f32> {
    let mut b = silence(0.85);
    let slip = whoosh(rng, 0.2, 350.0, 1100.0);
    mix(&mut b, &slip, 0.0, 0.8);
    let hz = rng.range(205.0, 225.0);
    for (at, gain) in [(0.17, 1.0), (0.4, 0.45), (0.55, 0.25), (0.65, 0.13)] {
        thump(&mut b, at, 200.0, 72.0, 0.17, 0.8 * gain);
        let lawn = Biquad::low_pass(800.0, 0.7);
        puff(&mut b, rng, at, lawn, 0.002, 0.07, 1.1 * gain);
        let body = [mode(hz, 0.12, 0.7), mode(hz * 2.3, 0.06, 0.4)];
        strike(&mut b, at, &body, 0.7 * gain);
    }
    b
}

/// A pull at nothing: only the crack, and the fringe that comes after it.
pub fn rug_cracks(rng: &mut Rng) -> Vec<f32> {
    let mut b = silence(0.42);
    cloth_cracks(&mut b, rng, 0.0, 1.0);
    let fringe = flutter(rng, 0.24, Biquad::band_pass(1300.0, 0.8), (30.0, 20.0));
    mix(&mut b, &fringe, 0.12, 0.6);
    b
}

/// A big empty box of cardboard. It booms a little, and its walls buzz against each other.
fn cardboard(b: &mut [f32], rng: &mut Rng, at: f32, hz: f32, gain: f32) {
    // Closer together than in wood, and dead at once.
    let walls = [
        mode(hz, 0.13, 1.0),
        mode(hz * 1.47, 0.09, 0.8),
        mode(hz * 2.09, 0.06, 0.6),
        mode(hz * 2.93, 0.035, 0.35),
    ];
    let mut boom = silence(0.17);
    strike(&mut boom, 0.0, &walls, 0.7 * gain);
    // It gives way a little, so nothing about it is hard.
    let soft_edge = samples(0.004);
    for (i, s) in boom.iter_mut().enumerate().take(soft_edge) {
        *s *= i as f32 / soft_edge as f32;
    }
    mix(b, &boom, at, 1.0);
    let paper = Biquad::band_pass(hz * 6.0, 0.6);
    puff(b, rng, at, paper, 0.004, 0.05, 1.1 * gain);
}

/// The front of a house is folded open, one panel after the other, and stands: "fop, fop, fop, bom".
pub fn cardboard_opens(rng: &mut Rng) -> Vec<f32> {
    let mut b = silence(0.8);
    for (i, at) in [0.05, 0.17, 0.28].into_iter().enumerate() {
        let hz = 300.0 + 65.0 * i as f32;
        // The panels rub on each other before each fold.
        let rub = whoosh(rng, 0.11, 700.0, 1900.0);
        mix(&mut b, &rub, at - 0.05, 0.4);
        cardboard(&mut b, rng, at, hz, 0.55);
    }
    cardboard(&mut b, rng, 0.45, 185.0, 1.2);
    thump(&mut b, 0.45, 150.0, 85.0, 0.14, 0.35);
    b
}

/// Something hits the cardboard: one hollow "bok", and it shivers.
pub fn cardboard_knock(rng: &mut Rng) -> Vec<f32> {
    let mut b = silence(0.45);
    let hz = rng.range(225.0, 270.0);
    cardboard(&mut b, rng, 0.0, hz, 1.0);
    let shiver = flutter(rng, 0.32, Biquad::band_pass(hz * 3.0, 1.2), (34.0, 22.0));
    mix(&mut b, &shiver, 0.04, 0.6);
    b
}

/// It has had enough: the cardboard crumples, folds in the middle and flops on the lawn.
pub fn cardboard_falls(rng: &mut Rng) -> Vec<f32> {
    let mut b = silence(1.25);
    cardboard(&mut b, rng, 0.0, 240.0, 0.8);
    for _ in 0..34 {
        let k = rng.unit();
        let paper = Biquad::band_pass(rng.range(900.0, 3000.0), 1.6);
        let (decay, gain) = (rng.range(0.015, 0.04), rng.range(0.3, 0.75));
        puff(&mut b, rng, 0.04 + 0.5 * k, paper, 0.002, decay, gain);
    }
    let falls = whoosh(rng, 0.3, 300.0, 900.0);
    mix(&mut b, &falls, 0.38, 0.6);
    for (at, hz, gain) in [(0.64, 150.0, 1.2), (0.84, 185.0, 0.45)] {
        cardboard(&mut b, rng, at, hz, gain);
        let lawn = Biquad::low_pass(650.0, 0.7);
        puff(&mut b, rng, at, lawn, 0.005, 0.14, 1.3 * gain);
        thump(&mut b, at, 130.0, 70.0, 0.15, 0.4 * gain);
    }
    b
}
