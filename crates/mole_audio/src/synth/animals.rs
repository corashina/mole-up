//! The animals that help in a fight. They are cheeky and never hurt: when one is scared, it
//! complains and trots home. The director plays the same voices higher for that.

use super::fight::{bubble, dirt_fall, mode};
use super::house;
use super::loops::{add, air, turning};
use super::voice::*;
use crate::dsp::*;
use std::f32::consts::TAU;

/// Two fingers in the mouth: "fweeEEt!" An animal is let go.
pub fn finger_whistle(rng: &mut Rng) -> Vec<f32> {
    let mut b = silence(0.55);
    let mut phase = 0.0_f32;
    let mut breath = Biquad::band_pass(2400.0, 2.0);
    for (i, s) in b.iter_mut().enumerate() {
        let t = i as f32 / SR;
        let hz = if t < 0.16 {
            1750.0 + 5200.0 * t
        } else {
            2580.0 - 900.0 * ((t - 0.16) / 0.39) + 1500.0 * ((t - 0.3).max(0.0) / 0.25).powi(2)
        };
        phase = (phase + hz / SR).fract();
        let gate = (t / 0.012).min(1.0) * ((0.55 - t) / 0.03).min(1.0);
        *s = ((TAU * phase).sin() + breath.tick(rng.noise()) * 0.18) * gate;
    }
    b
}

/// A tiny and very busy voice.
fn squeak(target: &mut [f32], at: f32, length: f32, hz: f32, gain: f32) {
    let mut phase = 0.0_f32;
    for (i, s) in target
        .iter_mut()
        .skip(samples(at))
        .take(samples(length))
        .enumerate()
    {
        let k = i as f32 / SR / length;
        phase = (phase + hz * (1.0 + 0.35 * (std::f32::consts::PI * k).sin()) / SR).fract();
        let tone = (TAU * phase).sin()
            + 0.35 * (TAU * 2.0 * phase).sin()
            + 0.12 * (TAU * 3.0 * phase).sin();
        *s += tone * swell(k, 1.0).sqrt() * gain;
    }
}

/// The moles talk about it: "eek-eek-ik!"
pub fn moles_squeak(rng: &mut Rng) -> Vec<f32> {
    let mut b = silence(0.55);
    let mut at = 0.0;
    for _ in 0..4 {
        let length = rng.range(0.06, 0.1);
        squeak(
            &mut b,
            at,
            length,
            rng.range(1500.0, 2150.0),
            rng.range(0.6, 1.0),
        );
        at += length + rng.range(0.02, 0.05);
    }
    b
}

/// A molehill pops up: "bwop", and crumbs. The next one is always closer.
pub fn molehill(rng: &mut Rng) -> Vec<f32> {
    let mut b = silence(0.8);
    bubble(&mut b, 0.0, rng.range(210.0, 250.0), 0.13, 1.5);
    thump(&mut b, 0.0, 200.0, 95.0, 0.13, 1.0);
    puff(
        &mut b,
        rng,
        0.0,
        Biquad::band_pass(900.0, 0.6),
        0.002,
        0.07,
        1.2,
    );
    let crumbs = dirt_fall(rng);
    mix(&mut b, &crumbs, 0.03, 0.55);
    squeak(&mut b, 0.2, 0.07, rng.range(1700.0, 2100.0), 0.3);
    fade_out(&mut b, 0.25);
    b
}

/// Small claws under a corner of the house: "skrt-skrt-skrt".
pub fn moles_dig(rng: &mut Rng) -> Vec<f32> {
    let mut b = silence(0.95);
    for i in 0..5 {
        let at = 0.16 * i as f32 + rng.range(0.0, 0.03);
        let start = samples(at);
        let (mut claw, turn) = (Biquad::band_pass(900.0, 1.0), rng.range(38.0, 52.0));
        for (j, s) in b.iter_mut().skip(start).take(samples(0.12)).enumerate() {
            let t = j as f32 / SR;
            if j % 32 == 0 {
                claw.set_band_pass(700.0 + 11_000.0 * t, 1.0);
            }
            *s += claw.tick(rng.noise())
                * swell(t, 0.12)
                * (0.5 + 0.5 * (TAU * turn * t).sin())
                * 2.6;
        }
        thump(&mut b, at + 0.03, 180.0, 90.0, 0.06, 0.6);
    }
    let crumbs = dirt_fall(rng);
    mix(&mut b, &crumbs, 0.0, 0.3);
    fade_out(&mut b, 0.12);
    b
}

/// "Wuff-WUFF!" at the fence.
pub fn dog_barks(rng: &mut Rng) -> Vec<f32> {
    let hz = rng.range(205.0, 235.0);
    let words = [
        syllable(0.1, OO, AH, (1.0, 1.9)),
        syllable(0.07, OO, MM, (0.7, 0.5)),
        syllable(0.13, OO, AH, (1.2, 2.2)),
    ];
    let mut b = mumble(rng, hz, 0.9, 0.5, &words);
    b.iter_mut().for_each(|s| *s = soft(*s * 2.4));
    b
}

/// Four paws and a tongue. Loops.
pub fn dog_runs(rng: &mut Rng) -> Vec<f32> {
    const LENGTH: f32 = 1.2;
    let mut b = air(
        rng,
        LENGTH,
        [
            (Biquad::band_pass(1500.0, 1.1), 1.0),
            (Biquad::band_pass(3200.0, 1.4), 0.4),
        ],
    );
    for (i, s) in b.iter_mut().enumerate() {
        // In, out, in, out: five breaths in the loop.
        let k = (i as f32 / SR / LENGTH * 10.0).fract();
        *s *= swell(k, 1.0) * 1.1;
    }
    for i in 0..12 {
        // A gallop: three and a rest.
        if i % 4 != 3 {
            let at = (i as f32 + 0.1) * LENGTH / 12.0;
            thump(&mut b, at, 220.0, 100.0, 0.05, 0.6);
            puff(
                &mut b,
                rng,
                at,
                Biquad::band_pass(650.0, 0.8),
                0.001,
                0.03,
                0.6,
            );
        }
    }
    b
}

/// It has a plank between its teeth and will not let go: "grrRRrr".
pub fn dog_growls(rng: &mut Rng) -> Vec<f32> {
    let words = [
        syllable(0.35, OO, EH, (0.8, 1.05)),
        syllable(0.4, EH, OO, (1.1, 0.75)),
    ];
    let hz = rng.range(98.0, 112.0);
    let mut b = mumble(rng, hz, 0.95, 0.6, &words);
    for (i, s) in b.iter_mut().enumerate() {
        let rattle = 0.45 + 0.55 * (TAU * 27.0 * i as f32 / SR).sin();
        *s = soft(*s * 2.0) * rattle;
    }
    b
}

/// The dog has had enough of this: "aow-ow-ow".
pub fn dog_yelps(rng: &mut Rng) -> Vec<f32> {
    let hz = rng.range(380.0, 430.0);
    let words = [
        syllable(0.16, AH, OO, (2.0, 1.3)),
        syllable(0.1, AH, OO, (1.7, 1.2)),
        syllable(0.12, AH, OO, (1.5, 1.0)),
    ];
    mumble(rng, hz, 1.15, 0.15, &words)
}

/// "Meh-eh-eh-eh".
pub fn goat_bleats(rng: &mut Rng) -> Vec<f32> {
    let hz = rng.range(300.0, 350.0);
    let words = [
        syllable(0.08, MM, EH, (0.95, 1.15)),
        syllable(0.75, EH, EH, (1.2, 0.95)),
    ];
    let mut b = mumble(rng, hz, 1.05, 0.2, &words);
    let shake = rng.range(8.5, 10.5);
    for (i, s) in b.iter_mut().enumerate() {
        let t = i as f32 / SR;
        let depth = (t / 0.2).min(1.0) * 0.75;
        *s = soft(*s * 1.5) * (1.0 - depth * (0.5 + 0.5 * (TAU * shake * t).cos()));
    }
    b
}

/// A goat eats a wall: a bite of wood, and then it chews.
pub fn goat_eats(rng: &mut Rng) -> Vec<f32> {
    let mut b = silence(1.4);
    let bite = house::wood_break(rng);
    mix(&mut b, &bite, 0.0, 0.8);
    for i in 0..4 {
        let at = 0.4 + 0.23 * i as f32;
        for _ in 0..9 {
            let hz = rng.range(700.0, 2600.0);
            let late = at + rng.range(0.0, 0.09);
            puff(
                &mut b,
                rng,
                late,
                Biquad::band_pass(hz, 2.0),
                0.0006,
                0.012,
                0.9,
            );
        }
        strike(&mut b, at, &[mode(410.0, 0.05, 1.0)], 0.3);
    }
    b
}

/// A swarm of bees, each on its own note. Loops.
pub fn bees_hum(rng: &mut Rng) -> Vec<f32> {
    const LENGTH: f32 = 2.0;
    // Whole numbers of turns in the loop, both for the note and for the way it wanders.
    let bees: [(f32, f32, f32); 9] = std::array::from_fn(|_| {
        let turns = rng.range(205.0, 275.0) * LENGTH;
        (
            turns.round() / LENGTH,
            (1 + rng.below(5)) as f32 / LENGTH,
            rng.unit(),
        )
    });
    let mut nose = [
        Biquad::band_pass(480.0, 1.3),
        Biquad::band_pass(1500.0, 1.5),
    ];
    let mut b = turning(LENGTH, |t| {
        let swarm: f32 = bees
            .iter()
            .map(|(hz, wander, from)| {
                let way = (TAU * (wander * t + from)).sin();
                let turn = hz * t + 3.0 * way + from;
                (1.0 - 2.0 * turn.rem_euclid(1.0)) * (0.6 + 0.4 * way)
            })
            .sum();
        nose[0].tick(swarm) + 0.7 * nose[1].tick(swarm)
    });
    let wings = air(rng, LENGTH, [(Biquad::band_pass(3000.0, 1.0), 1.0)]);
    add(&mut b, &wings, 0.12);
    b
}
