//! The mole at work: claws in each kind of soil, falling dirt, and the mole itself.

use crate::dsp::*;

/// Adds a cloud of tiny noise grains, the crumbly part of moving soil.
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

/// Noise that is dragged past the ear: the long part of a claw stroke.
fn scrape(
    target: &mut [f32],
    rng: &mut Rng,
    at: f32,
    length: f32,
    (from, to): (f32, f32),
    q: f32,
    gain: f32,
) {
    let start = samples(at);
    if start >= target.len() {
        return;
    }
    let mut filter = Biquad::band_pass(from, q);
    let mut wobble = Biquad::low_pass(45.0, 0.7);
    for (i, s) in target[start..].iter_mut().enumerate() {
        let t = i as f32 / SR;
        if t > length {
            break;
        }
        if i % 32 == 0 {
            filter.set_band_pass(from * (to / from).powf(t / length), q);
        }
        // Slow random wobble makes the claw catch and slip.
        let catch = (1.0 + wobble.tick(rng.noise()) * 9.0).clamp(0.1, 2.2);
        *s += filter.tick(rng.noise()) * swell(t, length).sqrt() * catch * gain;
    }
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

/// Soft, dark garden soil: a dull stroke and damp crumbs.
pub fn topsoil(rng: &mut Rng) -> Vec<f32> {
    let mut b = silence(0.42);
    let v = rng.range(0.9, 1.15);
    thump(&mut b, 0.0, 170.0 * v, 80.0 * v, 0.13, 0.5);
    scrape(&mut b, rng, 0.0, 0.2, (420.0 * v, 900.0 * v), 0.9, 1.1);
    Grains {
        per_second: 420.0,
        low: 350.0,
        high: 2600.0,
        q: 1.6,
        length: 0.012,
        gain: 0.7,
    }
    .add(&mut b, rng, |t| (1.0 - t / 0.42).powi(2));
    b
}

/// Heavy clay: a wet, sticky pull with a small pop as the lump lets go.
pub fn clay(rng: &mut Rng) -> Vec<f32> {
    let mut b = silence(0.46);
    let v = rng.range(0.88, 1.12);
    thump(&mut b, 0.0, 130.0 * v, 62.0 * v, 0.18, 0.7);
    scrape(&mut b, rng, 0.01, 0.26, (760.0 * v, 240.0 * v), 3.2, 1.7);
    let pops = 2 + rng.below(3);
    for _ in 0..pops {
        let at = rng.range(0.13, 0.33);
        bubble(&mut b, at, rng.range(260.0, 520.0) * v, 0.045, 0.42);
    }
    b
}

/// Flooded soil: a slap, a slosh and fat bubbles.
pub fn mud(rng: &mut Rng) -> Vec<f32> {
    let mut b = silence(0.55);
    let v = rng.range(0.88, 1.12);
    thump(&mut b, 0.0, 200.0 * v, 70.0 * v, 0.14, 0.7);
    puff(
        &mut b,
        rng,
        0.0,
        Biquad::band_pass(1300.0 * v, 0.7),
        0.002,
        0.05,
        0.8,
    );
    scrape(&mut b, rng, 0.04, 0.3, (380.0 * v, 1500.0 * v), 2.4, 1.5);
    for _ in 0..7 {
        let at = rng.range(0.1, 0.45);
        bubble(
            &mut b,
            at,
            rng.range(190.0, 620.0) * v,
            rng.range(0.03, 0.07),
            rng.range(0.15, 0.4),
        );
    }
    b
}

/// Dry sand: an airy swish that keeps trickling after the stroke.
pub fn sand(rng: &mut Rng) -> Vec<f32> {
    let mut b = silence(0.6);
    let v = rng.range(0.9, 1.12);
    scrape(&mut b, rng, 0.0, 0.22, (2300.0 * v, 4300.0 * v), 0.7, 1.0);
    scrape(&mut b, rng, 0.02, 0.2, (700.0 * v, 1100.0 * v), 0.8, 0.45);
    Grains {
        per_second: 1500.0,
        low: 2200.0,
        high: 7800.0,
        q: 2.2,
        length: 0.004,
        gain: 0.5,
    }
    .add(&mut b, rng, |t| (1.0 - t / 0.6).powf(1.6));
    b
}

fn stone(rng: &mut Rng, hz: f32, decay: f32) -> [Mode; 4] {
    let r = |rng: &mut Rng| rng.range(0.96, 1.04);
    [
        Mode {
            hz,
            decay,
            gain: 1.0,
        },
        Mode {
            hz: hz * 1.72 * r(rng),
            decay: decay * 0.7,
            gain: 0.7,
        },
        Mode {
            hz: hz * 2.46 * r(rng),
            decay: decay * 0.5,
            gain: 0.45,
        },
        Mode {
            hz: hz * 3.61 * r(rng),
            decay: decay * 0.35,
            gain: 0.25,
        },
    ]
}

/// Gravel: many small stones knocking together.
pub fn gravel(rng: &mut Rng) -> Vec<f32> {
    let mut b = silence(0.5);
    scrape(&mut b, rng, 0.0, 0.2, (900.0, 1600.0), 0.8, 0.5);
    for i in 0..38 {
        let k = i as f32 / 38.0;
        let at = k * k * 0.4 + rng.range(0.0, 0.02);
        let (hz, decay) = (rng.range(900.0, 3400.0), rng.range(0.01, 0.028));
        let modes = stone(rng, hz, decay);
        strike(&mut b, at, &modes, rng.range(0.08, 0.32) * (1.15 - k));
    }
    b
}

/// Solid rock: a hard clink, a short knock and a few chips.
pub fn rock(rng: &mut Rng) -> Vec<f32> {
    let mut b = silence(0.45);
    let hz = rng.range(1150.0, 1500.0);
    let modes = stone(rng, hz, 0.11);
    strike(&mut b, 0.0, &modes, 0.34);
    thump(&mut b, 0.0, 240.0, 120.0, 0.07, 0.6);
    puff(
        &mut b,
        rng,
        0.0,
        Biquad::high_pass(2500.0, 0.7),
        0.0005,
        0.02,
        0.5,
    );
    for _ in 0..7 {
        let at = rng.range(0.06, 0.32);
        let (hz, decay) = (rng.range(1800.0, 4600.0), rng.range(0.008, 0.02));
        let chip = stone(rng, hz, decay);
        strike(&mut b, at, &chip, rng.range(0.04, 0.12));
    }
    b
}

/// The claws bounce off something they are too weak for: a clear, slightly comic "no".
pub fn blocked(rng: &mut Rng) -> Vec<f32> {
    let mut b = silence(0.5);
    let hz = rng.range(620.0, 700.0);
    for (at, gain) in [(0.0, 1.0), (0.075, 0.45), (0.13, 0.2)] {
        strike(
            &mut b,
            at,
            &[
                Mode {
                    hz,
                    decay: 0.2,
                    gain: 0.35,
                },
                Mode {
                    hz: hz * 2.76,
                    decay: 0.16,
                    gain: 0.25,
                },
                Mode {
                    hz: hz * 5.4,
                    decay: 0.07,
                    gain: 0.14,
                },
            ],
            gain,
        );
        puff(
            &mut b,
            rng,
            at,
            Biquad::band_pass(3000.0, 0.8),
            0.0005,
            0.015,
            0.4 * gain,
        );
    }
    b
}

/// Loose dirt raining from a tunnel roof.
pub fn dirt_fall(rng: &mut Rng) -> Vec<f32> {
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

/// One shuffle of the mole along its tunnel.
pub fn crawl(rng: &mut Rng) -> Vec<f32> {
    let mut b = silence(0.26);
    let v = rng.range(0.85, 1.2);
    scrape(&mut b, rng, 0.0, 0.13, (500.0 * v, 340.0 * v), 0.8, 0.8);
    scrape(&mut b, rng, 0.09, 0.14, (900.0 * v, 620.0 * v), 1.0, 0.5);
    thump(&mut b, 0.01, 150.0 * v, 90.0 * v, 0.06, 0.35);
    b
}

/// The mole pops up through the lawn.
pub fn surface(rng: &mut Rng) -> Vec<f32> {
    let mut b = silence(0.8);
    thump(&mut b, 0.02, 120.0, 330.0, 0.13, 0.9);
    scrape(&mut b, rng, 0.0, 0.16, (500.0, 2100.0), 0.7, 1.2);
    Grains {
        per_second: 420.0,
        low: 500.0,
        high: 4200.0,
        q: 1.3,
        length: 0.013,
        gain: 0.55,
    }
    .add(&mut b, rng, |t| {
        if t < 0.08 {
            0.0
        } else {
            (1.0 - (t - 0.08) / 0.72).powi(2)
        }
    });
    b
}

/// A squeak with a gliding pitch. The three pitches are its start, top and end, in hertz.
fn squeak(
    target: &mut [f32],
    rng: &mut Rng,
    at: f32,
    length: f32,
    [from, top, to]: [f32; 3],
    gain: f32,
) {
    let start = samples(at);
    let mut phase = 0.0_f32;
    let mut breath = Biquad::band_pass(top * 1.5, 1.0);
    for (i, s) in target.iter_mut().skip(start).enumerate() {
        let t = i as f32 / SR;
        if t >= length {
            break;
        }
        let k = t / length;
        let hz = if k < 0.35 {
            from + (top - from) * (k / 0.35)
        } else {
            top + (to - top) * ((k - 0.35) / 0.65)
        } * (1.0 + 0.02 * (std::f32::consts::TAU * 27.0 * t).sin());
        phase = (phase + hz / SR).fract();
        let p = std::f32::consts::TAU * phase;
        let voice = p.sin() + 0.45 * (2.0 * p).sin() + 0.2 * (3.0 * p).sin();
        let env = (t / 0.008).min(1.0) * (1.0 - k).powf(0.6);
        *s += (voice * 0.5 + breath.tick(rng.noise()) * 0.25) * env * gain;
    }
}

/// The mole is hit: two indignant squeaks. Funny, not painful.
pub fn mole_hurt(rng: &mut Rng) -> Vec<f32> {
    let mut b = silence(0.5);
    let v = rng.range(0.93, 1.08);
    thump(&mut b, 0.0, 210.0, 90.0, 0.1, 0.6);
    squeak(
        &mut b,
        rng,
        0.03,
        0.15,
        [900.0 * v, 1750.0 * v, 1200.0 * v],
        0.55,
    );
    squeak(
        &mut b,
        rng,
        0.21,
        0.22,
        [1100.0 * v, 1500.0 * v, 640.0 * v],
        0.5,
    );
    b
}

/// A pleased chirp from the mole.
pub fn mole_happy(rng: &mut Rng) -> Vec<f32> {
    let mut b = silence(0.42);
    let v = rng.range(0.95, 1.08);
    squeak(
        &mut b,
        rng,
        0.0,
        0.11,
        [820.0 * v, 1050.0 * v, 1150.0 * v],
        0.45,
    );
    squeak(
        &mut b,
        rng,
        0.14,
        0.2,
        [1100.0 * v, 1650.0 * v, 1500.0 * v],
        0.5,
    );
    b
}
