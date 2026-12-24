//! The sound of the page: start-up, volume, and the worker that makes the sounds.

use js_sys::{Array, Float32Array};
use wars_audio::{Director, Ear, Scene, Slider, bank};
use wars_audio_web::GameAudio;
use wars_ui::Settings;
use wasm_bindgen::prelude::*;
use web_sys::{Event, MessageEvent, Worker, WorkerOptions, WorkerType};

use crate::page::{listen, with_page};

#[derive(Default)]
pub struct Speaker {
    /// Made after the first frame, so it does not delay it. None as well when there is no sound.
    audio: Option<GameAudio>,
    /// The player has clicked or pressed a key. Browsers allow no sound before that.
    allowed: bool,
}

impl Speaker {
    /// Call it once, after the first frame.
    pub fn start(&mut self, settings: &Settings) {
        match GameAudio::new(1).and_then(|audio| make_sounds().map(|()| audio)) {
            Ok(audio) => self.audio = Some(audio),
            Err(error) => web_sys::console::warn_2(&"The game has no sound:".into(), &error),
        }
        self.set_volumes(settings);
        if self.allowed {
            self.allow();
        }
    }

    /// The player did something, so the browser lets the page make sound.
    pub fn allow(&mut self) {
        self.allowed = true;
        if let Some(audio) = &mut self.audio {
            audio.unlock();
        }
    }

    pub fn set_volumes(&mut self, settings: &Settings) {
        if let Some(director) = self.director() {
            for (slider, percent) in [
                (Slider::Master, settings.master_volume),
                (Slider::Music, settings.music_volume),
                (Slider::Effects, settings.effects_volume),
            ] {
                director.set_volume(slider, f32::from(percent) / 100.0);
            }
        }
    }

    /// Takes the events that make sound. None without sound.
    pub fn director(&mut self) -> Option<&mut Director> {
        self.audio.as_mut().map(GameAudio::director)
    }

    /// Ends the lasting sounds of a house that the player left.
    pub fn leave_house(&mut self) {
        if let Some(director) = self.director() {
            director.stop_everything();
        }
    }

    pub fn play(&mut self, seconds: f32, ear: &Ear, scene: &Scene) {
        if let Some(audio) = &mut self.audio {
            audio.update(seconds, ear, scene);
        }
    }

    pub fn pause_when_hidden(&self) {
        self.audio.as_ref().map(GameAudio::pause_when_hidden);
    }

    /// Share of the sounds that are made.
    pub fn ready(&self) -> f32 {
        self.audio.as_ref().map_or(0.0, GameAudio::ready)
    }

    fn store(&mut self, number: usize, samples: &Float32Array) {
        // Fails only when memory runs out. The game goes on without that sound.
        self.audio
            .as_mut()
            .map(|audio| audio.store(number, samples));
    }
}

/// For the sound worker: how many sounds there are to make.
#[wasm_bindgen]
pub fn sound_count() -> usize {
    bank::count()
}

/// For the sound worker: the samples of one sound.
#[wasm_bindgen]
pub fn make_sound(number: usize) -> Vec<f32> {
    bank::render(number)
}

/// Makes all sounds in a worker and hands them to the page one by one.
fn make_sounds() -> Result<(), JsValue> {
    let options = WorkerOptions::new();
    options.set_type(WorkerType::Module);
    let worker = Worker::new_with_options("./sound-worker.js", &options)?;
    listen(&worker, "message", |event: MessageEvent| {
        let message: Array = event.data().unchecked_into();
        let number = message.get(0).as_f64().unwrap_or(f64::MAX) as usize;
        let samples: Float32Array = message.get(1).unchecked_into();
        with_page(|page| page.speaker.store(number, &samples));
    })?;
    listen(&worker, "error", |_: Event| {
        web_sys::console::warn_1(&"The game could not make its sounds.".into());
    })?;
    // The worker reuses the compiled program, so it does not download or compile it again.
    worker.post_message(&wasm_bindgen::module())
}
