//! Machines and shields: the potato cannon, the laser, the mattress and the mirror, and what
//! somebody carries out of the house to use against the other one.

use super::fight::{bubble, mode, rock_wall, sproing, whoosh};
use super::house;
use super::loops::{Engine, add, air, turning};
use crate::dsp::*;
use std::f32::consts::TAU;

/// Adds a tone whose pitch goes from `from` to `to` hertz, evenly to the ear. `shape` is its
/// loudness and gets the share of the time that has passed.
fn slide(
    target: &mut [f32],
    at: f32,
    length: f32,
    (from, to): (f32, f32),
    overtones: &[f32],
    shape: impl Fn(f32) -> f32,
) {
    let start = samples(at).min(target.len());
    let mut phase = 0.0_f32;
    for (i, s) in target[start..].iter_mut().enumerate() {
        let k = i as f32 / SR / length;
        if k >= 1.0 {
            break;
        }
        // Whole numbers of turns can be dropped, because every overtone is a whole number too.
        phase = (phase + from * (to / from).powf(k) / SR).fract();
        let edge = (k * length / 0.004).min(1.0) * ((1.0 - k) * length / 0.012).min(1.0);
        let tone: f32 = overtones
            .iter()
            .enumerate()
            .map(|(n, gain)| (TAU * phase * (n + 1) as f32).sin() * gain)
            .sum();
        *s += tone * shape(k) * edge;
    }
}

/// A potato leaves the tube: "thoomp".
pub fn cannon_shot(rng: &mut Rng) -> Vec<f32> {
    let mut b = silence(0.55);
    let tube = rng.range(182.0, 205.0);
    puff(
        &mut b,
        rng,
        0.0,
        Biquad::low_pass(950.0, 0.8),
        0.001,
        0.12,
        1.6,
    );
    thump(&mut b, 0.0, 430.0, 88.0, 0.24, 1.3);
    let ring = [
        mode(tube, 0.22, 1.0),
        mode(tube * 2.02, 0.14, 0.6),
        mode(tube * 3.05, 0.08, 0.35),
    ];
    strike(&mut b, 0.0, &ring, 0.9);
    let gas = whoosh(rng, 0.3, 500.0, 2400.0);
    mix(&mut b, &gas, 0.02, 0.45);
    b
}

/// Potatoes roll into the tube, each a bit higher than the last, because the tube gets shorter.
pub fn cannon_fills(rng: &mut Rng) -> Vec<f32> {
    let mut b = silence(1.5);
    for i in 0..5 {
        let at = 0.24 * i as f32 + rng.range(0.0, 0.05);
        let hz = 190.0 * (1.0 + 0.13 * i as f32);
        strike(
            &mut b,
            at,
            &[
                mode(hz, 0.13, 1.0),
                mode(hz * 2.0, 0.08, 0.6),
                mode(hz * 3.1, 0.04, 0.4),
            ],
            0.9,
        );
        thump(&mut b, at, 300.0, 120.0, 0.07, 0.6);
        puff(
            &mut b,
            rng,
            at + 0.05,
            Biquad::band_pass(700.0, 1.2),
            0.03,
            0.09,
            0.35,
        );
    }
    b
}

/// The tube is full: a valve hisses, and a latch closes.
pub fn cannon_ready(rng: &mut Rng) -> Vec<f32> {
    let mut b = silence(0.55);
    puff(
        &mut b,
        rng,
        0.0,
        Biquad::high_pass(2600.0, 0.7),
        0.01,
        0.2,
        0.8,
    );
    strike(
        &mut b,
        0.2,
        &[
            mode(720.0, 0.09, 1.0),
            mode(1680.0, 0.06, 0.7),
            mode(3150.0, 0.03, 0.4),
        ],
        1.2,
    );
    thump(&mut b, 0.2, 240.0, 110.0, 0.09, 0.9);
    b
}

/// A potato bursts.
pub fn splat(rng: &mut Rng) -> Vec<f32> {
    let mut b = silence(0.5);
    puff(
        &mut b,
        rng,
        0.0,
        Biquad::low_pass(1500.0, 1.1),
        0.001,
        0.07,
        1.8,
    );
    thump(&mut b, 0.0, 300.0, 110.0, 0.1, 0.9);
    for _ in 0..9 {
        let k = rng.unit();
        bubble(
            &mut b,
            0.02 + 0.3 * k * k,
            rng.range(380.0, 1100.0),
            0.035,
            0.45 * (1.1 - k),
        );
        let hz = rng.range(700.0, 2300.0);
        puff(
            &mut b,
            rng,
            0.03 + 0.34 * k,
            Biquad::band_pass(hz, 1.5),
            0.002,
            0.03,
            0.5 * (1.1 - k),
        );
    }
    b
}

/// The laser warms up: a hum that climbs for two seconds while its pulse gets faster. Whoever hears
/// it from over the fence knows how long is left.
pub fn laser_warms(_rng: &mut Rng) -> Vec<f32> {
    let length = 2.0;
    let mut b = silence(length);
    let beat = |k: f32| {
        // Pulses from 5 to 21 a second.
        let turns = length * (5.0 * k + 8.0 * k * k);
        0.6 + 0.4 * (TAU * turns).cos()
    };
    slide(
        &mut b,
        0.0,
        length,
        (120.0, 980.0),
        &[1.0, 0.6, 0.45, 0.25, 0.18],
        |k| (0.3 + 0.7 * k) * beat(k),
    );
    slide(&mut b, 0.0, length, (363.0, 2950.0), &[0.25], |k| k * k);
    b
}

/// The beam. A steady, angry buzz. Loops.
pub fn laser_burns(rng: &mut Rng) -> Vec<f32> {
    let mut b = turning(1.0, |t| {
        let buzz: f32 = (1..14)
            .map(|n| (TAU * 122.0 * n as f32 * t).sin() / (n as f32).powf(0.6))
            .sum();
        let edge = (TAU * 1952.0 * t).sin() * (0.5 + 0.5 * (TAU * 30.0 * t).sin());
        soft(buzz * 0.5 * (0.8 + 0.2 * (TAU * 15.0 * t).sin())) + 0.3 * edge
    });
    let hiss = air(rng, 1.0, [(Biquad::high_pass(4200.0, 0.7), 1.0)]);
    add(&mut b, &hiss, 0.08);
    b
}

/// Where the beam meets a wall: bacon in a hot pan. Loops.
pub fn laser_sizzles(rng: &mut Rng) -> Vec<f32> {
    let mut b = air(rng, 1.6, [(Biquad::band_pass(5200.0, 0.8), 0.35)]);
    // Drops stay away from the ends, so that none is cut in half.
    for _ in 0..120 {
        let (at, hz) = (rng.range(0.0, 1.55), rng.range(2200.0, 7500.0));
        let gain = rng.range(0.3, 1.3);
        puff(
            &mut b,
            rng,
            at,
            Biquad::band_pass(hz, 2.5),
            0.0005,
            0.011,
            gain,
        );
    }
    b
}

/// The power goes away: a hum that sinks into nothing.
pub fn power_down(_rng: &mut Rng) -> Vec<f32> {
    let mut b = silence(1.0);
    slide(
        &mut b,
        0.0,
        1.0,
        (760.0, 62.0),
        &[1.0, 0.55, 0.4, 0.2],
        |k| (1.0 - k).powf(1.3),
    );
    strike(
        &mut b,
        0.0,
        &[mode(1500.0, 0.03, 1.0), mode(620.0, 0.05, 0.8)],
        0.7,
    );
    b
}

/// The laser is cool again: two polite blips.
pub fn laser_ready(_rng: &mut Rng) -> Vec<f32> {
    let mut b = silence(0.32);
    slide(&mut b, 0.0, 0.11, (1046.0, 1046.0), &[1.0, 0.2], |_| 0.8);
    slide(&mut b, 0.14, 0.16, (1568.0, 1568.0), &[1.0, 0.2], |k| {
        1.0 - k
    });
    b
}

/// The mirror sends the beam back: a glassy "zzwing!"
pub fn laser_returns(_rng: &mut Rng) -> Vec<f32> {
    let mut b = silence(0.8);
    let glass = [
        mode(2093.0, 0.7, 1.0),
        mode(3136.0, 0.5, 0.6),
        mode(5274.0, 0.3, 0.35),
    ];
    strike(&mut b, 0.0, &glass, 0.8);
    slide(&mut b, 0.0, 0.32, (420.0, 3300.0), &[0.8, 0.4, 0.3], |k| {
        1.0 - 0.6 * k
    });
    slide(&mut b, 0.05, 0.3, (426.0, 3340.0), &[0.5], |k| 1.0 - k);
    b
}

/// Somebody carries a mattress: "fwump".
pub fn mattress_moves(rng: &mut Rng) -> Vec<f32> {
    let mut b = silence(0.6);
    puff(
        &mut b,
        rng,
        0.0,
        Biquad::low_pass(620.0, 0.7),
        0.02,
        0.2,
        1.4,
    );
    thump(&mut b, 0.01, 150.0, 80.0, 0.15, 0.6);
    sproing(&mut b, 0.06, rng.range(290.0, 330.0), 0.35, 0.12);
    b
}

/// The cover gives up: a long rip, and springs that want out.
pub fn mattress_tears(rng: &mut Rng) -> Vec<f32> {
    let mut b = silence(1.3);
    let (rip, mut turn) = (0.5, 0.0_f32);
    let mut cloth = Biquad::band_pass(1500.0, 0.9);
    for (i, s) in b.iter_mut().take(samples(rip)).enumerate() {
        let k = i as f32 / SR / rip;
        if i % 32 == 0 {
            cloth.set_band_pass(1300.0 + 2600.0 * k, 0.9);
        }
        // One thread after the other, faster and faster.
        turn = (turn + (55.0 + 150.0 * k) / SR).fract();
        *s += cloth.tick(rng.noise())
            * (1.0 - turn).powi(2)
            * (0.5 + k)
            * ((1.0 - k) / 0.1).min(1.0)
            * 1.8;
    }
    for (i, hz) in [260.0, 390.0, 310.0, 520.0].into_iter().enumerate() {
        let at = rip - 0.06 + 0.13 * i as f32;
        sproing(
            &mut b,
            at,
            hz * rng.range(0.95, 1.06),
            0.5,
            0.4 - 0.06 * i as f32,
        );
    }
    b
}

/// A big mirror wobbles in somebody's hands: "wubba-wub".
pub fn mirror_moves(rng: &mut Rng) -> Vec<f32> {
    let mut b = silence(0.75);
    let hz = rng.range(230.0, 260.0);
    let mut phase = 0.0_f32;
    for (i, s) in b.iter_mut().enumerate() {
        let t = i as f32 / SR;
        let bend = (TAU * 7.0 * t).sin();
        phase = (phase + hz * (1.0 + 0.3 * bend) / SR).fract();
        let tone =
            (TAU * phase).sin() + 0.5 * (TAU * phase * 2.0).sin() + 0.3 * (TAU * phase * 5.0).sin();
        *s = tone * (0.6 + 0.4 * bend) * hit(t, 0.02, 0.8);
    }
    strike(
        &mut b,
        0.0,
        &[mode(2600.0, 0.12, 1.0), mode(4100.0, 0.08, 0.6)],
        0.35,
    );
    b
}

/// The mirror shatters, and the last bits play a small tune on the floor. Seven years of bad luck.
pub fn mirror_breaks(rng: &mut Rng) -> Vec<f32> {
    let mut b = silence(1.6);
    for (at, gain) in [(0.0, 1.0), (0.05, 0.7), (0.13, 0.5)] {
        let pane = house::glass(rng);
        mix(&mut b, &pane, at, gain);
    }
    for i in 0..16 {
        let k = i as f32 / 16.0;
        let hz = rng.range(2400.0, 6400.0) * (1.0 - 0.3 * k);
        let at = 0.12 + 1.0 * k + rng.range(0.0, 0.05);
        strike(
            &mut b,
            at,
            &[mode(hz, 0.16, 1.0), mode(hz * 1.51, 0.09, 0.5)],
            0.35 * (1.1 - k),
        );
    }
    b
}

/// A vacuum cleaner. Its motor is heard through its pitch: slow while it sucks, fast before it
/// shoots. Loops.
pub fn vacuum_runs(rng: &mut Rng) -> Vec<f32> {
    let mut b = turning(1.0, |t| {
        let motor: f32 = [(1.0, 1.0), (2.0, 0.7), (3.0, 0.5), (5.0, 0.3), (8.0, 0.25)]
            .iter()
            .map(|(n, gain)| (TAU * 311.0 * n * t).sin() * gain)
            .sum();
        soft(motor * 0.6) * (0.9 + 0.1 * (TAU * 11.0 * t).sin())
    });
    let suction = air(
        rng,
        1.0,
        [
            (Biquad::band_pass(1900.0, 0.6), 1.0),
            (Biquad::band_pass(620.0, 1.5), 0.8),
        ],
    );
    add(&mut b, &suction, 0.8);
    b
}

/// Furniture sticks to the nozzle: "sss-THUP".
pub fn vacuum_catches(rng: &mut Rng) -> Vec<f32> {
    let mut b = silence(0.45);
    slide(&mut b, 0.0, 0.13, (240.0, 900.0), &[0.6, 0.3], |k| {
        0.3 + 0.7 * k
    });
    let breath = whoosh(rng, 0.14, 700.0, 3000.0);
    mix(&mut b, &breath, 0.0, 0.8);
    thump(&mut b, 0.13, 420.0, 120.0, 0.13, 1.5);
    puff(
        &mut b,
        rng,
        0.13,
        Biquad::band_pass(900.0, 0.7),
        0.0008,
        0.03,
        1.2,
    );
    b
}

/// The drum of a washing machine at full spin, a little out of balance. Loops.
pub fn washer_spins(rng: &mut Rng) -> Vec<f32> {
    let mut b = turning(1.0, |t| {
        let heavy = 0.5 + 0.5 * (TAU * 8.0 * t).sin();
        let drum =
            (TAU * 96.0 * t).sin() + 0.6 * (TAU * 192.0 * t).sin() + 0.4 * (TAU * 384.0 * t).sin();
        soft(drum * (0.3 + heavy)) * 0.7 + 0.16 * (TAU * 1150.0 * t).sin()
    });
    let water = air(rng, 1.0, [(Biquad::band_pass(750.0, 0.7), 1.0)]);
    for (i, (s, w)) in b.iter_mut().zip(&water).enumerate() {
        *s += w * (0.6 + 0.4 * (TAU * 8.0 * i as f32 / SR).sin());
    }
    b
}

/// A washing machine lands after a hop.
pub fn washer_hops(rng: &mut Rng) -> Vec<f32> {
    let mut b = silence(0.7);
    thump(&mut b, 0.0, 190.0, 58.0, 0.28, 1.4);
    let hz = rng.range(240.0, 275.0);
    let panel = [
        mode(hz, 0.32, 1.0),
        mode(hz * 1.73, 0.24, 0.8),
        mode(hz * 2.94, 0.16, 0.6),
        mode(hz * 4.6, 0.1, 0.4),
    ];
    strike(&mut b, 0.0, &panel, 0.8);
    strike(&mut b, 0.1, &panel, 0.25);
    puff(
        &mut b,
        rng,
        0.0,
        Biquad::band_pass(1400.0, 0.6),
        0.0006,
        0.05,
        1.0,
    );
    b
}

/// The machine leans on a wall and shakes everything in the room. Loops.
pub fn washer_rattles(rng: &mut Rng) -> Vec<f32> {
    const BLOWS: usize = 28;
    const LENGTH: f32 = 2.0;
    let mut b = air(rng, LENGTH, [(Biquad::band_pass(420.0, 0.8), 0.5)]);
    for i in 0..BLOWS {
        let at = (i as f32 + 0.1) * LENGTH / BLOWS as f32;
        let gain = if i % 2 == 0 { 1.0 } else { 0.6 } * rng.range(0.7, 1.1);
        let hz = rng.range(320.0, 420.0);
        // Short enough to be over before the loop is.
        strike(
            &mut b,
            at,
            &[
                mode(hz, 0.045, 1.0),
                mode(hz * 2.6, 0.035, 0.7),
                mode(hz * 6.1, 0.02, 0.5),
            ],
            gain,
        );
        thump(&mut b, at, 210.0, 90.0, 0.045, 0.9 * gain);
    }
    b
}

/// The water leaves: "glug-glug-glug-shlrrp".
pub fn washer_drains(rng: &mut Rng) -> Vec<f32> {
    let mut b = silence(1.9);
    let mut at = 0.0;
    for i in 0..11 {
        let hz = rng.range(230.0, 330.0) + 14.0 * i as f32;
        bubble(&mut b, at, hz, 0.1, 1.0);
        puff(
            &mut b,
            rng,
            at + 0.01,
            Biquad::band_pass(800.0, 1.4),
            0.01,
            0.06,
            0.35,
        );
        at += 0.15 - 0.007 * i as f32;
    }
    let mut throat = Biquad::band_pass(600.0, 3.0);
    let start = samples(1.25);
    for (i, s) in b[start..].iter_mut().enumerate() {
        let t = i as f32 / SR;
        if i % 32 == 0 {
            throat.set_band_pass(600.0 + 1500.0 * t / 0.5, 3.0);
        }
        *s += throat.tick(rng.noise()) * swell(t, 0.5) * (0.5 + 0.5 * (TAU * 26.0 * t).sin()) * 2.0;
    }
    b
}

/// The wheels of a tennis ball machine come up to speed.
pub fn tennis_starts(rng: &mut Rng) -> Vec<f32> {
    let mut b = silence(1.2);
    slide(
        &mut b,
        0.0,
        1.2,
        (130.0, 640.0),
        &[1.0, 0.5, 0.5, 0.2],
        |k| (0.5 + 0.5 * k) * ((1.0 - k) / 0.15).min(1.0),
    );
    strike(
        &mut b,
        0.0,
        &[mode(1900.0, 0.03, 1.0), mode(870.0, 0.05, 0.8)],
        0.8,
    );
    let belt = whoosh(rng, 1.2, 500.0, 1700.0);
    mix(&mut b, &belt, 0.0, 0.5);
    b
}

/// A tennis ball leaves: "pock".
pub fn tennis_shot(rng: &mut Rng) -> Vec<f32> {
    let mut b = silence(0.22);
    thump(&mut b, 0.0, 700.0, 260.0, 0.08, 1.2);
    let hz = rng.range(540.0, 620.0);
    strike(
        &mut b,
        0.0,
        &[mode(hz, 0.07, 1.0), mode(hz * 2.2, 0.04, 0.4)],
        0.8,
    );
    puff(
        &mut b,
        rng,
        0.0,
        Biquad::band_pass(1700.0, 0.7),
        0.0006,
        0.02,
        0.9,
    );
    b
}

/// A tennis ball bounces, softer each time.
pub fn tennis_bounces(rng: &mut Rng) -> Vec<f32> {
    let mut b = silence(0.75);
    let (mut at, mut gain, mut wait) = (0.0, 1.0, rng.range(0.24, 0.28));
    for _ in 0..4 {
        thump(&mut b, at, 380.0, 190.0, 0.07, gain);
        puff(
            &mut b,
            rng,
            at,
            Biquad::band_pass(1100.0, 0.8),
            0.001,
            0.02,
            0.6 * gain,
        );
        at += wait;
        wait *= 0.66;
        gain *= 0.5;
    }
    b
}

/// A giant magnet hums. Its pitch says how strong it is. Loops.
pub fn magnet_hums(_rng: &mut Rng) -> Vec<f32> {
    turning(1.0, |t| {
        // Only odd overtones, as a transformer has.
        let hum: f32 = [(1.0, 1.0), (3.0, 0.9), (5.0, 0.7), (7.0, 0.45), (11.0, 0.3)]
            .iter()
            .map(|(n, gain)| (TAU * 100.0 * n * t).sin() * gain)
            .sum();
        let throb = 0.65 + 0.35 * (TAU * 4.0 * t).sin();
        soft(hum * 0.7) * throb + 0.2 * (TAU * 1300.0 * t).sin() * throb * throb
    })
}

/// Something of metal sticks to the magnet: "CLANGgg".
pub fn magnet_catches(rng: &mut Rng) -> Vec<f32> {
    let mut b = silence(1.4);
    let hz = rng.range(300.0, 340.0);
    let bell = [
        mode(hz, 1.1, 0.8),
        mode(hz * 1.83, 0.9, 1.0),
        mode(hz * 2.76, 0.7, 0.8),
        mode(hz * 4.11, 0.45, 0.6),
        mode(hz * 6.3, 0.25, 0.5),
    ];
    strike(&mut b, 0.0, &bell, 0.8);
    strike(&mut b, 0.07, &bell, 0.3);
    thump(&mut b, 0.0, 260.0, 85.0, 0.2, 1.0);
    puff(
        &mut b,
        rng,
        0.0,
        Biquad::high_pass(2500.0, 0.7),
        0.0004,
        0.03,
        0.9,
    );
    b
}

/// The engine of the water truck and of the crane, a big and patient diesel. Loops.
pub fn truck_runs(rng: &mut Rng) -> Vec<f32> {
    let engine = Engine {
        firing: 39.0,
        cylinders: 6,
        body: [(170.0, 1.4, 1.0), (430.0, 1.8, 0.9), (1250.0, 1.4, 0.7)],
        drive: 1.8,
    };
    let mut b = engine.run(rng, 2.0);
    let fan = air(rng, 2.0, [(Biquad::band_pass(900.0, 0.6), 1.0)]);
    add(&mut b, &fan, 0.25);
    b
}

/// It stops: a small squeal, and "pssshhht".
pub fn truck_brakes(rng: &mut Rng) -> Vec<f32> {
    let mut b = silence(1.25);
    slide(&mut b, 0.0, 0.4, (1500.0, 1180.0), &[0.7, 0.35, 0.2], |k| {
        swell(k, 1.0) * 0.6 + 0.1 * (1.0 - k)
    });
    puff(
        &mut b,
        rng,
        0.38,
        Biquad::high_pass(1800.0, 0.6),
        0.012,
        0.6,
        1.1,
    );
    thump(&mut b, 0.38, 140.0, 70.0, 0.12, 0.7);
    b
}

/// The crane turns its arm: "beep ... beep ...". Loops.
pub fn crane_beeps(_rng: &mut Rng) -> Vec<f32> {
    let mut b = silence(0.9);
    slide(
        &mut b,
        0.05,
        0.38,
        (1250.0, 1250.0),
        &[1.0, 0.0, 0.25],
        |_| 0.8,
    );
    b
}

/// The wrecking ball swings: links of a chain under load, and a lot of air.
pub fn crane_swings(rng: &mut Rng) -> Vec<f32> {
    let mut b = silence(1.7);
    let wind = whoosh(rng, 1.5, 130.0, 620.0);
    mix(&mut b, &wind, 0.12, 2.2);
    for i in 0..13 {
        let hz = rng.range(900.0, 1500.0);
        let gain = 0.6 * (1.0 - i as f32 / 15.0);
        strike(
            &mut b,
            i as f32 * 0.075 + rng.range(0.0, 0.03),
            &[mode(hz, 0.07, 1.0), mode(hz * 2.3, 0.04, 0.7)],
            gain,
        );
    }
    let rope = house::creak(rng, 0.5);
    mix(&mut b, &rope, 0.0, 0.6);
    fade_out(&mut b, 0.2);
    b
}

/// The wrecking ball meets a wall.
pub fn wrecking_ball(rng: &mut Rng) -> Vec<f32> {
    let mut b = silence(1.8);
    thump(&mut b, 0.0, 170.0, 40.0, 0.9, 1.8);
    thump(&mut b, 0.0, 390.0, 120.0, 0.2, 1.0);
    puff(
        &mut b,
        rng,
        0.0,
        Biquad::band_pass(900.0, 0.4),
        0.0006,
        0.12,
        2.0,
    );
    strike(
        &mut b,
        0.0,
        &[
            mode(143.0, 0.8, 1.0),
            mode(317.0, 0.6, 0.6),
            mode(548.0, 0.4, 0.4),
        ],
        0.6,
    );
    let knock = rock_wall(rng);
    mix(&mut b, &knock, 0.0, 0.7);
    for i in 0..9 {
        let k = i as f32 / 9.0;
        let brick = house::masonry(rng, 0.4);
        mix(&mut b, &brick, 0.05 + 0.9 * k * k, 0.6 * (1.1 - k));
    }
    b.iter_mut().for_each(|s| *s = soft(*s));
    fade_out(&mut b, 0.3);
    b
}

/// A scooter with a pizza on the back. Loops.
pub fn scooter_runs(rng: &mut Rng) -> Vec<f32> {
    let engine = Engine {
        firing: 88.0,
        cylinders: 4,
        body: [(480.0, 2.0, 1.0), (1150.0, 2.5, 0.9), (2500.0, 2.0, 0.5)],
        drive: 1.5,
    };
    engine.run(rng, 1.5)
}

/// "Ding-dong".
pub fn doorbell(_rng: &mut Rng) -> Vec<f32> {
    let mut b = silence(1.7);
    for (at, hz) in [(0.0, 659.3), (0.42, 523.3)] {
        let bar = [
            mode(hz, 1.2, 1.0),
            mode(hz * 2.76, 0.5, 0.4),
            mode(hz * 5.4, 0.2, 0.25),
        ];
        strike(&mut b, at, &bar, 0.8);
    }
    b
}
