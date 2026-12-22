//! The people who live in the house. They mumble like the guards, but they are louder about it:
//! everything here is a cartoon fright and nothing hurts.

use crate::dsp::{Biquad, Mode, Rng, mix, puff, silence, strike, thump};
use crate::synth::guards::{AH, EE, EH, MM, OO, Syllable, mumble, syllable};

/// Pitch of a grown-up in hertz. The director plays the same sounds faster for somebody small.
const PITCH: f32 = 215.0;

fn say(rng: &mut Rng, high: f32, breath: f32, words: &[Syllable]) -> Vec<f32> {
    let hz = PITCH * high * rng.range(0.94, 1.07);
    mumble(rng, hz, 1.12, breath, words)
}

/// Half asleep: "mm-huh?"
pub fn huh(rng: &mut Rng) -> Vec<f32> {
    say(
        rng,
        0.8,
        0.16,
        &[
            syllable(0.16, MM, MM, (0.9, 0.85)),
            syllable(0.24, AH, OO, (0.95, 1.5)),
        ],
    )
}

/// Runs away: a long "waaaAAAaah" that wobbles with every step.
pub fn scream(rng: &mut Rng) -> Vec<f32> {
    let mut words = vec![syllable(0.12, OO, AH, (1.3, 1.9))];
    let steps = 5 + rng.below(3);
    for i in 0..steps {
        // Up at first, then out of breath.
        let k = i as f32 / steps as f32;
        let top = 2.15 - 0.55 * k * k;
        words.push(syllable(0.13, AH, EH, (top, top * 0.86)));
    }
    words.push(syllable(0.2, AH, OO, (1.55, 1.0)));
    say(rng, 1.15, 0.14, &words)
}

/// The house comes down: "ooooOOh!"
pub fn gasp(rng: &mut Rng) -> Vec<f32> {
    // A quick breath in first.
    let mut b = silence(1.1);
    puff(
        &mut b,
        rng,
        0.0,
        Biquad::band_pass(1700.0, 1.2),
        0.12,
        0.05,
        0.3,
    );
    let voice = say(
        rng,
        1.0,
        0.14,
        &[
            syllable(0.42, OO, OO, (1.1, 1.75)),
            syllable(0.3, OO, AH, (1.75, 1.05)),
        ],
    );
    mix(&mut b, &voice, 0.2, 1.0);
    b
}

/// There is a mole on the lawn: "eek! a-moh!"
pub fn eek(rng: &mut Rng) -> Vec<f32> {
    say(
        rng,
        1.2,
        0.1,
        &[
            syllable(0.26, EE, EE, (1.7, 2.3)),
            syllable(0.09, AH, AH, (1.2, 1.2)),
            syllable(0.32, MM, OO, (1.6, 1.0)),
        ],
    )
}

/// Safe: a long breath out.
pub fn phew(rng: &mut Rng) -> Vec<f32> {
    let mut b = silence(0.95);
    puff(
        &mut b,
        rng,
        0.0,
        Biquad::band_pass(1250.0, 1.4),
        0.05,
        0.22,
        0.55,
    );
    let voice = say(rng, 0.85, 0.35, &[syllable(0.5, EH, OO, (1.35, 0.7))]);
    mix(&mut b, &voice, 0.1, 0.6);
    b
}

/// A hop to the side.
pub fn hup(rng: &mut Rng) -> Vec<f32> {
    say(
        rng,
        1.1,
        0.16,
        &[
            syllable(0.07, AH, OO, (1.1, 1.5)),
            syllable(0.1, OO, MM, (1.6, 1.9)),
        ],
    )
}

/// A door flies open: the latch, the slam against the wall, and a rattle.
pub fn door(rng: &mut Rng) -> Vec<f32> {
    let mut b = silence(0.8);
    let latch = [Mode {
        hz: rng.range(1900.0, 2300.0),
        decay: 0.03,
        gain: 0.35,
    }];
    strike(&mut b, 0.0, &latch, 1.0);
    let hz = rng.range(165.0, 200.0);
    let panel =
        [(1.0, 0.12, 0.8), (2.3, 0.08, 0.5), (3.9, 0.05, 0.3)].map(|(times, decay, gain)| Mode {
            hz: hz * times,
            decay,
            gain,
        });
    let mut at = 0.1;
    for gain in [1.0, 0.35, 0.18, 0.09] {
        strike(&mut b, at, &panel, gain);
        thump(&mut b, at, 130.0, 65.0, 0.09, 0.8 * gain);
        puff(
            &mut b,
            rng,
            at,
            Biquad::band_pass(1400.0, 0.8),
            0.001,
            0.03,
            0.5 * gain,
        );
        at += rng.range(0.09, 0.14);
    }
    b
}
