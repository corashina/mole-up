#![expect(unsafe_code, reason = "every WebGL call in glow is unsafe")]

use std::{cell::RefCell, rc::Rc};

use glow::HasContext;
use js_sys::{Array, Float32Array};
use mole_audio::bank;
use mole_audio_web::GameAudio;
use mole_core::{AutoResolution, FixedStep};
use wasm_bindgen::{convert::FromWasmAbi, prelude::*};
use web_sys::{
    Document, Event, EventTarget, HtmlCanvasElement, KeyboardEvent, MessageEvent, MouseEvent,
    WebGl2RenderingContext, Window, Worker, WorkerOptions, WorkerType,
};

use crate::{Controls, Level};

const STEPS_PER_SECOND: u32 = 60;
const MAX_STEPS_PER_FRAME: u32 = 4;
/// Drawing time grows with the number of pixels. On a sharper screen the browser enlarges the
/// picture, so a 4K monitor costs no more than this.
const MAX_PIXELS: f64 = 1920.0 * 1200.0;

type FrameCallback = Closure<dyn FnMut(f64)>;

struct Page {
    window: Window,
    canvas: HtmlCanvasElement,
    gl: glow::Context,
    clock: FixedStep,
    resolution: AutoResolution,
    controls: Controls,
    level: Level,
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

    let campaign = mole_levels::campaign().map_err(|error| error.to_string())?;
    let house = &campaign.houses[chosen_house(&window)?.min(campaign.houses.len() - 1)];

    let page = Page {
        window: window.clone(),
        canvas: canvas.clone(),
        gl: glow::Context::from_webgl2_context(context),
        clock: FixedStep::new(STEPS_PER_SECOND, MAX_STEPS_PER_FRAME),
        resolution: AutoResolution::default(),
        controls: Controls::default(),
        level: Level::new(house, &campaign.rules),
        audio: None,
        may_play_sound: false,
        last_time_ms: None,
        steps_run: 0,
    };
    PAGE.set(Some(page));
    listen_to_player(&window, &document, &canvas)?;
    start_frames(window)
}

/// The address can name a house, such as `?house=10`, for tests and until there is a menu.
fn chosen_house(window: &Window) -> Result<usize, JsValue> {
    let search = window.location().search()?;
    let number = search
        .strip_prefix("?house=")
        .and_then(|number| number.parse::<usize>().ok());
    Ok(number.map_or(0, |number| number.saturating_sub(1)))
}

/// Reads for tests and bug reports. It never changes the game.
#[wasm_bindgen]
pub fn game_state() -> String {
    with_page(|page| {
        let intent = page.controls.intent();
        let mole = page.level.mole_position();
        format!(
            r#"{{"steps":{},"forward":{},"right":{},"yaw":{:.4},"pitch":{:.4},"dig":{},"surface":{},"scale":{},"sounds":{:.3},"mole":[{:.3},{:.3},{:.3}],"damage":{:.4},"strain":{:.3},"won":{}}}"#,
            page.steps_run,
            intent.forward,
            intent.right,
            intent.yaw,
            intent.pitch,
            intent.dig,
            intent.surface,
            page.resolution.scale(),
            page.audio.as_ref().map_or(0.0, GameAudio::ready),
            mole.x,
            mole.y,
            mole.z,
            page.level.sim().damage_share(),
            page.level.sim().strain().worst,
            page.level.won(),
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

fn listen_to_player(
    window: &Window,
    document: &Document,
    canvas: &HtmlCanvasElement,
) -> Result<(), JsValue> {
    let captured = {
        let document = document.clone();
        move || document.pointer_lock_element().is_some()
    };

    listen(canvas, "mousedown", {
        let captured = captured.clone();
        let canvas = canvas.clone();
        move |event: MouseEvent| {
            with_page(Page::allow_sound);
            if captured() {
                if event.button() == 0 {
                    with_page(|page| page.controls.mouse_button(true));
                }
            } else {
                // The first click only captures the mouse, so it does not dig by accident.
                canvas.request_pointer_lock();
            }
        }
    })?;
    listen(window, "mouseup", |event: MouseEvent| {
        if event.button() == 0 {
            with_page(|page| page.controls.mouse_button(false));
        }
    })?;
    listen(window, "mousemove", {
        let captured = captured.clone();
        move |event: MouseEvent| {
            if captured() {
                let (right, down) = (event.movement_x() as f32, event.movement_y() as f32);
                with_page(|page| page.controls.mouse_moved(right, down));
            }
        }
    })?;
    listen(document, "pointerlockchange", move |_: Event| {
        if !captured() {
            with_page(|page| page.controls.release_all());
        }
    })?;
    listen(window, "blur", |_: Event| {
        with_page(|page| page.controls.release_all());
    })?;
    listen(document, "visibilitychange", |_: Event| {
        with_page(|page| page.audio.as_ref().map(GameAudio::pause_when_hidden));
    })?;
    listen(window, "keydown", |event: KeyboardEvent| {
        // Leave browser shortcuts such as Ctrl+W and Ctrl+S alone.
        if event.ctrl_key() || event.alt_key() || event.meta_key() {
            return;
        }
        with_page(Page::allow_sound);
        if with_page(|page| page.controls.key_down(&event.code(), event.repeat())) == Some(true) {
            event.prevent_default();
        }
    })?;
    listen(window, "keyup", |event: KeyboardEvent| {
        with_page(|page| page.controls.key_up(&event.code()));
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

        self.resolution.frame(elapsed_ms / 1000.0);
        let intent = self.controls.intent();
        for _ in 0..self.clock.advance(elapsed_ms / 1000.0) {
            self.level.step(&intent);
            self.steps_run += 1;
        }
        self.fit_canvas();
        self.draw();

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

    fn start_audio(&mut self) {
        match GameAudio::new(1).and_then(|audio| make_sounds().map(|()| audio)) {
            Ok(audio) => self.audio = Some(audio),
            Err(error) => web_sys::console::warn_2(&"The game has no sound:".into(), &error),
        }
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
        let heard = self.level.take_heard();
        let Some(audio) = &mut self.audio else {
            return;
        };
        for event in heard {
            audio.director().event(event);
        }
        let ear = self.level.ear(self.controls.intent().yaw);
        audio.update(seconds, &ear, &self.level.scene());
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
