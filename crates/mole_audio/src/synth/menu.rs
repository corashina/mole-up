//! The menus and the money.

use crate::dsp::*;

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
