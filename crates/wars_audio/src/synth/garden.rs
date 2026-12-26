//! What a garden and a kitchen have to throw, roll, shoot and spray.

use super::fight::{bubble, mode, whoosh};
use super::house;
use super::loops::{Engine, add, air, turning};
use super::voice::{AH, EH, OO, mumble, syllable};
use crate::dsp::*;
use std::f32::consts::TAU;

/// A garden gnome goes to pieces: one hollow knock, then shards.
pub fn gnome_smashes(rng: &mut Rng) -> Vec<f32> {
    let mut b = silence(0.95);
    let hz = rng.range(430.0, 520.0);
    strike(
        &mut b,
        0.0,
        &[
            mode(hz, 0.09, 1.0),
            mode(hz * 2.3, 0.06, 0.8),
            mode(hz * 4.4, 0.03, 0.5),
        ],
        1.0,
    );
    thump(&mut b, 0.0, 320.0, 130.0, 0.09, 0.9);
    puff(
        &mut b,
        rng,
        0.0,
        Biquad::band_pass(2300.0, 0.6),
        0.0005,
        0.05,
        1.4,
    );
    for i in 0..5 {
        let k = i as f32 / 5.0;
        let shard = house::tile(rng);
        mix(&mut b, &shard, 0.03 + 0.42 * k, 0.6 * (1.1 - k));
    }
    fade_out(&mut b, 0.1);
    b
}

/// A bowling ball meets something: round, heavy and dull.
pub fn ball_hits(rng: &mut Rng) -> Vec<f32> {
    let mut b = silence(0.6);
    let hz = rng.range(225.0, 255.0);
    strike(
        &mut b,
        0.0,
        &[
            mode(hz, 0.16, 1.0),
            mode(hz * 2.35, 0.1, 0.8),
            mode(hz * 4.1, 0.05, 0.5),
        ],
        1.2,
    );
    thump(&mut b, 0.0, 240.0, 62.0, 0.26, 1.4);
    puff(
        &mut b,
        rng,
        0.0,
        Biquad::band_pass(1300.0, 0.6),
        0.0005,
        0.03,
        0.9,
    );
    b
}

/// A bowling ball rolls on the lawn. Loops.
pub fn ball_rolls_grass(rng: &mut Rng) -> Vec<f32> {
    let mut b = air(
        rng,
        1.5,
        [
            (Biquad::band_pass(230.0, 0.8), 1.3),
            (Biquad::band_pass(1500.0, 0.6), 0.35),
        ],
    );
    for (i, s) in b.iter_mut().enumerate() {
        // It is not quite round any more.
        *s *= 0.65 + 0.35 * (TAU * 6.0 * i as f32 / SR).sin();
    }
    b
}

/// A bowling ball rolls on boards: "trrr-dok-trrr-dok". Loops.
pub fn ball_rolls_floor(rng: &mut Rng) -> Vec<f32> {
    const BOARDS: usize = 8;
    const BOARD: f32 = 0.2;
    let mut b = air(
        rng,
        BOARD * BOARDS as f32,
        [
            (Biquad::band_pass(190.0, 1.2), 1.6),
            (Biquad::band_pass(560.0, 1.0), 0.7),
        ],
    );
    for i in 0..BOARDS {
        let hz = rng.range(300.0, 360.0);
        let at = (i as f32 + 0.1) * BOARD;
        strike(
            &mut b,
            at,
            &[mode(hz, 0.07, 1.0), mode(hz * 2.4, 0.05, 0.6)],
            0.5,
        );
    }
    b
}

/// A frying pan spins through the air: "fwip-fwip-fwip". Loops.
pub fn pan_flies(rng: &mut Rng) -> Vec<f32> {
    let mut b = air(
        rng,
        1.0,
        [
            (Biquad::band_pass(950.0, 1.6), 1.0),
            (Biquad::band_pass(2400.0, 1.6), 0.6),
        ],
    );
    for (i, s) in b.iter_mut().enumerate() {
        let turn = 0.5 - 0.5 * (TAU * 9.0 * i as f32 / SR).cos();
        *s *= 0.06 + 0.94 * turn * turn;
    }
    b
}

/// The pan hits: "BONGgg". Nobody can hear it without a smile.
pub fn pan_hits(rng: &mut Rng) -> Vec<f32> {
    let mut b = silence(1.3);
    let hz = rng.range(520.0, 570.0);
    let iron = [
        mode(hz, 1.0, 1.0),
        mode(hz * 1.012, 0.95, 0.6),
        mode(hz * 2.16, 0.6, 0.8),
        mode(hz * 3.61, 0.4, 0.5),
        mode(hz * 5.3, 0.2, 0.4),
    ];
    strike(&mut b, 0.0, &iron, 0.8);
    thump(&mut b, 0.0, 380.0, 150.0, 0.08, 0.7);
    puff(
        &mut b,
        rng,
        0.0,
        Biquad::band_pass(2800.0, 0.8),
        0.0004,
        0.02,
        0.8,
    );
    b
}

/// The pan is caught by its handle: a slap, and a ring that a hand stops.
pub fn pan_caught(rng: &mut Rng) -> Vec<f32> {
    let mut b = silence(0.32);
    puff(
        &mut b,
        rng,
        0.0,
        Biquad::band_pass(1300.0, 0.7),
        0.0008,
        0.04,
        1.5,
    );
    thump(&mut b, 0.0, 280.0, 140.0, 0.06, 0.8);
    strike(
        &mut b,
        0.0,
        &[mode(545.0, 0.16, 1.0), mode(1177.0, 0.1, 0.6)],
        0.5,
    );
    b
}

/// The rubber of the giant slingshot under load. The more power, the higher it is played. Loops.
pub fn sling_stretches(_rng: &mut Rng) -> Vec<f32> {
    let mut skin = [
        Biquad::band_pass(520.0, 5.0),
        Biquad::band_pass(1240.0, 5.0),
    ];
    turning(1.0, |t| {
        // Rubber sticks and slips: a slow creak that stumbles.
        let turn = 34.0 * t + 0.9 * (TAU * 2.0 * t).sin() + 0.4 * (TAU * 5.0 * t).sin();
        let slip = (1.0 - turn.rem_euclid(1.0)).powi(6) * 2.0 - 0.3;
        skin[0].tick(slip) * 2.4 + skin[1].tick(slip) * 1.4
    })
}

/// It lets go: "TWAAANGngng", and the load is gone.
pub fn sling_fires(rng: &mut Rng) -> Vec<f32> {
    let mut b = silence(1.2);
    let air = whoosh(rng, 0.5, 400.0, 2300.0);
    mix(&mut b, &air, 0.0, 0.9);
    puff(
        &mut b,
        rng,
        0.0,
        Biquad::band_pass(1900.0, 0.7),
        0.0005,
        0.03,
        1.4,
    );
    let hz = rng.range(98.0, 108.0);
    let mut phase = 0.0_f32;
    let mut mouth = Biquad::low_pass(2600.0, 1.4);
    for (i, s) in b.iter_mut().enumerate() {
        let t = i as f32 / SR;
        let flap = (TAU * (13.0 - 4.0 * t) * t).sin();
        phase = (phase + hz * (1.0 + 1.3 * (-t * 16.0).exp() + 0.1 * flap) / SR).fract();
        if i % 32 == 0 {
            mouth.set_low_pass(500.0 + 2300.0 * (-t * 5.0).exp(), 1.6);
        }
        *s += mouth.tick(1.0 - 2.0 * phase) * hit(t, 0.002, 1.1) * (0.8 + 0.2 * flap) * 1.1;
    }
    b
}

/// The fuse of a firework.
pub fn fuse(rng: &mut Rng) -> Vec<f32> {
    let mut b = silence(0.7);
    puff(
        &mut b,
        rng,
        0.0,
        Biquad::high_pass(3000.0, 0.7),
        0.004,
        0.9,
        0.5,
    );
    for _ in 0..45 {
        let (at, hz) = (rng.range(0.0, 0.64), rng.range(3000.0, 9000.0));
        puff(
            &mut b,
            rng,
            at,
            Biquad::band_pass(hz, 2.0),
            0.0004,
            0.01,
            0.9,
        );
    }
    b
}

/// A firework climbs for a second: "fweeeeeEEE".
pub fn rocket_flies(rng: &mut Rng) -> Vec<f32> {
    let length = 1.0;
    let mut b = silence(length);
    let (mut phase, top) = (0.0_f32, rng.range(3000.0, 3500.0));
    let mut jet = Biquad::high_pass(1500.0, 0.7);
    for (i, s) in b.iter_mut().enumerate() {
        let t = i as f32 / SR;
        let k = t / length;
        let hz = 1250.0 * (top / 1250.0).powf(k.sqrt()) * (1.0 + 0.02 * (TAU * 19.0 * t).sin());
        phase = (phase + hz / SR).fract();
        let edge = (t / 0.01).min(1.0) * ((length - t) / 0.03).min(1.0);
        *s = ((TAU * phase).sin() * (0.5 + 0.5 * k)
            + jet.tick(rng.noise()) * 0.5 * (1.0 - 0.7 * k))
            * edge;
    }
    b
}

/// A small bang, and a handful of coloured stars that crackle as they go out.
pub fn rocket_bangs(rng: &mut Rng) -> Vec<f32> {
    let mut b = silence(1.3);
    puff(
        &mut b,
        rng,
        0.0,
        Biquad::band_pass(1100.0, 0.5),
        0.0005,
        0.07,
        2.0,
    );
    thump(&mut b, 0.0, 330.0, 85.0, 0.22, 1.2);
    for _ in 0..34 {
        let k = rng.unit();
        let (at, hz) = (0.1 + 0.95 * k, rng.range(2600.0, 7600.0));
        if rng.chance(0.4) {
            strike(&mut b, at, &[mode(hz * 0.7, 0.09, 1.0)], 0.22 * (1.1 - k));
        }
        puff(
            &mut b,
            rng,
            at,
            Biquad::band_pass(hz, 1.6),
            0.0004,
            0.014,
            0.9 * (1.1 - k),
        );
    }
    b
}

fn mower() -> Engine {
    Engine {
        firing: 56.0,
        cylinders: 2,
        body: [(260.0, 1.6, 1.0), (820.0, 2.0, 1.0), (2100.0, 1.6, 0.7)],
        drive: 1.9,
    }
}

/// A runaway lawnmower. Loops.
pub fn mower_runs(rng: &mut Rng) -> Vec<f32> {
    let mut b = mower().run(rng, 1.5);
    let grass = air(rng, 1.5, [(Biquad::band_pass(3000.0, 0.7), 1.0)]);
    for (i, (s, g)) in b.iter_mut().zip(&grass).enumerate() {
        // The blade.
        *s += g * 0.5 * (0.5 + 0.5 * (TAU * 28.0 * i as f32 / SR).sin());
    }
    b
}

/// The cord is pulled: twice for nothing, and then it catches. Nothing else in the fight starts
/// like this, so it is a warning by itself.
pub fn mower_starts(rng: &mut Rng) -> Vec<f32> {
    let mut b = silence(1.7);
    for (at, putters) in [(0.0, 3), (0.5, 4)] {
        let cord = whoosh(rng, 0.2, 900.0, 3200.0);
        mix(&mut b, &cord, at, 1.1);
        for i in 0..putters {
            let t = at + 0.16 + 0.06 * i as f32 * (1.0 + 0.2 * i as f32);
            thump(&mut b, t, 260.0, 110.0, 0.05, 0.8 - 0.15 * i as f32);
            puff(
                &mut b,
                rng,
                t,
                Biquad::band_pass(800.0, 1.0),
                0.001,
                0.03,
                0.8,
            );
        }
    }
    let cord = whoosh(rng, 0.2, 900.0, 3400.0);
    mix(&mut b, &cord, 0.98, 1.1);
    let mut engine = mower().run(rng, 0.5);
    for (i, s) in engine.iter_mut().enumerate() {
        *s *= (i as f32 / SR / 0.2).min(1.0);
    }
    mix(&mut b, &engine, 1.13, 1.0);
    fade_out(&mut b, 0.12);
    b
}

/// The mower has met a wall: it coughs, stumbles and stops.
pub fn mower_chokes(rng: &mut Rng) -> Vec<f32> {
    let mut b = silence(1.4);
    let clank = house::metal(rng);
    mix(&mut b, &clank, 0.0, 1.0);
    let mut at = 0.02;
    for i in 0..13 {
        let k = i as f32 / 13.0;
        let gain = (1.0 - 0.6 * k) * rng.range(0.7, 1.1);
        thump(&mut b, at, 250.0, 95.0, 0.07, gain);
        puff(
            &mut b,
            rng,
            at,
            Biquad::band_pass(820.0 - 350.0 * k, 1.0),
            0.001,
            0.045,
            1.2 * gain,
        );
        at += 0.035 + 0.13 * k * k + rng.range(0.0, 0.03);
    }
    // The last breath.
    puff(
        &mut b,
        rng,
        at.min(1.1),
        Biquad::band_pass(1700.0, 0.8),
        0.03,
        0.2,
        0.4,
    );
    b
}

/// Water leaves a nozzle. Loops.
pub fn hose_sprays(rng: &mut Rng) -> Vec<f32> {
    let mut b = air(
        rng,
        1.5,
        [
            (Biquad::high_pass(3200.0, 0.7), 0.7),
            (Biquad::band_pass(1700.0, 0.7), 0.5),
        ],
    );
    for (i, s) in b.iter_mut().enumerate() {
        *s *= 0.88 + 0.12 * (TAU * 4.0 * i as f32 / SR).sin();
    }
    b
}

/// Water meets a wall or the lawn. Played slower, it is a whole truck of water. Loops.
pub fn water_splashes(rng: &mut Rng) -> Vec<f32> {
    let mut b = air(
        rng,
        2.0,
        [
            (Biquad::band_pass(850.0, 0.5), 1.0),
            (Biquad::band_pass(2600.0, 0.7), 0.6),
        ],
    );
    for _ in 0..90 {
        let (at, hz) = (rng.range(0.0, 1.9), rng.range(420.0, 1500.0));
        bubble(&mut b, at, hz, 0.05, rng.range(0.15, 0.5));
    }
    b
}

/// Thick paint runs down a wall: "blop, blop ... blop". It starts a moment after the splash, so that
/// it says one thing more: this one has hit the house.
pub fn paint_runs(rng: &mut Rng) -> Vec<f32> {
    let mut b = silence(1.3);
    let mut smear = Biquad::band_pass(700.0, 1.2);
    for (i, s) in b.iter_mut().enumerate() {
        let t = i as f32 / SR;
        if i % 32 == 0 {
            smear.set_band_pass(900.0 - 450.0 * t, 1.2);
        }
        *s = smear.tick(rng.noise()) * swell(t - 0.08, 0.9) * 0.3;
    }
    let mut at = 0.16;
    for i in 0..7 {
        let k = i as f32 / 7.0;
        let hz = rng.range(330.0, 420.0) * (1.5 - 0.6 * k);
        bubble(&mut b, at, hz, 0.075, 1.0 - 0.6 * k);
        at += 0.07 + 0.16 * k + rng.range(0.0, 0.03);
    }
    b
}

/// Paint in the face: "pfff-blblblbl-beh!". Played at the pitch of whoever it is.
pub fn splutters(rng: &mut Rng) -> Vec<f32> {
    let mut b = silence(0.95);
    puff(
        &mut b,
        rng,
        0.0,
        Biquad::band_pass(1700.0, 0.7),
        0.03,
        0.12,
        0.9,
    );
    let hz = rng.range(185.0, 205.0);
    let mut lips = mumble(rng, hz, 1.1, 0.35, &[syllable(0.42, OO, EH, (1.25, 0.95))]);
    for (i, s) in lips.iter_mut().enumerate() {
        // Loose lips flap about 22 times a second.
        let flap = 0.5 - 0.5 * (TAU * 22.0 * i as f32 / SR).cos();
        *s *= 0.08 + 1.1 * flap;
    }
    mix(&mut b, &lips, 0.1, 1.0);
    let words = [syllable(0.2, EH, AH, (1.35, 0.8))];
    let beh = mumble(rng, hz, 1.1, 0.2, &words);
    mix(&mut b, &beh, 0.6, 1.0);
    b
}

/// A leaf blower: a whine with a storm in it. Loops.
pub fn blower_runs(rng: &mut Rng) -> Vec<f32> {
    let mut b = turning(1.0, |t| {
        let whine: f32 = [(1.0, 1.0), (2.0, 0.8), (3.0, 0.4), (4.0, 0.35), (6.0, 0.2)]
            .iter()
            .map(|(n, gain)| (TAU * 226.0 * n * t + 0.8 * (TAU * 6.0 * t).sin()).sin() * gain)
            .sum();
        soft(whine * 0.8) * 0.6
    });
    let storm = air(
        rng,
        1.0,
        [
            (Biquad::band_pass(1300.0, 0.5), 1.0),
            (Biquad::high_pass(4000.0, 0.7), 0.4),
        ],
    );
    add(&mut b, &storm, 1.0);
    b
}
