//! The guards, as a mole hears them. The soil filter that muffles them is applied at playback, so
//! these are the sounds as heard in the open.
//!
//! Each guard has its own rhythm and pitch, because the player has to tell them apart by ear:
//! the homeowner is slow and heavy, the dog quick and light, the gardener squelches in rubber
//! boots, and the pest controller clinks with equipment.

use crate::dsp::*;
use std::f32::consts::TAU;

/// Heavy slippers on a lawn.
pub fn step_homeowner(rng: &mut Rng) -> Vec<f32> {
    let mut b = silence(0.34);
    let v = rng.range(0.92, 1.08);
    thump(&mut b, 0.0, 170.0 * v, 62.0 * v, 0.2, 0.95);
    thump(&mut b, 0.0, 330.0 * v, 190.0 * v, 0.07, 0.5);
    puff(
        &mut b,
        rng,
        0.004,
        Biquad::band_pass(700.0 * v, 0.7),
        0.002,
        0.07,
        0.55,
    );
    puff(
        &mut b,
        rng,
        0.09,
        Biquad::band_pass(1500.0 * v, 0.8),
        0.01,
        0.07,
        0.2,
    );
    b
}

/// Two light paws, close together.
pub fn step_dog(rng: &mut Rng) -> Vec<f32> {
    let mut b = silence(0.2);
    let v = rng.range(0.9, 1.12);
    for (at, gain) in [(0.0, 1.0), (rng.range(0.055, 0.075), 0.75)] {
        thump(&mut b, at, 380.0 * v, 210.0 * v, 0.045, 0.7 * gain);
        puff(
            &mut b,
            rng,
            at,
            Biquad::band_pass(2100.0 * v, 0.9),
            0.0008,
            0.025,
            0.55 * gain,
        );
    }
    b
}

/// Rubber boots: a thud and a squelch.
pub fn step_gardener(rng: &mut Rng) -> Vec<f32> {
    let mut b = silence(0.36);
    let v = rng.range(0.92, 1.1);
    thump(&mut b, 0.0, 210.0 * v, 88.0 * v, 0.13, 0.8);
    let mut f = Biquad::band_pass(500.0, 3.5);
    let start = samples(0.07);
    for (i, s) in b[start..].iter_mut().enumerate() {
        let t = i as f32 / SR;
        if t > 0.18 {
            break;
        }
        if i % 32 == 0 {
            f.set_band_pass((480.0 + 5200.0 * t) * v, 3.5);
        }
        *s += f.tick(rng.noise()) * swell(t, 0.18) * 1.3;
    }
    b
}

/// Work boots and a belt full of tins.
pub fn step_pest_controller(rng: &mut Rng) -> Vec<f32> {
    let mut b = silence(0.36);
    let v = rng.range(0.94, 1.07);
    thump(&mut b, 0.0, 240.0 * v, 105.0 * v, 0.11, 0.85);
    puff(
        &mut b,
        rng,
        0.0,
        Biquad::band_pass(1100.0, 0.7),
        0.001,
        0.035,
        0.5,
    );
    for _ in 0..3 {
        let hz = rng.range(1700.0, 2900.0);
        let modes = [
            Mode {
                hz,
                decay: 0.12,
                gain: 0.22,
            },
            Mode {
                hz: hz * 1.47,
                decay: 0.09,
                gain: 0.14,
            },
        ];
        strike(&mut b, rng.range(0.03, 0.14), &modes, rng.range(0.4, 0.9));
    }
    b
}

/// The homeowner stamps right above you.
pub fn stomp(rng: &mut Rng) -> Vec<f32> {
    let mut b = silence(0.7);
    thump(&mut b, 0.0, 210.0, 48.0, 0.4, 1.3);
    thump(&mut b, 0.0, 420.0, 160.0, 0.1, 0.8);
    puff(
        &mut b,
        rng,
        0.0,
        Biquad::band_pass(600.0, 0.5),
        0.001,
        0.16,
        1.2,
    );
    for _ in 0..40 {
        let at = rng.range(0.05, 0.6);
        let hz = rng.range(500.0, 2600.0);
        puff(
            &mut b,
            rng,
            at,
            Biquad::band_pass(hz, 1.5),
            0.0008,
            0.012,
            0.35 * (0.8 - at),
        );
    }
    b
}

/// A shovel bites into the ground: blade, then dirt.
pub fn shovel(rng: &mut Rng) -> Vec<f32> {
    let mut b = silence(0.75);
    let hz = rng.range(840.0, 960.0);
    let blade = [
        Mode {
            hz,
            decay: 0.22,
            gain: 0.3,
        },
        Mode {
            hz: hz * 2.71,
            decay: 0.14,
            gain: 0.2,
        },
        Mode {
            hz: hz * 4.9,
            decay: 0.08,
            gain: 0.12,
        },
    ];
    strike(&mut b, 0.0, &blade, 1.0);
    puff(
        &mut b,
        rng,
        0.0,
        Biquad::band_pass(1500.0, 0.5),
        0.004,
        0.16,
        1.2,
    );
    thump(&mut b, 0.01, 190.0, 85.0, 0.14, 0.7);
    puff(
        &mut b,
        rng,
        0.33,
        Biquad::band_pass(800.0, 0.6),
        0.05,
        0.25,
        0.9,
    );
    b
}

/// Vowels as three resonances of the throat, in hertz.
const AH: [f32; 3] = [730.0, 1090.0, 2440.0];
const OO: [f32; 3] = [320.0, 870.0, 2240.0];
const EH: [f32; 3] = [530.0, 1840.0, 2480.0];
const EE: [f32; 3] = [290.0, 2250.0, 3000.0];
const MM: [f32; 3] = [250.0, 1050.0, 2100.0];

struct Syllable {
    length: f32,
    from: [f32; 3],
    to: [f32; 3],
    /// Pitch at the start and end, relative to the speaker.
    pitch: (f32, f32),
}

const fn syllable(length: f32, from: [f32; 3], to: [f32; 3], pitch: (f32, f32)) -> Syllable {
    Syllable {
        length,
        from,
        to,
        pitch,
    }
}

/// Cartoon mumbling: the tune of speech without any words, so it needs no translation.
fn mumble(rng: &mut Rng, hz: f32, size: f32, breath: f32, words: &[Syllable]) -> Vec<f32> {
    let gap = 0.025;
    let total: f32 = words.iter().map(|w| w.length + gap).sum();
    let mut b = silence(total + 0.08);
    let mut at = 0.0;
    let mut phase = 0.0_f32;
    for word in words {
        let mut throat = word.from.map(|f| Biquad::band_pass(f * size, 7.0));
        let start = samples(at);
        for (i, s) in b[start..].iter_mut().enumerate() {
            let t = i as f32 / SR;
            if t >= word.length {
                break;
            }
            let k = t / word.length;
            if i % 32 == 0 {
                for (f, (a, z)) in throat.iter_mut().zip(word.from.iter().zip(word.to)) {
                    f.set_band_pass((a + (z - a) * k) * size, 7.0);
                }
            }
            let wobble = 1.0 + 0.015 * (TAU * 5.5 * t).sin();
            let pitch = hz * (word.pitch.0 + (word.pitch.1 - word.pitch.0) * k) * wobble;
            phase = (phase + pitch / SR).fract();
            // Rounded saw: close to what vocal cords make.
            let cords = (1.0 - phase).powi(2) * 2.0 - 0.66 + rng.noise() * breath;
            let env = (t / 0.018).min(1.0) * ((word.length - t) / 0.05).min(1.0);
            let mut v = 0.0;
            for (f, g) in throat.iter_mut().zip([1.0, 0.7, 0.4]) {
                v += f.tick(cords) * g;
            }
            *s += (v * 1.6 + cords * 0.05) * env;
        }
        at += word.length + gap;
    }
    b
}

/// The homeowner's voice. `mood` 0 is "hm?", 1 "hey!", 2 "aaah, my house!".
pub fn voice_homeowner(rng: &mut Rng, mood: usize) -> Vec<f32> {
    let v = rng.range(0.95, 1.06);
    match mood {
        0 => mumble(
            rng,
            112.0 * v,
            1.0,
            0.1,
            &[syllable(0.34, MM, MM, (0.95, 1.45))],
        ),
        1 => mumble(
            rng,
            150.0 * v,
            1.0,
            0.12,
            &[
                syllable(0.24, EH, EE, (1.25, 1.0)),
                syllable(0.12, OO, AH, (0.95, 1.05)),
                syllable(0.3, AH, OO, (1.35, 0.8)),
            ],
        ),
        _ => mumble(
            rng,
            205.0 * v,
            1.05,
            0.15,
            &[
                syllable(0.62, AH, AH, (1.0, 1.7)),
                syllable(0.16, MM, AH, (1.3, 1.2)),
                syllable(0.52, AH, OO, (1.55, 0.75)),
            ],
        ),
    }
}

/// The gardener's voice: higher and singsong.
pub fn voice_gardener(rng: &mut Rng, mood: usize) -> Vec<f32> {
    let v = rng.range(0.95, 1.06);
    if mood == 0 {
        mumble(
            rng,
            205.0 * v,
            1.17,
            0.14,
            &[
                syllable(0.17, OO, OO, (1.0, 1.1)),
                syllable(0.3, OO, EH, (1.0, 1.6)),
            ],
        )
    } else {
        mumble(
            rng,
            250.0 * v,
            1.17,
            0.14,
            &[
                syllable(0.13, AH, EH, (1.1, 1.3)),
                syllable(0.13, EH, AH, (1.3, 1.1)),
                syllable(0.36, EE, AH, (1.6, 0.9)),
            ],
        )
    }
}

/// The pest controller talks through a mask.
pub fn voice_pest_controller(rng: &mut Rng, mood: usize) -> Vec<f32> {
    let v = rng.range(0.96, 1.04);
    let mut b = if mood == 0 {
        mumble(
            rng,
            98.0 * v,
            0.92,
            0.3,
            &[
                syllable(0.2, MM, OO, (1.0, 0.95)),
                syllable(0.32, OO, MM, (1.0, 0.8)),
            ],
        )
    } else {
        mumble(
            rng,
            118.0 * v,
            0.92,
            0.3,
            &[
                syllable(0.15, OO, AH, (1.0, 1.1)),
                syllable(0.15, EH, EH, (1.1, 1.0)),
                syllable(0.34, AH, MM, (1.2, 0.8)),
            ],
        )
    };
    Biquad::band_pass(620.0, 0.9).run(&mut b);
    b.iter_mut().for_each(|s| *s = soft(*s * 3.0));
    b
}

/// The dog barks. Two barks for a real alarm, one short "wuf" if it only suspects something.
pub fn bark(rng: &mut Rng, alarm: bool) -> Vec<f32> {
    let v = rng.range(0.94, 1.08);
    let mut b = silence(if alarm { 0.62 } else { 0.28 });
    let barks: &[(f32, f32)] = if alarm {
        &[(0.0, 1.0), (0.3, 0.95)]
    } else {
        &[(0.0, 0.7)]
    };
    for &(at, gain) in barks {
        let start = samples(at);
        let mut throat = [
            Biquad::band_pass(560.0 * v, 4.0),
            Biquad::band_pass(1250.0 * v, 5.0),
            Biquad::band_pass(2700.0, 4.0),
        ];
        let mut phase = 0.0_f32;
        let length = if alarm { 0.19 } else { 0.15 };
        for (i, s) in b[start..].iter_mut().enumerate() {
            let t = i as f32 / SR;
            if t > length {
                break;
            }
            let k = t / length;
            let hz = (if alarm { 330.0 } else { 210.0 })
                * v
                * (0.75 + 0.7 * (std::f32::consts::PI * k).sin());
            phase = (phase + hz / SR).fract();
            let cords = (phase * 2.0 - 1.0) * 0.75 + rng.noise() * (0.35 + 0.5 * (1.0 - k).powi(4));
            let v: f32 = throat
                .iter_mut()
                .zip([1.0, 0.8, 0.35])
                .map(|(f, g)| f.tick(cords) * g)
                .sum();
            let env = (t / 0.006).min(1.0) * (1.0 - k).powf(0.7);
            *s += soft(v * 2.4) * env * gain;
        }
    }
    b
}

/// The dog has your scent: quick snuffling that loops until it stops.
pub fn sniff(rng: &mut Rng) -> Vec<f32> {
    let mut b = silence(1.6);
    let mut at = 0.0;
    let mut inward = true;
    while at < 1.36 {
        let length = rng.range(0.07, 0.11);
        let centre = if inward { 2300.0 } else { 1300.0 };
        let mut f = Biquad::band_pass(centre, 1.3);
        let start = samples(at);
        for (i, s) in b[start..].iter_mut().enumerate() {
            let t = i as f32 / SR;
            if t > length {
                break;
            }
            *s += f.tick(rng.noise()) * swell(t, length) * if inward { 1.0 } else { 0.55 };
        }
        at += length + rng.range(0.015, 0.05);
        inward = !inward;
    }
    b
}

/// Fast paws throwing earth: the dog, or anyone else, is digging down to you. Loops.
pub fn dig_from_above(rng: &mut Rng) -> Vec<f32> {
    let mut b = silence(1.44);
    for i in 0..8 {
        let at = i as f32 * 0.18 + rng.range(0.0, 0.02);
        let stroke = super::digging::topsoil(rng);
        mix(
            &mut b,
            &stroke[..stroke.len().min(samples(0.17))],
            at,
            if i % 2 == 0 { 0.9 } else { 0.7 },
        );
    }
    fade_out(&mut b, 0.01);
    b
}

/// Water from the gardener's hose hitting the ground.
pub fn hose(rng: &mut Rng) -> Vec<f32> {
    let mut b = silence(2.4);
    let mut jet = Biquad::band_pass(4200.0, 0.6);
    let mut splash = Biquad::band_pass(1100.0, 0.7);
    let mut sway = Biquad::low_pass(2.5, 0.7);
    for s in &mut b {
        let g = 1.0 + (sway.tick(rng.noise()) * 30.0).clamp(-0.4, 0.4);
        let n = rng.noise();
        *s = (jet.tick(n) * 0.5 + splash.tick(n) * 0.5) * g;
    }
    make_loop(b, 0.4)
}

/// A mole trap goes off: metal jaws and a comic spring.
pub fn trap(rng: &mut Rng) -> Vec<f32> {
    let mut b = silence(0.9);
    let jaws = [
        Mode {
            hz: 740.0,
            decay: 0.18,
            gain: 0.4,
        },
        Mode {
            hz: 1910.0,
            decay: 0.14,
            gain: 0.35,
        },
        Mode {
            hz: 3480.0,
            decay: 0.08,
            gain: 0.25,
        },
    ];
    strike(&mut b, 0.0, &jaws, 1.0);
    puff(
        &mut b,
        rng,
        0.0,
        Biquad::high_pass(1800.0, 0.7),
        0.0004,
        0.025,
        1.0,
    );
    let mut phase = 0.0_f32;
    for (i, s) in b.iter_mut().enumerate().skip(samples(0.03)) {
        let t = i as f32 / SR - 0.03;
        // Boing: the wobble slows down as the spring settles.
        let hz = 250.0 * (1.0 + 0.3 * (TAU * (15.0 * t - 5.0 * t * t)).sin() * (-3.0 * t).exp());
        phase = (phase + hz / SR).fract();
        let p = TAU * phase;
        *s += (p.sin() + 0.4 * (3.0 * p).sin()) * hit(t, 0.004, 0.75) * 0.45;
    }
    b
}

/// The pest controller's ground scanner: a slow sweep with a double blip. Loops.
pub fn scanner(_rng: &mut Rng) -> Vec<f32> {
    let length = 1.6;
    let mut b = silence(length);
    let mut phase = 0.0_f32;
    for (i, s) in b.iter_mut().enumerate() {
        let t = i as f32 / SR;
        let hz = 300.0 + 170.0 * (TAU * t / length).sin();
        phase = (phase + hz / SR).fract();
        let p = TAU * phase;
        // The gain ends where it starts, so the loop has no seam.
        *s = (p.sin() + 0.35 * (2.0 * p).sin()) * 0.16 * (0.5 - 0.5 * (TAU * t / length).cos());
    }
    for at in [0.7, 0.84] {
        strike(
            &mut b,
            at,
            &[
                Mode {
                    hz: 1480.0,
                    decay: 0.12,
                    gain: 0.6,
                },
                Mode {
                    hz: 2960.0,
                    decay: 0.08,
                    gain: 0.2,
                },
            ],
            1.0,
        );
    }
    b
}

/// Smoke pumped into the tunnel, with the slow breathing of a gas mask behind it. Loops.
pub fn smoke(rng: &mut Rng) -> Vec<f32> {
    let mut b = silence(3.4);
    let mut gas = Biquad::band_pass(2600.0, 0.5);
    let mut mask = Biquad::band_pass(900.0, 2.2);
    for (i, s) in b.iter_mut().enumerate() {
        let t = i as f32 / SR;
        let (n, m) = (rng.noise(), rng.noise());
        let breath = swell(t % 1.5, 0.9);
        *s = gas.tick(n) * 0.28 + mask.tick(m) * breath * 0.7;
    }
    make_loop(b, 0.4)
}

/// The homeowner draws breath and strains before a swing.
pub fn windup_homeowner(rng: &mut Rng) -> Vec<f32> {
    let mut b = silence(0.75);
    let mut air = Biquad::band_pass(900.0, 1.2);
    for (i, s) in b.iter_mut().enumerate() {
        let t = i as f32 / SR;
        if i % 32 == 0 {
            air.set_band_pass(700.0 + 1900.0 * t, 1.2);
        }
        *s = air.tick(rng.noise()) * swell(t, 0.36) * 1.2;
    }
    let grunt = mumble(rng, 130.0, 1.0, 0.12, &[syllable(0.36, MM, EE, (1.0, 1.9))]);
    mix(&mut b, &grunt, 0.3, 1.0);
    b
}

/// The dog growls before it lunges.
pub fn windup_dog(rng: &mut Rng) -> Vec<f32> {
    let length = 0.8;
    let mut b = silence(length);
    let mut throat = [
        Biquad::band_pass(430.0, 3.0),
        Biquad::band_pass(1150.0, 4.0),
    ];
    let mut phase = 0.0_f32;
    for (i, s) in b.iter_mut().enumerate() {
        let t = i as f32 / SR;
        let k = t / length;
        phase = (phase + (92.0 + 60.0 * k) / SR).fract();
        // The flutter of a growl speeds up towards the lunge.
        let flutter = 0.55 + 0.45 * (TAU * (24.0 + 10.0 * k) * t).sin();
        let cords = (phase * 2.0 - 1.0 + rng.noise() * 0.5) * flutter;
        let v = throat[0].tick(cords) + 0.7 * throat[1].tick(cords);
        *s = soft(v * 2.2)
            * (0.25 + 0.75 * k)
            * ((length - t) / 0.04).min(1.0)
            * (t / 0.03).min(1.0);
    }
    b
}

/// The gardener opens the tap: a squeaking valve and water racing up the hose.
pub fn windup_gardener(rng: &mut Rng) -> Vec<f32> {
    let length = 0.8;
    let mut b = silence(length);
    let mut phase = 0.0_f32;
    let mut rush = Biquad::band_pass(500.0, 1.8);
    for (i, s) in b.iter_mut().enumerate() {
        let t = i as f32 / SR;
        let k = t / length;
        if i % 32 == 0 {
            rush.set_band_pass(420.0 + 2600.0 * k * k, 1.8);
        }
        let turn = swell(t % 0.2, 0.17) * if t < 0.6 { 1.0 } else { 0.0 };
        phase = (phase + (1050.0 + 350.0 * (t % 0.2) / 0.2 + 260.0 * k) / SR).fract();
        let p = TAU * phase;
        let valve = (p.sin() + 0.4 * (2.0 * p).sin()) * turn * 0.3;
        *s = valve + rush.tick(rng.noise()) * k * 1.1 * ((length - t) / 0.03).min(1.0);
    }
    b
}

/// The pest controller's sprayer charges up.
pub fn windup_pest_controller(rng: &mut Rng) -> Vec<f32> {
    let length = 0.8;
    let mut b = silence(length);
    let mut phase = 0.0_f32;
    let mut air = Biquad::band_pass(1800.0, 0.8);
    for (i, s) in b.iter_mut().enumerate() {
        let t = i as f32 / SR;
        let k = t / length;
        phase = (phase + (260.0 * (k * 1.9).exp2()) / SR).fract();
        let p = TAU * phase;
        let whine = p.sin() + 0.5 * (2.0 * p).sin() + 0.25 * (3.0 * p).sin();
        let pump = if (t * 9.0).fract() < 0.4 { 1.0 } else { 0.25 };
        *s = (whine * 0.3 + air.tick(rng.noise()) * pump * 0.5)
            * (0.3 + 0.7 * k)
            * ((length - t) / 0.03).min(1.0);
    }
    b
}

/// A swing that misses: a quick whoosh.
pub fn swing(rng: &mut Rng) -> Vec<f32> {
    let length = 0.3;
    let mut b = silence(length);
    let mut f = Biquad::band_pass(500.0, 1.6);
    for (i, s) in b.iter_mut().enumerate() {
        let t = i as f32 / SR;
        if i % 32 == 0 {
            f.set_band_pass(450.0 + 1500.0 * swell(t, length), 1.6);
        }
        *s = f.tick(rng.noise()) * swell(t, length);
    }
    b
}

/// A guard is dazed: little birds circle the head. Nobody gets hurt.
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

/// A trap is set in the lawn: ratchet clicks and a clunk.
pub fn trap_placed(rng: &mut Rng) -> Vec<f32> {
    let mut b = silence(0.6);
    for i in 0..5 {
        let hz = 1300.0 + 90.0 * i as f32;
        let modes = [
            Mode {
                hz,
                decay: 0.03,
                gain: 0.5,
            },
            Mode {
                hz: hz * 2.3,
                decay: 0.02,
                gain: 0.3,
            },
        ];
        strike(&mut b, i as f32 * 0.06, &modes, 0.8);
    }
    strike(
        &mut b,
        0.38,
        &[
            Mode {
                hz: 520.0,
                decay: 0.09,
                gain: 0.7,
            },
            Mode {
                hz: 1240.0,
                decay: 0.06,
                gain: 0.4,
            },
        ],
        1.0,
    );
    puff(
        &mut b,
        rng,
        0.38,
        Biquad::band_pass(900.0, 0.7),
        0.001,
        0.05,
        0.6,
    );
    b
}
