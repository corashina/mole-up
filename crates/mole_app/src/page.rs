#![expect(unsafe_code, reason = "every WebGL call in glow is unsafe")]

use std::{cell::RefCell, rc::Rc};

use glow::HasContext;
use js_sys::{Array, Float32Array};
use mole_audio::{Ear, Scene, Slider, bank};
use mole_audio_web::GameAudio;
use mole_core::{AutoResolution, FixedStep};
use wasm_bindgen::{convert::FromWasmAbi, prelude::*};
use web_sys::{
    Document, Event, EventTarget, HtmlCanvasElement, HtmlElement, MessageEvent,
    WebGl2RenderingContext, Window, Worker, WorkerOptions, WorkerType,
};

use crate::Controls;
use crate::menus::{Menus, Request, Situation};

const STEPS_PER_SECOND: u32 = 60;
const MAX_STEPS_PER_FRAME: u32 = 4;
/// Drawing time grows with the number of pixels. On a sharper screen the browser enlarges the
/// picture, so a 4K monitor costs no more than this.
const MAX_PIXELS: f64 = 1920.0 * 1200.0;

/// Right after opening, the page is busy making its sounds. Slow frames then say nothing about
/// drawing, and changing the resolution costs a slow frame of its own.
const WARM_UP_MS: f64 = 3000.0;

type FrameCallback = Closure<dyn FnMut(f64)>;

struct Page {
    window: Window,
    canvas: HtmlCanvasElement,
    gl: glow::Context,
    clock: FixedStep,
    resolution: AutoResolution,
    controls: Controls,
    menus: Menus,
    /// How the house stands that is being played.
    situation: Option<Situation>,
    /// Made after the first frame, so it does not delay it. None as well when there is no sound.
    audio: Option<GameAudio>,
    /// The player has clicked or pressed a key. Browsers allow no sound before that.
    may_play_sound: bool,
    last_time_ms: Option<f64>,
    steps_run: u64,
}

thread_local! {
    /// The browser calls in from many events, and each one needs the same page.
    static PAGE: RefCell<Option<Page>> = const { RefCell::new(None) };
}

fn with_page<R>(work: impl FnOnce(&mut Page) -> R) -> Option<R> {
    PAGE.with_borrow_mut(|page| page.as_mut().map(work))
}

#[wasm_bindgen(start)]
fn start() -> Result<(), JsValue> {
    // Without this, a crash shows only "unreachable" and a function number.
    std::panic::set_hook(Box::new(|panic| {
        web_sys::console::error_1(&panic.to_string().into());
    }));

    // The sound worker loads the same file, and a worker has no window.
    let Some(window) = web_sys::window() else {
        return Ok(());
    };
    let document = window.document().ok_or("no document")?;
    let canvas: HtmlCanvasElement = document
        .get_element_by_id("game")
        .ok_or("the page has no #game canvas")?
        .dyn_into()?;
    let context: WebGl2RenderingContext = canvas
        .get_context("webgl2")?
        .ok_or("This browser has no WebGL2, which the game needs.")?
        .dyn_into()?;

    let overlay: HtmlElement = document
        .get_element_by_id("ui")
        .ok_or("the page has no #ui element")?
        .dyn_into()?;

    let page = Page {
        window: window.clone(),
        canvas: canvas.clone(),
        gl: glow::Context::from_webgl2_context(context),
        clock: FixedStep::new(STEPS_PER_SECOND, MAX_STEPS_PER_FRAME),
        resolution: AutoResolution::default(),
        controls: Controls::default(),
        menus: Menus::new(&overlay)?,
        situation: None,
        audio: None,
        may_play_sound: false,
        last_time_ms: None,
        steps_run: 0,
    };
    PAGE.set(Some(page));
    listen_to_player(&window, &document)?;
    start_frames(window)
}

/// Reads for tests and bug reports. It never changes the game.
#[wasm_bindgen]
pub fn game_state() -> String {
    with_page(|page| {
        let intent = page.controls.intent();
        format!(
            r#"{{"steps":{},"forward":{},"right":{},"yaw":{:.4},"pitch":{:.4},"dig":{},"climb":{},"surface":{},"house":{},"paused":{},"scale":{},"sounds":{:.3}}}"#,
            page.steps_run,
            intent.forward,
            intent.right,
            intent.yaw,
            intent.pitch,
            intent.dig,
            intent.climb,
            intent.surface,
            page.menus.in_house(),
            page.menus.is_paused(),
            page.resolution.scale(),
            page.audio.as_ref().map_or(0.0, GameAudio::ready),
        )
    })
    .unwrap_or_default()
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
        with_page(|page| {
            // Fails only when memory runs out. The game goes on without that sound.
            page.audio
                .as_mut()
                .map(|audio| audio.store(number, &samples))
        });
    })?;
    listen(&worker, "error", |_: Event| {
        web_sys::console::warn_1(&"The game could not make its sounds.".into());
    })?;
    // The worker reuses the compiled program, so it does not download or compile it again.
    worker.post_message(&wasm_bindgen::module())
}

fn start_frames(window: Window) -> Result<(), JsValue> {
    // The callback has to own itself to ask for the next frame, hence the shared cell.
    let callback: Rc<RefCell<Option<FrameCallback>>> = Rc::default();
    let next = Rc::clone(&callback);
    let first = window.clone();
    *callback.borrow_mut() = Some(Closure::new(move |time_ms| {
        with_page(|page| page.frame(time_ms));
        if let Some(callback) = next.borrow().as_ref() {
            // This fails only when the page is being closed.
            let _ = request_frame(&window, callback);
        }
    }));
    if let Some(callback) = callback.borrow().as_ref() {
        request_frame(&first, callback)?;
    }
    Ok(())
}

/// The menus read the keys and the mouse themselves. This is only about sound.
fn listen_to_player(window: &Window, document: &Document) -> Result<(), JsValue> {
    for name in ["mousedown", "keydown"] {
        listen(window, name, |_: Event| {
            with_page(Page::allow_sound);
        })?;
    }
    listen(document, "visibilitychange", |_: Event| {
        with_page(|page| page.audio.as_ref().map(GameAudio::pause_when_hidden));
    })
}

/// Listens for as long as the page is open.
fn listen<E: FromWasmAbi + 'static>(
    target: &EventTarget,
    name: &str,
    react: impl FnMut(E) + 'static,
) -> Result<(), JsValue> {
    let callback = Closure::<dyn FnMut(E)>::new(react);
    target.add_event_listener_with_callback(name, callback.as_ref().unchecked_ref())?;
    callback.forget();
    Ok(())
}

fn request_frame(window: &Window, callback: &FrameCallback) -> Result<i32, JsValue> {
    window.request_animation_frame(callback.as_ref().unchecked_ref())
}

impl Page {
    fn frame(&mut self, time_ms: f64) {
        let first_frame = self.last_time_ms.is_none();
        let elapsed_ms = time_ms - self.last_time_ms.unwrap_or(time_ms);
        self.last_time_ms = Some(time_ms);

        if time_ms > WARM_UP_MS {
            self.resolution.frame(elapsed_ms / 1000.0);
        }
        self.follow_menus();
        self.menus.steer(&mut self.controls);
        if !self.menus.is_paused() {
            for _ in 0..self.clock.advance(elapsed_ms / 1000.0) {
                self.steps_run += 1;
            }
        }
        self.fit_canvas();
        self.draw();
        if let Some(situation) = &self.situation {
            self.menus.show(situation, self.controls.intent().yaw);
        }

        if first_frame {
            // The speed test reads this mark as the load time.
            if let Some(performance) = self.window.performance() {
                let _ = performance.mark("mole:first-frame");
            }
            self.start_audio();
        } else {
            self.play_sound((elapsed_ms / 1000.0) as f32);
        }
    }

    fn follow_menus(&mut self) {
        for request in self.menus.take_requests(self.situation.as_ref()) {
            match request {
                Request::Start(number) => {
                    self.situation = Some(Situation::at_start(self.menus.house(number)));
                    self.controls = Controls::default();
                }
                Request::Leave => self.situation = None,
                Request::Settings => self.set_volumes(),
            }
        }
    }

    fn set_volumes(&mut self) {
        let settings = self.menus.settings();
        if let Some(audio) = &mut self.audio {
            for (slider, percent) in [
                (Slider::Master, settings.master_volume),
                (Slider::Music, settings.music_volume),
                (Slider::Effects, settings.effects_volume),
            ] {
                audio
                    .director()
                    .set_volume(slider, f32::from(percent) / 100.0);
            }
        }
    }

    fn start_audio(&mut self) {
        match GameAudio::new(1).and_then(|audio| make_sounds().map(|()| audio)) {
            Ok(audio) => self.audio = Some(audio),
            Err(error) => web_sys::console::warn_2(&"The game has no sound:".into(), &error),
        }
        self.set_volumes();
        if self.may_play_sound {
            self.allow_sound();
        }
    }

    fn allow_sound(&mut self) {
        self.may_play_sound = true;
        if let Some(audio) = &mut self.audio {
            audio.unlock();
        }
    }

    fn play_sound(&mut self, seconds: f32) {
        let Some(audio) = &mut self.audio else {
            return;
        };
        let yaw = self.controls.intent().yaw;
        let ear = Ear {
            right: [yaw.cos(), 0.0, yaw.sin()],
            ..Ear::default()
        };
        let scene = match &self.situation {
            Some(situation) if !self.menus.is_paused() => Scene {
                alertness: situation.alertness,
                stress: situation.strain,
                ..Scene::default()
            },
            _ => Scene {
                menu: true,
                ..Scene::default()
            },
        };
        audio.update(seconds, &ear, &scene);
    }

    fn fit_canvas(&self) {
        let width = f64::from(self.canvas.client_width());
        let height = f64::from(self.canvas.client_height());
        let ratio = self
            .window
            .device_pixel_ratio()
            .min((MAX_PIXELS / (width * height).max(1.0)).sqrt())
            * f64::from(self.resolution.scale());
        let (width, height) = ((width * ratio) as u32, (height * ratio) as u32);
        // Setting the size clears the canvas and reallocates it, so do it only on a change.
        if (self.canvas.width(), self.canvas.height()) != (width, height) {
            self.canvas.set_width(width);
            self.canvas.set_height(height);
        }
    }

    fn draw(&self) {
        // A slow pulse of sky blue, so a frozen loop is visible at a glance.
        let seconds = self.steps_run as f32 / STEPS_PER_SECOND as f32;
        let glow_amount = 0.05 * seconds.sin();
        // SAFETY: the context was made for this canvas and is used only on this thread.
        unsafe {
            self.gl.viewport(
                0,
                0,
                self.canvas.width() as i32,
                self.canvas.height() as i32,
            );
            self.gl
                .clear_color(0.45 + glow_amount, 0.75 + glow_amount, 0.95, 1.0);
            self.gl.clear(glow::COLOR_BUFFER_BIT);
        }
    }
}
