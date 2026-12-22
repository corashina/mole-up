//! The house: the creaks that warn, the breaking, the big fall, and its pipes and cables.

use crate::dsp::*;

const WOOD: [(f32, f32, f32); 6] = [
    (1.0, 0.09, 1.0),
    (1.94, 0.075, 0.8),
    (3.05, 0.06, 0.6),
    (4.4, 0.045, 0.45),
    (6.3, 0.03, 0.3),
    (9.1, 0.02, 0.2),
];

fn wood(rng: &mut Rng, hz: f32, ring: f32) -> Vec<Mode> {
    WOOD.iter()
        .map(|&(ratio, decay, gain)| Mode {
            hz: hz * ratio * rng.range(0.96, 1.05),
            decay: decay * ring,
            gain,
        })
        .collect()
}

/// Timber under load. Wood creaks because its fibres stick and slip, so this is a train of tiny
/// slips that keep hitting the ringing beam, faster as the beam gives way.
///
/// `strain` runs from 0 (a sleepy old house) to 1 (get out now).
pub fn creak(rng: &mut Rng, strain: f32) -> Vec<f32> {
    let length = rng.range(0.7, 0.95) + strain * 0.45;
    let mut b = silence(length + 0.25);
    let beam = rng.range(210.0, 290.0) * (1.0 - 0.25 * strain);
    let modes = wood(rng, beam, 0.75);
    let (slow, fast) = (
        rng.range(24.0, 36.0),
        rng.range(75.0, 110.0) + 50.0 * strain,
    );
    let turn = rng.range(0.45, 0.8);
    let mut t = 0.0;
    while t < length {
        let k = t / length;
        // The rate climbs to a peak and sags again, which gives the "eeeeEEErk".
        let climb = if k < turn {
            k / turn
        } else {
            1.0 - 0.55 * (k - turn) / (1.0 - turn)
        };
        let rate = slow + (fast - slow) * climb;
        let level = swell(t + 0.02, length + 0.06).powf(0.45);
        strike(&mut b, t, &modes, 0.16 * level * rng.range(0.7, 1.15));
        t += rng.range(0.9, 1.1) / rate;
    }
    // Badly strained beams also pop.
    let pops = (strain * 5.0) as usize;
    for _ in 0..pops {
        let at = rng.range(0.15, length);
        let hz = rng.range(420.0, 800.0);
        let m = wood(rng, hz, 0.5);
        strike(&mut b, at, &m, rng.range(0.2, 0.4));
        puff(
            &mut b,
            rng,
            at,
            Biquad::high_pass(1500.0, 0.7),
            0.0004,
            0.018,
            0.5,
        );
    }
    b
}

/// The whole house shifts its weight: a deep moan with a creak riding on it. The last warning.
pub fn groan(rng: &mut Rng) -> Vec<f32> {
    let length = 2.1;
    let mut b = silence(length);
    let base = rng.range(66.0, 80.0);
    let mut phase = 0.0_f32;
    let mut throat = Biquad::band_pass(420.0, 1.4);
    let mut wander = Biquad::low_pass(3.0, 0.7);
    let mut out = silence(length);
    for (i, s) in out.iter_mut().enumerate() {
        let t = i as f32 / SR;
        let k = t / length;
        let drift = wander.tick(rng.noise()) * 6.0;
        let hz = base * (1.18 - 0.36 * k) * (1.0 + drift * 0.05);
        phase = (phase + hz / SR).fract();
        // A saw through a moving formant: like a door the size of a house.
        if i % 64 == 0 {
            throat.set_band_pass(520.0 - 260.0 * k + 120.0 * drift, 1.3);
        }
        let saw = phase * 2.0 - 1.0;
        *s = (throat.tick(saw) * 1.5 + saw * 0.12) * swell(t, length).powf(0.6);
    }
    Biquad::low_pass(1800.0, 0.7).run(&mut out);
    mix(&mut b, &out, 0.0, 0.7);
    let rider = creak(rng, 0.8);
    mix(&mut b, &rider, 0.35, 0.55);
    b
}

/// Plaster dust and crumbs trickling down: the quietest warning.
pub fn dust(rng: &mut Rng) -> Vec<f32> {
    let mut b = silence(1.3);
    for _ in 0..150 {
        let k = rng.unit();
        let at = k * 1.2;
        let hz = rng.range(1600.0, 6500.0);
        puff(
            &mut b,
            rng,
            at,
            Biquad::band_pass(hz, 3.0),
            0.0005,
            0.006,
            0.6 * (1.1 - k),
        );
    }
    let mut hiss = Biquad::band_pass(3800.0, 0.8);
    for (i, s) in b.iter_mut().enumerate() {
        *s += hiss.tick(rng.noise()) * swell(i as f32 / SR, 1.3) * 0.05;
    }
    b
}

/// A beam or stud snaps.
pub fn wood_break(rng: &mut Rng) -> Vec<f32> {
    let mut b = silence(0.6);
    let hz = rng.range(230.0, 340.0);
    // Splinters race up to the snap, then it lets go.
    let snap = rng.range(0.05, 0.1);
    let mut t = 0.0;
    while t < snap {
        puff(
            &mut b,
            rng,
            t,
            Biquad::band_pass(2600.0, 0.8),
            0.0003,
            0.008,
            0.4,
        );
        t += rng.range(0.004, 0.016);
    }
    let modes = wood(rng, hz, 1.1);
    strike(&mut b, snap, &modes, 0.4);
    thump(&mut b, snap, 190.0, 85.0, 0.12, 0.7);
    puff(
        &mut b,
        rng,
        snap,
        Biquad::band_pass(1700.0, 0.5),
        0.0004,
        0.07,
        1.4,
    );
    for _ in 0..9 {
        let at = snap + rng.range(0.03, 0.3);
        let hz = rng.range(500.0, 1500.0);
        let m = wood(rng, hz, 0.35);
        strike(&mut b, at, &m, rng.range(0.04, 0.14));
    }
    b
}

/// A lump of wood lands.
pub fn wood_hit(rng: &mut Rng) -> Vec<f32> {
    let mut b = silence(0.32);
    let hz = rng.range(170.0, 380.0);
    let modes = wood(rng, hz, 1.2);
    strike(&mut b, 0.0, &modes, 0.4);
    thump(&mut b, 0.0, 150.0, 75.0, 0.09, 0.5);
    puff(
        &mut b,
        rng,
        0.0,
        Biquad::band_pass(1200.0, 0.6),
        0.0005,
        0.03,
        0.6,
    );
    b
}

/// Bricks or concrete: a dry crunch with grit after it. `size` 0 is a brick, 1 a slab.
pub fn masonry(rng: &mut Rng, size: f32) -> Vec<f32> {
    let mut b = silence(0.55 + 0.35 * size);
    let pitch = 1.0 - 0.45 * size;
    thump(
        &mut b,
        0.0,
        180.0 * pitch,
        70.0 * pitch,
        0.13 + 0.12 * size,
        0.9,
    );
    puff(
        &mut b,
        rng,
        0.0,
        Biquad::band_pass(850.0 * pitch, 0.5),
        0.0006,
        0.09 + 0.08 * size,
        1.6,
    );
    let chips = 24 + (size * 24.0) as usize;
    for i in 0..chips {
        let k = i as f32 / chips as f32;
        let at = k * k * (0.42 + 0.3 * size) + rng.range(0.0, 0.02);
        let hz = rng.range(700.0, 2900.0) * pitch;
        let ring = rng.range(0.01, 0.03);
        let modes = [
            Mode {
                hz,
                decay: ring,
                gain: 1.0,
            },
            Mode {
                hz: hz * 1.83,
                decay: ring * 0.7,
                gain: 0.6,
            },
        ];
        strike(&mut b, at, &modes, rng.range(0.06, 0.26) * (1.1 - k));
    }
    b
}

/// Natural stone from a foundation wall: fewer, larger lumps than brick, and they knock.
pub fn stone(rng: &mut Rng) -> Vec<f32> {
    let mut b = masonry(rng, 0.45);
    for (at, gain) in [
        (0.0, 0.5),
        (rng.range(0.12, 0.2), 0.3),
        (rng.range(0.28, 0.4), 0.16),
    ] {
        let hz = rng.range(520.0, 760.0);
        let modes = [
            Mode {
                hz,
                decay: 0.06,
                gain: 1.0,
            },
            Mode {
                hz: hz * 1.9,
                decay: 0.04,
                gain: 0.6,
            },
        ];
        strike(&mut b, at, &modes, gain);
    }
    b
}

/// A window goes: a bright burst, then shards tinkling down.
pub fn glass(rng: &mut Rng) -> Vec<f32> {
    let mut b = silence(1.0);
    puff(
        &mut b,
        rng,
        0.0,
        Biquad::high_pass(3000.0, 0.7),
        0.0004,
        0.07,
        0.8,
    );
    for i in 0..34 {
        let k = i as f32 / 34.0;
        let at = k.powf(1.7) * 0.75 + rng.range(0.0, 0.015);
        let hz = rng.range(2100.0, 6800.0);
        let ring = rng.range(0.04, 0.16);
        let modes = [
            Mode {
                hz,
                decay: ring,
                gain: 1.0,
            },
            Mode {
                hz: hz * 1.51,
                decay: ring * 0.7,
                gain: 0.5,
            },
            Mode {
                hz: hz * 2.12,
                decay: ring * 0.5,
                gain: 0.3,
            },
        ];
        strike(&mut b, at, &modes, rng.range(0.05, 0.2) * (1.1 - k));
    }
    b
}

/// Metal on the ground: gutters, pans, radiators.
pub fn metal(rng: &mut Rng) -> Vec<f32> {
    let mut b = silence(0.9);
    let hz = rng.range(310.0, 520.0);
    let bounce = rng.range(0.11, 0.17);
    for (at, gain) in [
        (0.0, 1.0),
        (bounce, 0.5),
        (bounce * 1.7, 0.26),
        (bounce * 2.1, 0.14),
    ] {
        let modes: Vec<Mode> = [1.0, 1.58, 2.24, 2.92, 4.13, 5.4, 7.2]
            .iter()
            .enumerate()
            .map(|(i, r)| Mode {
                hz: hz * r * rng.range(0.99, 1.01),
                decay: 0.55 / (1.0 + i as f32 * 0.4),
                gain: 0.3 / (1.0 + i as f32 * 0.25),
            })
            .collect();
        strike(&mut b, at, &modes, gain);
        puff(
            &mut b,
            rng,
            at,
            Biquad::band_pass(2800.0, 0.7),
            0.0004,
            0.015,
            0.5 * gain,
        );
    }
    b
}

/// A roof tile breaks: higher and more hollow than brick.
pub fn tile(rng: &mut Rng) -> Vec<f32> {
    let mut b = silence(0.45);
    for _ in 0..4 {
        let at = rng.range(0.0, 0.16);
        let hz = rng.range(780.0, 1500.0);
        let modes = [
            Mode {
                hz,
                decay: 0.07,
                gain: 1.0,
            },
            Mode {
                hz: hz * 2.3,
                decay: 0.05,
                gain: 0.55,
            },
            Mode {
                hz: hz * 3.9,
                decay: 0.03,
                gain: 0.3,
            },
        ];
        strike(&mut b, at, &modes, rng.range(0.2, 0.42));
        puff(
            &mut b,
            rng,
            at,
            Biquad::band_pass(1900.0, 0.7),
            0.0004,
            0.04,
            0.6,
        );
    }
    b
}

/// A section of the house lets go. This is the moment the whole game is about, so it has three
/// parts: a crack you hear on any speaker, a drop you feel on good ones, and a long dusty tail.
/// `size` 0 is a shed wall, 1 a mansion wing.
pub fn collapse(rng: &mut Rng, size: f32) -> Vec<f32> {
    let length = 2.2 + 1.3 * size;
    let mut b = silence(length);
    for i in 0..(5 + (size * 5.0) as usize) {
        let snap = wood_break(rng);
        mix(&mut b, &snap, i as f32 * rng.range(0.018, 0.045), 0.8);
    }
    let boom = 0.16;
    thump(
        &mut b,
        boom,
        150.0,
        34.0 + 8.0 * (1.0 - size),
        0.9 + 0.7 * size,
        1.5,
    );
    thump(&mut b, boom, 260.0, 95.0, 0.35, 0.9);
    let mut body = silence(length);
    let mut filter = Biquad::low_pass(1500.0, 0.6);
    let mut churn = Biquad::low_pass(14.0, 0.7);
    for (i, s) in body.iter_mut().enumerate() {
        let t = i as f32 / SR - boom;
        if i % 32 == 0 {
            filter.set_low_pass(260.0 + 2600.0 * (-t.max(0.0) * 2.0).exp(), 0.6);
        }
        let grit = (1.0 + churn.tick(rng.noise()) * 22.0).clamp(0.15, 2.5);
        *s = filter.tick(rng.noise()) * hit(t, 0.012, length * 0.95) * grit;
    }
    mix(&mut b, &body, 0.0, 1.5);
    for _ in 0..(14 + (size * 18.0) as usize) {
        let k = rng.unit();
        let at = boom + 0.05 + k * k * (length * 0.75);
        let piece = match rng.below(5) {
            0 | 1 => wood_hit(rng),
            2 => tile(rng),
            3 => masonry(rng, 0.2),
            _ => wood_break(rng),
        };
        mix(&mut b, &piece, at, rng.range(0.25, 0.7) * (1.05 - 0.7 * k));
    }
    b.iter_mut().for_each(|s| *s = soft(*s * 1.1));
    fade_out(&mut b, 0.4);
    b
}

/// The endless part of a collapse. The game turns it up while a lot is falling.
pub fn rumble(rng: &mut Rng) -> Vec<f32> {
    let mut b = silence(3.4);
    let mut low = Biquad::low_pass(170.0, 0.8);
    let mut mid = Biquad::band_pass(480.0, 0.6);
    let mut churn = Biquad::low_pass(9.0, 0.7);
    for s in &mut b {
        let g = (1.0 + churn.tick(rng.noise()) * 26.0).clamp(0.25, 2.4);
        let n = rng.noise();
        *s = (low.tick(n) * 2.6 + mid.tick(n) * 0.8) * g;
    }
    for _ in 0..70 {
        let at = rng.range(0.0, 3.2);
        let hz = rng.range(130.0, 420.0);
        let m = wood(rng, hz, 0.8);
        strike(&mut b, at, &m, rng.range(0.04, 0.2));
    }
    b.iter_mut().for_each(|s| *s = soft(*s));
    make_loop(b, 0.5)
}

/// A water pipe bursts.
pub fn pipe_burst(rng: &mut Rng) -> Vec<f32> {
    let mut b = silence(1.2);
    let modes: Vec<Mode> = [430.0, 910.0, 1480.0, 2270.0]
        .iter()
        .map(|&hz| Mode {
            hz,
            decay: 0.4,
            gain: 0.28,
        })
        .collect();
    strike(&mut b, 0.0, &modes, 1.0);
    puff(
        &mut b,
        rng,
        0.02,
        Biquad::band_pass(2400.0, 0.4),
        0.03,
        1.1,
        1.0,
    );
    puff(
        &mut b,
        rng,
        0.02,
        Biquad::band_pass(600.0, 0.6),
        0.02,
        0.6,
        0.7,
    );
    fade_out(&mut b, 0.2);
    b
}

/// Running water, for a broken pipe or the gardener's flood.
pub fn water(rng: &mut Rng) -> Vec<f32> {
    let mut b = silence(3.0);
    let mut hiss = Biquad::band_pass(1700.0, 0.5);
    for s in &mut b {
        *s = hiss.tick(rng.noise()) * 0.3;
    }
    // Hundreds of closing bubbles are what makes noise sound wet.
    for _ in 0..330 {
        let (at, hz) = (rng.range(0.0, 2.9), rng.range(320.0, 1500.0));
        super::digging::bubble(
            &mut b,
            at,
            hz,
            rng.range(0.012, 0.05),
            rng.range(0.05, 0.24),
        );
    }
    make_loop(b, 0.4)
}

/// A power cable is cut: a fat spark, then a few more.
pub fn cable_snap(rng: &mut Rng) -> Vec<f32> {
    let mut b = silence(0.9);
    let mut at = 0.0;
    let mut gain = 1.0;
    while at < 0.75 {
        let length = rng.range(0.02, 0.09);
        let start = samples(at);
        let mut f = Biquad::high_pass(900.0, 0.7);
        for i in 0..samples(length).min(b.len() - start) {
            let t = i as f32 / SR;
            // Mains hum chops the arc 100 times a second.
            let gate = if (t * 100.0).fract() < 0.45 {
                1.0
            } else {
                0.12
            };
            b[start + i] += f.tick(rng.noise()) * gate * gain * (1.0 - t / length);
        }
        thump(&mut b, at, 320.0, 110.0, 0.03, 0.5 * gain);
        at += length + rng.range(0.02, 0.16);
        gain *= 0.72;
    }
    b
}

/// The loose end of a cut cable keeps spitting sparks. Loops for as long as the blackout lasts.
pub fn cable_arc(rng: &mut Rng) -> Vec<f32> {
    let mut b = silence(3.6);
    let mut at = 0.12;
    while at < 3.3 {
        let length = rng.range(0.015, 0.07);
        let hz = rng.range(1500.0, 3800.0);
        let gain = rng.range(0.3, 1.0);
        puff(
            &mut b,
            rng,
            at,
            Biquad::band_pass(hz, 0.7),
            0.0006,
            length,
            gain,
        );
        thump(&mut b, at, 240.0, 100.0, 0.02, 0.3 * gain);
        // Sparks come in clumps with quiet between them.
        at += length
            + if rng.chance(0.3) {
                rng.range(0.3, 0.8)
            } else {
                rng.range(0.02, 0.09)
            };
    }
    fade_out(&mut b, 0.05);
    b
}

/// The lights go out: every motor in the house winds down.
pub fn power_down(_rng: &mut Rng) -> Vec<f32> {
    let length = 1.3;
    let mut b = silence(length);
    let mut phase = 0.0_f32;
    let mut f = Biquad::low_pass(2400.0, 0.9);
    for (i, s) in b.iter_mut().enumerate() {
        let k = i as f32 / SR / length;
        let hz = 330.0 * (1.0 - k).powf(1.6) + 38.0;
        phase = (phase + hz / SR).fract();
        if i % 64 == 0 {
            f.set_low_pass(2400.0 * (1.0 - k) + 160.0, 0.9);
        }
        *s = f.tick(phase * 2.0 - 1.0) * (1.0 - k).powf(0.7) * 0.6;
    }
    strike(
        &mut b,
        0.0,
        &[Mode {
            hz: 1300.0,
            decay: 0.03,
            gain: 0.5,
        }],
        1.0,
    );
    b
}
