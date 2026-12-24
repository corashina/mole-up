//! Decides what is heard. The game reports what happens as [`Event`]s and the state of the level
//! as a [`Scene`]; once per frame the director answers with [`Command`]s.
//!
//! It works out distance and direction, keeps the number of sounds down, times the creaks that warn
//! of a collapse, and runs the music.

use crate::dsp::{Rng, db};
use crate::music::{
    self, BEATS_PER_BAR, BPM, Instrument, Layer, Mood, MoodTracker, Pulse, Stinger,
};
use crate::sounds::Sound;

mod fight;
mod weather;

pub use fight::{BigTool, Fight, Ground, Line, Missile, Person, Side};

/// A position in metres. Y points up and the lawn is at 0.
pub type Vec3 = [f32; 3];

/// What the house is made of.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[expect(missing_docs, reason = "the names say it all")]
pub enum Material {
    Wood,
    Brick,
    Stone,
    Concrete,
    Glass,
    Metal,
    RoofTile,
}

impl Material {
    fn sound(self) -> Sound {
        match self {
            Self::Wood => Sound::WoodHit,
            Self::Brick => Sound::Brick,
            Self::Stone => Sound::Stone,
            Self::Concrete => Sound::Concrete,
            Self::Glass => Sound::Glass,
            Self::Metal => Sound::Metal,
            Self::RoofTile => Sound::RoofTile,
        }
    }
}

/// Menu sounds.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[expect(missing_docs, reason = "the names say it all")]
pub enum Ui {
    Move,
    Select,
    Back,
    Denied,
    Coin,
    Buy,
}

/// Something that just happened.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Event {
    /// Parts of the house came apart. `pieces` is how many in this step.
    Break {
        material: Material,
        at: Vec3,
        pieces: u32,
    },
    /// A loose piece hit something with this much energy, in joules.
    Impact {
        material: Material,
        at: Vec3,
        energy: f32,
    },
    /// A whole section let go. `size` is the share of the house that is falling, 0 to 1.
    Collapse { at: Vec3, size: f32 },
    /// Something went off with a bang.
    Explosion { at: Vec3 },
    /// Menu and display sounds.
    Ui(Ui),
    /// Something in the fight between the two neighbours.
    Fight(Fight),
    /// How hard it rains and how strong the wind is, 0 to 1, and whether the player is under a
    /// roof. Report it as often as you like. It stays like this until the next report.
    Weather { rain: f32, wind: f32, indoors: bool },
    /// Thunder rolls far away. Nobody is in danger.
    Thunder,
}

/// Where the player listens from.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ear {
    /// Position of the camera.
    pub at: Vec3,
    /// Unit vector that points to the right of the screen.
    pub right: Vec3,
}

impl Default for Ear {
    fn default() -> Self {
        Self {
            at: [0.0, 1.6, 0.0],
            right: [1.0, 0.0, 0.0],
        }
    }
}

/// The state of the fight, reported every frame.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Scene {
    /// How near the fight is to its end, 0 to 1: 1 when a house is as broken as it may be.
    pub tension: f32,
    /// How close the weakest part of a house is to letting go, 0 to 1.
    pub stress: f32,
    /// Where that part is.
    pub weakest: Vec3,
    /// True while a whole house is coming down. A single room is not enough.
    pub collapsing: bool,
    /// True in menus, which have their own music and no creaks.
    pub menu: bool,
}

/// Volume groups. `Duck` sits between `Music` and the output, so that turning the music down
/// for a warning never touches the player's own setting.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[expect(missing_docs, reason = "explained above")]
pub enum Bus {
    Master,
    Music,
    Duck,
    Effects,
    Interface,
}

/// The sliders in the settings.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[expect(missing_docs, reason = "the names say it all")]
pub enum Slider {
    Master,
    Music,
    Effects,
}

/// Names one running loop.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct LoopId(pub u32);

/// How to play something. Times are in seconds on the audio clock.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Voice {
    /// Linear gain.
    pub gain: f32,
    /// -1 is left, 1 is right.
    pub pan: f32,
    /// Playback speed, 1 is normal.
    pub rate: f32,
}

/// What the platform has to do.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Command {
    /// Play a sound once at time `start`.
    Play {
        sound: Sound,
        take: u8,
        bus: Bus,
        voice: Voice,
        start: f64,
    },
    /// Start this loop, or glide it to the new values if it is already running.
    Loop {
        id: LoopId,
        sound: Sound,
        voice: Voice,
    },
    /// Fade out and stop this loop.
    LoopStop { id: LoopId },
    /// Play one note at time `start`. `layer` is `None` for phrases that ignore the layers.
    Note {
        instrument: Instrument,
        layer: Option<Layer>,
        gain: f32,
        pan: f32,
        rate: f32,
        start: f64,
    },
    /// Glide a music layer to this gain within `seconds`.
    LayerGain {
        layer: Layer,
        gain: f32,
        seconds: f32,
    },
    /// Glide a volume group to this gain within `seconds`.
    BusGain { bus: Bus, gain: f32, seconds: f32 },
}

/// Music is written ahead by this much, so that a slow frame never leaves a hole in it. A
/// collapse can hold up a frame for a tenth of a second.
const LOOK_AHEAD: f64 = 0.35;
const BEAT: f64 = 60.0 / BPM as f64;
const BAR: f64 = BEAT * BEATS_PER_BAR as f64;
/// Balance of the music against the effects.
const MUSIC_LEVEL: f32 = 1.0;
/// Voices each priority may use: texture gives way first, warnings always fit.
const VOICES: [usize; 3] = [16, 22, 30];
const RUMBLE: LoopId = LoopId(u32::MAX);
#[derive(Clone, Copy, Debug)]
struct Running {
    id: LoopId,
    sound: Sound,
    at: Vec3,
    pitch: f32,
    /// How much of it there is, 0 to 1.
    level: f32,
    sent: Option<Voice>,
    /// Distance in the last frame and the pitch that follows from it.
    away: Option<f32>,
    rate: f32,
    /// 0 to 1. A plane comes out of the distance and goes back into it.
    fade: f32,
    leaving: bool,
}

/// See the [module documentation](self).
#[derive(Clone, Debug)]
pub struct Director {
    rng: Rng,
    now: f64,
    ear: Ear,
    out: Vec<Command>,
    last_take: Vec<u8>,
    last_start: Vec<f64>,
    /// End time and priority of each sound that is playing.
    playing: Vec<(f64, u8)>,
    loops: Vec<Running>,
    /// Falling pieces that may still get a sound of their own right now.
    impacts: f32,
    /// The same for parts that break.
    breaks: f32,
    rumble: f32,
    rumble_at: Vec3,
    rumble_sent: f32,
    last_creak: f64,
    /// Stretches or shortens the present wait a little, so that creaks never sound like a clock.
    creak_spread: f32,
    next_dust: f64,
    /// Until when, and by how many dB, the music makes room.
    duck: (f64, f32),
    duck_sent: f32,
    fight: fight::Mood,
    weather: weather::Weather,
    music: Music,
}

#[derive(Clone, Debug)]
struct Music {
    seed: u32,
    tracker: MoodTracker,
    playing: Mood,
    bar: u32,
    /// When the next bar starts. `None` until the first update.
    next_bar: Option<f64>,
    notes: Vec<(f64, music::Note)>,
    layers_sent: [f32; 5],
}

impl Director {
    /// A director for one session. The seed varies the music and the choice of takes.
    #[must_use]
    pub fn new(seed: u32) -> Self {
        Self {
            rng: Rng::new(seed),
            now: 0.0,
            ear: Ear::default(),
            out: Vec::with_capacity(64),
            last_take: vec![u8::MAX; Sound::ALL.len()],
            last_start: vec![f64::NEG_INFINITY; Sound::ALL.len()],
            playing: Vec::with_capacity(32),
            loops: Vec::with_capacity(8),
            impacts: 8.0,
            breaks: 5.0,
            rumble: 0.0,
            rumble_at: [0.0; 3],
            rumble_sent: 0.0,
            last_creak: f64::NEG_INFINITY,
            creak_spread: 1.0,
            next_dust: 0.0,
            duck: (0.0, 0.0),
            duck_sent: 0.0,
            fight: fight::Mood::default(),
            weather: weather::Weather::default(),
            music: Music {
                seed,
                tracker: MoodTracker::new(),
                playing: Mood::Fight,
                bar: 0,
                next_bar: None,
                notes: Vec::with_capacity(96),
                layers_sent: [-1.0; 5],
            },
        }
    }

    /// Sets a slider, 0 to 1. Halfway sounds about half as loud, and 0 is silent.
    pub fn set_volume(&mut self, slider: Slider, position: f32) {
        let p = if position.is_nan() {
            0.0
        } else {
            position.clamp(0.0, 1.0)
        };
        let gain = p * p;
        let mut set = |bus, gain| {
            self.out.push(Command::BusGain {
                bus,
                gain,
                seconds: 0.05,
            })
        };
        match slider {
            Slider::Master => set(Bus::Master, gain),
            Slider::Music => set(Bus::Music, gain),
            Slider::Effects => {
                set(Bus::Effects, gain);
                set(Bus::Interface, gain);
            }
        }
    }

    /// Reports something that just happened. It is heard from the next [`Self::update`] on.
    pub fn event(&mut self, event: Event) {
        match event {
            Event::Break {
                material,
                at,
                pieces,
            } => self.broke(material, at, pieces),
            Event::Impact {
                material,
                at,
                energy,
            } => self.landed(material, at, energy),
            Event::Collapse { at, size } => self.collapse(at, unit(size)),
            Event::Explosion { at } => {
                self.play_at(Sound::Explosion, at, 1.0, 1.0);
                self.make_room(1.2, -7.0);
            }
            Event::Ui(ui) => {
                let sound = match ui {
                    Ui::Move => Sound::UiMove,
                    Ui::Select => Sound::UiSelect,
                    Ui::Back => Sound::UiBack,
                    Ui::Denied => Sound::UiDenied,
                    Ui::Coin => Sound::Coin,
                    Ui::Buy => Sound::Buy,
                };
                self.play(sound, Bus::Interface, FLAT, 0.0);
                if ui == Ui::Buy {
                    self.sting(Stinger::Purchase, false);
                }
            }
            Event::Fight(event) => self.fight(event),
            Event::Weather {
                rain,
                wind,
                indoors,
            } => self.weather(rain, wind, indoors),
            Event::Thunder => self.thunder(),
        }
    }

    /// Advances to `now`, the time of the audio clock in seconds, and appends the commands of this
    /// frame to `commands`. `dt` is the time since the last frame.
    pub fn update(
        &mut self,
        now: f64,
        dt: f32,
        ear: &Ear,
        scene: &Scene,
        commands: &mut Vec<Command>,
    ) {
        let dt = if dt.is_finite() {
            dt.clamp(0.0, 0.25)
        } else {
            0.0
        };
        self.now = now;
        self.ear = *ear;
        self.playing.retain(|&(end, _)| end > now);
        self.impacts = (self.impacts + 26.0 * dt).min(8.0);
        self.breaks = (self.breaks + 9.0 * dt).min(5.0);
        self.rumble *= (-dt / 0.55).exp();
        self.fight.cool(dt);

        if !scene.menu {
            self.creaks(scene);
        }
        self.steer_loops(dt);
        self.steer_rumble();
        self.steer_duck();
        self.steer_weather(dt, scene.menu);
        self.run_music(dt, scene);
        commands.append(&mut self.out);
    }

    // ----------------------------------------------------------------------------------- effects

    fn play_here(&mut self, sound: Sound, gain: f32) {
        self.play(sound, Bus::Effects, Voice { gain, ..FLAT }, 0.0);
    }

    fn play_at(&mut self, sound: Sound, at: Vec3, gain: f32, rate: f32) {
        let mut voice = self.place(sound, at, gain);
        voice.rate = rate;
        self.play(sound, Bus::Effects, voice, 0.0);
    }

    fn play(&mut self, sound: Sound, bus: Bus, mut voice: Voice, delay: f64) {
        let (i, spec) = (sound as usize, sound.spec());
        let start = self.now + delay;
        let full = self.playing.len() >= VOICES[usize::from(spec.priority.min(2))];
        // Two of the same within a blink sound like one that is too loud. A delayed one is an
        // answer to something, and it has to come.
        let too_soon = delay == 0.0 && start < self.last_start[i] + f64::from(spec.gap);
        if full || too_soon || !voice.gain.is_finite() || voice.gain < 0.004 || !start.is_finite() {
            return;
        }
        let mut take = self.rng.below(usize::from(spec.takes)) as u8;
        if take == self.last_take[i] && spec.takes > 1 {
            take = (take + 1) % spec.takes;
        }
        self.last_take[i] = take;
        self.last_start[i] = start;
        voice.rate *= 1.0 + self.rng.range(-spec.vary, spec.vary);
        // Lengths differ per take, so this assumes a typical one. Being wrong only shifts the
        // voice limit a little.
        self.playing.push((start + 0.7, spec.priority));
        self.out.push(Command::Play {
            sound,
            take,
            bus,
            voice,
            start,
        });
    }

    /// How a sound at `at` reaches the ear: quieter with distance.
    fn place(&self, sound: Sound, at: Vec3, gain: f32) -> Voice {
        let ear = self.ear.at;
        let to: Vec3 = [at[0] - ear[0], at[1] - ear[1], at[2] - ear[2]];
        let away = distance(at, ear);
        if !away.is_finite() {
            // A bad position is silent. Browsers throw an error on numbers like this.
            return Voice { gain: 0.0, ..FLAT };
        }
        let reach = sound.spec().reach;
        let side =
            (to[0] * self.ear.right[0] + to[1] * self.ear.right[1] + to[2] * self.ear.right[2])
                / away.max(0.8);
        Voice {
            gain: gain / (1.0 + away / reach),
            pan: (side * 0.85).clamp(-0.85, 0.85),
            rate: 1.0,
        }
    }

    fn broke(&mut self, material: Material, at: Vec3, pieces: u32) {
        if pieces == 0 {
            return;
        }
        let sound = if material == Material::Wood {
            Sound::WoodBreak
        } else {
            material.sound()
        };
        let many = (pieces as f32).log2().min(5.0);
        self.shake(at, 0.02 * pieces.min(12) as f32);
        // A house that comes apart breaks something in every step. Without a limit the snaps
        // would take all the voices, and nobody would hear the pieces land.
        let price = 1.2 - 0.14 * many;
        if self.breaks < price {
            return;
        }
        self.breaks -= price;
        self.play_at(sound, at, 0.55 + 0.09 * many, 1.0 - 0.04 * many);
    }

    /// Hundreds of pieces land in a collapse. The hardest few hits are played one by one and the
    /// rest only feed the rumble, which sounds the same and costs nothing.
    fn landed(&mut self, material: Material, at: Vec3, energy: f32) {
        if !energy.is_finite() || energy < 4.0 {
            return;
        }
        // 0 for a dropped twig, 1 for a falling wall of 40 kJ.
        let force = (energy / 4.0).log10().clamp(0.0, 4.0) / 4.0;
        self.shake(at, 0.05 * force * force);
        // While many land, small ones have to wait for a quieter moment.
        let price = 1.0 + (1.0 - force);
        if self.impacts >= price + (1.0 - force) * 3.0 {
            self.impacts -= price;
            self.play_at(
                material.sound(),
                at,
                0.12 + 0.88 * force,
                1.18 - 0.36 * force,
            );
        }
    }

    fn shake(&mut self, at: Vec3, amount: f32) {
        self.rumble = (self.rumble + amount).min(1.0);
        for (here, there) in self.rumble_at.iter_mut().zip(at) {
            *here += (there - *here) * 0.2;
        }
    }

    fn collapse(&mut self, at: Vec3, size: f32) {
        let sound = if size > 0.45 {
            Sound::CollapseBig
        } else {
            Sound::CollapseSmall
        };
        self.play_at(sound, at, 0.6 + 0.4 * (size * 2.5).min(1.0), 1.0);
        self.rumble_at = at;
        self.rumble = self.rumble.max(0.35 + 0.65 * size);
        self.make_room(0.9, -6.0);
    }

    /// The warning before a collapse: rare and mild at first, then louder, closer together and
    /// joined by dust and groans.
    fn creaks(&mut self, scene: &Scene) {
        let stress = unit(scene.stress);
        if stress < 0.12 || scene.collapsing {
            return;
        }
        // Worked out anew each frame, so that a sudden rise brings the next creak forward.
        let wait = (7.5 * (1.0 - stress).powf(1.6) + 1.0) * self.creak_spread;
        if self.now >= self.last_creak + f64::from(wait) {
            let sound = if stress > 0.85 && self.rng.chance(0.35) {
                Sound::Groan
            } else if stress > 0.72 {
                Sound::CreakUrgent
            } else if stress > 0.4 {
                Sound::CreakLoud
            } else {
                Sound::CreakSoft
            };
            self.play_at(sound, scene.weakest, 0.75 + 0.25 * stress, 1.0);
            if stress > 0.4 {
                self.make_room(1.1, -3.0 - 4.0 * stress);
            }
            self.last_creak = self.now;
            self.creak_spread = self.rng.range(0.75, 1.25);
        }
        if stress > 0.5 && self.now >= self.next_dust {
            self.play_at(Sound::Dust, scene.weakest, stress, 1.0);
            self.next_dust = self.now + f64::from(self.rng.range(0.8, 2.2) / stress);
        }
    }

    // ------------------------------------------------------------------------------------- loops

    fn loop_on(&mut self, id: LoopId, sound: Sound, at: Vec3, pitch: f32, level: f32) {
        if self.loops.iter().any(|l| l.id == id && l.sound != sound) {
            // The same thing does something else now, such as a ball that rolls on into a house.
            self.loop_off(id);
        }
        if let Some(running) = self.loops.iter_mut().find(|l| l.id == id) {
            running.at = at;
            running.pitch = pitch;
            running.level = level;
            running.leaving = false;
        } else {
            self.loops.push(Running {
                id,
                sound,
                at,
                pitch,
                level,
                sent: None,
                away: None,
                rate: 1.0,
                fade: 0.0,
                leaving: false,
            });
        }
    }

    fn loop_off(&mut self, id: LoopId) {
        if let Some(i) = self.loops.iter().position(|l| l.id == id)
            && self.loops.swap_remove(i).sent.is_some()
        {
            self.out.push(Command::LoopStop { id });
        }
    }

    fn steer_loops(&mut self, dt: f32) {
        for i in 0..self.loops.len() {
            let Running {
                id,
                sound,
                at,
                pitch,
                level,
                sent,
                ..
            } = self.loops[i];
            let mut voice = self.place(sound, at, level);
            voice.rate = pitch;
            // A storm goes on for so long that warnings need room in it.
            if matches!(sound, Sound::Rain | Sound::Tornado) {
                voice.gain *= self.weather.room();
            }
            // Only a plane is fast enough for its pitch to change.
            if sound == Sound::Plane {
                self.fly(i, dt, &mut voice);
            }
            // Only changes that can be heard are worth a call into the browser.
            let changed = sent.is_none_or(|old| {
                (voice.gain - old.gain).abs() > 0.02 * old.gain.max(0.02)
                    || (voice.pan - old.pan).abs() > 0.03
                    || (voice.rate - old.rate).abs() > 0.004
            });
            if changed {
                self.loops[i].sent = Some(voice);
                self.out.push(Command::Loop { id, sound, voice });
            }
        }
        while let Some(gone) = self.loops.iter().find(|l| l.leaving && l.fade <= 0.0) {
            self.loop_off(gone.id);
        }
    }

    fn steer_rumble(&mut self) {
        let level = if self.rumble < 0.01 { 0.0 } else { self.rumble };
        if (level - self.rumble_sent).abs() < 0.015 && (level > 0.0 || self.rumble_sent == 0.0) {
            return;
        }
        self.rumble_sent = level;
        if level == 0.0 {
            self.out.push(Command::LoopStop { id: RUMBLE });
        } else {
            let mut voice = self.place(Sound::Rumble, self.rumble_at, level);
            voice.pan *= 0.5;
            self.out.push(Command::Loop {
                id: RUMBLE,
                sound: Sound::Rumble,
                voice,
            });
        }
    }

    /// Ends all lasting sounds, such as a plane. For when the player leaves the fight or starts it
    /// again, because nobody reports their end then.
    pub fn stop_everything(&mut self) {
        while let Some(running) = self.loops.pop() {
            if running.sent.is_some() {
                self.out.push(Command::LoopStop { id: running.id });
            }
        }
        self.rumble = 0.0;
        self.stop_weather();
    }

    // ------------------------------------------------------------------------------------- music

    fn make_room(&mut self, seconds: f64, decibels: f32) {
        let end = self.now + seconds;
        // Of two reasons to be quiet, the stronger one wins and the later end holds.
        self.duck = if self.duck.0 > self.now {
            (self.duck.0.max(end), self.duck.1.min(decibels))
        } else {
            (end, decibels)
        };
    }

    fn steer_duck(&mut self) {
        let wanted = if self.duck.0 > self.now {
            self.duck.1
        } else {
            0.0
        };
        if wanted != self.duck_sent {
            // Quick to make room, slow to come back, so that the music does not pump.
            let seconds = if wanted < self.duck_sent { 0.06 } else { 0.6 };
            self.duck_sent = wanted;
            self.out.push(Command::BusGain {
                bus: Bus::Duck,
                gain: db(wanted),
                seconds,
            });
        }
    }

    /// Plays a short phrase now. `alone` stops the music for it, and starts afresh afterwards.
    fn sting(&mut self, kind: Stinger, alone: bool) {
        let start = self.now + 0.03;
        let mut end = start;
        for note in music::stinger(kind) {
            let at = start + f64::from(note.beat) * BEAT;
            end = end.max(at);
            self.out.push(Command::Note {
                instrument: note.instrument,
                layer: None,
                gain: note.gain * MUSIC_LEVEL,
                pan: note.pan,
                rate: note.rate(),
                start: at,
            });
        }
        if alone {
            self.music.notes.clear();
            self.music.bar = 0;
            self.music.next_bar = Some(end + 2.0);
        }
    }

    fn run_music(&mut self, dt: f32, scene: &Scene) {
        let now = self.now;
        let pulse = Pulse {
            heat: self.fight.heat,
            danger: f32::from(u8::from(now < self.fight.danger_until)),
            tension: unit(scene.stress).max(unit(scene.tension)),
            collapsing: scene.collapsing,
        };
        let m = &mut self.music;
        m.tracker.update(dt, &pulse);
        let mood = if scene.menu {
            Mood::Shop
        } else {
            m.tracker.mood()
        };

        let gains = if scene.menu {
            Mood::Shop.default_gains()
        } else {
            m.tracker.layer_gains()
        };
        for (&layer, gain) in Layer::ALL.iter().zip(gains) {
            let sent = &mut m.layers_sent[layer.index()];
            let settled = (gain == 0.0 || gain == 1.0) && *sent != gain;
            if settled || (gain - *sent).abs() > 0.02 {
                *sent = gain;
                self.out.push(Command::LayerGain {
                    layer,
                    gain: gain * MUSIC_LEVEL,
                    seconds: 0.08,
                });
            }
        }

        let next = m.next_bar.get_or_insert(now + 0.1);
        if *next < now - 0.2 {
            // The clock jumped, for example after a pause. Go on from here instead of catching up.
            *next = now + 0.05;
            m.notes.clear();
        }
        while *next < now + LOOK_AHEAD {
            // The victory music opens with a crash, so it always starts from its first bar.
            if mood == Mood::Collapse && m.playing != Mood::Collapse {
                m.bar = 0;
            }
            m.playing = mood;
            let start = *next;
            m.notes.extend(
                music::bar(mood, m.bar, m.seed)
                    .into_iter()
                    .map(|n| (start + f64::from(n.beat) * BEAT, n)),
            );
            m.bar = m.bar.wrapping_add(1);
            *next += BAR;
        }
        let out = &mut self.out;
        m.notes.retain(|&(start, note)| {
            let due = start < now + LOOK_AHEAD;
            if due {
                out.push(Command::Note {
                    instrument: note.instrument,
                    layer: Some(note.layer),
                    gain: note.gain,
                    pan: note.pan,
                    rate: note.rate(),
                    start,
                });
            }
            !due
        });
    }
}

const FLAT: Voice = Voice {
    gain: 1.0,
    pan: 0.0,
    rate: 1.0,
};

fn unit(x: f32) -> f32 {
    if x.is_nan() { 0.0 } else { x.clamp(0.0, 1.0) }
}

fn distance(a: Vec3, b: Vec3) -> f32 {
    ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)).sqrt()
}

#[cfg(test)]
mod tests {
    use super::*;

    pub(super) struct Game {
        pub director: Director,
        pub now: f64,
        pub ear: Ear,
        pub scene: Scene,
    }

    impl Game {
        pub fn new() -> Self {
            Self {
                director: Director::new(3),
                now: 0.0,
                ear: Ear::default(),
                scene: Scene::default(),
            }
        }

        pub fn frame(&mut self) -> Vec<Command> {
            let mut commands = Vec::new();
            self.now += 1.0 / 60.0;
            self.director
                .update(self.now, 1.0 / 60.0, &self.ear, &self.scene, &mut commands);
            commands
        }

        pub fn run(&mut self, seconds: f64) -> Vec<Command> {
            (0..(seconds * 60.0) as usize)
                .flat_map(|_| self.frame())
                .collect()
        }

        pub fn hear(&mut self, event: Event) -> Voice {
            self.frame();
            self.director.event(event);
            plays(&self.frame())
                .first()
                .map(|p| p.1)
                .expect("nothing was played")
        }
    }

    pub(super) fn plays(commands: &[Command]) -> Vec<(Sound, Voice, f64)> {
        commands
            .iter()
            .filter_map(|c| match *c {
                Command::Play {
                    sound,
                    voice,
                    start,
                    ..
                } => Some((sound, voice, start)),
                _ => None,
            })
            .collect()
    }

    fn step(at: Vec3) -> Event {
        Event::Fight(Fight::Step {
            side: Side::Theirs,
            ground: Ground::Lawn,
            at,
            strength: 1.0,
        })
    }

    #[test]
    fn farther_means_quieter() {
        let mut last = f32::INFINITY;
        for z in [-2.0, -6.0, -12.0, -24.0] {
            let gain = Game::new().hear(step([0.0, 0.0, z])).gain;
            assert!(gain < last && gain > 0.0, "{gain} at {z} m, {last} before");
            last = gain;
        }
    }

    #[test]
    fn sounds_come_from_their_side() {
        assert!(Game::new().hear(step([4.0, 0.0, 0.0])).pan > 0.4);
        assert!(Game::new().hear(step([-4.0, 0.0, 0.0])).pan < -0.4);
        assert!(Game::new().hear(step([0.0, 0.0, 0.0])).pan.abs() < 0.01);
    }

    #[test]
    fn the_same_take_never_plays_twice_in_a_row() {
        let mut game = Game::new();
        let mut last = None;
        for _ in 0..200 {
            game.director.event(Event::Fight(Fight::Throw {
                side: Side::Mine,
                at: [0.0; 3],
            }));
            for command in game.run(0.2) {
                if let Command::Play {
                    sound: Sound::Throw,
                    take,
                    ..
                } = command
                {
                    assert_ne!(Some(take), last);
                    last = Some(take);
                }
            }
        }
        assert!(last.is_some());
    }

    #[test]
    fn a_collapse_never_starts_too_many_voices() {
        let mut game = Game::new();
        game.scene.collapsing = true;
        let mut starts = Vec::new();
        let mut loudest_rumble = 0.0_f32;
        game.director.event(Event::Collapse {
            at: [0.0, 2.0, -4.0],
            size: 1.0,
        });
        for frame in 0..180_u32 {
            for i in 0..40_u32 {
                let energy = 10.0 * ((frame * 40 + i) % 977) as f32;
                game.director.event(Event::Impact {
                    material: Material::Brick,
                    at: [1.0, 0.0, -4.0],
                    energy,
                });
                game.director.event(Event::Break {
                    material: Material::Wood,
                    at: [0.0, 1.0, -4.0],
                    pieces: 3,
                });
            }
            for command in game.frame() {
                match command {
                    Command::Play { start, .. } => starts.push(start),
                    Command::Loop {
                        id: RUMBLE, voice, ..
                    } => loudest_rumble = loudest_rumble.max(voice.gain),
                    _ => {}
                }
            }
        }
        for &t in &starts {
            let together = starts.iter().filter(|&&s| s > t - 0.7 && s <= t).count();
            assert!(together <= VOICES[2], "{together} voices at {t}");
        }
        assert!(
            starts.len() > 30,
            "a collapse should be busy, got {}",
            starts.len()
        );
        assert!(loudest_rumble > 0.4);
        // Once everything lies still, the rumble has to end.
        game.scene.collapsing = false;
        assert!(game.run(6.0).contains(&Command::LoopStop { id: RUMBLE }));
    }

    #[test]
    fn creaks_speed_up_with_stress() {
        let count = |stress: f32| {
            let mut game = Game::new();
            game.scene.stress = stress;
            let warnings = [
                Sound::CreakSoft,
                Sound::CreakLoud,
                Sound::CreakUrgent,
                Sound::Groan,
            ];
            plays(&game.run(60.0))
                .iter()
                .filter(|p| warnings.contains(&p.0))
                .count()
        };
        let (none, some, many) = (count(0.05), count(0.4), count(0.95));
        assert_eq!(none, 0);
        assert!(
            (8..25).contains(&some),
            "{some} creaks a minute at medium stress"
        );
        assert!(many > 35, "{many} creaks a minute just before the collapse");
    }

    #[test]
    fn a_sudden_strain_does_not_wait_for_the_slow_creaks() {
        let mut game = Game::new();
        game.scene.stress = 0.15;
        let first = plays(&game.run(0.5));
        assert!(first.iter().any(|p| p.0 == Sound::CreakSoft), "{first:?}");
        game.scene.stress = 0.99;
        let next = plays(&game.run(1.5));
        let urgent = [Sound::CreakUrgent, Sound::Groan];
        assert!(next.iter().any(|p| urgent.contains(&p.0)), "{next:?}");
    }

    #[test]
    fn loops_start_move_and_stop_once() {
        let mut game = Game::new();
        let side = Side::Theirs;
        let winding = |x| {
            Event::Fight(Fight::Winding {
                side,
                at: [x, 0.0, 0.0],
            })
        };
        game.director.event(winding(0.0));
        let started = game.frame();
        game.director.event(winding(0.0));
        let still = game.frame();
        game.director.event(winding(5.0));
        let moved = game.frame();
        game.director.event(Event::Fight(Fight::Wound {
            side,
            at: [5.0, 0.0, 0.0],
            ready: false,
        }));
        let stopped = game.run(1.0);
        let steers = |c: &[Command]| {
            c.iter()
                .filter(|c| matches!(c, Command::Loop { .. }))
                .count()
        };
        assert_eq!(
            (steers(&started), steers(&still), steers(&moved)),
            (1, 0, 1)
        );
        let stops = |c: &&Command| matches!(c, Command::LoopStop { .. });
        assert_eq!(stopped.iter().filter(stops).count(), 1);
    }

    #[test]
    fn music_is_written_ahead_and_survives_slow_frames() {
        let mut game = Game::new();
        game.scene.menu = true;
        let mut notes: Vec<f64> = Vec::new();
        for frame in 0..600 {
            // Every fifth frame takes a tenth of a second, as in a big collapse.
            let dt = if frame % 5 == 0 { 0.1 } else { 1.0 / 60.0 };
            game.now += dt;
            let mut commands = Vec::new();
            game.director
                .update(game.now, dt as f32, &game.ear, &game.scene, &mut commands);
            for command in commands {
                if let Command::Note { start, .. } = command {
                    assert!(
                        start > game.now,
                        "a note was {:.3} s late",
                        game.now - start
                    );
                    notes.push(start);
                }
            }
        }
        assert!(notes.len() > 100);
    }

    #[test]
    fn music_goes_on_after_a_pause() {
        let mut game = Game::new();
        game.scene.menu = true;
        game.run(3.0);
        game.now += 60.0;
        let notes = game
            .run(3.0)
            .iter()
            .filter(|c| matches!(c, Command::Note { .. }))
            .count();
        assert!((5..200).contains(&notes), "{notes} notes in three seconds");
    }

    #[test]
    fn the_collapse_changes_the_music() {
        let mut game = Game::new();
        game.run(5.0);
        assert_eq!(game.director.music.playing, Mood::Fight);
        game.scene.collapsing = true;
        game.run(3.0);
        assert_eq!(game.director.music.playing, Mood::Collapse);
    }

    #[test]
    fn bad_numbers_do_no_harm() {
        let mut game = Game::new();
        let nan = f32::NAN;
        game.scene = Scene {
            tension: nan,
            stress: nan,
            weakest: [nan; 3],
            ..Scene::default()
        };
        for energy in [nan, f32::INFINITY, -1.0] {
            game.director.event(Event::Impact {
                material: Material::Wood,
                at: [0.0; 3],
                energy,
            });
        }
        game.director.event(Event::Collapse {
            at: [nan; 3],
            size: nan,
        });
        game.director.set_volume(Slider::Master, nan);
        for command in game.run(2.0) {
            if let Command::Play { voice, .. } | Command::Loop { voice, .. } = command {
                assert!(
                    voice.gain.is_finite() && voice.pan.is_finite() && voice.rate.is_finite(),
                    "{voice:?}"
                );
            }
        }
    }

    #[test]
    fn the_plane_falls_silent_when_the_player_leaves() {
        let mut game = Game::new();
        game.director.event(Event::Fight(Fight::PlaneAt {
            side: Side::Mine,
            at: [2.0, 9.0, 0.0],
        }));
        let started = game.run(0.5);
        assert!(started.iter().any(|c| matches!(c, Command::Loop { .. })));
        game.director.stop_everything();
        let left = game.frame();
        assert!(left.iter().any(|c| matches!(c, Command::LoopStop { .. })));
        assert!(!left.iter().any(|c| matches!(c, Command::Loop { .. })));
    }

    #[test]
    fn sliders_reach_silence() {
        let mut game = Game::new();
        game.director.set_volume(Slider::Music, 0.0);
        assert!(game.frame().iter().any(|c| matches!(
            c,
            Command::BusGain {
                bus: Bus::Music,
                gain: 0.0,
                ..
            }
        )));
    }
}
