//! What each of the ten neighbours has to say for themselves, and the one who brings the pizza.
//! One line each, so that a player knows who lives there before they have seen anybody.

use super::voice::*;
use crate::dsp::*;

/// Pitch of an ordinary voice in hertz. The director plays it faster or slower for each neighbour.
const PITCH: f32 = 140.0;

fn say(rng: &mut Rng, breath: f32, words: &[Syllable]) -> Vec<f32> {
    mumble(rng, PITCH, 1.03, breath, words)
}

/// "Harr-RUMPH. Hah!"
pub fn homeowner(rng: &mut Rng) -> Vec<f32> {
    let words = [
        syllable(0.2, AH, AH, (0.95, 1.1)),
        syllable(0.34, OO, MM, (1.35, 0.8)),
        syllable(0.05, MM, MM, (0.6, 0.6)),
        syllable(0.2, AH, AH, (1.6, 1.2)),
    ];
    say(rng, 0.25, &words)
}

/// Yodels, because the cabin asks for it: "yo-de-lay-hee-HOO".
pub fn camper(rng: &mut Rng) -> Vec<f32> {
    let words = [
        syllable(0.15, OO, AH, (1.0, 1.0)),
        syllable(0.1, EH, EH, (1.26, 1.26)),
        syllable(0.17, EH, EE, (1.0, 1.0)),
        syllable(0.2, EE, EE, (1.89, 1.89)),
        syllable(0.42, OO, OO, (2.52, 2.45)),
    ];
    say(rng, 0.08, &words)
}

/// A dry cough and a chuckle: "eh-heh-hem... oh-hoh."
pub fn pensioner(rng: &mut Rng) -> Vec<f32> {
    let words = [
        syllable(0.09, EH, EH, (1.2, 1.0)),
        syllable(0.09, EH, EH, (1.3, 1.05)),
        syllable(0.2, EH, MM, (1.15, 0.8)),
        syllable(0.09, MM, MM, (0.6, 0.6)),
        syllable(0.13, OO, OO, (1.3, 1.2)),
        syllable(0.24, OO, OO, (1.5, 1.0)),
    ];
    say(rng, 0.55, &words)
}

/// Talks to a dog, also when there is none: "oozza-goo-BOY-ooh?"
pub fn dog_owner(rng: &mut Rng) -> Vec<f32> {
    let words = [
        syllable(0.1, OO, OO, (1.5, 1.7)),
        syllable(0.1, AH, AH, (1.6, 1.5)),
        syllable(0.14, OO, OO, (1.5, 1.9)),
        syllable(0.2, OO, EE, (2.3, 1.8)),
        syllable(0.26, OO, OO, (1.6, 2.5)),
    ];
    say(rng, 0.15, &words)
}

/// In no hurry at all: "whoooaaah, duuude."
pub fn surfer(rng: &mut Rng) -> Vec<f32> {
    let words = [
        syllable(0.55, OO, AH, (0.95, 1.55)),
        syllable(0.18, AH, AH, (1.5, 1.05)),
        syllable(0.48, OO, OO, (1.25, 0.8)),
    ];
    say(rng, 0.25, &words)
}

/// Hums to the roses.
pub fn gardener(rng: &mut Rng) -> Vec<f32> {
    let tune = [
        (0.16, 1.0),
        (0.16, 1.122),
        (0.16, 1.26),
        (0.28, 1.498),
        (0.16, 1.26),
        (0.34, 1.0),
    ];
    let words = tune.map(|(length, note)| syllable(length, MM, MM, (note, note)));
    say(rng, 0.06, &words)
}

/// Knows every tune from the television: "ta-ta-ta-TAAA!"
pub fn tv_fan(rng: &mut Rng) -> Vec<f32> {
    let words = [
        syllable(0.09, AH, AH, (1.335, 1.335)),
        syllable(0.09, AH, AH, (1.335, 1.335)),
        syllable(0.09, AH, AH, (1.335, 1.335)),
        syllable(0.26, AH, AH, (1.782, 1.782)),
        syllable(0.13, AH, AH, (1.587, 1.587)),
        syllable(0.42, AH, EH, (2.0, 1.95)),
    ];
    let mut b = say(rng, 0.08, &words);
    b.iter_mut().for_each(|s| *s = soft(*s * 1.8));
    b
}

/// "Yeeee-HAW!"
pub fn farmer(rng: &mut Rng) -> Vec<f32> {
    let words = [
        syllable(0.42, EE, EE, (1.6, 2.4)),
        syllable(0.42, AH, OO, (2.6, 1.3)),
    ];
    let mut b = say(rng, 0.2, &words);
    b.iter_mut().for_each(|s| *s = soft(*s * 1.6));
    b
}

/// Finds this rather amusing: "hoh. Hoh. Hoh-hooooh."
pub fn millionaire(rng: &mut Rng) -> Vec<f32> {
    let words = [
        syllable(0.17, OO, AH, (1.35, 1.1)),
        syllable(0.08, OO, MM, (0.7, 0.6)),
        syllable(0.17, OO, AH, (1.3, 1.05)),
        syllable(0.08, OO, MM, (0.7, 0.6)),
        syllable(0.13, OO, AH, (1.3, 1.1)),
        syllable(0.5, OO, OO, (1.7, 0.95)),
    ];
    say(rng, 0.18, &words)
}

/// Breathes through a mask, and approves: "hhhuuu... kshhh... mm-HMM."
pub fn pest_controller(rng: &mut Rng) -> Vec<f32> {
    let mut b = silence(1.55);
    puff(
        &mut b,
        rng,
        0.0,
        Biquad::band_pass(620.0, 2.5),
        0.3,
        0.12,
        2.2,
    );
    puff(
        &mut b,
        rng,
        0.46,
        Biquad::band_pass(1500.0, 1.3),
        0.03,
        0.5,
        1.5,
    );
    let words = [
        syllable(0.14, MM, MM, (1.0, 0.9)),
        syllable(0.3, MM, MM, (1.1, 1.6)),
    ];
    let voice = say(rng, 0.1, &words);
    mix(&mut b, &voice, 1.0, 1.5);
    b
}

/// The courier at the door, who is never in a bad mood: "peet-SAAA!"
pub fn courier(rng: &mut Rng) -> Vec<f32> {
    let words = [
        syllable(0.16, EE, EE, (1.9, 2.2)),
        syllable(0.09, EE, EH, (1.5, 1.7)),
        syllable(0.4, AH, AH, (2.7, 2.1)),
    ];
    say(rng, 0.12, &words)
}
