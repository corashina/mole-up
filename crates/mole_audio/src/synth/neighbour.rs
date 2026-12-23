//! The neighbour next door. Their voice is the best warning in the game, so each line has its own
//! tune: a player who hears only two notes of it should know what comes over the fence.
//!
//! Nobody uses words, and nobody is hurt.

use super::voice::*;
use crate::dsp::{Biquad, Rng, mix, puff, silence, soft};

/// Pitch of an ordinary neighbour in hertz. The director plays the same sounds faster or slower
/// for the others.
const PITCH: f32 = 140.0;

fn say(rng: &mut Rng, high: f32, breath: f32, words: &[Syllable]) -> Vec<f32> {
    let hz = PITCH * high * rng.range(0.96, 1.05);
    mumble(rng, hz, 1.03, breath, words)
}

/// Minding their own business, badly: "mrm-mrr-mrmm".
pub fn grumble(rng: &mut Rng) -> Vec<f32> {
    let mut words = Vec::new();
    for i in 0..(4 + rng.below(3)) {
        let pitch = rng.range(0.75, 1.0);
        let vowel = if i % 2 == 0 { OO } else { EH };
        let length = rng.range(0.09, 0.17);
        words.push(syllable(length, MM, vowel, (pitch, pitch * 0.92)));
    }
    words.push(syllable(0.24, OO, MM, (0.85, 0.65)));
    say(rng, 0.9, 0.16, &words)
}

/// Throws something: "hnn-HUP!"
pub fn throw(rng: &mut Rng) -> Vec<f32> {
    let words = [
        syllable(0.1, MM, MM, (0.95, 1.1)),
        syllable(0.15, AH, OO, (1.6, 1.25)),
    ];
    say(rng, 1.1, 0.2, &words)
}

/// Pleased with themselves: "ha-ha-ha-haaa".
pub fn laugh(rng: &mut Rng) -> Vec<f32> {
    let count = 4 + rng.below(2);
    let mut words = Vec::new();
    for i in 0..count {
        let top = 1.75 - 0.13 * i as f32;
        words.push(syllable(0.095, AH, EH, (top, top * 0.8)));
    }
    words.push(syllable(0.3, AH, AH, (1.35, 0.85)));
    say(rng, 1.15, 0.25, &words)
}

/// Loads the catapult: "heeave... hoooh... HAAA!" Three long steps up.
pub fn warn_catapult(rng: &mut Rng) -> Vec<f32> {
    let words = [
        syllable(0.3, EH, EE, (0.9, 1.1)),
        syllable(0.3, AH, OO, (1.2, 1.35)),
        syllable(0.42, AH, AH, (1.6, 2.1)),
    ];
    let mut b = say(rng, 1.15, 0.14, &words);
    b.iter_mut().for_each(|s| *s = soft(*s * 1.3));
    b
}

/// Has ordered a plane: a sly "ooh-hoo-hoo" and then "uuUUP!"
pub fn warn_plane(rng: &mut Rng) -> Vec<f32> {
    let words = [
        syllable(0.13, OO, OO, (2.0, 1.7)),
        syllable(0.13, OO, OO, (1.8, 1.5)),
        syllable(0.16, OO, OO, (1.6, 1.3)),
        syllable(0.46, AH, OO, (1.2, 2.5)),
    ];
    say(rng, 1.1, 0.12, &words)
}

/// Has an idea, and is far too pleased with it: "heh-heh... hmm-HMMM!" The tool itself says what it is.
pub fn warn_any(rng: &mut Rng) -> Vec<f32> {
    let words = [
        syllable(0.1, EH, EH, (1.3, 1.05)),
        syllable(0.13, EH, EH, (1.4, 1.1)),
        syllable(0.16, EE, EE, (1.2, 1.5)),
        syllable(0.36, EE, AH, (1.7, 2.3)),
    ];
    let mut b = say(rng, 1.12, 0.14, &words);
    b.iter_mut().for_each(|s| *s = soft(*s * 1.4));
    b
}

/// Their wall was hit: "hey! wah-dah-BAH!"
pub fn angry(rng: &mut Rng) -> Vec<f32> {
    let words = [
        syllable(0.17, EH, EE, (1.7, 1.45)),
        syllable(0.09, OO, AH, (1.35, 1.4)),
        syllable(0.09, EH, AH, (1.45, 1.35)),
        syllable(0.26, AH, OO, (1.75, 1.05)),
    ];
    let mut b = say(rng, 1.15, 0.16, &words);
    b.iter_mut().for_each(|s| *s = soft(*s * 1.6));
    b
}

/// One of their rooms is gone: "naaaaAAAW, my-my-myyy".
pub fn despair(rng: &mut Rng) -> Vec<f32> {
    let words = [
        syllable(0.5, AH, OO, (1.2, 2.0)),
        syllable(0.12, MM, AH, (1.6, 1.5)),
        syllable(0.12, MM, AH, (1.5, 1.35)),
        syllable(0.46, MM, EE, (1.4, 0.8)),
    ];
    say(rng, 1.2, 0.15, &words)
}

/// Is knocked over: "WOAH-oof".
pub fn oof(rng: &mut Rng) -> Vec<f32> {
    let words = [
        syllable(0.26, OO, AH, (1.5, 2.2)),
        syllable(0.16, OO, MM, (1.0, 0.6)),
    ];
    say(rng, 1.1, 0.25, &words)
}

/// Has lost: a long sigh and a small "mmph".
pub fn beaten(rng: &mut Rng) -> Vec<f32> {
    let mut b = silence(1.5);
    let words = [
        syllable(0.7, AH, OO, (1.5, 0.7)),
        syllable(0.12, MM, MM, (0.7, 0.8)),
        syllable(0.2, MM, MM, (0.85, 0.6)),
    ];
    let voice = say(rng, 1.1, 0.3, &words);
    mix(&mut b, &voice, 0.0, 1.0);
    puff(
        &mut b,
        rng,
        0.35,
        Biquad::band_pass(1100.0, 1.2),
        0.2,
        0.5,
        0.25,
    );
    b
}

/// Sees something big come down: "eek! oh-OH!"
pub fn startled(rng: &mut Rng) -> Vec<f32> {
    let words = [
        syllable(0.2, EE, EE, (2.2, 2.9)),
        syllable(0.09, OO, OO, (1.6, 1.5)),
        syllable(0.26, OO, AH, (2.0, 1.4)),
    ];
    say(rng, 1.15, 0.12, &words)
}
