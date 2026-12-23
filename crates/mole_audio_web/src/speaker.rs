use std::collections::HashMap;

use js_sys::Float32Array;
use mole_audio::bank::{self, Item};
use mole_audio::dsp::SAMPLE_RATE;
use mole_audio::music::{Instrument, Layer};
use mole_audio::{Bus, Command, LoopId, Sound, Voice};
use wasm_bindgen::prelude::*;
use web_sys::{
    AudioBuffer, AudioBufferSourceNode, AudioNode, AudioParam, AudioScheduledSourceNode,
    BaseAudioContext, BiquadFilterNode, BiquadFilterType, GainNode, StereoPannerNode,
};

/// A filter above this changes nothing that can be heard, so it is left out.
const OPEN: f32 = 12_000.0;
/// Time constant for steering running loops, short enough to follow and long enough not to click.
const GLIDE: f64 = 0.05;

struct Running {
    source: AudioBufferSourceNode,
    filter: BiquadFilterNode,
    gain: GainNode,
    pan: StereoPannerNode,
}

struct Buses {
    master: GainNode,
    music: GainNode,
    duck: GainNode,
    effects: GainNode,
    interface: GainNode,
    layers: Vec<GainNode>,
}

/// Holds the generated sounds and the mixing desk of one audio context.
pub struct Speaker {
    context: BaseAudioContext,
    buses: Buses,
    sounds: Vec<Vec<Option<AudioBuffer>>>,
    instruments: Vec<Option<AudioBuffer>>,
    loops: HashMap<u32, Running>,
    /// Loops that should run, but whose sound does not exist yet.
    waiting: HashMap<u32, (Sound, Voice)>,
    made: usize,
    /// Every item before this one is stored.
    next: usize,
}

impl Speaker {
    /// Builds the mixing desk. No sound exists until [`Self::store`] or [`Self::make_next`]
    /// has added it.
    ///
    /// # Errors
    /// Fails if the browser refuses to create audio nodes.
    pub fn new(context: BaseAudioContext) -> Result<Self, JsValue> {
        // Catches the loudest moments of a collapse. Everything else stays below it.
        let limiter = context.create_dynamics_compressor()?;
        limiter.threshold().set_value(-7.0);
        limiter.knee().set_value(4.0);
        limiter.ratio().set_value(20.0);
        limiter.attack().set_value(0.002);
        limiter.release().set_value(0.18);
        // The browser turns a compressor's output up by itself. This takes that back.
        let trim = context.create_gain()?;
        trim.gain().set_value(0.85);
        limiter
            .connect_with_audio_node(&trim)?
            .connect_with_audio_node(&context.destination())?;

        let master = gain_into(&context, &limiter)?;
        let music = gain_into(&context, &master)?;
        let duck = gain_into(&context, &music)?;
        let effects = gain_into(&context, &master)?;
        let interface = gain_into(&context, &master)?;
        let layers = Layer::ALL
            .iter()
            .map(|_| {
                let layer = gain_into(&context, &duck)?;
                layer.gain().set_value(0.0);
                Ok(layer)
            })
            .collect::<Result<_, JsValue>>()?;
        Ok(Self {
            context,
            buses: Buses {
                master,
                music,
                duck,
                effects,
                interface,
                layers,
            },
            sounds: Sound::ALL
                .iter()
                .map(|s| vec![None; usize::from(s.spec().takes)])
                .collect(),
            instruments: vec![None; Instrument::ALL.len()],
            loops: HashMap::new(),
            waiting: HashMap::new(),
            made: 0,
            next: 0,
        })
    }

    /// Number of buffers stored so far, out of [`bank::count`].
    #[must_use]
    pub fn made(&self) -> usize {
        self.made
    }

    /// Bytes of memory the finished sounds take up.
    #[must_use]
    pub fn bytes(&self) -> usize {
        self.sounds
            .iter()
            .flatten()
            .chain(&self.instruments)
            .flatten()
            .map(|b| b.length() as usize * 4)
            .sum()
    }

    /// Generates one more buffer right here. Returns false once all of them exist.
    ///
    /// One buffer can take many milliseconds. In the game, let a worker call [`bank::render`] and
    /// hand the result to [`Self::store`].
    ///
    /// # Errors
    /// Fails if the browser is out of memory.
    pub fn make_next(&mut self) -> Result<bool, JsValue> {
        while bank::item(self.next).is_some_and(|item| self.slot(item).is_some()) {
            self.next += 1;
        }
        if self.next >= bank::count() {
            return Ok(false);
        }
        let samples = bank::render(self.next);
        self.store(self.next, &Float32Array::from(samples.as_slice()))?;
        Ok(true)
    }

    /// Stores the samples of item number `n` from [`bank::render`]. The order does not matter, and
    /// an unknown or repeated number is ignored.
    ///
    /// # Errors
    /// Fails if the browser is out of memory.
    pub fn store(&mut self, n: usize, samples: &Float32Array) -> Result<(), JsValue> {
        let Some(item) = bank::item(n) else {
            return Ok(());
        };
        if samples.length() == 0 || self.slot(item).is_some() {
            return Ok(());
        }
        let buffer = self
            .context
            .create_buffer(1, samples.length(), SAMPLE_RATE as f32)?;
        buffer.copy_to_channel_with_f32_array(samples, 0)?;
        *self.slot(item) = Some(buffer);
        self.made += 1;
        if let Item::Sound(sound, _) = item {
            self.start_waiting(sound)?;
        }
        Ok(())
    }

    fn slot(&mut self, item: Item) -> &mut Option<AudioBuffer> {
        match item {
            Item::Sound(sound, take) => &mut self.sounds[sound as usize][usize::from(take)],
            Item::Instrument(instrument) => &mut self.instruments[instrument as usize],
        }
    }

    /// Starts the loops that were asked for before their sound existed.
    fn start_waiting(&mut self, sound: Sound) -> Result<(), JsValue> {
        let now = self.context.current_time();
        let ready: Vec<(u32, Voice)> = self
            .waiting
            .iter()
            .filter(|(_, (wanted, _))| *wanted == sound)
            .map(|(&id, &(_, voice))| (id, voice))
            .collect();
        for (id, voice) in ready {
            self.waiting.remove(&id);
            self.start_loop(id, sound, voice, now)?;
        }
        Ok(())
    }

    /// The generated samples of a sound, if it is ready.
    #[must_use]
    pub fn buffer(&self, sound: Sound, take: usize) -> Option<&AudioBuffer> {
        self.sounds[sound as usize].get(take)?.as_ref()
    }

    /// This version of a sound, or any other one while this one is still being made.
    fn any_buffer(&self, sound: Sound, take: u8) -> Option<&AudioBuffer> {
        self.buffer(sound, usize::from(take))
            .or_else(|| self.sounds[sound as usize].iter().flatten().next())
    }

    /// Carries out commands that were decided at time `now` on the audio clock.
    ///
    /// A sound that is not generated yet is skipped: a missing thud is better than a late one. A
    /// loop starts as soon as its sound is ready.
    pub fn apply(&mut self, commands: &[Command], now: f64) {
        for command in commands {
            // Fails only if the context is closed, and then there is nothing left to hear.
            let _ = self.carry_out(command, now);
        }
    }

    fn carry_out(&mut self, command: &Command, now: f64) -> Result<(), JsValue> {
        match *command {
            Command::Play {
                sound,
                take,
                bus,
                voice,
                start,
            } => {
                let Some(buffer) = self.any_buffer(sound, take) else {
                    return Ok(());
                };
                let source = self.context.create_buffer_source()?;
                source.set_buffer(Some(buffer));
                source.playback_rate().set_value(voice.rate);
                let mut end: AudioNode = source.clone().into();
                if voice.cutoff < OPEN {
                    let filter = self.filter(voice.cutoff)?;
                    end = end.connect_with_audio_node(&filter)?;
                }
                self.finish(&end, voice.gain, voice.pan, self.bus(bus))?;
                source.start_with_when(start.max(now))?;
            }
            Command::Note {
                instrument,
                layer,
                gain,
                pan,
                rate,
                start,
            } => {
                let Some(buffer) = &self.instruments[instrument as usize] else {
                    return Ok(());
                };
                let source = self.context.create_buffer_source()?;
                source.set_buffer(Some(buffer));
                source.playback_rate().set_value(rate);
                let target = layer.map_or(&self.buses.music, |l| &self.buses.layers[l.index()]);
                self.finish(&source, gain, pan, target)?;
                source.start_with_when(start.max(now))?;
            }
            Command::Loop {
                id: LoopId(id),
                sound,
                voice,
            } => {
                if let Some(running) = self.loops.get(&id) {
                    glide(&running.gain.gain(), voice.gain, now, GLIDE)?;
                    glide(&running.pan.pan(), voice.pan, now, GLIDE)?;
                    glide(&running.source.playback_rate(), voice.rate, now, GLIDE)?;
                    glide(
                        &running.filter.frequency(),
                        voice.cutoff.min(OPEN),
                        now,
                        GLIDE,
                    )?;
                } else {
                    self.start_loop(id, sound, voice, now)?;
                }
            }
            Command::LoopStop { id: LoopId(id) } => {
                self.waiting.remove(&id);
                if let Some(running) = self.loops.remove(&id) {
                    glide(&running.gain.gain(), 0.0, now, GLIDE)?;
                    // Ten time constants later nothing is left to hear.
                    AsRef::<AudioScheduledSourceNode>::as_ref(&running.source)
                        .stop_with_when(now + 10.0 * GLIDE)?;
                }
            }
            Command::LayerGain {
                layer,
                gain,
                seconds,
            } => {
                glide(
                    &self.buses.layers[layer.index()].gain(),
                    gain,
                    now,
                    f64::from(seconds) / 3.0,
                )?;
            }
            Command::BusGain { bus, gain, seconds } => {
                glide(&self.bus(bus).gain(), gain, now, f64::from(seconds) / 3.0)?;
            }
        }
        Ok(())
    }

    fn start_loop(&mut self, id: u32, sound: Sound, voice: Voice, now: f64) -> Result<(), JsValue> {
        let Some(buffer) = self.any_buffer(sound, 0) else {
            self.waiting.insert(id, (sound, voice));
            return Ok(());
        };
        let source = self.context.create_buffer_source()?;
        source.set_buffer(Some(buffer));
        source.set_loop(true);
        source.playback_rate().set_value(voice.rate);
        let filter = self.filter(voice.cutoff.min(OPEN))?;
        source.connect_with_audio_node(&filter)?;
        let (gain, pan) = self.finish(&filter, 0.0, voice.pan, &self.buses.effects)?;
        glide(&gain.gain(), voice.gain, now, GLIDE)?;
        source.start_with_when(now)?;
        self.loops.insert(
            id,
            Running {
                source,
                filter,
                gain,
                pan,
            },
        );
        Ok(())
    }

    /// Stops every loop at once.
    pub fn silence_loops(&mut self, now: f64) {
        self.waiting.clear();
        let ids: Vec<u32> = self.loops.keys().copied().collect();
        let stops: Vec<Command> = ids
            .into_iter()
            .map(|id| Command::LoopStop { id: LoopId(id) })
            .collect();
        self.apply(&stops, now);
    }

    fn filter(&self, cutoff: f32) -> Result<BiquadFilterNode, JsValue> {
        let filter = self.context.create_biquad_filter()?;
        filter.set_type(BiquadFilterType::Lowpass);
        filter.frequency().set_value(cutoff);
        filter.q().set_value(0.0);
        Ok(filter)
    }

    fn finish(
        &self,
        from: &AudioNode,
        gain: f32,
        pan: f32,
        into: &GainNode,
    ) -> Result<(GainNode, StereoPannerNode), JsValue> {
        let volume = self.context.create_gain()?;
        volume.gain().set_value(gain);
        let panner = self.context.create_stereo_panner()?;
        panner.pan().set_value(pan);
        from.connect_with_audio_node(&volume)?
            .connect_with_audio_node(&panner)?
            .connect_with_audio_node(into)?;
        Ok((volume, panner))
    }

    fn bus(&self, bus: Bus) -> &GainNode {
        match bus {
            Bus::Master => &self.buses.master,
            Bus::Music => &self.buses.music,
            Bus::Duck => &self.buses.duck,
            Bus::Effects => &self.buses.effects,
            Bus::Interface => &self.buses.interface,
        }
    }
}

fn gain_into(context: &BaseAudioContext, target: &AudioNode) -> Result<GainNode, JsValue> {
    let gain = context.create_gain()?;
    gain.connect_with_audio_node(target)?;
    Ok(gain)
}

/// Moves a setting smoothly. `time` is how long most of the change takes.
fn glide(param: &AudioParam, value: f32, now: f64, time: f64) -> Result<(), JsValue> {
    param
        .set_target_at_time(value, now, time.max(0.004))
        .map(|_| ())
}
