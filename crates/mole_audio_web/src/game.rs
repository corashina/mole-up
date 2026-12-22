use js_sys::Float32Array;
use mole_audio::{Command, Director, Ear, Scene, Sound, bank};
use wasm_bindgen::prelude::*;
use web_sys::{AudioContext, AudioContextState, Performance, VisibilityState, Window};

use crate::Speaker;

/// The game's sound: a [`Director`], a [`Speaker`] and the browser's rules about when a page may
/// make noise.
pub struct GameAudio {
    window: Window,
    clock: Option<Performance>,
    context: AudioContext,
    speaker: Speaker,
    director: Director,
    commands: Vec<Command>,
    unlocked: bool,
}

impl GameAudio {
    /// Opens the audio system. It stays silent until [`Self::unlock`].
    ///
    /// # Errors
    /// Fails if the browser has no Web Audio. The game should then go on without sound.
    pub fn new(seed: u32) -> Result<Self, JsValue> {
        let window = web_sys::window().ok_or("no window")?;
        let context = AudioContext::new()?;
        let speaker = Speaker::new(context.clone().unchecked_into())?;
        Ok(Self {
            clock: window.performance(),
            window,
            context,
            speaker,
            director: Director::new(seed),
            commands: Vec::with_capacity(64),
            unlocked: false,
        })
    }

    /// Call this from a click or a key press. Browsers refuse to play sound before one.
    pub fn unlock(&mut self) {
        self.unlocked = true;
        let _ = self.context.resume();
    }

    /// Takes over item number `n`, generated elsewhere with [`mole_audio::bank::render`]. Items may
    /// come in any order and while the game runs.
    ///
    /// # Errors
    /// Fails if the browser is out of memory.
    pub fn store(&mut self, n: usize, samples: &Float32Array) -> Result<(), JsValue> {
        self.speaker.store(n, samples)
    }

    /// How many of the sounds are ready, 0 to 1.
    #[must_use]
    pub fn ready(&self) -> f32 {
        self.speaker.made() as f32 / bank::count() as f32
    }

    /// For tools. The game uses [`Self::store`], because one sound can take longer than a frame.
    ///
    /// Generates sounds for about `milliseconds`, at least one. Returns how much is ready, 0 to 1.
    pub fn load(&mut self, milliseconds: f64) -> f32 {
        let time = |clock: &Option<Performance>| clock.as_ref().map_or(0.0, Performance::now);
        let start = time(&self.clock);
        while matches!(self.speaker.make_next(), Ok(true)) {
            if self.clock.is_none() || time(&self.clock) - start >= milliseconds {
                break;
            }
        }
        self.ready()
    }

    /// Where the game reports what happens, and where the volume is set.
    pub fn director(&mut self) -> &mut Director {
        &mut self.director
    }

    /// The generated sounds.
    #[must_use]
    pub fn speaker(&self) -> &Speaker {
        &self.speaker
    }

    /// Plays everything that was reported since the last frame. Call it once per frame.
    pub fn update(&mut self, dt: f32, ear: &Ear, scene: &Scene) {
        if self.pause_when_hidden() {
            return;
        }
        let now = self.context.current_time();
        self.commands.clear();
        self.director
            .update(now, dt, ear, scene, &mut self.commands);
        self.speaker.apply(&self.commands, now);
    }

    /// A page in the background gets no frames, so its music would stop and its loops would run
    /// on. Pausing the clock stops both and picks them up where they were.
    ///
    /// Call it from the page's `visibilitychange` event too, because that comes when frames do
    /// not. Returns true while there is nothing to play.
    pub fn pause_when_hidden(&self) -> bool {
        let hidden = self
            .window
            .document()
            .is_some_and(|page| page.visibility_state() == VisibilityState::Hidden);
        let running = self.context.state() == AudioContextState::Running;
        if hidden && running {
            let _ = self.context.suspend();
        } else if !hidden && !running && self.unlocked {
            let _ = self.context.resume();
        }
        hidden || !running
    }

    /// Plays one version of a sound as it is, without distance or limits. For tools.
    pub fn play_raw(&mut self, sound: Sound, take: u8) {
        let voice = mole_audio::Voice {
            gain: 1.0,
            pan: 0.0,
            cutoff: f32::INFINITY,
            rate: 1.0,
        };
        let now = self.context.current_time();
        self.speaker.apply(
            &[Command::Play {
                sound,
                take,
                bus: mole_audio::Bus::Effects,
                voice,
                start: now,
            }],
            now,
        );
    }
}
