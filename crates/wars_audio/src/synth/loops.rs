//! Building blocks for sounds that run until they are stopped. Each one closes without a click.

use crate::dsp::{Biquad, Rng, SR, make_loop, silence, soft};

/// A loop made of a wave that fits in it a whole number of times. `wave` gets the time in seconds.
/// It is run twice, and only the second round is kept, because by then the filters have settled.
pub(super) fn turning(seconds: f32, mut wave: impl FnMut(f32) -> f32) -> Vec<f32> {
    let mut b = silence(seconds);
    let round = b.len();
    for i in 0..round * 2 {
        let v = wave((i % round) as f32 / SR);
        if i >= round {
            b[i - round] = v;
        }
    }
    b
}

/// A loop of noise, as wide as its filters let through. Each filter has a gain.
pub(super) fn air<const N: usize>(
    rng: &mut Rng,
    seconds: f32,
    mut filters: [(Biquad, f32); N],
) -> Vec<f32> {
    const JOIN: f32 = 0.1;
    let (kept, join) = (silence(seconds).len(), silence(JOIN).len());
    let mut b = vec![0.0; kept + join];
    for s in &mut b {
        let noise = rng.noise();
        *s = filters.iter_mut().map(|(f, g)| f.tick(noise) * *g).sum();
    }
    let mut b = make_loop(b, JOIN);
    b.resize(kept, 0.0);
    b
}

/// An engine that turns evenly.
pub(super) struct Engine {
    /// Bangs in a second. `firing * seconds` has to be a multiple of `cylinders`.
    pub firing: f32,
    /// Each cylinder is a little different, which gives an engine its limp.
    pub cylinders: usize,
    /// Hertz, sharpness and gain of what makes the housing hum.
    pub body: [(f32, f32, f32); 3],
    /// How far it is driven into a growl.
    pub drive: f32,
}

impl Engine {
    pub fn run(&self, rng: &mut Rng, seconds: f32) -> Vec<f32> {
        let strokes: Vec<f32> = (0..self.cylinders).map(|_| rng.range(0.55, 1.2)).collect();
        let mut body = self
            .body
            .map(|(hz, q, gain)| (Biquad::band_pass(hz, q), gain));
        turning(seconds, |t| {
            // Half a sample late, so that rounding never moves a bang to the wrong side.
            let turn = (t + 0.5 / SR) * self.firing;
            let bang = strokes[turn as usize % self.cylinders];
            let push = bang * (1.0 - turn.fract()).powi(3) * 2.0 - 0.4;
            let hum: f32 = body.iter_mut().map(|(f, g)| f.tick(push) * *g).sum();
            soft((push * 0.15 + hum) * self.drive)
        })
    }
}

/// Adds a loop to another one of the same length.
pub(super) fn add(target: &mut [f32], source: &[f32], gain: f32) {
    for (t, s) in target.iter_mut().zip(source) {
        *t += s * gain;
    }
}
