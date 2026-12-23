//! The fight over the fence: what is thrown, what throws it, and where it lands. The breaking of
//! the walls themselves is in [`super::house`]; these sounds lie on top of it.

use super::house;
use super::voice::{AH, EH, OO, mumble, syllable};
use crate::dsp::*;
use std::f32::consts::TAU;

pub(super) const fn mode(hz: f32, decay: f32, gain: f32) -> Mode {
    Mode { hz, decay, gain }
}

/// Air rushing past something: noise whose colour rises and falls with the speed.
pub(super) fn whoosh(rng: &mut Rng, length: f32, low: f32, high: f32) -> Vec<f32> {
    let mut b = silence(length);
    let mut f = Biquad::band_pass(low, 1.5);
    for (i, s) in b.iter_mut().enumerate() {
        let t = i as f32 / SR;
        // Fast at the start, because the arm is behind it.
        let speed = swell((t / length).powf(0.6), 1.0);
        if i % 32 == 0 {
            f.set_band_pass(low + (high - low) * speed, 1.5);
        }
        *s = f.tick(rng.noise()) * speed;
    }
    b
}

/// A metal spring: a chirp of bending waves, with the high ones first.
pub(super) fn sproing(target: &mut [f32], at: f32, hz: f32, length: f32, gain: f32) {
    let start = samples(at).min(target.len());
    let mut phase = 0.0_f32;
    for (i, s) in target[start..].iter_mut().enumerate() {
        let t = i as f32 / SR;
        if t > length {
            break;
        }
        let wobble = 1.0 + 0.32 * (TAU * (17.0 - 6.0 * t / length) * t).sin();
        phase = (phase + hz * wobble * (1.0 + 0.5 * (-t * 14.0).exp()) / SR).fract();
        let tone = (TAU * phase).sin() + 0.35 * (TAU * phase * 3.0).sin();
        *s += tone * hit(t, 0.004, length) * gain;
    }
}

/// An arm swings and lets go.
pub fn throw(rng: &mut Rng) -> Vec<f32> {
    let (length, high) = (rng.range(0.24, 0.3), rng.range(1900.0, 2500.0));
    let mut b = whoosh(rng, length, 380.0, high);
    // A sleeve snaps at the end of the swing.
    puff(
        &mut b,
        rng,
        0.1,
        Biquad::band_pass(1300.0, 1.0),
        0.002,
        0.04,
        0.5,
    );
    b
}

/// A rock meets a wall: a hard knock, a dull thud behind it, and crumbs.
pub fn rock_wall(rng: &mut Rng) -> Vec<f32> {
    let mut b = silence(0.75);
    let hz = rng.range(820.0, 1100.0);
    let knock = [
        mode(hz, 0.045, 1.0),
        mode(hz * 1.62, 0.03, 0.7),
        mode(hz * 2.71, 0.018, 0.45),
    ];
    strike(&mut b, 0.0, &knock, 1.0);
    puff(
        &mut b,
        rng,
        0.0,
        Biquad::high_pass(1800.0, 0.7),
        0.0004,
        0.02,
        0.8,
    );
    thump(&mut b, 0.002, 260.0, 90.0, 0.16, 1.0);
    // The wall answers like a big box.
    let wall = rng.range(170.0, 215.0);
    strike(
        &mut b,
        0.004,
        &[mode(wall, 0.16, 0.7), mode(wall * 1.9, 0.1, 0.4)],
        1.0,
    );
    for _ in 0..16 {
        let k = rng.unit();
        let at = 0.05 + 0.55 * k;
        let hz = rng.range(900.0, 4200.0);
        puff(
            &mut b,
            rng,
            at,
            Biquad::band_pass(hz, 2.0),
            0.0006,
            0.014,
            0.42 * (1.1 - k),
        );
    }
    b
}

/// A rock lands on the lawn and rolls.
pub fn rock_lawn(rng: &mut Rng) -> Vec<f32> {
    let mut b = silence(0.6);
    let mut at = 0.0;
    for gain in [1.0, 0.4, 0.2, 0.1] {
        thump(&mut b, at, 230.0, 95.0, 0.1, gain);
        puff(
            &mut b,
            rng,
            at,
            Biquad::band_pass(850.0, 0.7),
            0.001,
            0.05,
            0.8 * gain,
        );
        at += rng.range(0.1, 0.15);
    }
    b
}

/// The winch of a catapult: a wooden pawl over a ratchet and rope under load. Loops.
pub fn winch(rng: &mut Rng) -> Vec<f32> {
    // The clicks repeat exactly, so the ends of the loop fit together at a multiple of the beat.
    const CLICK: f32 = 0.16;
    const CLICKS: usize = 10;
    const JOIN: f32 = 0.05;
    let mut b = silence(CLICK * CLICKS as f32 + JOIN);
    for i in 0..=CLICKS {
        let up = if (i % CLICKS).is_multiple_of(2) {
            1.0
        } else {
            1.07
        };
        let modes = [
            mode(610.0 * up, 0.06, 0.9),
            mode(1490.0 * up, 0.035, 0.6),
            mode(2650.0 * up, 0.02, 0.35),
        ];
        // A click comes a little after the join, never inside it.
        strike(&mut b, i as f32 * CLICK + JOIN * 1.2, &modes, 1.0);
        thump(
            &mut b,
            i as f32 * CLICK + JOIN * 1.2,
            260.0,
            140.0,
            0.05,
            0.5,
        );
    }
    // Rope and timber complain.
    let mut rope = Biquad::band_pass(480.0, 4.0);
    let mut slip = Biquad::low_pass(24.0, 0.7);
    for s in &mut b {
        let strain = (slip.tick(rng.noise()) * 26.0).clamp(0.0, 1.6);
        *s += rope.tick(rng.noise()) * strain * 0.5;
    }
    make_loop(b, JOIN)
}

/// The arm is down and the pin is in: clack, clunk.
pub fn catapult_ready(rng: &mut Rng) -> Vec<f32> {
    let mut b = silence(0.5);
    for (at, hz, gain) in [(0.0, 880.0, 0.7), (0.13, 430.0, 1.0)] {
        let modes = [
            mode(hz, 0.09, 1.0),
            mode(hz * 2.13, 0.06, 0.6),
            mode(hz * 3.7, 0.03, 0.35),
        ];
        strike(&mut b, at, &modes, gain);
        thump(&mut b, at, 210.0, 95.0, 0.1, 0.8 * gain);
        puff(
            &mut b,
            rng,
            at,
            Biquad::band_pass(1500.0, 0.8),
            0.0006,
            0.03,
            0.5 * gain,
        );
    }
    b
}

/// The catapult lets go: the pin, the arm that slams into its beam, a load that whooshes away,
/// and an arm that goes on wobbling.
pub fn catapult_fire(rng: &mut Rng) -> Vec<f32> {
    let mut b = silence(1.5);
    strike(
        &mut b,
        0.0,
        &[mode(1250.0, 0.03, 0.8), mode(2900.0, 0.02, 0.5)],
        0.8,
    );
    let air = whoosh(rng, 0.62, 260.0, 1500.0);
    mix(&mut b, &air, 0.02, 1.1);
    let slam = 0.13;
    let hz = rng.range(118.0, 132.0);
    let beam = [
        mode(hz * 1.7, 0.2, 1.0),
        mode(hz * 3.3, 0.13, 0.75),
        mode(hz * 5.9, 0.07, 0.5),
        mode(hz * 9.4, 0.04, 0.35),
    ];
    strike(&mut b, slam, &beam, 1.1);
    thump(&mut b, slam, 190.0, 58.0, 0.3, 1.3);
    puff(
        &mut b,
        rng,
        slam,
        Biquad::band_pass(1700.0, 0.6),
        0.0005,
        0.05,
        1.2,
    );
    // "Dwoing-oing-oing": the arm swings to and fro, a bit faster each time.
    let mut phase = 0.0_f32;
    let start = samples(slam + 0.03);
    for (i, s) in b[start..].iter_mut().enumerate() {
        let t = i as f32 / SR;
        let sway = (TAU * (9.0 + 5.0 * t) * t).cos();
        phase = (phase + (hz * 1.9 + 46.0 * sway) / SR).fract();
        let tone = (TAU * phase).sin() + 0.45 * (TAU * 2.0 * phase).sin();
        *s += tone * (0.55 + 0.45 * sway) * hit(t, 0.02, 1.15) * 0.55;
    }
    b
}

/// Something big comes down: the long falling whistle of every cartoon. It ends where the thing
/// lands, so the director stretches it to fit.
pub fn whistle(_rng: &mut Rng) -> Vec<f32> {
    let length = 1.6;
    let mut b = silence(length);
    let mut phase = 0.0_f32;
    for (i, s) in b.iter_mut().enumerate() {
        let t = i as f32 / SR;
        let k = t / length;
        let hz = 2050.0 * (0.3_f32).powf(k.powf(1.25)) * (1.0 + 0.012 * (TAU * 6.5 * t).sin());
        phase = (phase + hz / SR).fract();
        let tone = (TAU * phase).sin() + 0.12 * (TAU * 2.0 * phase).sin();
        *s = tone * (t / 0.02).min(1.0) * (0.35 + 0.65 * k) * ((length - t) / 0.03).min(1.0);
    }
    b
}

/// A boulder goes through a wall. Bigger than anything thrown by hand.
pub fn boulder(rng: &mut Rng) -> Vec<f32> {
    let mut b = silence(1.5);
    puff(
        &mut b,
        rng,
        0.0,
        Biquad::band_pass(1200.0, 0.4),
        0.0005,
        0.09,
        2.0,
    );
    thump(&mut b, 0.0, 230.0, 46.0, 0.6, 1.5);
    thump(&mut b, 0.0, 480.0, 150.0, 0.16, 0.9);
    let knock = rock_wall(rng);
    mix(&mut b, &knock, 0.0, 0.9);
    for i in 0..12 {
        let k = i as f32 / 12.0;
        let piece = match rng.below(3) {
            0 => house::wood_break(rng),
            1 => house::masonry(rng, 0.3),
            _ => house::wood_hit(rng),
        };
        let at = 0.03 + k * k * 0.9 + rng.range(0.0, 0.05);
        mix(&mut b, &piece, at, 0.75 * (1.05 - k));
    }
    b.iter_mut().for_each(|s| *s = soft(*s));
    fade_out(&mut b, 0.3);
    b
}

/// Two tones at once, as a telephone sends them.
fn key_tone(target: &mut [f32], at: f32, length: f32, (low, high): (f32, f32), gain: f32) {
    let start = samples(at).min(target.len());
    for (i, s) in target[start..].iter_mut().enumerate() {
        let t = i as f32 / SR;
        if t > length {
            break;
        }
        let edge = (t / 0.004).min(1.0) * ((length - t) / 0.004).clamp(0.0, 1.0);
        *s += ((TAU * low * t).sin() + (TAU * high * t).sin()) * 0.5 * edge * gain;
    }
}

/// Five keys and one ring.
pub fn phone_dial(rng: &mut Rng) -> Vec<f32> {
    const ROWS: [f32; 4] = [697.0, 770.0, 852.0, 941.0];
    const COLUMNS: [f32; 3] = [1209.0, 1336.0, 1477.0];
    let mut b = silence(1.35);
    for i in 0..5 {
        let key = (ROWS[rng.below(4)], COLUMNS[rng.below(3)]);
        key_tone(&mut b, i as f32 * 0.115, 0.075, key, 0.9);
    }
    // The ringing tone purrs, because its two notes are close together.
    key_tone(&mut b, 0.72, 0.5, (440.0, 480.0), 0.8);
    b
}

/// The pilot says yes, through a very small loudspeaker.
pub fn phone_pilot(rng: &mut Rng) -> Vec<f32> {
    let hz = rng.range(165.0, 185.0);
    let words = [
        syllable(0.12, OO, AH, (1.0, 1.1)),
        syllable(0.09, AH, EH, (1.2, 1.1)),
        syllable(0.09, EH, OO, (1.05, 1.15)),
        syllable(0.26, OO, AH, (1.3, 0.9)),
    ];
    let mut b = mumble(rng, hz, 1.0, 0.2, &words);
    Biquad::band_pass(1500.0, 1.1).run(&mut b);
    b.iter_mut().for_each(|s| *s = soft(*s * 5.0) * 0.5);
    let end = b.len() as f32 / SR;
    b.extend(silence(0.12));
    strike(
        &mut b,
        end,
        &[mode(1800.0, 0.02, 1.0), mode(900.0, 0.03, 0.6)],
        0.5,
    );
    b
}

/// A small propeller plane that has seen better days. Loops; the director bends its pitch as it
/// flies past.
pub fn plane(rng: &mut Rng) -> Vec<f32> {
    // Whole numbers of turns fit in the loop, so it closes without a cross-fade.
    const SECONDS: f32 = 2.0;
    const FIRING: f32 = 84.0;
    let mut b = silence(SECONDS);
    let mut body = [
        Biquad::band_pass(260.0, 1.6),
        Biquad::band_pass(640.0, 2.2),
        Biquad::band_pass(1450.0, 2.0),
    ];
    // Each of the seven cylinders is a little different, which gives the lazy "putter-putter".
    let cylinders: [f32; 7] = std::array::from_fn(|_| rng.range(0.6, 1.15));
    // Twice round: the filters settle in the first round and only the second is kept.
    let round = b.len();
    for i in 0..round * 2 {
        let t = (i % round) as f32 / SR;
        let turn = t * FIRING;
        let bang = cylinders[turn as usize % 7] * (1.0 - turn.fract()).powi(3) * 2.0 - 0.4;
        let blade = 0.72 + 0.28 * (TAU * FIRING / 3.0 * t).sin();
        let sway = 1.0 + 0.12 * (TAU * t / SECONDS * 3.0).sin();
        let mut v = bang * 0.18;
        for (f, gain) in body.iter_mut().zip([1.0, 0.8, 0.5]) {
            v += f.tick(bang) * gain;
        }
        if i >= round {
            b[i - round] = soft(v * 1.4) * blade * sway;
        }
    }
    b
}

/// A piano arrives without its movers.
pub fn piano(rng: &mut Rng) -> Vec<f32> {
    let mut b = silence(2.8);
    let crash = boulder(rng);
    mix(&mut b, &crash, 0.0, 0.8);
    // Every string at once, and none of them in tune any more.
    for i in 0..26 {
        let note = 33.0 + i as f32 * 2.3 + rng.range(-0.6, 0.6);
        let hz = midi_hz(note);
        let decay = rng.range(1.1, 2.6) * (1.15 - i as f32 / 40.0);
        let at = rng.range(0.0, 0.07);
        let modes = [
            mode(hz, decay, 0.16),
            mode(hz * 2.01, decay * 0.7, 0.1),
            mode(hz * 3.03, decay * 0.45, 0.06),
        ];
        strike(&mut b, at, &modes, rng.range(0.6, 1.0));
    }
    // A few keys hop off afterwards.
    for i in 0..6 {
        let at = 0.75 + i as f32 * rng.range(0.13, 0.2);
        let hz = midi_hz(rng.range(72.0, 92.0));
        strike(
            &mut b,
            at,
            &[mode(hz, 0.5, 0.2), mode(hz * 2.0, 0.3, 0.08)],
            1.0,
        );
        strike(&mut b, at, &[mode(1500.0, 0.02, 0.3)], 1.0);
    }
    b.iter_mut().for_each(|s| *s = soft(*s));
    fade_out(&mut b, 0.5);
    b
}

/// A cast-iron bathtub arrives. It is mostly a bell.
pub fn bathtub(rng: &mut Rng) -> Vec<f32> {
    let mut b = silence(2.2);
    let crash = boulder(rng);
    mix(&mut b, &crash, 0.0, 0.65);
    let hz = rng.range(205.0, 225.0);
    let shell = [
        mode(hz, 1.5, 0.75),
        mode(hz * 1.52, 1.2, 0.55),
        mode(hz * 2.44, 0.9, 0.5),
        mode(hz * 3.61, 0.7, 0.4),
        mode(hz * 5.23, 0.45, 0.3),
        mode(hz * 7.7, 0.25, 0.2),
    ];
    let mut at = 0.0;
    for gain in [1.0, 0.45, 0.25, 0.14, 0.08] {
        strike(&mut b, at, &shell, gain);
        at += rng.range(0.13, 0.2) * (0.6 + gain);
    }
    // One tap keeps dripping.
    for i in 0..3 {
        bubble(&mut b, 1.25 + 0.22 * i as f32, 900.0, 0.05, 0.25);
    }
    b.iter_mut().for_each(|s| *s = soft(*s));
    fade_out(&mut b, 0.3);
    b
}

/// A machine falls apart: a spring, a plank, and a wheel that rolls away.
pub fn machine_breaks(rng: &mut Rng) -> Vec<f32> {
    let mut b = silence(1.3);
    let snap = house::wood_break(rng);
    mix(&mut b, &snap, 0.0, 1.0);
    let hz = rng.range(300.0, 360.0);
    sproing(&mut b, 0.06, hz, 0.85, 0.6);
    for at in [0.22, 0.38] {
        let plank = house::wood_hit(rng);
        mix(&mut b, &plank, at, 0.6);
    }
    let clang = house::metal(rng);
    mix(&mut b, &clang, 0.5, 0.45);
    b
}

/// One blow of a hammer on a nail in a plank.
pub fn hammer(rng: &mut Rng) -> Vec<f32> {
    let mut b = silence(0.26);
    let hz = rng.range(2300.0, 2650.0);
    strike(
        &mut b,
        0.0,
        &[mode(hz, 0.05, 0.6), mode(hz * 1.51, 0.03, 0.4)],
        1.0,
    );
    let plank = rng.range(330.0, 400.0);
    let board = [
        mode(plank, 0.08, 1.0),
        mode(plank * 2.4, 0.05, 0.6),
        mode(plank * 4.1, 0.03, 0.3),
    ];
    strike(&mut b, 0.0, &board, 1.0);
    puff(
        &mut b,
        rng,
        0.0,
        Biquad::band_pass(1900.0, 0.8),
        0.0004,
        0.015,
        0.8,
    );
    b
}

/// A mattress catches it: a soft "whump" and tired springs.
pub fn mattress(rng: &mut Rng) -> Vec<f32> {
    let mut b = silence(0.95);
    thump(&mut b, 0.0, 200.0, 82.0, 0.2, 1.0);
    puff(
        &mut b,
        rng,
        0.0,
        Biquad::low_pass(900.0, 0.7),
        0.004,
        0.1,
        1.0,
    );
    let hz = rng.range(205.0, 245.0);
    sproing(&mut b, 0.03, hz, 0.75, 0.55);
    sproing(&mut b, 0.05, hz * 1.63, 0.45, 0.22);
    b
}

/// One room comes down while the rest of the house stays up. Unlike the fall of a whole house it
/// has a clear beginning and end: the floor lets go, everything in it drops, and it lands once.
pub fn room_falls(rng: &mut Rng) -> Vec<f32> {
    let mut b = silence(2.4);
    // The floor tears.
    for i in 0..4 {
        let snap = house::wood_break(rng);
        mix(
            &mut b,
            &snap,
            i as f32 * rng.range(0.05, 0.08),
            0.55 + 0.1 * i as f32,
        );
    }
    // A short drop with nothing but air, then the landing.
    let air = whoosh(rng, 0.4, 180.0, 700.0);
    mix(&mut b, &air, 0.14, 0.8);
    let lands = rng.range(0.42, 0.5);
    thump(&mut b, lands, 190.0, 44.0, 0.7, 1.6);
    thump(&mut b, lands, 380.0, 130.0, 0.2, 0.9);
    let mut dust = Biquad::low_pass(1900.0, 0.6);
    let start = samples(lands);
    for (i, s) in b[start..].iter_mut().enumerate() {
        let t = i as f32 / SR;
        if i % 32 == 0 {
            dust.set_low_pass(300.0 + 2600.0 * (-t * 4.0).exp(), 0.6);
        }
        *s += dust.tick(rng.noise()) * hit(t, 0.004, 1.2) * 1.5;
    }
    // Somebody's furniture: boards, plates, a lamp, and a pan that takes its time.
    for i in 0..12 {
        let k = i as f32 / 12.0;
        let piece = match i % 6 {
            0 | 3 => house::wood_hit(rng),
            1 => house::masonry(rng, 0.2),
            2 => house::tile(rng),
            4 => house::wood_break(rng),
            _ => house::glass(rng),
        };
        mix(&mut b, &piece, lands + 0.02 + k * 0.75, 0.6 * (1.1 - k));
    }
    let hz = rng.range(640.0, 760.0);
    let mut at = lands + 0.55;
    let mut wait = 0.17;
    for i in 0..9 {
        let pan = [mode(hz, 0.16, 0.5), mode(hz * 2.76, 0.1, 0.3)];
        strike(&mut b, at, &pan, 0.4 * (1.0 - i as f32 / 10.0));
        at += wait;
        wait *= 0.82;
    }
    b.iter_mut().for_each(|s| *s = soft(*s * 1.1));
    fade_out(&mut b, 0.3);
    b
}

/// Somebody lands on their back: a slide whistle, a flop, and a moment to think about it.
pub fn knocked_over(rng: &mut Rng) -> Vec<f32> {
    let mut b = silence(0.95);
    let mut phase = 0.0_f32;
    let fall = 0.34;
    for (i, s) in b.iter_mut().take(samples(fall)).enumerate() {
        let t = i as f32 / SR;
        let k = t / fall;
        phase = (phase + (1250.0 - 800.0 * k) * (1.0 + 0.02 * (TAU * 9.0 * t).sin()) / SR).fract();
        *s += (TAU * phase).sin() * (t / 0.01).min(1.0) * ((fall - t) / 0.03).min(1.0) * 0.45;
    }
    thump(&mut b, fall, 210.0, 72.0, 0.22, 1.2);
    puff(
        &mut b,
        rng,
        fall,
        Biquad::band_pass(620.0, 0.6),
        0.002,
        0.1,
        1.1,
    );
    thump(&mut b, fall + 0.17, 240.0, 110.0, 0.1, 0.45);
    puff(
        &mut b,
        rng,
        fall + 0.17,
        Biquad::band_pass(900.0, 0.7),
        0.002,
        0.06,
        0.4,
    );
    b
}

/// A shoe on the lawn.
pub fn step_grass(rng: &mut Rng) -> Vec<f32> {
    let mut b = silence(0.2);
    let v = rng.range(0.9, 1.1);
    thump(&mut b, 0.0, 210.0 * v, 100.0 * v, 0.07, 0.5);
    puff(
        &mut b,
        rng,
        0.0,
        Biquad::band_pass(1700.0 * v, 0.7),
        0.006,
        0.05,
        0.6,
    );
    puff(
        &mut b,
        rng,
        0.06,
        Biquad::band_pass(3100.0 * v, 0.8),
        0.012,
        0.05,
        0.35,
    );
    b
}

/// A shoe on floorboards.
pub fn step_floor(rng: &mut Rng) -> Vec<f32> {
    let mut b = silence(0.24);
    let v = rng.range(0.92, 1.08);
    let board = [
        mode(205.0 * v, 0.09, 0.9),
        mode(410.0 * v, 0.05, 0.5),
        mode(890.0 * v, 0.025, 0.3),
    ];
    strike(&mut b, 0.0, &board, 1.0);
    thump(&mut b, 0.0, 190.0 * v, 100.0 * v, 0.07, 0.5);
    puff(
        &mut b,
        rng,
        0.0,
        Biquad::band_pass(1500.0 * v, 0.7),
        0.001,
        0.02,
        0.4,
    );
    // The heel, then the toes.
    strike(&mut b, 0.075, &board, 0.3);
    b
}

/// Somebody sees stars: little birds circle the head. Nobody gets hurt.
pub fn dazed(rng: &mut Rng) -> Vec<f32> {
    let mut b = silence(1.5);
    for i in 0..9 {
        let start = samples(i as f32 * 0.155 + rng.range(0.0, 0.02));
        let base = if i % 3 == 0 { 2500.0 } else { 3000.0 } * rng.range(0.96, 1.04);
        let mut phase = 0.0_f32;
        for (j, s) in b.iter_mut().skip(start).take(samples(0.09)).enumerate() {
            let t = j as f32 / SR;
            phase = (phase + base * (1.0 + 0.22 * (TAU * 14.0 * t).sin()) / SR).fract();
            *s += (TAU * phase).sin() * swell(t, 0.09) * 0.6;
        }
    }
    b
}

/// The bang: a hard front edge, a deep body and dirt raining down.
pub fn explosion(rng: &mut Rng) -> Vec<f32> {
    let mut b = silence(2.0);
    puff(
        &mut b,
        rng,
        0.0,
        Biquad::band_pass(1400.0, 0.4),
        0.0005,
        0.1,
        2.4,
    );
    thump(&mut b, 0.0, 240.0, 38.0, 0.9, 1.7);
    thump(&mut b, 0.0, 420.0, 130.0, 0.22, 1.0);
    let mut f = Biquad::low_pass(2400.0, 0.6);
    for (i, s) in b.iter_mut().enumerate() {
        let t = i as f32 / SR;
        if i % 32 == 0 {
            f.set_low_pass(180.0 + 3200.0 * (-t * 5.0).exp(), 0.6);
        }
        *s = soft(*s + f.tick(rng.noise()) * hit(t, 0.003, 1.5) * 2.0);
    }
    let rain = dirt_fall(rng);
    mix(&mut b, &rain, 0.45, 0.35);
    fade_out(&mut b, 0.3);
    b
}

/// Adds a cloud of tiny noise grains, the crumbly part of falling dirt.
///
/// `shape` gives the density over time from 0 to 1, `low` and `high` the band the grains fall in.
struct Grains {
    per_second: f32,
    low: f32,
    high: f32,
    q: f32,
    length: f32,
    gain: f32,
}

impl Grains {
    fn add(&self, target: &mut [f32], rng: &mut Rng, shape: impl Fn(f32) -> f32) {
        let seconds = target.len() as f32 / SR;
        let count = (seconds * self.per_second) as usize;
        for _ in 0..count {
            let at = rng.range(0.0, seconds);
            let level = shape(at);
            if level <= 0.0 || !rng.chance(level) {
                continue;
            }
            // Squaring favours the low end of the band, as real crumbs do.
            let k = rng.unit();
            let hz = self.low * (self.high / self.low).powf(k * k);
            let length = self.length * rng.range(0.5, 1.6);
            let gain = self.gain * rng.range(0.3, 1.0) * (0.4 + 0.6 * level);
            puff(
                target,
                rng,
                at,
                Biquad::band_pass(hz, self.q),
                0.0008,
                length,
                gain,
            );
        }
    }
}

/// Loose dirt raining down.
pub(super) fn dirt_fall(rng: &mut Rng) -> Vec<f32> {
    let mut b = silence(1.1);
    Grains {
        per_second: 520.0,
        low: 280.0,
        high: 3400.0,
        q: 1.4,
        length: 0.016,
        gain: 0.7,
    }
    .add(&mut b, rng, |t| swell(t, 1.1).sqrt() * (1.0 - t / 1.6));
    for _ in 0..9 {
        let at = rng.range(0.05, 0.85);
        let hz = rng.range(120.0, 230.0);
        thump(&mut b, at, hz, hz * 0.6, 0.06, rng.range(0.1, 0.35));
    }
    b
}

/// A rising blip, which is the sound of a bubble closing.
pub(super) fn bubble(target: &mut [f32], at: f32, hz: f32, length: f32, gain: f32) {
    let mut phase = 0.0_f32;
    for (i, s) in target
        .iter_mut()
        .skip(samples(at))
        .take(samples(length))
        .enumerate()
    {
        let t = i as f32 / SR;
        phase += hz * (1.0 + 18.0 * t) / SR;
        *s += (std::f32::consts::TAU * phase).sin() * hit(t, 0.002, length) * gain;
    }
}
