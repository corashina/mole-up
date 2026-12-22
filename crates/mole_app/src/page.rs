//! The browser side: start-up, the frame loop and what a frame does.

use std::{cell::RefCell, rc::Rc};

use mole_audio::{Ear, Scene};
use mole_core::{AutoResolution, FixedStep};
use wasm_bindgen::{convert::FromWasmAbi, prelude::*};
use web_sys::{
    Document, Event, EventTarget, HtmlCanvasElement, HtmlElement, WebGl2RenderingContext, Window,
};

use crate::menus::{Menus, Request};
use crate::speaker::Speaker;
use crate::view::Moment;
use crate::{Controls, Loading, Playing, Progress, Situation, View};

const STEPS_PER_SECOND: u32 = 60;
const MAX_STEPS_PER_FRAME: u32 = 4;
/// Drawing time grows with the number of pixels. On a sharper screen the browser enlarges the
/// picture, so a 4K monitor costs no more than this.
const MAX_PIXELS: f64 = 1920.0 * 1200.0;

/// Right after opening, the page is busy making its sounds. Slow frames then say nothing about
/// drawing, and changing the resolution costs a slow frame of its own.
const WARM_UP_MS: f64 = 3000.0;

/// While a house loads, a frame starts no more work after this. A single part can still take longer.
const LOAD_MS: f64 = 10.0;
/// The simulation gets this much of each frame, which leaves enough for 30 FPS. A PC that needs more
/// shows a large fall in slow motion. Catching up instead would make each frame slower still.
const STEPS_MS: f64 = 26.0;

type FrameCallback = Closure<dyn FnMut(f64)>;

/// Everything on the page. The files next to this one read it through [`with_page`].
pub(crate) struct Page {
    pub window: Window,
    pub canvas: HtmlCanvasElement,
    pub view: View,
    pub clock: FixedStep,
    pub resolution: AutoResolution,
    pub controls: Controls,
    pub menus: Menus,
    pub playing: Option<Box<Playing>>,
    /// The house being built or played, as its place in the campaign.
    pub house: usize,
    /// Set until the house can be seen.
    pub loading: Option<Loading>,
    pub speaker: Speaker,
    pub last_time_ms: Option<f64>,
    /// How long the simulation took in the last frame.
    pub steps_ms: f64,
    pub steps_run: u64,
}

thread_local! {
    /// The browser calls in from many events, and each one needs the same page.
    static PAGE: RefCell<Option<Page>> = const { RefCell::new(None) };
}

pub(crate) fn with_page<R>(work: impl FnOnce(&mut Page) -> R) -> Option<R> {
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
        .get_context_with_context_options("webgl2", &context_options()?)?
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
        house: 0,
        loading: None,
        menus: Menus::new(&overlay)?,
        speaker: Speaker::default(),
        last_time_ms: None,
        steps_ms: 0.0,
        steps_run: 0,
    };
    PAGE.set(Some(page));
    listen_to_player(&window, &document)?;
    start_frames(window)
}

/// The page behind the picture never shows through, so the browser need not mix the two. Laptops with
/// two graphics cards should use the fast one.
fn context_options() -> Result<JsValue, JsValue> {
    let options = js_sys::Object::new();
    js_sys::Reflect::set(&options, &"alpha".into(), &false.into())?;
    js_sys::Reflect::set(
        &options,
        &"powerPreference".into(),
        &"high-performance".into(),
    )?;
    Ok(options.into())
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
            with_page(|page| page.speaker.allow());
        })?;
    }
    listen(document, "visibilitychange", |_: Event| {
        with_page(|page| page.speaker.pause_when_hidden());
    })
}

/// Listens for as long as the page is open.
pub(crate) fn listen<E: FromWasmAbi + 'static>(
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

        if time_ms > WARM_UP_MS && self.loading.is_none() {
            self.resolution
                .frame(elapsed_ms / 1000.0, self.steps_ms / 1000.0);
        }
        self.follow_menus();
        self.menus.steer(&mut self.controls);
        self.steps_ms = 0.0;
        if self.loading.is_some() {
            self.load();
        } else if !self.menus.is_paused() {
            if let Some(playing) = &mut self.playing {
                self.menus.use_equipment(&mut playing.level);
            }
            self.run_steps(elapsed_ms / 1000.0 * f64::from(self.pace()));
        }
        self.fit_canvas();
        self.draw((elapsed_ms / 1000.0) as f32);
        self.finish_loading();
        if let Some(playing) = &self.playing {
            let yaw = self.controls.intent().yaw;
            let kit = playing.level.gear().kit();
            self.menus.show(&playing.situation(), yaw, kit);
            self.show_help();
        }

        if first_frame {
            // The speed test reads this mark as the load time.
            if let Some(performance) = self.window.performance() {
                let _ = performance.mark("mole:first-frame");
            }
            self.speaker.start(&self.menus.settings());
        } else {
            self.play_sound((elapsed_ms / 1000.0) as f32);
        }
    }

    fn now(&self) -> f64 {
        self.window.performance().map_or(0.0, |clock| clock.now())
    }

    fn run_steps(&mut self, seconds: f64) {
        let start = self.now();
        let mut before = start;
        for _ in 0..self.clock.advance(seconds) {
            self.steps_run += 1;
            self.step();
            let now = self.now();
            self.steps_ms = now - start;
            // Leave the rest out if another step like this one would take too long.
            if self.steps_ms + (now - before) > STEPS_MS {
                break;
            }
            before = now;
        }
    }

    fn step(&mut self) {
        if let Some(playing) = &mut self.playing {
            playing.step(&mut self.controls, self.speaker.director());
        }
    }

    /// Speed of the world, where 1 is normal.
    fn pace(&self) -> f32 {
        let feel = self.playing.as_ref().map(|p| p.handling.feel());
        feel.map_or(1.0, |feel| feel.pace())
    }

    fn situation(&self) -> Situation {
        self.playing
            .as_ref()
            .map_or_else(Situation::default, |playing| playing.situation())
    }

    fn show_help(&mut self) {
        let Some(playing) = &mut self.playing else {
            return;
        };
        if let Some(lessons) = playing.guide.take_learnt() {
            self.menus.learnt(lessons);
        }
        let yaw = self.controls.intent().yaw;
        self.menus.show_guide(&playing.help(yaw));
    }

    fn follow_menus(&mut self) {
        let situation = self.situation();
        for request in self.menus.take_requests(&situation) {
            match request {
                Request::Start(number) => self.start_house(number),
                Request::Leave => {
                    self.playing = None;
                    self.loading = None;
                    self.menus.show_loading(None);
                    self.speaker.leave_house();
                }
                Request::Settings => self.speaker.set_volumes(&self.menus.settings()),
            }
        }
    }

    /// Starts to build a house afresh, behind a sign.
    fn start_house(&mut self, number: usize) {
        let old = self.playing.take().filter(|_| number == self.house);
        self.house = number;
        self.speaker.leave_house();
        self.loading = Some(Loading::new(
            old.map(|playing| playing.level.into_sim()),
            self.menus.kit(self.menus.house(number)),
            self.steps_run,
            self.menus.lessons(),
        ));
        self.menus.show_loading(Some(number));
    }

    /// Builds as much of the house as fits into this frame.
    fn load(&mut self) {
        let Some(loading) = &mut self.loading else {
            return;
        };
        let house = self.menus.house(self.house);
        let clock = self.window.performance();
        let now = || clock.as_ref().map_or(f64::MAX, web_sys::Performance::now);
        let end = now() + LOAD_MS;
        loop {
            match loading.step(house, self.menus.rules(), &mut self.view) {
                Ok(Progress::More) => {}
                Ok(Progress::Wait) => return,
                Ok(Progress::Ready(playing)) => {
                    let [x, z] = house.start;
                    self.controls = Controls::default();
                    self.controls.turn([(-x).atan2(z), 0.0]);
                    self.playing = Some(playing);
                    return;
                }
                Err(error) => report(Err(error)),
            }
            if now() >= end {
                return;
            }
        }
    }

    /// Takes the sign away once the picture behind it is complete.
    fn finish_loading(&mut self) {
        let drawing = self.loading.as_ref().is_some_and(Loading::only_draws);
        if drawing && self.view.ready() {
            self.loading = None;
            self.menus.forget_equipment();
            self.menus.show_loading(None);
            if let Some(performance) = self.window.performance() {
                let _ = performance.mark("mole:house-ready");
            }
        }
    }

    /// Whether the player is in a house and can see it.
    pub fn house_is_ready(&self) -> bool {
        self.menus.in_house() && self.loading.is_none()
    }

    fn play_sound(&mut self, seconds: f32) {
        let (ear, mut scene) = match &self.playing {
            Some(playing) => playing.sound(self.controls.intent().yaw),
            None => (Ear::default(), Scene::default()),
        };
        scene.menu = self.playing.is_none() || self.menus.is_paused();
        self.speaker.play(seconds, &ear, &scene);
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
        let Some(playing) = &mut self.playing else {
            // The title hides the canvas, so draw only as long as that loads shaders and models. A
            // house that loads does so itself.
            if self.loading.is_none() && !self.view.ready() {
                report(self.view.prepare(size));
            }
            return;
        };
        let intent = self.controls.intent();
        // A paused world keeps its dust in the air.
        let seconds = if self.menus.is_paused() { 0.0 } else { seconds };
        let Playing {
            level, handling, ..
        } = &mut **playing;
        let feel = handling.feel_mut();
        feel.frame(seconds);
        let moment = Moment {
            size,
            look: [intent.yaw, intent.pitch],
            blend: self.clock.blend(),
            seconds: seconds * feel.pace(),
            sway: feel.sway(self.menus.settings().reduce_shake),
            paws: feel.paws(),
        };
        report(self.view.frame(level, &moment));
    }
}

/// The game goes on after a drawing error, because the next frame may work again.
fn report(drawn: Result<(), String>) {
    if let Err(error) = drawn {
        web_sys::console::error_1(&error.into());
    }
}
