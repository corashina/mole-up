//! Tools that help their own side: the barbecue, the remote-controlled car and the party speaker.

use super::fight::{bubble, mode, whoosh};
use super::loops::{add, air, turning};
use super::machines::slide;
use super::voice::{MM, mumble, syllable};
use crate::dsp::*;
use std::f32::consts::TAU;

/// Thin sheet metal, such as the bowl of a grill: many notes that do not belong together.
fn sheet(b: &mut [f32], rng: &mut Rng, at: f32, hz: f32, ring: f32, gain: f32) {
    let tin = [
        mode(hz, ring, 1.0),
        mode(hz * 1.51, ring * 0.8, 0.7),
        mode(hz * 2.33, ring * 0.6, 0.6),
        mode(hz * 3.64, ring * 0.35, 0.45),
        mode(hz * 5.17, ring * 0.2, 0.3),
    ];
    strike(b, at, &tin, 0.5 * gain);
    let edge = Biquad::band_pass(3200.0, 0.7);
    puff(b, rng, at, edge, 0.0004, 0.014, 0.8 * gain);
}

/// The grill stands: its legs one after the other, and the grate drops into its place.
pub fn grill_stands(rng: &mut Rng) -> Vec<f32> {
    let mut b = silence(0.48);
    for (at, hz, gain) in [(0.0, 610.0, 0.7), (0.07, 700.0, 0.55)] {
        sheet(&mut b, rng, at, hz, 0.09, gain);
        thump(&mut b, at, 210.0, 100.0, 0.07, 0.5 * gain);
    }
    sheet(&mut b, rng, 0.17, 430.0, 0.28, 1.0);
    thump(&mut b, 0.17, 230.0, 110.0, 0.09, 0.6);
    b
}

/// Fat that spits: `count` drops from `from` to `to` seconds. More of them come at the start when
/// `early` is above 1.
fn spits(b: &mut [f32], rng: &mut Rng, count: usize, (from, to): (f32, f32), early: f32) {
    for _ in 0..count {
        let at = from + (to - from) * rng.unit().powf(early);
        let (hz, gain) = (rng.range(1300.0, 5200.0), rng.range(0.3, 1.2));
        let drop = Biquad::band_pass(hz, 1.8);
        puff(b, rng, at, drop, 0.0006, 0.014, gain);
    }
}

/// A raw sausage meets the hot grate: "tsssh".
pub fn sausage_on(rng: &mut Rng) -> Vec<f32> {
    let mut b = silence(0.55);
    let slap = Biquad::low_pass(900.0, 0.8);
    puff(&mut b, rng, 0.0, slap, 0.002, 0.05, 1.2);
    puff(
        &mut b,
        rng,
        0.015,
        Biquad::band_pass(4300.0, 0.6),
        0.02,
        0.5,
        0.9,
    );
    spits(&mut b, rng, 36, (0.02, 0.5), 1.8);
    fade_out(&mut b, 0.1);
    b
}

/// It cooks: a round, wet sizzle, fatter than the hiss of a laser on a wall. Loops.
pub fn sausage_sizzles(rng: &mut Rng) -> Vec<f32> {
    const LENGTH: f32 = 1.2;
    let filters = [
        (Biquad::band_pass(2600.0, 0.7), 0.3),
        (Biquad::band_pass(5600.0, 0.8), 0.18),
    ];
    let mut b = air(rng, LENGTH, filters);
    // Drops stay away from the ends, so that none is cut in half.
    spits(&mut b, rng, 80, (0.0, LENGTH - 0.03), 1.0);
    b
}

/// It is golden, so take it off now: the bell of a kitchen timer, "ding-DING".
pub fn sausage_golden(_rng: &mut Rng) -> Vec<f32> {
    let mut b = silence(0.8);
    for (at, hz, gain) in [(0.0, 880.0, 0.75), (0.1, 1318.5, 1.0)] {
        let bell = [
            mode(hz, 0.6, 1.0),
            // A second one beside it makes the bell shimmer.
            mode(hz * 1.004, 0.55, 0.5),
            mode(hz * 2.0, 0.3, 0.45),
            mode(hz * 2.76, 0.12, 0.3),
        ];
        strike(&mut b, at, &bell, gain);
    }
    fade_out(&mut b, 0.2);
    b
}

/// It is eaten: a fork, a happy "mm-MMH!", and two small bells.
pub fn sausage_eaten(rng: &mut Rng) -> Vec<f32> {
    let mut b = silence(0.85);
    let fork = [
        mode(2350.0, 0.22, 1.0),
        mode(3790.0, 0.12, 0.6),
        mode(6100.0, 0.05, 0.4),
    ];
    strike(&mut b, 0.0, &fork, 0.35);
    let happy = [
        syllable(0.13, MM, MM, (1.0, 1.12)),
        syllable(0.36, MM, MM, (1.5, 1.05)),
    ];
    let voice = mumble(rng, 196.0, 1.1, 0.03, &happy);
    mix(&mut b, &voice, 0.09, 1.3);
    for (at, hz) in [(0.42, 1318.5), (0.52, 1760.0)] {
        strike(
            &mut b,
            at,
            &[mode(hz, 0.35, 1.0), mode(hz * 2.76, 0.1, 0.3)],
            0.2,
        );
    }
    b
}

/// It is burnt: a hiss, a puff of smoke, and a tone that gives up: "wah-waaah".
pub fn sausage_burns(rng: &mut Rng) -> Vec<f32> {
    let mut b = silence(1.0);
    let hiss = Biquad::high_pass(2600.0, 0.7);
    puff(&mut b, rng, 0.0, hiss, 0.01, 0.42, 0.7);
    let smoke = Biquad::low_pass(620.0, 0.8);
    puff(&mut b, rng, 0.03, smoke, 0.03, 0.25, 1.6);
    let horn = [1.0, 0.7, 0.5, 0.3, 0.18, 0.1];
    slide(&mut b, 0.16, 0.2, (311.0, 294.0), &horn, |k| {
        0.45 * (1.0 - 0.4 * k)
    });
    slide(&mut b, 0.4, 0.58, (277.0, 175.0), &horn, |k| {
        // The hand on the horn opens and shuts.
        0.5 * (1.0 - k).powf(0.7) * (0.75 + 0.25 * (TAU * 3.4 * k).cos())
    });
    b
}

/// The grill falls over: it clatters, and the lid turns on its edge until it lies flat.
pub fn grill_falls(rng: &mut Rng) -> Vec<f32> {
    let mut b = silence(1.0);
    for (at, hz, gain) in [(0.0, 420.0, 1.0), (0.11, 640.0, 0.7), (0.19, 520.0, 0.5)] {
        sheet(&mut b, rng, at, hz, 0.22, gain);
        thump(&mut b, at, 220.0, 95.0, 0.1, 0.7 * gain);
    }
    // Each touch comes sooner than the one before, and is softer.
    let (mut at, mut wait, mut gain) = (0.32, 0.115, 0.55);
    while gain > 0.06 {
        let hz = rng.range(840.0, 880.0);
        sheet(&mut b, rng, at, hz, 0.12, gain);
        at += wait;
        wait = (wait * 0.86).max(0.03);
        gain *= 0.84;
    }
    fade_out(&mut b, 0.08);
    b
}

/// A plain electric beep. Not a pure tone, or it would seem to come from everywhere.
fn beep(b: &mut [f32], at: f32, length: f32, hz: f32, gain: f32) {
    slide(
        b,
        at,
        length,
        (hz, hz),
        &[1.0, 0.0, 0.33, 0.0, 0.15],
        |_| gain,
    );
}

/// The toy car is switched on: two beeps, and its servo turns once: "bi-bip, vwee".
pub fn car_starts(_rng: &mut Rng) -> Vec<f32> {
    let mut b = silence(0.42);
    beep(&mut b, 0.0, 0.05, 1174.7, 0.7);
    beep(&mut b, 0.08, 0.07, 1568.0, 0.7);
    let servo = [1.0, 0.5, 0.6, 0.3, 0.35, 0.15];
    slide(&mut b, 0.17, 0.24, (240.0, 660.0), &servo, |k| {
        0.5 * swell(k.powf(0.6), 1.0)
    });
    b
}

/// The driver stops, or goes on. One tiny beep.
pub fn car_beeps(_rng: &mut Rng) -> Vec<f32> {
    let mut b = silence(0.075);
    beep(&mut b, 0.0, 0.07, 1396.9, 1.0);
    b
}

/// The motor of a toy: a thin buzz with the whine of its gears. The director plays it faster and
/// higher when the car is faster. Loops.
pub fn car_runs(rng: &mut Rng) -> Vec<f32> {
    let mut b = turning(0.5, |t| {
        let turn = TAU * 210.0 * t;
        // The brushes of the motor.
        let buzz = (turn.sin() + 0.6 * (turn * 2.0).sin() + 0.45 * (turn * 3.0).sin()) * 0.9;
        // Seven teeth, and one of them is worn.
        let gears = (turn * 7.0).sin() * (0.7 + 0.3 * (TAU * 30.0 * t).sin());
        soft(buzz) + 0.38 * gears + 0.12 * (turn * 14.0).sin()
    });
    let wheels = air(rng, 0.5, [(Biquad::band_pass(3400.0, 0.7), 1.0)]);
    add(&mut b, &wheels, 0.3);
    b
}

/// The car takes something on: "plick-pop".
pub fn car_takes(rng: &mut Rng) -> Vec<f32> {
    let mut b = silence(0.17);
    let click = Biquad::band_pass(3600.0, 1.0);
    puff(&mut b, rng, 0.0, click, 0.0004, 0.01, 1.0);
    bubble(&mut b, 0.035, 520.0, 0.09, 1.0);
    b
}

/// The car is home: the horn of a toy, "meep-meep!"
pub fn car_home(_rng: &mut Rng) -> Vec<f32> {
    let mut b = silence(0.42);
    let reed = [1.0, 0.75, 0.6, 0.4, 0.3, 0.15];
    for (at, length) in [(0.0, 0.1), (0.15, 0.24)] {
        // Two reeds, a third apart, as in the horn of a car.
        for hz in [698.5, 880.0] {
            slide(&mut b, at, length, (hz * 0.97, hz), &reed, |k| {
                0.4 * (1.0 - 0.3 * k)
            });
        }
    }
    b
}

/// The car is turned over: plastic on the lawn, and its wheels turn in the air until they stop.
pub fn car_crashes(rng: &mut Rng) -> Vec<f32> {
    let mut b = silence(0.8);
    for (at, hz, gain) in [(0.0, 760.0, 1.0), (0.1, 980.0, 0.6), (0.17, 860.0, 0.35)] {
        // Plastic is dead at once.
        let shell = [
            mode(hz, 0.045, 1.0),
            mode(hz * 1.7, 0.03, 0.8),
            mode(hz * 2.9, 0.018, 0.5),
        ];
        strike(&mut b, at, &shell, 0.8 * gain);
        let crack = Biquad::band_pass(2400.0, 0.7);
        puff(&mut b, rng, at, crack, 0.0005, 0.025, 1.1 * gain);
        thump(&mut b, at, 260.0, 120.0, 0.07, 0.6 * gain);
    }
    let motor = [1.0, 0.5, 0.4, 0.0, 0.0, 0.0, 0.35];
    slide(&mut b, 0.2, 0.58, (430.0, 75.0), &motor, |k| {
        0.35 * (1.0 - k)
    });
    b
}

// The party is in F major. That is the scale of the music of the fight, D minor, from its bright
// side, so that nothing clashes while one takes over from the other. The drum and the stab are
// made on D, and the director moves them to the root of each chord.
const D2: f32 = 73.42;
const D4: f32 = 293.66;
const F4: f32 = 349.23;
const C6: f32 = 1046.5;

/// A big drum that nobody can miss: a click for small speakers, and the thud behind it. It starts
/// at its loudest, because people click on it.
fn kick(b: &mut [f32], rng: &mut Rng, gain: f32) {
    let stick = Biquad::band_pass(3000.0, 0.6);
    puff(b, rng, 0.0, stick, 0.0002, 0.012, 1.3 * gain);
    strike(b, 0.0, &[mode(420.0, 0.05, 0.5)], gain);
    thump(b, 0.0, 330.0, 58.0, 0.2, 1.3 * gain);
}

/// A plucked bass guitar. Most of it is overtones, because small speakers have no deep tones. The
/// fifth one is weak: it would turn a sad chord into a happy one.
fn bass(b: &mut [f32], at: f32, length: f32, hz: f32, gain: f32) {
    slide(
        b,
        at,
        length,
        (hz, hz),
        &[0.8, 1.0, 0.8, 0.5, 0.12, 0.2],
        |k| gain * (1.0 - k).powf(0.8),
    );
}

/// Many hands clap at almost the same time.
fn clap(b: &mut [f32], rng: &mut Rng, gain: f32) {
    for (at, decay, level) in [(0.0, 0.012, 1.0), (0.011, 0.012, 0.8), (0.023, 0.13, 1.0)] {
        let palms = Biquad::band_pass(1500.0, 0.9);
        puff(b, rng, at, palms, 0.0005, decay, 1.6 * level * gain);
    }
}

/// Synthetic trumpets play all of `notes` for a moment. Each is a pair, a little out of tune.
fn stab(b: &mut [f32], notes: &[f32], length: f32, bright: (f32, f32), gain: f32) {
    let mut band = silence(length);
    for (i, hz) in notes
        .iter()
        .flat_map(|hz| [hz * 0.997, hz * 1.003])
        .enumerate()
    {
        // Pairs that start together would cancel each other out later.
        let mut phase = (i as f32 * 0.37).fract();
        for s in &mut band {
            phase = (phase + hz / SR).fract();
            *s += 1.0 - 2.0 * phase;
        }
    }
    let mut mouth = Biquad::low_pass(bright.0, 1.0);
    for (i, s) in band.iter_mut().enumerate() {
        let t = i as f32 / SR;
        let k = t / length;
        if i % 32 == 0 {
            mouth.set_low_pass(bright.0 * (bright.1 / bright.0).powf(k), 1.0);
        }
        let shape = (t / 0.003).min(1.0) * (1.0 - k).powf(1.2);
        *s = mouth.tick(*s) * shape / notes.len() as f32;
    }
    mix(b, &band, 0.0, gain);
}

/// One note of the tune: a bright pluck, between a toy piano and a bell.
fn pluck(b: &mut [f32], hz: f32, length: f32, gain: f32) {
    let string = [
        mode(hz, length, 1.0),
        mode(hz * 2.0, length * 0.6, 0.5),
        mode(hz * 3.0, length * 0.35, 0.3),
        mode(hz * 4.0, length * 0.2, 0.2),
    ];
    strike(b, 0.0, &string, gain);
}

/// The needle goes down on the record: a click, dust in the groove, and a breath that rises to the
/// first beat.
pub fn party_starts(rng: &mut Rng) -> Vec<f32> {
    let mut b = silence(0.56);
    strike(
        &mut b,
        0.0,
        &[mode(1250.0, 0.025, 1.0), mode(2900.0, 0.015, 0.6)],
        0.8,
    );
    thump(&mut b, 0.0, 190.0, 80.0, 0.08, 0.8);
    for _ in 0..22 {
        let (at, hz) = (rng.range(0.05, 0.5), rng.range(1800.0, 5500.0));
        let (dust, gain) = (Biquad::band_pass(hz, 1.5), rng.range(0.2, 0.7));
        puff(&mut b, rng, at, dust, 0.0003, 0.005, gain);
    }
    let rises = &mut b[samples(0.1)..];
    let length = rises.len() as f32;
    let mut breath = Biquad::band_pass(500.0, 1.2);
    for (i, s) in rises.iter_mut().enumerate() {
        let k = i as f32 / length;
        if i % 32 == 0 {
            breath.set_band_pass(500.0 * 8.0_f32.powf(k), 1.2);
        }
        *s += breath.tick(rng.noise()) * k * k * 0.8;
    }
    b
}

/// The beat: the drum, and a short bass note right behind it, on D.
pub fn party_beat(rng: &mut Rng) -> Vec<f32> {
    let mut b = silence(0.4);
    kick(&mut b, rng, 1.0);
    bass(&mut b, 0.05, 0.33, D2, 0.4);
    b
}

/// The cymbal between two beats: "ts".
pub fn party_hat(rng: &mut Rng) -> Vec<f32> {
    let mut b = silence(0.09);
    let brass = Biquad::high_pass(7000.0, 0.8);
    puff(&mut b, rng, 0.0, brass, 0.001, 0.07, 1.0);
    b
}

/// A click on the beat: everybody claps, and the trumpets play the chord on D. It has no third, so
/// it fits a happy and a sad chord.
pub fn party_stab(rng: &mut Rng) -> Vec<f32> {
    let mut b = silence(0.32);
    clap(&mut b, rng, 0.8);
    stab(&mut b, &[D4, D4 * 1.5, D4 * 2.0], 0.3, (4200.0, 700.0), 0.9);
    b
}

/// The same click plays the next note of the tune, here C.
pub fn party_note(_rng: &mut Rng) -> Vec<f32> {
    let mut b = silence(0.45);
    pluck(&mut b, C6, 0.42, 1.0);
    b
}

/// The music breaks down: a hand scratches over the record, and then the motor stops.
pub fn party_stops(rng: &mut Rng) -> Vec<f32> {
    let mut b = silence(0.95);
    // Forwards, back and forwards again: the needle sings higher when the hand is faster.
    for (at, length, high) in [(0.0, 0.09, 2600.0), (0.1, 0.12, 1700.0)] {
        let groove = whoosh(rng, length, 500.0, high);
        mix(&mut b, &groove, at, 1.6);
        slide(
            &mut b,
            at,
            length,
            (high * 0.16, high * 0.45),
            &[1.0, 0.6, 0.5, 0.4, 0.3],
            |k| 0.35 * swell(k, 1.0),
        );
    }
    // The last chord sinks and gets darker with the speed of the record.
    let (from, length) = (0.23, 0.7);
    let start = samples(from);
    let mut phases = [0.0_f32, 0.3, 0.6];
    let mut dark = Biquad::low_pass(3500.0, 0.8);
    for (i, s) in b[start..start + samples(length)].iter_mut().enumerate() {
        let k = i as f32 / SR / length;
        let speed = (1.0 - k).powf(1.4);
        let mut chord = 0.0;
        for (phase, note) in phases.iter_mut().zip([1.0, 1.26, 1.5]) {
            *phase = (*phase + F4 * note * speed / SR).fract();
            chord += 1.0 - 2.0 * *phase;
        }
        if i % 32 == 0 {
            dark.set_low_pass(300.0 + 3200.0 * speed, 0.8);
        }
        let edge = (k * length / 0.006).min(1.0);
        *s += dark.tick(chord) * 0.3 * edge * (1.0 - k).powf(0.6);
    }
    b
}

/// The last chord, F major: the drum, the bass, the trumpets, the claps, and the top of the tune.
pub fn party_ends(rng: &mut Rng) -> Vec<f32> {
    let mut b = silence(1.25);
    kick(&mut b, rng, 0.9);
    bass(&mut b, 0.05, 0.9, F4 / 4.0, 0.35);
    clap(&mut b, rng, 0.7);
    let chord = [F4, F4 * 1.26, F4 * 1.498, F4 * 2.0];
    stab(&mut b, &chord, 0.95, (5200.0, 500.0), 1.1);
    pluck(&mut b, F4 * 4.0, 1.0, 0.4);
    let cymbal = Biquad::high_pass(5000.0, 0.7);
    puff(&mut b, rng, 0.0, cymbal, 0.002, 0.9, 0.35);
    fade_out(&mut b, 0.25);
    b
}
