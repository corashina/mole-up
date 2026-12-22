use std::{cell::RefCell, rc::Rc};

use js_sys::{Array, Float32Array};
use mole_audio::{Ear, Event as Heard, Scene, Slider, bank};
use mole_audio_events::{SoundLink, ear};
use mole_audio_web::GameAudio;
use mole_core::{AutoResolution, FixedStep};
use mole_guards::Mood;
use mole_ui::hud::AlertStage;
use wasm_bindgen::{convert::FromWasmAbi, prelude::*};
use web_sys::{
    Document, Event, EventTarget, HtmlCanvasElement, HtmlElement, MessageEvent,
    WebGl2RenderingContext, Window, Worker, WorkerOptions, WorkerType,
};

use crate::menus::{Menus, Request, Situation};
use crate::{Controls, Intent, Level, View};

const STEPS_PER_SECOND: u32 = 60;
const MAX_STEPS_PER_FRAME: u32 = 4;
/// Drawing time grows with the number of pixels. On a sharper screen the browser enlarges the
/// picture, so a 4K monitor costs no more than this.
const MAX_PIXELS: f64 = 1920.0 * 1200.0;

/// Right after opening, the page is busy making its sounds. Slow frames then say nothing about
/// drawing, and changing the resolution costs a slow frame of its own.
const WARM_UP_MS: f64 = 3000.0;

type FrameCallback = Closure<dyn FnMut(f64)>;

/// The house being played.
struct Playing {
    level: Level,
    sound: SoundLink,
}

struct Page {
    window: Window,
    canvas: HtmlCanvasElement,
    view: View,
    clock: FixedStep,
    resolution: AutoResolution,
    controls: Controls,
    menus: Menus,
    playing: Option<Playing>,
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

    let gl = glow::Context::from_webgl2_context(context);
    let page = Page {
        window: window.clone(),
        canvas: canvas.clone(),
        view: View::new(gl)?,
        clock: FixedStep::new(STEPS_PER_SECOND, MAX_STEPS_PER_FRAME),
        resolution: AutoResolution::default(),
        controls: Controls::default(),
        playing: None,
        menus: Menus::new(&overlay)?,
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
        // Nothing of this without a house, so that a test cannot read an old one by mistake.
        let level = page.playing.as_ref().map_or_else(String::new, |Playing { level, .. }| {
            let mole = level.mole_position();
            let squad = level.guards().squad();
            let guards: Vec<String> = squad
                .guards()
                .map(|guard| format!("[{:.2},{:.2}]", guard.at.x, guard.at.z))
                .collect();
            format!(
                r#","mole":[{:.3},{:.3},{:.3}],"collapsed":{:.4},"strain":{:.3},"moving":{},"won":{},"hits_left":{},"alertness":{:.3},"guards":[{}]"#,
                mole.x,
                mole.y,
                mole.z,
                level.sim().damage_share(),
                level.sim().strain().worst,
                level.sim().moving_bodies(),
                level.won(),
                squad.hits_left(),
                squad.alertness(),
                guards.join(","),
            )
        });
        format!(
            r#"{{"steps":{},"forward":{},"right":{},"yaw":{:.4},"pitch":{:.4},"dig":{},"climb":{},"surface":{},"house":{},"paused":{},"scale":{},"sounds":{:.3},"drawn":{}{level}}}"#,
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
            page.view.ready(),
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
            let intent = self.controls.intent();
            for _ in 0..self.clock.advance(elapsed_ms / 1000.0) {
                self.steps_run += 1;
                self.step(&intent);
            }
        }
        self.fit_canvas();
        self.draw((elapsed_ms / 1000.0) as f32);
        if self.playing.is_some() {
            let situation = self.situation();
            self.menus.show(&situation, self.controls.intent().yaw);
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

    fn step(&mut self, intent: &Intent) {
        let Some(Playing { level, sound }) = &mut self.playing else {
            return;
        };
        let wins = level.step(intent);
        if let Some(audio) = &mut self.audio {
            sound.step(level.sim(), audio.director());
            let guards = level.guards();
            sound.guards(guards.events(), guards.squad().guards(), audio.director());
            if wins {
                audio.director().event(Heard::HouseDown);
            }
        }
    }

    /// What the displays show.
    fn situation(&self) -> Situation {
        self.playing
            .as_ref()
            .map_or_else(Situation::default, |Playing { level, .. }| {
                let squad = level.guards().squad();
                Situation {
                    mole: level.mole_position().to_array(),
                    collapsed: level.sim().damage_share(),
                    strain: level.sim().strain().worst,
                    hits_left: squad.hits_left() as u8,
                    alertness: squad.alertness(),
                    stage: stage(squad.mood()),
                }
            })
    }

    fn follow_menus(&mut self) {
        let situation = self.situation();
        for request in self.menus.take_requests(&situation) {
            match request {
                Request::Start(number) => self.start_house(number),
                Request::Leave => self.playing = None,
                Request::Settings => self.set_volumes(),
            }
        }
    }

    /// Builds a house afresh and looks at it.
    fn start_house(&mut self, number: usize) {
        let house = self.menus.house(number);
        let mut level = Level::new(house, self.menus.rules(), self.steps_run);
        let [x, z] = house.start;
        self.controls = Controls::default();
        self.controls.turn([(-x).atan2(z), 0.0]);
        report(self.view.load(house, &mut level));
        self.playing = Some(Playing {
            sound: SoundLink::new(level.sim()),
            level,
        });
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
        let (listener, mut scene) = match &self.playing {
            Some(Playing { level, sound }) => {
                let yaw = self.controls.intent().yaw;
                let sim = level.sim();
                (
                    ear(sim.mole().eye(), yaw),
                    sound.scene(sim, level.guards().squad().alertness()),
                )
            }
            None => (Ear::default(), Scene::default()),
        };
        scene.menu = self.playing.is_none() || self.menus.is_paused();
        audio.update(seconds, &listener, &scene);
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

    fn draw(&mut self, seconds: f32) {
        let size = (self.canvas.width(), self.canvas.height());
        let Some(Playing { level, .. }) = &mut self.playing else {
            // The title hides the canvas, so draw only as long as that loads shaders and models.
            if !self.view.ready() {
                report(self.view.prepare(size));
            }
            return;
        };
        let intent = self.controls.intent();
        // A paused world keeps its dust in the air.
        let seconds = if self.menus.is_paused() { 0.0 } else { seconds };
        let dig = f32::from(u8::from(intent.dig));
        let look = [intent.yaw, intent.pitch];
        let blend = self.clock.blend();
        report(self.view.frame(level, look, blend, size, seconds, dig));
    }
}

fn stage(mood: Mood) -> AlertStage {
    match mood {
        Mood::Calm => AlertStage::Calm,
        Mood::Curious => AlertStage::Curious,
        Mood::Alert => AlertStage::Alert,
        Mood::Hunting => AlertStage::Hunting,
    }
}

/// The game goes on after a drawing error, because the next frame may work again.
fn report(drawn: Result<(), String>) {
    if let Err(error) = drawn {
        web_sys::console::error_1(&error.into());
    }
}
