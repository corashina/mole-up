//! The mole's equipment, and the menus.

use crate::dsp::*;
use std::f32::consts::TAU;

/// The sonar goes out: a round "poing" with a tail that the tunnel answers.
pub fn sonar_ping(_rng: &mut Rng) -> Vec<f32> {
    let mut b = silence(1.3);
    let mut phase = 0.0_f32;
    for (i, s) in b.iter_mut().enumerate() {
        let t = i as f32 / SR;
        let hz = 980.0 + 260.0 * (-t * 26.0).exp();
        phase = (phase + hz / SR).fract();
        let p = TAU * phase;
        *s = (p.sin() + 0.22 * (2.0 * p).sin()) * hit(t, 0.004, 0.75) * 0.8;
    }
    let dry = b.clone();
    mix(&mut b, &dry, 0.17, 0.3);
    mix(&mut b, &dry, 0.34, 0.13);
    fade_out(&mut b, 0.1);
    b
}

/// The answer to a ping. Each thing it can find has its own colour: 0 a foundation (dull knock),
/// 1 a pipe (metal ring), 2 a guard (nervous warble).
pub fn sonar_echo(_rng: &mut Rng, kind: usize) -> Vec<f32> {
    let mut b = silence(0.45);
    match kind {
        0 => strike(
            &mut b,
            0.0,
            &[
                Mode {
                    hz: 392.0,
                    decay: 0.16,
                    gain: 0.8,
                },
                Mode {
                    hz: 610.0,
                    decay: 0.1,
                    gain: 0.4,
                },
            ],
            1.0,
        ),
        1 => strike(
            &mut b,
            0.0,
            &[
                Mode {
                    hz: 1568.0,
                    decay: 0.4,
                    gain: 0.5,
                },
                Mode {
                    hz: 2510.0,
                    decay: 0.3,
                    gain: 0.3,
                },
                Mode {
                    hz: 4090.0,
                    decay: 0.2,
                    gain: 0.16,
                },
            ],
            1.0,
        ),
        _ => {
            let mut phase = 0.0_f32;
            for (i, s) in b.iter_mut().enumerate() {
                let t = i as f32 / SR;
                let hz = 740.0 * (1.0 + 0.09 * (TAU * 17.0 * t).sin());
                phase = (phase + hz / SR).fract();
                *s = (TAU * phase).sin() * hit(t, 0.006, 0.38) * 0.8;
            }
        }
    }
    b
}

/// The vibration sensor feels a step above: a soft double tick.
pub fn sensor_tick(rng: &mut Rng) -> Vec<f32> {
    let mut b = silence(0.16);
    for (at, gain) in [(0.0, 1.0), (0.06, 0.6)] {
        strike(
            &mut b,
            at,
            &[
                Mode {
                    hz: 1250.0,
                    decay: 0.035,
                    gain: 0.7,
                },
                Mode {
                    hz: 2350.0,
                    decay: 0.02,
                    gain: 0.35,
                },
            ],
            gain,
        );
        puff(
            &mut b,
            rng,
            at,
            Biquad::high_pass(3500.0, 0.7),
            0.0004,
            0.006,
            0.3 * gain,
        );
    }
    b
}

/// Unfolding or folding the paper map.
pub fn map_paper(rng: &mut Rng) -> Vec<f32> {
    let mut b = silence(0.45);
    for _ in 0..46 {
        let k = rng.unit();
        let hz = rng.range(1800.0, 7000.0);
        let length = rng.range(0.004, 0.018);
        let gain = rng.range(0.2, 0.8) * swell(k * 0.45 + 0.02, 0.5);
        puff(
            &mut b,
            rng,
            k * 0.4,
            Biquad::band_pass(hz, 1.2),
            0.0008,
            length,
            gain,
        );
    }
    b
}

/// A burning fuse. Loops until the bang.
pub fn fuse(rng: &mut Rng) -> Vec<f32> {
    let mut b = silence(1.8);
    let mut f = Biquad::band_pass(5200.0, 0.7);
    for s in &mut b {
        *s = f.tick(rng.noise()) * 0.22;
    }
    for _ in 0..70 {
        let at = rng.range(0.0, 1.75);
        let hz = rng.range(2600.0, 7600.0);
        puff(
            &mut b,
            rng,
            at,
            Biquad::band_pass(hz, 1.2),
            0.0004,
            0.008,
            0.8,
        );
    }
    make_loop(b, 0.3)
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
    let rain = super::digging::dirt_fall(rng);
    mix(&mut b, &rain, 0.45, 0.35);
    fade_out(&mut b, 0.3);
    b
}

/// Wooden "tok" for moving through menus.
pub fn ui_move(_rng: &mut Rng) -> Vec<f32> {
    let mut b = silence(0.07);
    strike(
        &mut b,
        0.0,
        &[
            Mode {
                hz: 720.0,
                decay: 0.035,
                gain: 0.6,
            },
            Mode {
                hz: 1980.0,
                decay: 0.018,
                gain: 0.25,
            },
        ],
        1.0,
    );
    b
}

/// Choosing something in a menu.
pub fn ui_select(_rng: &mut Rng) -> Vec<f32> {
    let mut b = silence(0.2);
    for (at, hz) in [(0.0, 587.33), (0.055, 880.0)] {
        strike(
            &mut b,
            at,
            &[
                Mode {
                    hz,
                    decay: 0.11,
                    gain: 0.6,
                },
                Mode {
                    hz: hz * 3.93,
                    decay: 0.035,
                    gain: 0.2,
                },
            ],
            1.0,
        );
    }
    b
}

/// Going back.
pub fn ui_back(_rng: &mut Rng) -> Vec<f32> {
    let mut b = silence(0.2);
    for (at, hz) in [(0.0, 587.33), (0.055, 440.0)] {
        strike(
            &mut b,
            at,
            &[
                Mode {
                    hz,
                    decay: 0.1,
                    gain: 0.55,
                },
                Mode {
                    hz: hz * 3.93,
                    decay: 0.03,
                    gain: 0.16,
                },
            ],
            1.0,
        );
    }
    b
}

/// Too expensive, or not allowed.
pub fn ui_denied(_rng: &mut Rng) -> Vec<f32> {
    let mut b = silence(0.32);
    for at in [0.0, 0.11] {
        strike(
            &mut b,
            at,
            &[
                Mode {
                    hz: 185.0,
                    decay: 0.12,
                    gain: 0.8,
                },
                Mode {
                    hz: 392.0,
                    decay: 0.08,
                    gain: 0.5,
                },
                Mode {
                    hz: 830.0,
                    decay: 0.03,
                    gain: 0.25,
                },
            ],
            1.0,
        );
    }
    b
}

/// One coin. The game plays a run of these while the payout counts up.
pub fn coin(rng: &mut Rng) -> Vec<f32> {
    let mut b = silence(0.4);
    let hz = 2093.0 * rng.range(0.985, 1.015);
    for (at, k) in [(0.0, 1.0), (0.05, 1.335)] {
        strike(
            &mut b,
            at,
            &[
                Mode {
                    hz: hz * k,
                    decay: 0.28,
                    gain: 0.45,
                },
                Mode {
                    hz: hz * k * 2.41,
                    decay: 0.12,
                    gain: 0.16,
                },
            ],
            1.0,
        );
    }
    b
}

/// Buying an upgrade: a till, more or less.
pub fn buy(rng: &mut Rng) -> Vec<f32> {
    let mut b = silence(0.8);
    puff(
        &mut b,
        rng,
        0.0,
        Biquad::band_pass(2100.0, 0.7),
        0.001,
        0.03,
        0.8,
    );
    thump(&mut b, 0.0, 260.0, 150.0, 0.06, 0.5);
    for (at, hz) in [(0.09, 1174.66), (0.16, 1760.0)] {
        strike(
            &mut b,
            at,
            &[
                Mode {
                    hz,
                    decay: 0.6,
                    gain: 0.4,
                },
                Mode {
                    hz: hz * 2.76,
                    decay: 0.3,
                    gain: 0.16,
                },
            ],
            1.0,
        );
    }
    b
}
