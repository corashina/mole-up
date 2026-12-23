//! The score: instruments, composition and the logic that decides which mood is playing.
//!
//! There are no audio files. Each [`Instrument`] is rendered once as a short buffer, and the
//! platform plays [`Note`]s by starting that buffer at a different speed ([`Note::rate`]).
//! [`bar`] writes one bar of music at a time, so music costs almost no memory.
//!
//! Everything is in D minor at one tempo, over one shared 32-bar form (A A B A). The hook, "peek
//! and duck", jumps up a sixth and slides back down in semitones: a mole popping out of a hole,
//! seeing somebody, and sinking again. It opens the tune on the home chord, returns one semitone
//! higher, and comes back in F major when the house falls.
//!
//! The fight between the neighbours has its own piece over the same harmony, see [`Mood::Feud`]: a
//! tango, because that is a dance for two people who cannot let go of each other. Its tune is an
//! argument. The clarinet nags on one side of the stage, the bassoon mocks it on the other, and
//! in the last bars of each round they shout at the same time.
//!
//! How to play it: at every bar line call [`bar`] with the mood from [`MoodTracker::mood`], and
//! multiply each note by the gain of its [`Layer`] from [`MoodTracker::layer_gains`].

use crate::dsp::{Biquad, Mode, Rng, SR, fade_out, midi_hz, normalize, puff, silence, strike};
use std::f32::consts::{PI, TAU};

/// Tempo of every mood, in beats per minute.
pub const BPM: f32 = 116.0;
/// Beats in every bar.
pub const BEATS_PER_BAR: u32 = 4;

/// Loudest sample of every instrument buffer.
const PEAK: f32 = 0.85;

// ---------------------------------------------------------------------------------------------
// Instruments
// ---------------------------------------------------------------------------------------------

/// Everything the band can play. Each one is a single short buffer.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Instrument {
    /// Plucked violin or viola.
    PizzHigh,
    /// Plucked cello: the tiptoeing bass line.
    PizzLow,
    /// Wooden bars hit with a soft mallet.
    Marimba,
    /// A short, dry clarinet note.
    ClarinetShort,
    /// A held clarinet note with a little vibrato.
    ClarinetLong,
    /// A short bassoon note: the grumpy answer to the tune.
    Bassoon,
    /// A short tuba note.
    Tuba,
    /// A trombone with a plunger mute that opens as it plays.
    Trombone,
    /// Nervous bowed strings.
    Strings,
    /// Small steel bars.
    Glockenspiel,
    /// Hollow wooden block.
    Woodblock,
    /// One stroke of a shaker.
    Shaker,
    /// Snare drum played lightly.
    Snare,
    /// Kettledrum.
    Timpani,
    /// Crash cymbal.
    Cymbal,
}

impl Instrument {
    /// Every instrument, in declaration order, so `ALL[i] as usize == i`.
    pub const ALL: &[Self] = &[
        Self::PizzHigh,
        Self::PizzLow,
        Self::Marimba,
        Self::ClarinetShort,
        Self::ClarinetLong,
        Self::Bassoon,
        Self::Tuba,
        Self::Trombone,
        Self::Strings,
        Self::Glockenspiel,
        Self::Woodblock,
        Self::Shaker,
        Self::Snare,
        Self::Timpani,
        Self::Cymbal,
    ];

    /// MIDI note that the buffer sounds at when it is played at normal speed. For instruments
    /// without a pitch this is only a reference point.
    #[must_use]
    pub fn root(self) -> f32 {
        match self {
            Self::PizzHigh | Self::Marimba | Self::ClarinetShort | Self::ClarinetLong => 69.0,
            Self::PizzLow => 50.0,
            Self::Bassoon => 55.0,
            Self::Tuba => 38.0,
            Self::Trombone => 53.0,
            Self::Strings => 62.0,
            Self::Glockenspiel => 86.0,
            Self::Woodblock => 79.0,
            Self::Timpani => 45.0,
            Self::Shaker | Self::Snare | Self::Cymbal => 60.0,
        }
    }

    /// False for percussion that has no clear note.
    #[must_use]
    pub fn is_pitched(self) -> bool {
        !matches!(
            self,
            Self::Woodblock | Self::Shaker | Self::Snare | Self::Cymbal
        )
    }

    /// Position in the stereo picture, as on a small stage.
    fn seat(self) -> f32 {
        match self {
            Self::PizzHigh => -0.35,
            Self::Strings => -0.25,
            Self::ClarinetShort | Self::ClarinetLong => 0.15,
            Self::Bassoon => 0.3,
            Self::Marimba => 0.4,
            Self::Glockenspiel => -0.45,
            Self::Woodblock => 0.5,
            Self::Shaker => -0.5,
            Self::Trombone => 0.25,
            Self::Snare => -0.1,
            Self::PizzLow | Self::Tuba | Self::Timpani | Self::Cymbal => 0.0,
        }
    }

    /// Renders the buffer: mono at [`crate::dsp::SAMPLE_RATE`], ending at zero.
    #[must_use]
    pub fn render(self) -> Vec<f32> {
        let hz = midi_hz(self.root());
        let mut out = match self {
            Self::PizzHigh => pluck(
                hz,
                0.55,
                0.32,
                5200.0,
                &[(290.0, 0.7), (520.0, 0.6), (1150.0, 0.5)],
            ),
            Self::PizzLow => pluck(
                hz,
                0.8,
                0.6,
                2600.0,
                &[(105.0, 0.5), (210.0, 0.8), (430.0, 0.5)],
            ),
            Self::Marimba => {
                let mut b = silence(0.75);
                // Marimba bars are carved so that the second mode is two octaves up.
                let modes = [
                    mode(hz, 0.7, 1.0),
                    mode(hz * 4.0, 0.16, 0.3),
                    mode(hz * 9.9, 0.04, 0.12),
                ];
                strike(&mut b, 0.0, &modes, 1.0);
                puff(
                    &mut b,
                    &mut Rng::new(3),
                    0.0,
                    Biquad::band_pass(900.0, 0.8),
                    0.001,
                    0.025,
                    0.5,
                );
                b
            }
            Self::Glockenspiel => {
                let mut b = silence(1.3);
                let modes = [
                    mode(hz, 1.3, 1.0),
                    mode(hz * 2.756, 0.6, 0.35),
                    mode(hz * 5.404, 0.2, 0.18),
                ];
                strike(&mut b, 0.0, &modes, 1.0);
                b
            }
            Self::Woodblock => {
                let mut b = silence(0.16);
                let modes = [
                    mode(hz, 0.1, 1.0),
                    mode(hz * 1.83, 0.06, 0.6),
                    mode(hz * 3.4, 0.03, 0.3),
                ];
                strike(&mut b, 0.0, &modes, 1.0);
                puff(
                    &mut b,
                    &mut Rng::new(5),
                    0.0,
                    Biquad::band_pass(2400.0, 1.0),
                    0.0005,
                    0.012,
                    0.7,
                );
                b
            }
            Self::Timpani => {
                let mut b = silence(1.2);
                let modes = [
                    mode(hz, 1.1, 1.0),
                    mode(hz * 1.504, 0.8, 0.55),
                    mode(hz * 1.99, 0.5, 0.35),
                    mode(hz * 2.44, 0.35, 0.2),
                ];
                strike(&mut b, 0.0, &modes, 1.0);
                puff(
                    &mut b,
                    &mut Rng::new(8),
                    0.0,
                    Biquad::low_pass(420.0, 0.7),
                    0.001,
                    0.07,
                    1.6,
                );
                b
            }
            Self::Shaker => {
                let mut b = silence(0.13);
                let mut rng = Rng::new(11);
                puff(
                    &mut b,
                    &mut rng,
                    0.0,
                    Biquad::band_pass(6200.0, 0.9),
                    0.012,
                    0.08,
                    1.0,
                );
                b
            }
            Self::Snare => {
                let mut b = silence(0.28);
                let mut rng = Rng::new(13);
                strike(
                    &mut b,
                    0.0,
                    &[mode(192.0, 0.12, 0.6), mode(331.0, 0.08, 0.4)],
                    1.0,
                );
                puff(
                    &mut b,
                    &mut rng,
                    0.0,
                    Biquad::band_pass(3600.0, 0.5),
                    0.001,
                    0.2,
                    1.0,
                );
                b
            }
            Self::Cymbal => {
                let mut b = silence(1.5);
                let mut rng = Rng::new(17);
                puff(
                    &mut b,
                    &mut rng,
                    0.0,
                    Biquad::high_pass(4200.0, 0.6),
                    0.001,
                    1.4,
                    0.6,
                );
                puff(
                    &mut b,
                    &mut rng,
                    0.0,
                    Biquad::band_pass(1700.0, 0.6),
                    0.001,
                    0.35,
                    0.7,
                );
                // A crowd of unrelated modes is what makes metal shimmer instead of hiss.
                let modes: Vec<Mode> = (0..14)
                    .map(|_| mode(rng.range(500.0, 9000.0), rng.range(0.3, 1.2), 0.07))
                    .collect();
                strike(&mut b, 0.0, &modes, 1.0);
                b
            }
            Self::ClarinetShort => CLARINET.play(hz, 0.26, 0.012, 0.07),
            Self::ClarinetLong => CLARINET.play(hz, 1.05, 0.02, 0.22),
            Self::Bassoon => BASSOON.play(hz, 0.36, 0.014, 0.12),
            Self::Tuba => TUBA.play(hz, 0.46, 0.016, 0.16),
            Self::Trombone => TROMBONE.play(hz, 0.75, 0.018, 0.22),
            Self::Strings => bowed(hz),
        };
        normalize(&mut out, PEAK);
        fade_out(&mut out, 0.03);
        out
    }
}

fn mode(hz: f32, decay: f32, gain: f32) -> Mode {
    Mode { hz, decay, gain }
}

/// Plucked string: a pulse runs round a loop as long as one period and loses its highs on every
/// lap (Karplus-Strong), then a few resonances stand in for the wooden body.
fn pluck(hz: f32, seconds: f32, decay: f32, bright_hz: f32, body: &[(f32, f32)]) -> Vec<f32> {
    // Part of each lap that comes from the previous sample. It darkens the tone as it rings and
    // delays the loop by the same fraction of a sample.
    const DAMP: f32 = 0.42;
    let period = SR / hz.max(20.0);
    let loop_delay = period - DAMP;
    // The all-pass filter supplies the fraction of a sample that keeps the string in tune.
    let whole = ((loop_delay - 0.3).floor() as usize).max(2);
    let fraction = loop_delay - whole as f32;
    let all_pass = (1.0 - fraction) / (1.0 + fraction);
    let shrink = (-6.9 * period / (decay * SR)).exp();

    // The force of a string plucked a fifth of the way along, plus some finger noise.
    let mut rng = Rng::new(21);
    let mut soften = Biquad::low_pass(bright_hz, 0.6);
    let mut line: Vec<f32> = (0..whole)
        .map(|i| {
            let force = if (i as f32) < whole as f32 * 0.2 {
                1.0
            } else {
                -0.25
            };
            soften.tick(force + rng.noise() * 0.12)
        })
        .collect();

    let mut resonances: Vec<(Biquad, f32)> = body
        .iter()
        .map(|&(at, gain)| (Biquad::band_pass(at, 3.0), gain))
        .collect();
    let (mut place, mut previous, mut in_before, mut out_before) = (0, 0.0, 0.0, 0.0);
    let mut out = silence(seconds);
    for s in &mut out {
        let x = line[place];
        let damped = (x * (1.0 - DAMP) + previous * DAMP) * shrink;
        previous = x;
        let tuned = all_pass * (damped - out_before) + in_before;
        in_before = damped;
        out_before = tuned;
        line[place] = tuned;
        place += 1;
        if place == whole {
            place = 0;
        }
        *s = x * 0.6
            + resonances
                .iter_mut()
                .map(|(f, gain)| f.tick(x) * *gain)
                .sum::<f32>();
    }
    out
}

/// A wind instrument: harmonics that brighten as the note starts, vibrato, and breath noise.
struct Wind {
    /// Loudness of each harmonic, fundamental first.
    harmonics: &'static [f32],
    /// How dark the first instant is, `0..1`. Each harmonic is weaker by this factor again.
    dark: f32,
    /// Seconds for the tone to open up.
    opens: f32,
    /// Depth of the vibrato as a fraction of the pitch.
    vibrato: f32,
    /// Loudness of the breath.
    breath: f32,
    /// Seconds for a held note to sink by 60 dB. Large means steady.
    sag: f32,
}

// Only the odd harmonics are strong, because the tube is closed at the reed.
const CLARINET: Wind = Wind {
    harmonics: &[1.0, 0.05, 0.46, 0.07, 0.24, 0.09, 0.11, 0.06, 0.05, 0.02],
    dark: 0.6,
    opens: 0.03,
    vibrato: 0.0035,
    breath: 0.05,
    sag: 5.0,
};
// The bumps near 500 Hz and 1200 Hz are what make a bassoon sound nasal.
const BASSOON: Wind = Wind {
    harmonics: &[
        0.5, 1.0, 0.95, 0.5, 0.34, 0.42, 0.3, 0.15, 0.1, 0.07, 0.05, 0.03,
    ],
    dark: 0.65,
    opens: 0.02,
    vibrato: 0.002,
    breath: 0.04,
    sag: 1.6,
};
const TUBA: Wind = Wind {
    harmonics: &[1.0, 0.85, 0.6, 0.4, 0.24, 0.14, 0.08, 0.04, 0.02],
    dark: 0.4,
    opens: 0.04,
    vibrato: 0.0,
    breath: 0.05,
    sag: 1.4,
};
const TROMBONE: Wind = Wind {
    harmonics: &[
        0.6, 0.9, 1.0, 0.85, 0.65, 0.5, 0.38, 0.28, 0.2, 0.13, 0.09, 0.06,
    ],
    dark: 0.45,
    opens: 0.11,
    vibrato: 0.004,
    breath: 0.03,
    sag: 2.5,
};

impl Wind {
    fn play(&self, hz: f32, seconds: f32, attack: f32, release: f32) -> Vec<f32> {
        let mut rng = Rng::new(31);
        let mut airway = Biquad::band_pass((hz * 5.0).clamp(400.0, 2600.0), 0.8);
        let mut out = silence(seconds);
        let mut phase = 0.0_f32;
        for (i, s) in out.iter_mut().enumerate() {
            let t = i as f32 / SR;
            let end = ((seconds - t) / release).clamp(0.0, 1.0);
            let level =
                (t / attack).min(1.0) * end * end * (3.0 - 2.0 * end) * (-6.9 * t / self.sag).exp();
            // The tone closes again as the breath stops.
            let open = (1.0 - (1.0 - self.dark) * (-t / self.opens).exp()) * (0.75 + 0.25 * end);
            // Vibrato only starts once a note is held.
            let wobble = self.vibrato * ((t - 0.2) * 3.0).clamp(0.0, 1.0) * (TAU * 5.3 * t).sin();
            phase = (phase + hz * (1.0 + wobble) / SR).fract();
            let breath = airway.tick(rng.noise()) * self.breath * (1.0 + 4.0 * (-t / 0.012).exp());
            *s = level * (harmonics(phase, self.harmonics, open) + breath);
        }
        out
    }
}

/// Sum of sines at whole multiples of one phase. Each harmonic is quieter by another factor of
/// `open`. Uses the recurrence for `sin(n x)`, so there is one sine per sample, not one each.
fn harmonics(phase: f32, levels: &[f32], open: f32) -> f32 {
    let (sin, cos) = (TAU * phase).sin_cos();
    let (mut before, mut now, mut gain, mut sum) = (0.0_f32, sin, 1.0_f32, 0.0_f32);
    for level in levels {
        sum += now * level * gain;
        gain *= open;
        (before, now) = (now, 2.0 * cos * now - before);
    }
    sum
}

/// Three string players, slightly apart in pitch, making short nervous bow strokes.
fn bowed(hz: f32) -> Vec<f32> {
    const LEVELS: [f32; 12] = [
        1.0, 0.62, 0.5, 0.34, 0.26, 0.2, 0.14, 0.12, 0.08, 0.06, 0.05, 0.03,
    ];
    const SECONDS: f32 = 1.5;
    let mut rng = Rng::new(41);
    let mut rosin = Biquad::band_pass(2800.0, 0.7);
    let mut out = silence(SECONDS);
    let mut phases = [0.0_f32, 0.31, 0.67];
    let steps = [0.9978, 1.0, 1.0023].map(|k| hz * k / SR);
    let (mut stroke, mut accent) = (0.35_f32, 1.0_f32);
    for (i, s) in out.iter_mut().enumerate() {
        let t = i as f32 / SR;
        stroke += 12.5 / SR;
        if stroke >= 1.0 {
            stroke -= 1.0;
            accent = rng.range(0.75, 1.0);
        }
        let bow = accent * (0.35 + 0.65 * (PI * stroke).sin());
        let level = (t / 0.01).min(1.0) * ((SECONDS - t) / 0.5).clamp(0.0, 1.0);
        let mut sum = 0.0;
        for (phase, step) in phases.iter_mut().zip(steps) {
            *phase = (*phase + step).fract();
            sum += harmonics(*phase, &LEVELS, 0.93);
        }
        *s = level * bow * (sum + rosin.tick(rng.noise()) * 0.25);
    }
    out
}

// ---------------------------------------------------------------------------------------------
// Score types
// ---------------------------------------------------------------------------------------------

/// Groups of notes that fade in and out separately while the music keeps going.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Layer {
    /// Bass line and quiet harmony. Always on.
    Bed,
    /// Light percussion. Comes in when somebody gets curious.
    Groove,
    /// The melody and its answers.
    Tune,
    /// Nervous strings and brass while guards are hunting.
    Danger,
    /// Drum rolls when the house is close to falling, and the whole band when it falls.
    Collapse,
}

impl Layer {
    /// Every layer, in the order used by [`MoodTracker::layer_gains`].
    pub const ALL: &[Self] = &[
        Self::Bed,
        Self::Groove,
        Self::Tune,
        Self::Danger,
        Self::Collapse,
    ];

    /// Position of this layer in [`MoodTracker::layer_gains`].
    #[must_use]
    pub fn index(self) -> usize {
        self as usize
    }
}

/// One note to schedule.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Note {
    /// When it starts, in beats from the start of the bar (or of the stinger).
    pub beat: f32,
    /// Which buffer to play.
    pub instrument: Instrument,
    /// Pitch as a MIDI note number.
    pub midi: f32,
    /// Linear gain.
    pub gain: f32,
    /// Stereo position from -1 (left) to 1 (right).
    pub pan: f32,
    /// Layer whose gain also applies.
    pub layer: Layer,
}

impl Note {
    /// Playback speed that makes the instrument's buffer sound at this note's pitch.
    #[must_use]
    pub fn rate(&self) -> f32 {
        ((self.midi - self.instrument.root()) / 12.0).exp2()
    }
}

/// What the music is about right now.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Mood {
    /// Relaxed and cheerful. Also used for the title screen.
    Shop,
    /// Quiet digging, with long gaps so that the player can listen.
    Sneak,
    /// Somebody is hunting the mole.
    Alert,
    /// The house is coming down.
    Collapse,
    /// Two neighbours fight. How much of it is heard follows how lively the fight is.
    Feud,
}

impl Mood {
    /// Every mood.
    pub const ALL: &[Self] = &[
        Self::Shop,
        Self::Sneak,
        Self::Alert,
        Self::Collapse,
        Self::Feud,
    ];

    /// Layer gains for playing this mood without a [`MoodTracker`], such as in the shop.
    #[must_use]
    pub fn default_gains(self) -> [f32; 5] {
        match self {
            Self::Shop => [1.0, 1.0, 1.0, 0.0, 0.0],
            Self::Sneak => [1.0, 0.0, CALM_TUNE, 0.0, 0.0],
            Self::Alert => [1.0, 1.0, 1.0, 1.0, 0.0],
            Self::Collapse => [1.0, 1.0, 1.0, 0.0, 1.0],
            Self::Feud => [1.0, 1.0, 1.0, 0.0, 0.0],
        }
    }
}

/// Short one-off phrases for big moments. They ignore the layer gains.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Stinger {
    /// The house is down: the level is won.
    HouseDown,
    /// The mole was caught: the level is lost.
    Caught,
    /// Something was bought in the shop.
    Purchase,
    /// A guard has just noticed the mole.
    Spotted,
    /// The neighbour is about to do something big.
    BigAttack,
}

impl Stinger {
    /// Every stinger.
    pub const ALL: &[Self] = &[
        Self::HouseDown,
        Self::Caught,
        Self::Purchase,
        Self::Spotted,
        Self::BigAttack,
    ];
}

// ---------------------------------------------------------------------------------------------
// Composition
// ---------------------------------------------------------------------------------------------

/// A chord: its bass note (MIDI, in the plucked cello's range) and its notes above that.
#[derive(Clone, Copy, Debug)]
struct Chord {
    bass: u8,
    steps: &'static [u8],
}

const MINOR: &[u8] = &[0, 3, 7];
const MAJOR: &[u8] = &[0, 4, 7];
const SEVENTH: &[u8] = &[0, 4, 7, 10];

const DM: Chord = Chord {
    bass: 50,
    steps: MINOR,
};
const D7: Chord = Chord {
    bass: 50,
    steps: SEVENTH,
};
const EB: Chord = Chord {
    bass: 51,
    steps: MAJOR,
};
const F: Chord = Chord {
    bass: 53,
    steps: MAJOR,
};
const GM: Chord = Chord {
    bass: 43,
    steps: MINOR,
};
const A7: Chord = Chord {
    bass: 45,
    steps: SEVENTH,
};
const BB: Chord = Chord {
    bass: 46,
    steps: MAJOR,
};
const BB7: Chord = Chord {
    bass: 46,
    steps: SEVENTH,
};
const C7: Chord = Chord {
    bass: 48,
    steps: SEVENTH,
};

impl Chord {
    /// The chord note closest to `near`, `degree` places up from the root.
    fn tone(self, degree: usize, near: f32) -> f32 {
        let pitch = f32::from(self.bass) + f32::from(self.steps[degree % self.steps.len()]);
        pitch + ((near - pitch) / 12.0).round() * 12.0
    }

    /// The fifth, on whichever side keeps the bass line close to home.
    fn low_fifth(self) -> f32 {
        f32::from(self.bass) + if self.bass >= 50 { -5.0 } else { 7.0 }
    }
}

/// One bar of melody: beats and MIDI notes.
type Line = &'static [(f32, u8)];

/// Eight bars of harmony and melody.
struct Phrase {
    chords: [Chord; 8],
    tune: [Line; 8],
}

/// The hook over the home chord, the hook a semitone higher, then up to the peak and back down.
const CREEP: Phrase = Phrase {
    chords: [DM, DM, EB, DM, GM, DM, BB7, A7],
    tune: [
        &[(0.0, 62), (1.0, 71), (1.5, 70), (2.0, 69)],
        &[(0.0, 65), (1.0, 64), (1.5, 63), (2.0, 62)],
        &[(0.0, 63), (1.0, 72), (1.5, 71), (2.0, 70)],
        &[
            (0.0, 69),
            (0.5, 65),
            (1.0, 62),
            (1.5, 61),
            (2.0, 62),
            (3.0, 57),
        ],
        &[(0.0, 67), (1.0, 76), (1.5, 75), (2.0, 74)],
        &[
            (0.0, 74),
            (0.5, 72),
            (1.0, 69),
            (1.5, 68),
            (2.0, 69),
            (3.0, 65),
        ],
        &[(0.0, 62), (1.0, 70), (1.5, 69), (2.0, 68)],
        &[(0.0, 67), (0.5, 64), (1.0, 61), (1.5, 64), (2.0, 57)],
    ],
};

/// As [`CREEP`], but the end climbs into the middle section.
const CREEP_UP: Phrase = Phrase {
    chords: CREEP.chords,
    tune: [
        CREEP.tune[0],
        CREEP.tune[1],
        CREEP.tune[2],
        CREEP.tune[3],
        CREEP.tune[4],
        CREEP.tune[5],
        CREEP.tune[6],
        &[
            (0.0, 67),
            (1.0, 70),
            (1.5, 69),
            (2.0, 73),
            (3.0, 69),
            (3.5, 71),
        ],
    ],
};

/// Middle section: a longer, warmer line in F major that remembers the hook at the end.
const DAYDREAM: Phrase = Phrase {
    chords: [F, C7, F, D7, GM, DM, EB, A7],
    tune: [
        &[(0.0, 72), (1.5, 69), (2.0, 65), (3.0, 67), (3.5, 69)],
        &[(0.0, 70), (1.5, 67), (2.0, 64), (3.0, 65), (3.5, 67)],
        &[(0.0, 69), (1.0, 72), (1.5, 74), (2.0, 72), (3.5, 69)],
        &[(0.0, 66), (1.0, 69), (1.5, 71), (2.0, 72), (3.0, 74)],
        &[(0.0, 70), (1.5, 69), (2.0, 67), (3.0, 66), (3.5, 67)],
        &[(0.0, 69), (1.5, 65), (2.0, 62)],
        &[(0.0, 63), (1.0, 72), (1.5, 71), (2.0, 70)],
        &[(0.0, 69), (0.5, 67), (1.0, 64), (1.5, 61), (2.0, 57)],
    ],
};

/// As [`CREEP`], but it finds its way home.
const CREEP_HOME: Phrase = Phrase {
    chords: [DM, DM, EB, DM, GM, BB7, A7, DM],
    tune: [
        CREEP.tune[0],
        CREEP.tune[1],
        CREEP.tune[2],
        CREEP.tune[3],
        CREEP.tune[4],
        CREEP.tune[6],
        &[
            (0.0, 69),
            (0.5, 67),
            (1.0, 64),
            (1.5, 62),
            (2.0, 61),
            (3.0, 64),
        ],
        &[(0.0, 62), (0.5, 69), (1.0, 74)],
    ],
};

/// The payoff: the hook in F major, on nearly every bar.
const TUMBLE: Phrase = Phrase {
    chords: [F, C7, F, D7, GM, C7, F, A7],
    tune: [
        &[
            (0.0, 65),
            (1.0, 74),
            (1.5, 73),
            (2.0, 72),
            (3.0, 69),
            (3.5, 70),
        ],
        &[
            (0.0, 64),
            (1.0, 72),
            (1.5, 71),
            (2.0, 70),
            (3.0, 67),
            (3.5, 69),
        ],
        &[
            (0.0, 69),
            (0.5, 72),
            (1.0, 77),
            (1.5, 76),
            (2.0, 77),
            (3.0, 72),
        ],
        &[
            (0.0, 66),
            (1.0, 74),
            (1.5, 73),
            (2.0, 72),
            (3.0, 69),
            (3.5, 70),
        ],
        &[
            (0.0, 67),
            (1.0, 76),
            (1.5, 75),
            (2.0, 74),
            (3.0, 70),
            (3.5, 74),
        ],
        &[
            (0.0, 76),
            (0.5, 74),
            (1.0, 72),
            (1.5, 70),
            (2.0, 67),
            (3.0, 72),
        ],
        &[(0.0, 69), (1.0, 77), (1.5, 76), (2.0, 72), (3.0, 69)],
        &[
            (0.0, 69),
            (0.5, 73),
            (1.0, 76),
            (1.5, 77),
            (2.0, 76),
            (3.0, 73),
            (3.5, 69),
        ],
    ],
};

/// The answer: a romp through D minor, the hook in B flat, and a run up to the last chord.
const ROMP: Phrase = Phrase {
    chords: [DM, A7, DM, F, BB, F, C7, F],
    tune: [
        &[
            (0.0, 74),
            (0.5, 69),
            (1.0, 65),
            (1.5, 69),
            (2.0, 74),
            (3.0, 77),
            (3.5, 76),
        ],
        &[
            (0.0, 76),
            (0.5, 73),
            (1.0, 69),
            (1.5, 73),
            (2.0, 76),
            (3.0, 79),
            (3.5, 77),
        ],
        &[(0.0, 77), (1.0, 74), (1.5, 73), (2.0, 74), (3.0, 69)],
        &[(0.0, 72), (1.0, 69), (1.5, 70), (2.0, 72), (3.0, 77)],
        &[(0.0, 70), (1.0, 79), (1.5, 78), (2.0, 77), (3.0, 74)],
        &[(0.0, 72), (0.5, 74), (1.0, 72), (1.5, 69), (2.0, 65)],
        &[
            (0.0, 67),
            (0.5, 69),
            (1.0, 70),
            (1.5, 71),
            (2.0, 72),
            (2.5, 74),
            (3.0, 76),
        ],
        &[(0.0, 77), (1.0, 72), (1.5, 71), (2.0, 72), (3.0, 65)],
    ],
};

/// The argument: "da-da-DEE-da, DUM", said once by each side, then again with less patience, and
/// then by both together. Who plays which bar is in [`TALKERS`].
const QUARREL: Phrase = Phrase {
    chords: [DM, DM, A7, A7, GM, DM, EB, A7],
    tune: [
        &[
            (0.0, 69),
            (0.75, 69),
            (1.0, 70),
            (1.5, 69),
            (2.0, 74),
            (3.0, 69),
        ],
        &[(0.0, 77), (0.75, 76), (1.0, 74), (1.5, 72), (2.0, 69)],
        &[
            (0.0, 73),
            (0.75, 73),
            (1.0, 74),
            (1.5, 73),
            (2.0, 76),
            (3.0, 73),
        ],
        &[(0.0, 79), (0.75, 77), (1.0, 76), (1.5, 74), (2.0, 73)],
        &[(0.0, 70), (0.75, 70), (1.0, 72), (1.5, 70), (2.0, 74)],
        &[(0.0, 69), (0.75, 69), (1.0, 70), (1.5, 69), (2.0, 77)],
        &[
            (0.0, 75),
            (0.5, 74),
            (1.0, 75),
            (1.5, 74),
            (2.0, 79),
            (3.0, 75),
        ],
        &[(0.0, 73), (0.5, 76), (1.0, 73), (1.5, 70), (2.0, 69)],
    ],
};

/// As [`QUARREL`], but somebody has the last word.
const QUARREL_END: Phrase = Phrase {
    chords: [DM, DM, A7, A7, GM, DM, A7, DM],
    tune: [
        QUARREL.tune[0],
        QUARREL.tune[1],
        QUARREL.tune[2],
        QUARREL.tune[3],
        QUARREL.tune[4],
        QUARREL.tune[5],
        &[
            (0.0, 76),
            (0.5, 74),
            (1.0, 73),
            (1.5, 70),
            (2.0, 69),
            (3.0, 73),
        ],
        &[(0.0, 74), (0.75, 69), (1.0, 65), (1.5, 69), (2.0, 62)],
    ],
};

/// Middle section: long, smug lines about what a nice house one has.
const BRAG: Phrase = Phrase {
    chords: [BB, F, C7, F, GM, DM, EB, A7],
    tune: [
        &[(0.0, 74), (1.5, 75), (2.0, 74), (3.0, 70)],
        &[(0.0, 72), (1.5, 74), (2.0, 72), (3.0, 69)],
        &[(0.0, 70), (1.5, 72), (2.0, 70), (3.0, 67)],
        &[
            (0.0, 69),
            (1.0, 72),
            (1.5, 71),
            (2.0, 72),
            (3.0, 77),
            (3.5, 76),
        ],
        &[(0.0, 74), (0.75, 74), (1.0, 75), (1.5, 74), (2.0, 79)],
        &[(0.0, 77), (0.75, 76), (1.0, 74), (1.5, 73), (2.0, 74)],
        &[(0.0, 75), (1.0, 79), (1.5, 78), (2.0, 75)],
        &[
            (0.0, 73),
            (0.5, 74),
            (1.0, 76),
            (1.5, 77),
            (2.0, 79),
            (3.0, 73),
        ],
    ],
};

/// Who plays each bar of a phrase in [`Mood::Feud`].
#[derive(Clone, Copy, PartialEq, Eq)]
enum Talker {
    You,
    Them,
    Both,
    /// Somebody thinks of an answer.
    Nobody,
}

use Talker::{Both, Nobody, Them, You};
const TALKERS: [[Talker; 8]; 5] = [
    [You, You, Them, Them, You, Them, Both, Both],
    [Them, Them, You, You, Them, You, Both, Both],
    [You, You, Them, Them, You, Them, Both, Nobody],
    [Them, Nobody, You, Nobody, Them, You, Both, Both],
    [You, Them, You, Them, Both, Both, Nobody, Both],
];

/// The eight-bar phrase that a bar belongs to.
fn phrase(mood: Mood, bar_index: u32) -> &'static Phrase {
    let section = bar_index / 8;
    if mood == Mood::Feud {
        return match section % 4 {
            0 | 1 => &QUARREL,
            2 => &BRAG,
            _ => &QUARREL_END,
        };
    }
    if mood == Mood::Collapse {
        if section.is_multiple_of(2) {
            &TUMBLE
        } else {
            &ROMP
        }
    } else {
        match section % 4 {
            0 => &CREEP,
            1 => &CREEP_UP,
            2 => &DAYDREAM,
            _ => &CREEP_HOME,
        }
    }
}

fn chord(mood: Mood, bar_index: u32) -> Chord {
    phrase(mood, bar_index).chords[(bar_index % 8) as usize]
}

/// Off-beats arrive a little late, which makes the music limp like somebody on tiptoe.
fn swing(beat: f32) -> f32 {
    const OFF_BEAT: f32 = 0.57;
    let (whole, part) = (beat.floor(), beat.fract());
    whole
        + if part < 0.5 {
            part * 2.0 * OFF_BEAT
        } else {
            OFF_BEAT + (part - 0.5) * 2.0 * (1.0 - OFF_BEAT)
        }
}

/// Collects notes and gives them the small unevenness of real players.
struct Page {
    notes: Vec<Note>,
    rng: Rng,
    /// Plays the beats as written, without the limp.
    straight: bool,
    /// Moves the players to one side of the stage.
    lean: f32,
}

impl Page {
    fn new(seed: u32) -> Self {
        Self {
            notes: Vec::with_capacity(48),
            rng: Rng::new(seed),
            straight: false,
            lean: 0.0,
        }
    }

    /// Adds a note, moved by whole octaves if the instrument cannot reach it.
    fn play(&mut self, layer: Layer, instrument: Instrument, beat: f32, midi: f32, gain: f32) {
        let away = midi - instrument.root();
        let octaves = if away > 12.0 {
            -((away - 12.0) / 12.0).ceil()
        } else if away < -12.0 {
            ((-away - 12.0) / 12.0).ceil()
        } else {
            0.0
        };
        self.notes.push(Note {
            beat: if self.straight { beat } else { swing(beat) } + self.rng.range(0.0, 0.012),
            instrument,
            midi: midi + octaves * 12.0,
            gain: gain * self.rng.range(0.88, 1.0),
            pan: (instrument.seat() + self.lean).clamp(-0.8, 0.8),
            layer,
        });
    }

    /// Adds a drum or block hit, `up` semitones above its normal pitch.
    fn tap(&mut self, layer: Layer, instrument: Instrument, beat: f32, up: f32, gain: f32) {
        self.play(layer, instrument, beat, instrument.root() + up, gain);
    }

    fn finish(mut self) -> Vec<Note> {
        self.notes.sort_by(|a, b| a.beat.total_cmp(&b.beat));
        self.notes
    }
}

/// A note of the bass line.
#[derive(Clone, Copy)]
enum Step {
    Root,
    Third,
    Fifth,
    /// One semitone below the next bar's root.
    Lead,
}

type Bass = &'static [(f32, Step)];

// Pattern lists have lengths 3, 5 and 7, which never line up with the eight-bar phrases, so the
// accompaniment under a tune is different each time the tune comes round.
const TIPTOE: [Bass; 5] = [
    &[(0.0, Step::Root), (2.0, Step::Fifth)],
    &[(0.0, Step::Root), (1.0, Step::Third), (2.0, Step::Fifth)],
    &[(0.0, Step::Root), (3.5, Step::Lead)],
    &[(0.0, Step::Root), (2.0, Step::Fifth), (2.5, Step::Root)],
    &[(0.0, Step::Root), (1.5, Step::Fifth), (2.0, Step::Root)],
];
const STROLL: [Bass; 5] = [
    &[(0.0, Step::Root), (2.0, Step::Fifth), (3.5, Step::Lead)],
    &[(0.0, Step::Root), (1.5, Step::Root), (2.0, Step::Fifth)],
    &[
        (0.0, Step::Root),
        (1.0, Step::Third),
        (2.0, Step::Fifth),
        (3.0, Step::Lead),
    ],
    &[(0.0, Step::Root), (2.0, Step::Fifth), (3.0, Step::Third)],
    &[
        (0.0, Step::Root),
        (2.0, Step::Root),
        (2.5, Step::Fifth),
        (3.5, Step::Lead),
    ],
];
const HURRY: [Bass; 3] = [
    &[
        (0.0, Step::Root),
        (0.5, Step::Root),
        (1.0, Step::Fifth),
        (1.5, Step::Root),
        (2.0, Step::Root),
        (2.5, Step::Third),
        (3.0, Step::Fifth),
        (3.5, Step::Lead),
    ],
    &[
        (0.0, Step::Root),
        (0.5, Step::Fifth),
        (1.0, Step::Root),
        (2.0, Step::Root),
        (2.5, Step::Fifth),
        (3.0, Step::Root),
        (3.5, Step::Lead),
    ],
    &[
        (0.0, Step::Root),
        (1.0, Step::Third),
        (1.5, Step::Third),
        (2.0, Step::Fifth),
        (2.5, Step::Fifth),
        (3.0, Step::Root),
        (3.5, Step::Lead),
    ],
];

/// The limping bass of a tango.
const TANGO: [Bass; 5] = [
    &[
        (0.0, Step::Root),
        (1.5, Step::Fifth),
        (2.0, Step::Root),
        (3.0, Step::Fifth),
    ],
    &[
        (0.0, Step::Root),
        (1.5, Step::Root),
        (2.0, Step::Fifth),
        (3.5, Step::Lead),
    ],
    &[
        (0.0, Step::Root),
        (1.0, Step::Root),
        (2.0, Step::Fifth),
        (3.0, Step::Root),
    ],
    &[
        (0.0, Step::Root),
        (1.5, Step::Third),
        (2.0, Step::Fifth),
        (3.0, Step::Lead),
    ],
    &[
        (0.0, Step::Root),
        (0.5, Step::Fifth),
        (2.0, Step::Root),
        (3.0, Step::Fifth),
        (3.5, Step::Lead),
    ],
];

/// Castanet rhythms on the woodblock, as beats and pitch offsets.
const CASTANETS: [&[(f32, f32)]; 7] = [
    &[(0.5, 0.0), (0.75, 0.0), (1.0, 4.0), (3.0, 0.0)],
    &[(1.5, 0.0), (1.75, 0.0), (2.0, 4.0)],
    &[(0.5, 0.0), (1.0, 4.0), (2.5, 0.0), (2.75, 0.0), (3.0, 4.0)],
    &[(1.0, 0.0), (3.0, 4.0), (3.5, 0.0)],
    &[(0.5, 0.0), (0.75, 0.0), (1.0, 4.0), (2.5, 0.0), (3.0, 0.0)],
    &[(2.5, 0.0), (2.75, 0.0), (3.0, 4.0), (3.5, 0.0)],
    &[(1.0, 4.0), (1.5, 0.0), (3.0, 0.0), (3.25, 0.0), (3.5, 4.0)],
];

/// Woodblock rhythms as beats and pitch offsets.
const TICKS: [&[(f32, f32)]; 7] = [
    &[(1.0, 0.0), (3.0, -5.0)],
    &[(1.0, 0.0), (2.5, 0.0), (3.0, -5.0)],
    &[(1.5, 0.0), (3.0, -5.0)],
    &[(1.0, 0.0), (1.5, 0.0), (3.0, -5.0)],
    &[(1.0, 0.0), (3.0, -5.0), (3.5, -5.0)],
    &[(0.5, 0.0), (1.0, 0.0), (3.0, -5.0)],
    &[(1.0, 0.0), (3.0, 0.0), (3.25, -5.0), (3.5, 0.0)],
];

/// Orders in which arpeggios visit the notes of a chord.
const ARPEGGIOS: [[usize; 8]; 3] = [
    [0, 1, 2, 1, 3, 2, 1, 2],
    [2, 1, 0, 1, 2, 3, 2, 1],
    [0, 2, 1, 2, 0, 1, 2, 3],
];

fn pick<T: Copy, const N: usize>(list: &[T; N], index: u32) -> T {
    list[index as usize % N]
}

/// Everything a bar's players need to know.
struct Place {
    index: u32,
    chord: Chord,
    next: Chord,
    line: Line,
    /// Bar within the eight-bar phrase.
    at: u32,
    /// Number of phrases before this one.
    section: u32,
    /// Moves the pattern cycles, so that another seed gives another arrangement.
    shift: u32,
}

/// Writes one bar of music. The same arguments always give the same notes.
///
/// `bar_index` counts bars since the music started. Keep counting when the mood changes: the
/// harmony is shared, so the tune carries on where it was. For [`Mood::Collapse`] it is better to
/// start again from 0, because that bar has the crash and the hook. Notes are sorted by beat and all start
/// inside the bar. `seed` picks the arrangement; use the level number or a random value.
#[must_use]
pub fn bar(mood: Mood, bar_index: u32, seed: u32) -> Vec<Note> {
    let mut page = Page::new(
        seed.wrapping_mul(0x9E37_79B1)
            ^ bar_index.wrapping_mul(0x85EB_CA77)
            ^ ((mood as u32) << 29),
    );
    let place = Place {
        index: bar_index,
        chord: chord(mood, bar_index),
        next: chord(mood, bar_index.wrapping_add(1)),
        line: phrase(mood, bar_index).tune[(bar_index % 8) as usize],
        at: bar_index % 8,
        section: bar_index / 8,
        shift: Rng::new(seed).next_u32() % 105,
    };
    match mood {
        Mood::Shop => shop(&mut page, &place),
        Mood::Sneak => sneak(&mut page, &place),
        Mood::Alert => alert(&mut page, &place),
        Mood::Collapse => collapse(&mut page, &place),
        Mood::Feud => feud(&mut page, &place),
    }
    page.finish()
}

/// Plays a bass pattern.
fn bass(
    page: &mut Page,
    place: &Place,
    pattern: Bass,
    instrument: Instrument,
    octave: f32,
    gain: f32,
) {
    let root = f32::from(place.chord.bass);
    for &(beat, step) in pattern {
        let midi = match step {
            Step::Root => root,
            Step::Third => place.chord.tone(1, root),
            Step::Fifth => place.chord.low_fifth(),
            Step::Lead => f32::from(place.next.bass) - 1.0,
        };
        let accent = if beat == 0.0 { 1.0 } else { 0.8 };
        page.play(Layer::Bed, instrument, beat, midi + octave, gain * accent);
    }
}

/// Plays the melody. `loose` is how freely it is varied: 0 plays it as written.
fn tune(
    page: &mut Page,
    place: &Place,
    instrument: Instrument,
    octave: f32,
    gain: f32,
    loose: f32,
) {
    for (i, &(beat, midi)) in place.line.iter().enumerate() {
        let midi = f32::from(midi) + octave;
        let on_beat = beat.fract() == 0.0;
        // The hook lives between beats 0 and 2 and stays whole. Only the edges are varied.
        let edge = beat >= 2.5 || (beat == 0.5 && place.line.len() > 4);
        if edge && page.rng.chance(loose * 0.45) {
            continue;
        }
        let gap = place.line.get(i + 1).map_or(BEATS_PER_BAR as f32, |n| n.0) - beat;
        let player = if instrument == Instrument::ClarinetShort && gap >= 1.5 {
            Instrument::ClarinetLong
        } else {
            instrument
        };
        let accent = if on_beat { 1.0 } else { 0.82 };
        // A quick slide in from below, as clarinets and fingers like to do.
        if beat == 1.0 && page.rng.chance(loose * 0.5) {
            page.play(Layer::Tune, instrument, 0.875, midi - 1.0, gain * 0.5);
        }
        page.play(Layer::Tune, player, beat, midi, gain * accent);
        // A small echo in a gap.
        if gap >= 1.0 && beat >= 1.0 && page.rng.chance(loose * 0.4) {
            page.play(Layer::Tune, instrument, beat + 0.5, midi, gain * 0.45);
        }
    }
}

fn sneak(page: &mut Page, place: &Place) {
    use Instrument::*;
    // Bars that the tune plays in each phrase. The gaps are for listening.
    const PEEKS: [[bool; 8]; 3] = [
        [true, true, false, false, true, true, false, false],
        [true, false, true, true, false, false, false, true],
        [true, true, false, false, false, false, true, true],
    ];
    // Short grumpy replies from below, as beats and chord notes. A new one in every phrase, so that
    // phrases without a tune still differ.
    const REPLIES: [&[(f32, usize)]; 4] = [
        &[(2.0, 2), (3.0, 0)],
        &[(2.0, 0), (2.5, 2), (3.0, 0)],
        &[(2.0, 0), (3.5, 0)],
        &[(1.5, 2), (2.0, 0)],
    ];
    let turn = place.index.wrapping_add(place.shift);

    // Bars 4 and 8 of each phrase are left almost empty.
    let hush = place.at % 4 == 3;
    if !hush {
        bass(page, place, pick(&TIPTOE, turn), PizzLow, 0.0, 0.15);
    } else if place.at == 3 {
        page.play(Layer::Bed, PizzLow, 0.0, f32::from(place.chord.bass), 0.13);
    }

    // Every fifth phrase has no tune at all.
    let resting = place.section % 5 == 3;
    let peeking = pick(&pick(&PEEKS, place.section), place.at);
    if peeking && !resting {
        let (player, octave, gain) = match place.section % 4 {
            0 => (PizzHigh, 0.0, 0.28),
            1 => (ClarinetShort, 0.0, 0.075),
            2 => (Bassoon, -12.0, 0.125),
            _ => (Marimba, 0.0, 0.17),
        };
        tune(
            page,
            place,
            player,
            octave,
            gain,
            if place.section == 0 { 0.0 } else { 0.6 },
        );
    } else if place.at == 2 || (resting && place.at == 5) {
        for &(beat, degree) in pick(&REPLIES, place.section) {
            let midi = place.chord.tone(degree, 48.0);
            page.play(Layer::Tune, Bassoon, beat, midi, 0.1);
        }
    }

    for &(beat, up) in pick(&TICKS, turn) {
        page.tap(Layer::Groove, Woodblock, beat, up, 0.07);
    }
    if place.at % 2 == 1 {
        page.tap(Layer::Groove, Shaker, 2.0, 0.0, 0.05);
        page.tap(Layer::Groove, Shaker, 3.5, 0.0, 0.04);
    }
    danger(page, place, 0.05);
    omen(page, place);
}

/// Strings that creep in while somebody is suspicious.
fn danger(page: &mut Page, place: &Place, gain: f32) {
    let degree = pick(&[1, 2, 1, 0, 2], place.index);
    page.play(
        Layer::Danger,
        Instrument::Strings,
        0.0,
        place.chord.tone(degree, 62.0),
        gain,
    );
    if place.index % 3 != 1 {
        page.play(
            Layer::Danger,
            Instrument::Strings,
            2.0,
            place.chord.tone(degree + 1, 62.0),
            gain * 0.85,
        );
    }
}

/// Drums and trembling wood that warn that the house is about to give way.
fn omen(page: &mut Page, place: &Place) {
    use Instrument::*;
    let root = f32::from(place.chord.bass);
    page.play(Layer::Collapse, Timpani, 0.0, root, 0.16);
    if place.index % 2 == 1 {
        for (i, beat) in [2.0, 2.5, 3.0, 3.25, 3.5, 3.75].into_iter().enumerate() {
            page.play(Layer::Collapse, Timpani, beat, root, 0.07 + 0.02 * i as f32);
        }
    } else {
        for (i, beat) in [2.0, 2.25, 2.5, 2.75, 3.0].into_iter().enumerate() {
            let midi = place.chord.tone(i, 60.0 + place.at as f32);
            page.play(Layer::Collapse, Marimba, beat, midi, 0.08);
        }
    }
}

fn shop(page: &mut Page, place: &Place) {
    use Instrument::*;
    let turn = place.index.wrapping_add(place.shift);
    bass(page, place, pick(&STROLL, turn), PizzLow, 0.0, 0.24);
    // Marimba chords on the back beats.
    for (beat, gain) in [(1.0, 0.1), (3.0, 0.085)] {
        page.play(Layer::Bed, Marimba, beat, place.chord.tone(1, 62.0), gain);
        page.play(Layer::Bed, Marimba, beat, place.chord.tone(2, 66.0), gain);
    }

    let loose = if place.section == 0 { 0.0 } else { 0.7 };
    // Three soloists over a four-phrase form: 96 bars before the same one returns to a phrase.
    let solo = place.section % 3;
    match (solo, place.section % 4) {
        (0, _) | (_, 2) => tune(page, place, ClarinetShort, 0.0, 0.1, loose),
        (1, _) => tune(page, place, Marimba, 0.0, 0.24, loose),
        _ => tune(page, place, Bassoon, -12.0, 0.2, loose),
    }
    if place.at % 4 == 3 {
        // A sparkle in the gap at the end of a line.
        let order = pick(&ARPEGGIOS, turn / 4);
        for (i, beat) in [2.5, 3.0, 3.5].into_iter().enumerate() {
            page.play(
                Layer::Tune,
                Glockenspiel,
                beat,
                place.chord.tone(order[i], 86.0),
                0.045,
            );
        }
    }

    for &(beat, up) in pick(&TICKS, turn) {
        page.tap(Layer::Groove, Woodblock, beat, up, 0.09);
    }
    for beat in [0.5, 1.5, 2.5, 3.5] {
        if !page.rng.chance(0.15) {
            page.tap(Layer::Groove, Shaker, beat, 0.0, 0.07);
        }
    }
}

fn alert(page: &mut Page, place: &Place) {
    use Instrument::*;
    let turn = place.index.wrapping_add(place.shift);
    bass(page, place, pick(&HURRY, turn), PizzLow, 0.0, 0.27);
    page.play(
        Layer::Bed,
        Tuba,
        0.0,
        f32::from(place.chord.bass) - 12.0,
        0.2,
    );

    // Bar 6 has no tune, so that the chase can breathe.
    if place.at != 5 {
        let loose = if place.section == 0 { 0.2 } else { 0.7 };
        match place.section % 3 {
            0 => tune(page, place, ClarinetShort, 0.0, 0.125, loose),
            1 => {
                tune(page, place, PizzHigh, 0.0, 0.38, loose);
                tune(page, place, Bassoon, -12.0, 0.12, 0.0);
            }
            _ => tune(page, place, Marimba, 0.0, 0.25, loose),
        }
    }

    for half in 0..8 {
        let beat = half as f32 * 0.5;
        let gain = if half % 2 == 1 { 0.1 } else { 0.06 };
        page.tap(Layer::Groove, Shaker, beat, 0.0, gain);
    }
    for &(beat, up) in pick(&TICKS, turn) {
        page.tap(Layer::Groove, Woodblock, beat, up, 0.13);
    }
    page.tap(Layer::Groove, Snare, 1.0, 0.0, 0.16);
    page.tap(Layer::Groove, Snare, 3.0, 0.0, 0.18);
    if place.at % 4 == 3 {
        page.tap(Layer::Groove, Snare, 3.5, 0.0, 0.08);
        page.tap(Layer::Groove, Snare, 3.75, 0.0, 0.09);
    }

    danger(page, place, 0.1);
    if place.index % 2 == 1 {
        // Brass barks on an off-beat.
        let beat = pick(&[1.5, 2.5, 3.5], turn / 2);
        page.play(
            Layer::Danger,
            Trombone,
            beat,
            place.chord.tone(0, 53.0),
            0.11,
        );
        page.play(
            Layer::Danger,
            Trombone,
            beat,
            place.chord.tone(1, 57.0),
            0.09,
        );
    }
    omen(page, place);
}

fn collapse(page: &mut Page, place: &Place) {
    use Instrument::*;
    let turn = place.index.wrapping_add(place.shift);
    let root = f32::from(place.chord.bass);

    // Oom-pah.
    page.play(Layer::Bed, Tuba, 0.0, root - 12.0, 0.33);
    page.play(Layer::Bed, Tuba, 2.0, place.chord.low_fifth() - 12.0, 0.28);
    if place.index % 3 == 2 {
        page.play(
            Layer::Bed,
            Tuba,
            3.5,
            f32::from(place.next.bass) - 13.0,
            0.22,
        );
    }
    for beat in [1.0, 3.0] {
        page.play(Layer::Bed, PizzHigh, beat, place.chord.tone(1, 62.0), 0.13);
        page.play(Layer::Bed, PizzHigh, beat, place.chord.tone(2, 66.0), 0.13);
        page.play(Layer::Bed, PizzLow, beat, place.chord.tone(0, 53.0), 0.15);
    }

    // The tune in octaves, led by a different player on each phrase.
    let loose = if place.section == 0 { 0.0 } else { 0.4 };
    match place.section % 3 {
        0 => {
            tune(page, place, ClarinetShort, 0.0, 0.17, loose);
            tune(page, place, Trombone, -12.0, 0.18, 0.0);
        }
        1 => {
            tune(page, place, PizzHigh, 0.0, 0.38, loose);
            tune(page, place, ClarinetShort, 0.0, 0.12, 0.0);
            tune(page, place, Bassoon, -12.0, 0.2, 0.0);
        }
        _ => {
            tune(page, place, Marimba, 0.0, 0.36, loose);
            tune(page, place, ClarinetShort, 0.0, 0.14, 0.0);
        }
    }
    tune(page, place, Glockenspiel, 12.0, 0.08, 0.0);

    page.play(Layer::Groove, Timpani, 0.0, root, 0.24);
    page.tap(Layer::Groove, Snare, 1.0, 0.0, 0.3);
    page.tap(Layer::Groove, Snare, 3.0, 0.0, 0.33);
    for half in 0..8 {
        let beat = half as f32 * 0.5;
        page.tap(
            Layer::Groove,
            Shaker,
            beat,
            0.0,
            if half % 2 == 1 { 0.13 } else { 0.08 },
        );
    }
    for &(beat, up) in pick(&TICKS, turn) {
        page.tap(Layer::Groove, Woodblock, beat, up, 0.12);
    }

    // Marimba tumbling down and scrambling up again in sixteenths.
    let order = pick(&ARPEGGIOS, turn);
    for (i, &degree) in order.iter().chain(&order).enumerate() {
        if i % 4 != 0 && page.rng.chance(0.12) {
            continue;
        }
        let climb = if place.index.is_multiple_of(2) {
            16 - i
        } else {
            i
        };
        let midi = place.chord.tone(degree, 62.0 + climb as f32 * 0.9);
        page.play(Layer::Collapse, Marimba, i as f32 * 0.25, midi, 0.11);
    }
    if place.at.is_multiple_of(4) {
        page.tap(
            Layer::Collapse,
            Cymbal,
            0.0,
            0.0,
            if place.at == 0 { 0.24 } else { 0.15 },
        );
    }
    if place.at % 4 == 3 {
        // Fill into the next line.
        for (i, beat) in [2.0, 2.5, 3.0, 3.25, 3.5, 3.75].into_iter().enumerate() {
            page.play(
                Layer::Collapse,
                Timpani,
                beat,
                place.chord.tone(if i < 2 { 2 } else { 0 }, 47.0),
                0.14,
            );
            page.tap(Layer::Collapse, Snare, beat, 0.0, 0.07 + 0.02 * i as f32);
        }
    }
}

fn feud(page: &mut Page, place: &Place) {
    use Instrument::*;
    // How far apart the two stand. The neighbour is not always on the right in the game, but an
    // argument needs two sides.
    const APART: f32 = 0.42;
    page.straight = true;
    let turn = place.index.wrapping_add(place.shift);
    let root = f32::from(place.chord.bass);
    let who = pick(&pick(&TALKERS, place.section), place.at);

    bass(page, place, pick(&TANGO, turn), PizzLow, 0.0, 0.24);
    // Short chords that shrug on the off-beats.
    let shrugs: &[f32] = pick(&[&[1.0, 3.0], &[0.75, 3.0], &[1.0, 2.5, 3.0]], turn);
    for &beat in shrugs {
        page.play(Layer::Bed, PizzHigh, beat, place.chord.tone(1, 62.0), 0.1);
        page.play(Layer::Bed, PizzHigh, beat, place.chord.tone(2, 66.0), 0.1);
    }

    // The first time round it is as written. Later they ornament, and lend their seats to others.
    let loose = if place.section == 0 { 0.0 } else { 0.65 };
    let (you, them) = pick(
        &[
            ((ClarinetShort, 0.0, 0.12), (Bassoon, -12.0, 0.22)),
            ((PizzHigh, 0.0, 0.36), (Trombone, -12.0, 0.15)),
            ((ClarinetShort, 0.0, 0.12), (Trombone, -12.0, 0.15)),
            ((Marimba, 0.0, 0.26), (Bassoon, -12.0, 0.22)),
        ],
        place.section,
    );
    if who == You || who == Both {
        page.lean = -APART;
        tune(page, place, you.0, you.1, you.2, loose);
    }
    if who == Them || who == Both {
        page.lean = APART;
        // When both shout, this side only hits the words that matter.
        tune(
            page,
            place,
            them.0,
            them.1,
            them.2,
            if who == Both { 1.0 } else { loose },
        );
    }
    if who == Nobody {
        // Fingers drum on the fence.
        page.lean = APART;
        for (i, beat) in [2.5, 2.75, 3.0, 3.25].into_iter().enumerate() {
            page.tap(Layer::Tune, Woodblock, beat, -8.0 + 2.0 * i as f32, 0.1);
        }
    }
    page.lean = 0.0;

    // The livelier the fight, the more people join in.
    for &(beat, up) in pick(&CASTANETS, turn) {
        page.tap(Layer::Groove, Woodblock, beat, up, 0.13);
    }
    for (beat, gain) in [(0.0, 0.1), (1.5, 0.12), (2.0, 0.09), (3.0, 0.14)] {
        page.tap(Layer::Groove, Snare, beat, 0.0, gain);
    }
    if place.at % 4 == 3 {
        page.tap(Layer::Groove, Snare, 3.5, 0.0, 0.1);
        page.tap(Layer::Groove, Snare, 3.75, 0.0, 0.12);
    }
    page.play(Layer::Groove, Tuba, 0.0, root - 12.0, 0.22);
    page.play(
        Layer::Groove,
        Tuba,
        2.0,
        place.chord.low_fifth() - 12.0,
        0.17,
    );

    // Something big is coming: strings hold their breath and the kettledrum walks closer.
    danger(page, place, 0.13);
    for (i, beat) in [0.0, 1.0, 2.0, 2.5, 3.0, 3.5].into_iter().enumerate() {
        page.play(Layer::Danger, Timpani, beat, root, 0.1 + 0.02 * i as f32);
    }
    omen(page, place);
}

/// Writes a stinger, sorted by beat. It may run past one bar and fits over any chord change if
/// the background music is stopped or turned down while it plays.
#[must_use]
pub fn stinger(kind: Stinger) -> Vec<Note> {
    use Instrument::*;
    let mut page = Page::new(kind as u32 + 100);
    let layer = Layer::Tune;
    match kind {
        Stinger::HouseDown => {
            // The hook in F major, a run, and a big last chord.
            for (beat, midi) in [(0.0, 65.0), (1.0, 74.0), (1.5, 73.0), (2.0, 72.0)] {
                page.play(layer, ClarinetShort, beat, midi, 0.24);
                page.play(layer, Trombone, beat, midi - 12.0, 0.2);
                page.play(layer, Glockenspiel, beat, midi + 12.0, 0.12);
            }
            page.tap(layer, Cymbal, 0.0, 0.0, 0.26);
            page.play(layer, Tuba, 0.0, 41.0, 0.32);
            page.play(layer, Tuba, 2.0, 36.0, 0.3);
            for (i, midi) in [60.0, 62.0, 64.0, 67.0, 70.0, 72.0].into_iter().enumerate() {
                let beat = 2.5 + i as f32 * 0.25;
                page.play(layer, Marimba, beat, midi, 0.24);
                page.tap(layer, Snare, beat, 0.0, 0.06 + 0.02 * i as f32);
            }
            // Two short chords and a long one.
            for (beat, gain) in [(4.0, 0.8), (4.5, 0.6), (5.0, 1.0)] {
                page.play(layer, Tuba, beat, 41.0, 0.3 * gain);
                page.play(layer, Timpani, beat, 41.0, 0.24 * gain);
                page.play(layer, Trombone, beat, 53.0, 0.17 * gain);
                page.play(layer, Trombone, beat, 57.0, 0.15 * gain);
                page.play(layer, Marimba, beat, 77.0, 0.16 * gain);
            }
            page.play(layer, ClarinetLong, 5.0, 72.0, 0.15);
            page.play(layer, ClarinetLong, 5.0, 77.0, 0.15);
            page.play(layer, Glockenspiel, 5.0, 89.0, 0.13);
            page.tap(layer, Cymbal, 5.0, 0.0, 0.22);
        }
        Stinger::Caught => {
            // A hopeful peek, a tumble down the stairs, a thump, and one last star.
            page.play(layer, ClarinetShort, 0.0, 62.0, 0.22);
            page.play(layer, ClarinetShort, 0.5, 71.0, 0.24);
            for (i, midi) in [70.0, 69.0, 65.0, 63.0, 62.0, 58.0, 57.0]
                .into_iter()
                .enumerate()
            {
                let beat = 1.25 + i as f32 * 0.25;
                page.play(layer, Marimba, beat, midi, 0.3 - 0.012 * i as f32);
                page.play(layer, Bassoon, beat, midi - 12.0, 0.17);
            }
            page.play(layer, Tuba, 3.5, 38.0, 0.42);
            page.play(layer, Timpani, 3.5, 38.0, 0.36);
            page.play(layer, Bassoon, 3.5, 53.0, 0.18);
            page.play(layer, Bassoon, 3.5, 57.0, 0.18);
            page.play(layer, Glockenspiel, 5.0, 93.0, 0.12);
        }
        Stinger::Purchase => {
            for (i, midi) in [65.0, 69.0, 72.0, 77.0].into_iter().enumerate() {
                let beat = i as f32 * 0.25;
                page.play(layer, Marimba, beat, midi, 0.26);
                page.play(layer, Glockenspiel, beat, midi + 12.0, 0.11);
            }
            page.tap(layer, Woodblock, 1.5, 0.0, 0.2);
            page.tap(layer, Woodblock, 1.75, 5.0, 0.24);
        }
        Stinger::Spotted => {
            // The home chord with the semitone above squeezed against it.
            for (instrument, midi, gain) in [
                (PizzHigh, 74.0, 0.26),
                (PizzHigh, 75.0, 0.2),
                (Trombone, 57.0, 0.24),
                (Trombone, 63.0, 0.2),
                (Tuba, 38.0, 0.3),
                (Timpani, 38.0, 0.26),
            ] {
                page.play(layer, instrument, 0.0, midi, gain);
            }
            page.play(layer, Strings, 0.5, 69.0, 0.16);
            page.play(layer, Strings, 0.5, 63.0, 0.13);
        }
        Stinger::BigAttack => {
            // "Chan-CHAAN": two steps of a tango, the second a semitone too high.
            page.straight = true;
            for (beat, up, gain) in [(0.0, 0.0, 0.75), (0.5, 1.0, 1.0)] {
                for (instrument, midi, level) in [
                    (Trombone, 50.0, 0.24),
                    (Trombone, 57.0, 0.2),
                    (PizzHigh, 74.0, 0.24),
                    (Tuba, 38.0, 0.3),
                    (Timpani, 38.0, 0.28),
                ] {
                    page.play(layer, instrument, beat, midi + up, level * gain);
                }
            }
            page.play(layer, Strings, 0.5, 63.0, 0.18);
            page.play(layer, Strings, 0.5, 69.0, 0.15);
        }
    }
    page.finish()
}

// ---------------------------------------------------------------------------------------------
// Mood
// ---------------------------------------------------------------------------------------------

/// Internal step of the tracker. A fixed step gives the same music at any frame rate.
const STEP: f32 = 1.0 / 120.0;
/// Longest frame that is followed. After a longer pause the rest is skipped.
const LONGEST_FRAME: f32 = 2.0;
/// Alertness above which the chase starts, and below which it can end.
const ALERT_ON: f32 = 0.6;
const ALERT_OFF: f32 = 0.35;
/// Shortest chase and shortest celebration, in seconds.
const ALERT_HOLD: f32 = 4.0;
const COLLAPSE_HOLD: f32 = 6.0;
/// Gain of the tune while nobody suspects anything.
const CALM_TUNE: f32 = 0.7;

/// Turns the state of the game into a [`Mood`] and layer gains that never flicker.
///
/// It chooses between Sneak, Alert and Collapse. The game picks [`Mood::Shop`] itself, together
/// with [`Mood::default_gains`].
#[derive(Clone, Debug)]
pub struct MoodTracker {
    mood: Mood,
    alertness: f32,
    stress: f32,
    gains: [f32; 5],
    /// How near a big attack is. Only a fight between neighbours has it.
    danger: Option<f32>,
    /// Seconds before the current mood is allowed to end.
    hold: f32,
    /// Time not yet used up by a whole step.
    spare: f32,
}

impl Default for MoodTracker {
    fn default() -> Self {
        Self::new()
    }
}

impl MoodTracker {
    /// A tracker at the start of a level: sneaking, nobody alarmed.
    #[must_use]
    pub fn new() -> Self {
        Self {
            mood: Mood::Sneak,
            alertness: 0.0,
            stress: 0.0,
            gains: Mood::Sneak.default_gains(),
            danger: None,
            hold: 0.0,
            spare: 0.0,
        }
    }

    /// Advances by `dt` seconds. `alertness` is how alarmed the guards are and `stress` how close
    /// the house is to falling, both from 0 to 1. Set `collapsing` while the house is coming down.
    /// Values that are out of range or not numbers are treated as the nearest sensible value.
    pub fn update(&mut self, dt: f32, alertness: f32, stress: f32, collapsing: bool) {
        self.danger = None;
        self.spare += tidy(dt, LONGEST_FRAME);
        let (alertness, stress) = (tidy(alertness, 1.0), tidy(stress, 1.0));
        while self.spare >= STEP {
            self.spare -= STEP;
            self.step(alertness, stress, collapsing);
        }
    }

    /// Advances a fight between neighbours by `dt` seconds. `heat` is how lively it is, `danger` is
    /// 1 while a big attack is on its way, and `stress` is how close your house is to losing a
    /// room, all from 0 to 1. Set `collapsing` when the fight is won and the house comes down.
    pub fn feud(&mut self, dt: f32, heat: f32, danger: f32, stress: f32, collapsing: bool) {
        self.spare += tidy(dt, LONGEST_FRAME);
        let danger = tidy(danger, 1.0);
        let mut near = self.danger.unwrap_or(0.0);
        let (heat, stress) = (tidy(heat, 1.0), tidy(stress, 1.0));
        while self.spare >= STEP {
            self.spare -= STEP;
            glide(&mut near, danger, 0.4, 1.2);
            self.danger = Some(near);
            self.step(heat, stress, collapsing);
        }
    }

    fn step(&mut self, alertness: f32, stress: f32, collapsing: bool) {
        // Tension rises quickly and settles slowly.
        glide(&mut self.alertness, alertness, 0.3, 2.0);
        glide(&mut self.stress, stress, 0.5, 1.5);

        self.hold = (self.hold - STEP).max(0.0);
        if collapsing {
            self.mood = Mood::Collapse;
            self.hold = COLLAPSE_HOLD;
        } else if self.danger.is_some() {
            if self.hold == 0.0 || self.mood != Mood::Collapse {
                self.mood = Mood::Feud;
            }
        } else if self.mood == Mood::Alert {
            if self.alertness < ALERT_OFF && self.hold == 0.0 {
                self.mood = Mood::Sneak;
            }
        } else if self.hold == 0.0 {
            if self.alertness > ALERT_ON {
                self.mood = Mood::Alert;
                self.hold = ALERT_HOLD;
            } else {
                self.mood = Mood::Sneak;
            }
        }

        let target = match self.mood {
            Mood::Collapse => Mood::Collapse.default_gains(),
            Mood::Alert => [
                1.0,
                1.0,
                1.0,
                ramp(self.alertness, 0.2, 0.7),
                ramp(self.stress, 0.5, 0.95),
            ],
            Mood::Feud => [
                1.0,
                ramp(self.alertness, 0.15, 0.6),
                CALM_TUNE + (1.0 - CALM_TUNE) * ramp(self.alertness, 0.1, 0.4),
                self.danger.unwrap_or(0.0),
                ramp(self.stress, 0.5, 0.95),
            ],
            Mood::Sneak | Mood::Shop => [
                1.0,
                ramp(self.alertness, 0.1, 0.45),
                CALM_TUNE + (1.0 - CALM_TUNE) * ramp(self.alertness, 0.1, 0.45),
                ramp(self.alertness, 0.25, 0.7),
                ramp(self.stress, 0.5, 0.95),
            ],
        };
        for (gain, target) in self.gains.iter_mut().zip(target) {
            glide(gain, target, 0.35, 0.9);
        }
    }

    /// The mood to use for the next bar.
    #[must_use]
    pub fn mood(&self) -> Mood {
        self.mood
    }

    /// Current gain of each layer, `0..=1`, in the order of [`Layer::ALL`].
    #[must_use]
    pub fn layer_gains(&self) -> [f32; 5] {
        self.gains
    }
}

/// Limits a value to `0..=high`. Not-a-number becomes 0.
fn tidy(x: f32, high: f32) -> f32 {
    if x.is_nan() { 0.0 } else { x.clamp(0.0, high) }
}

/// Moves `value` towards `target` by one [`STEP`]. The times are how long most of the change
/// takes, in seconds, on the way up and on the way down.
fn glide(value: &mut f32, target: f32, up: f32, down: f32) {
    let time = if target > *value { up } else { down };
    *value += (target - *value) * (1.0 - (-STEP / time).exp());
}

/// 0 below `low`, 1 above `high`, and a straight line between.
fn ramp(x: f32, low: f32, high: f32) -> f32 {
    ((x - low) / (high - low)).clamp(0.0, 1.0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dsp::samples;
    use std::collections::{HashMap, HashSet};

    /// Bars in at least 90 seconds.
    fn ninety_seconds() -> usize {
        (90.0 * BPM / 60.0 / BEATS_PER_BAR as f32).ceil() as usize
    }

    /// A bar without the tiny differences in timing and loudness.
    fn written(mood: Mood, index: u32, seed: u32) -> Vec<(i32, usize, i32)> {
        let mut notes: Vec<_> = bar(mood, index, seed)
            .iter()
            .map(|n| ((n.beat * 20.0) as i32, n.instrument as usize, n.midi as i32))
            .collect();
        notes.sort_unstable();
        notes
    }

    /// Size of one frequency in a signal, with a window that hides the edges.
    fn strength(signal: &[f32], hz: f32) -> f64 {
        let w = std::f64::consts::TAU * f64::from(hz) / f64::from(SR);
        let n = signal.len() as f64;
        let (mut re, mut im) = (0.0, 0.0);
        for (i, s) in signal.iter().enumerate() {
            let i = i as f64;
            let v = f64::from(*s) * (0.5 - 0.5 * (std::f64::consts::TAU * i / n).cos());
            re += v * (w * i).cos();
            im += v * (w * i).sin();
        }
        re.hypot(im)
    }

    #[test]
    fn instruments_are_clean_and_short() {
        for (i, &instrument) in Instrument::ALL.iter().enumerate() {
            assert_eq!(i, instrument as usize);
            let b = instrument.render();
            assert!(
                b.iter().all(|s| s.is_finite() && s.abs() <= 0.9),
                "{instrument:?} too loud"
            );
            assert_eq!(b.last(), Some(&0.0), "{instrument:?} does not end at zero");
            assert!(b.len() < samples(1.6), "{instrument:?} too long");
            let start = b
                .iter()
                .position(|s| s.abs() > PEAK * 0.02)
                .unwrap_or(b.len());
            assert!(
                start < samples(0.003),
                "{instrument:?} starts after {start} samples"
            );
            assert_eq!(b, instrument.render());
        }
    }

    #[test]
    fn instruments_are_in_tune() {
        for &instrument in Instrument::ALL.iter().filter(|i| i.is_pitched()) {
            let b = instrument.render();
            // Skip the attack, which has no clear pitch.
            let part = &b[samples(0.02)..b.len().min(samples(0.62))];
            let best: i32 = (-40..=40)
                .map(|cents| {
                    (
                        cents,
                        strength(part, midi_hz(instrument.root() + cents as f32 / 100.0)),
                    )
                })
                .max_by(|a, b| a.1.total_cmp(&b.1))
                .map_or(99, |b| b.0);
            assert!(best.abs() <= 6, "{instrument:?} is {best} cents off");
        }
    }

    #[test]
    fn bars_are_sorted_and_playable() {
        for &mood in Mood::ALL {
            for index in (0..200).chain([u32::MAX - 1, u32::MAX]) {
                let notes = bar(mood, index, index ^ 0x55);
                assert!(notes.windows(2).all(|w| w[0].beat <= w[1].beat));
                for n in notes {
                    assert!((0.0..BEATS_PER_BAR as f32).contains(&n.beat), "{n:?}");
                    assert!((n.midi - n.instrument.root()).abs() <= 12.0, "{n:?}");
                    assert!(n.gain > 0.0 && n.gain <= 0.5 && n.pan.abs() <= 1.0, "{n:?}");
                }
            }
        }
    }

    #[test]
    fn stingers_are_sorted_and_playable() {
        for &kind in Stinger::ALL {
            let notes = stinger(kind);
            assert!(!notes.is_empty());
            assert!(notes.windows(2).all(|w| w[0].beat <= w[1].beat));
            assert!(
                notes
                    .iter()
                    .all(|n| n.beat >= 0.0 && (n.midi - n.instrument.root()).abs() <= 12.0)
            );
        }
    }

    #[test]
    fn strong_beats_belong_to_the_chord() {
        for &mood in Mood::ALL {
            for index in 0..192 {
                let chord = chord(mood, index);
                for n in bar(mood, index, 9) {
                    let strong = n.beat < 0.02 || (2.0..2.02).contains(&n.beat);
                    if strong && n.instrument.is_pitched() {
                        let step = (n.midi as i32 - i32::from(chord.bass)).rem_euclid(12) as u8;
                        assert!(chord.steps.contains(&step), "{mood:?} bar {index}: {n:?}");
                    }
                }
            }
        }
    }

    #[test]
    fn no_phrase_repeats_within_ninety_seconds() {
        // What you would hear at the usual layer gains, in every window of four bars.
        for &mood in Mood::ALL {
            let gains = mood.default_gains();
            for seed in 0..12 {
                let audible = |index| -> Vec<(i32, usize, i32)> {
                    let on: HashSet<_> = bar(mood, index, seed)
                        .iter()
                        .filter(|n| gains[n.layer.index()] > 0.0)
                        .map(|n| ((n.beat * 20.0) as i32, n.instrument as usize, n.midi as i32))
                        .collect();
                    written(mood, index, seed)
                        .into_iter()
                        .filter(|n| on.contains(n))
                        .collect()
                };
                let bars: Vec<_> = (0..200).map(audible).collect();
                let mut last_heard = HashMap::new();
                for (start, window) in bars.windows(4).enumerate() {
                    if let Some(before) = last_heard.insert(window, start) {
                        assert!(
                            start - before >= ninety_seconds(),
                            "{mood:?} seed {seed}: bar {before} is repeated at bar {start}"
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn same_input_gives_same_music() {
        for &mood in Mood::ALL {
            assert_eq!(bar(mood, 17, 3), bar(mood, 17, 3));
            assert!((0..8).any(|i| written(mood, i, 3) != written(mood, i, 4)));
        }
    }

    #[test]
    fn sneaking_leaves_silence_and_starts_with_the_hook() {
        let gains = Mood::Sneak.default_gains();
        let count = |i| {
            bar(Mood::Sneak, i, 1)
                .iter()
                .filter(|n| gains[n.layer.index()] > 0.0)
                .count()
        };
        let quiet = (0..160).filter(|&i| count(i) <= 1).count();
        assert!(quiet >= 16, "only {quiet} of 160 bars are nearly empty");
        let busiest = (0..160).map(count).max().unwrap_or(0);
        assert!(busiest <= 11, "{busiest} notes in one bar");
        let hook: Vec<f32> = bar(Mood::Sneak, 0, 1)
            .iter()
            .filter(|n| n.layer == Layer::Tune)
            .map(|n| n.midi)
            .collect();
        assert_eq!(hook, [62.0, 71.0, 70.0, 69.0]);
    }

    #[test]
    fn tracker_does_not_flicker_near_a_threshold() {
        for centre in [ALERT_ON, ALERT_OFF, 0.45] {
            let mut tracker = MoodTracker::new();
            let mut rng = Rng::new(1);
            let (mut changes, mut before) = (0, tracker.mood());
            let mut gains = tracker.layer_gains();
            for _ in 0..60 * 60 {
                tracker.update(1.0 / 60.0, centre + rng.range(-0.15, 0.15), 0.5, false);
                changes += i32::from(tracker.mood() != before);
                before = tracker.mood();
                for (old, new) in gains.iter().zip(tracker.layer_gains()) {
                    assert!((old - new).abs() < 0.05, "gain jumped from {old} to {new}");
                }
                gains = tracker.layer_gains();
            }
            assert!(changes <= 1, "{changes} mood changes around {centre}");
        }
    }

    #[test]
    fn tracker_is_the_same_at_any_frame_rate() {
        let run = |fps: u32| {
            let mut tracker = MoodTracker::new();
            let mut moods = Vec::new();
            for frame in 0..fps * 30 {
                let second = frame / fps;
                let (alertness, stress) = match second {
                    0..5 => (0.1, 0.0),
                    5..12 => (0.9, 0.6),
                    _ => (0.2, 0.8),
                };
                tracker.update(
                    1.0 / fps as f32,
                    alertness,
                    stress,
                    (22..24).contains(&second),
                );
                if frame % fps == fps - 1 {
                    moods.push((tracker.mood(), tracker.layer_gains()));
                }
            }
            moods
        };
        let (slow, fast) = (run(30), run(144));
        assert!(
            slow.iter().any(|m| m.0 == Mood::Alert) && slow.iter().any(|m| m.0 == Mood::Collapse)
        );
        for (a, b) in slow.iter().zip(&fast) {
            assert_eq!(a.0, b.0);
            for (x, y) in a.1.iter().zip(b.1) {
                assert!((x - y).abs() < 0.02, "{x} at 30 fps, {y} at 144 fps");
            }
        }
    }

    #[test]
    fn tracker_survives_nonsense() {
        let mut tracker = MoodTracker::new();
        for bad in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY, -1.0, 1e30] {
            tracker.update(bad, bad, bad, false);
            tracker.update(0.1, bad, bad, false);
            assert!(
                tracker
                    .layer_gains()
                    .iter()
                    .all(|g| (0.0..=1.0).contains(g))
            );
        }
    }
}
