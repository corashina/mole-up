//! Weather: rain, wind and thunder far away, and the storm that somebody orders by phone.

use super::fight::{bubble, mode, whoosh};
use super::loops::{add, air, turning};
use super::machines::slide;
use crate::dsp::*;
use std::f32::consts::TAU;

/// A loop of noise whose colour moves. `colour` gives hertz and loudness for the share of the loop
/// that has passed. It has to be the same at 1 as at 0, and to go on from there.
fn swirl(rng: &mut Rng, seconds: f32, q: f32, colour: impl Fn(f32) -> (f32, f32)) -> Vec<f32> {
    const JOIN: f32 = 0.1;
    let kept = samples(seconds);
    let mut b = vec![0.0; kept + samples(JOIN)];
    let mut f = Biquad::band_pass(colour(0.0).0, q);
    let mut gain = 0.0;
    for (i, s) in b.iter_mut().enumerate() {
        if i % 32 == 0 {
            let (hz, loud) = colour(i as f32 / kept as f32);
            f.set_band_pass(hz, q);
            gain = loud;
        }
        *s = f.tick(rng.noise()) * gain;
    }
    let mut b = make_loop(b, JOIN);
    b.resize(kept, 0.0);
    b
}

/// Rain on a lawn and on roofs: a soft hiss made of many drops. Played slower, it is heard from
/// inside a house. Loops.
pub fn rain(rng: &mut Rng) -> Vec<f32> {
    const LENGTH: f32 = 2.4;
    let mut b = air(
        rng,
        LENGTH,
        [
            (Biquad::band_pass(3600.0, 0.5), 0.3),
            (Biquad::band_pass(1200.0, 0.5), 0.45),
        ],
    );
    // So many that none of them stands out when the loop comes round again. They stay away from
    // the end, so that none is cut in half.
    for _ in 0..340 {
        let (at, hz) = (rng.range(0.0, LENGTH - 0.03), rng.range(1500.0, 5600.0));
        let gain = rng.range(0.15, 0.6);
        let drop = Biquad::band_pass(hz, 1.6);
        puff(&mut b, rng, at, drop, 0.0006, 0.012, gain);
    }
    for _ in 0..60 {
        let (at, hz) = (rng.range(0.0, LENGTH - 0.05), rng.range(600.0, 1500.0));
        bubble(&mut b, at, hz, 0.03, rng.range(0.04, 0.14));
    }
    b
}

/// Wind around the corners of a house. Its gusts come from the director, because in a loop this
/// short they would repeat. Loops.
pub fn wind(rng: &mut Rng) -> Vec<f32> {
    const LENGTH: f32 = 3.0;
    let mut b = swirl(rng, LENGTH, 0.8, |k| {
        let turn = TAU * k;
        (430.0 * (1.0 + 0.2 * turn.sin()), 1.0 + 0.12 * turn.cos())
    });
    let howl = swirl(rng, LENGTH, 7.0, |k| {
        let turn = TAU * k;
        let bend = 0.12 * (turn + 1.0).sin() + 0.06 * (2.0 * turn).sin();
        (640.0 * (1.0 + bend), 1.0)
    });
    add(&mut b, &howl, 0.9);
    b
}

/// Adds thunder: noise that gets darker and rolls on in bumps. Each bump is its start, its length
/// in seconds and its loudness.
fn roll(target: &mut [f32], rng: &mut Rng, bright: f32, fades: f32, bumps: &[(f32, f32, f32)]) {
    let mut low = Biquad::low_pass(bright, 0.6);
    let mut body = Biquad::band_pass(330.0, 0.6);
    for (i, s) in target.iter_mut().enumerate() {
        let t = i as f32 / SR;
        if i % 32 == 0 {
            low.set_low_pass(170.0 + (bright - 170.0) * (-t * fades).exp(), 0.6);
        }
        let loud: f32 = bumps
            .iter()
            .map(|(at, length, gain)| hit(t - at, 0.05, *length) * gain)
            .sum();
        let noise = rng.noise();
        *s += (low.tick(noise) * 1.6 + body.tick(noise) * 0.7) * loud;
    }
}

/// Thunder far away: a soft, low roll, and a different one each time.
pub fn thunder_far(rng: &mut Rng) -> Vec<f32> {
    let mut b = silence(2.8);
    let mut bumps = [(0.0, 1.1, 0.7); 5];
    let mut at = 0.0;
    for bump in &mut bumps[1..] {
        at += rng.range(0.16, 0.5);
        *bump = (at, rng.range(0.7, 1.5), rng.range(0.4, 1.0));
    }
    roll(&mut b, rng, 420.0, 1.2, &bumps);
    fade_out(&mut b, 0.7);
    b
}

/// The dark cloud over a house clears its throat: "grrrRRRUMble". Everybody knows what comes next.
pub fn storm_rumbles(rng: &mut Rng) -> Vec<f32> {
    const LENGTH: f32 = 2.4;
    let mut b = silence(LENGTH);
    let bumps = [
        (0.0, 0.9, 0.5),
        (0.3, 0.9, 0.7),
        (0.6, 1.2, 1.1),
        (1.0, 1.4, 0.8),
    ];
    roll(&mut b, rng, 1500.0, 1.1, &bumps);
    // A growl that slows down, so that it is no other engine and no falling wall.
    let mut turn = 0.0_f32;
    for (i, s) in b.iter_mut().enumerate() {
        let k = i as f32 / SR / LENGTH;
        turn = (turn + (23.0 - 14.0 * k) / SR).fract();
        *s *= 0.45 + 1.1 * (1.0 - turn) * (1.0 - turn);
    }
    slide(
        &mut b,
        0.0,
        1.7,
        (98.0, 61.0),
        &[0.5, 0.45, 0.4, 0.3, 0.2, 0.14],
        |k| swell(0.12 + 0.88 * k, 1.0) * 0.5,
    );
    b.iter_mut().for_each(|s| *s = soft(*s * 0.9));
    fade_out(&mut b, 0.5);
    b
}

/// Lightning strikes a roof: "kr-r-RACK! brrooom". Loud, but without the highest notes, which
/// would hurt.
pub fn lightning(rng: &mut Rng) -> Vec<f32> {
    let mut b = silence(1.6);
    let mut at = 0.0;
    for i in 0..5 {
        let hz = rng.range(1100.0, 2300.0);
        let gain = 0.9 + 0.35 * i as f32;
        let snap = Biquad::band_pass(hz, 0.7);
        puff(&mut b, rng, at, snap, 0.0008, 0.05, gain);
        at += rng.range(0.014, 0.034);
    }
    // The zap of a cartoon.
    slide(
        &mut b,
        0.0,
        0.2,
        (rng.range(1500.0, 1900.0), 170.0),
        &[0.8, 0.45, 0.3],
        |k| 1.0 - 0.7 * k,
    );
    thump(&mut b, at, 320.0, 62.0, 0.5, 1.5);
    let mut boom = silence(1.6 - at);
    let bumps = [(0.0, 1.6, 1.6), (0.2, 1.5, 1.4), (0.5, 1.4, 1.0)];
    roll(&mut boom, rng, 1300.0, 4.0, &bumps);
    mix(&mut b, &boom, at, 1.0);
    b.iter_mut().for_each(|s| *s = soft(*s));
    fade_out(&mut b, 0.35);
    b
}

/// A tornado: wind that goes round and round, "whoom-whoom-whoom", with bits of a garden in it.
/// Loops.
pub fn tornado(rng: &mut Rng) -> Vec<f32> {
    const LENGTH: f32 = 2.0;
    const TURNS: f32 = 6.0;
    let mut b = swirl(rng, LENGTH, 1.1, |k| {
        let near = 0.5 + 0.5 * (TAU * TURNS * k).sin();
        (300.0 * 3.4_f32.powf(near), 0.6 + 1.0 * near)
    });
    let drone = turning(LENGTH, |t| {
        let turn = TAU * TURNS / LENGTH * t;
        let near = 0.5 + 0.5 * turn.sin();
        let tone: f32 = [(1.0, 1.0), (2.0, 0.8), (3.0, 0.5), (4.0, 0.3)]
            .iter()
            .map(|(n, gain)| (n * (TAU * 118.0 * t + 1.6 * turn.cos())).sin() * gain)
            .sum();
        tone * (0.35 + 0.65 * near)
    });
    add(&mut b, &drone, 0.22);
    // Pots, forks and a letterbox. They stay away from the end.
    for _ in 0..14 {
        let (at, hz) = (rng.range(0.0, LENGTH - 0.1), rng.range(500.0, 1700.0));
        let bit = [mode(hz, 0.06, 1.0), mode(hz * 2.4, 0.03, 0.5)];
        strike(&mut b, at, &bit, rng.range(0.05, 0.16));
    }
    b
}

/// The tornado touches the ground: "fwOOMP".
pub fn tornado_lands(rng: &mut Rng) -> Vec<f32> {
    let mut b = silence(1.0);
    let falls = whoosh(rng, 0.55, 260.0, 1700.0);
    mix(&mut b, &falls, 0.0, 1.6);
    thump(&mut b, 0.24, 340.0, 66.0, 0.5, 1.4);
    let dust = Biquad::low_pass(1100.0, 0.7);
    puff(&mut b, rng, 0.24, dust, 0.01, 0.75, 1.6);
    fade_out(&mut b, 0.15);
    b
}

/// The storm has had enough: it spins away, "fwip-fwip-fwip", and the sun says "ta-ding".
pub fn storm_goes(rng: &mut Rng) -> Vec<f32> {
    let mut b = silence(1.7);
    let (mut at, mut wait) = (0.0, 0.2);
    for i in 0..5 {
        let up = 1.0 + 0.3 * i as f32;
        let turn = whoosh(rng, wait, 420.0 * up, 1500.0 * up);
        mix(&mut b, &turn, at, 1.3 - 0.2 * i as f32);
        at += wait * 0.85;
        wait *= 0.84;
    }
    slide(&mut b, 0.05, at, (330.0, 1250.0), &[0.3, 0.08], |k| {
        swell(0.1 + 0.9 * k, 1.0)
    });
    for (later, hz) in [(0.0, 1046.5), (0.13, 1568.0)] {
        let bell = [mode(hz, 0.7, 1.0), mode(hz * 2.76, 0.25, 0.25)];
        strike(&mut b, at + later, &bell, 0.32);
    }
    b
}
