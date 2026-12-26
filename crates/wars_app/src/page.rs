//! The browser side: start-up, the frame loop and what a frame does.

use std::{cell::RefCell, rc::Rc};

use wars_audio::{Ear, Scene};
use wars_core::{AutoResolution, FixedStep, Owner};
use wars_sim::Sim;
use wars_tools::{Kit, Tool};
use wars_ui::screens::Pick;
use wasm_bindgen::{convert::FromWasmAbi, prelude::*};
use web_sys::{
    Document, Event, EventTarget, HtmlCanvasElement, HtmlElement, WebGl2RenderingContext,
    WebGlContextAttributes, WebGlPowerPreference, Window,
};

use crate::menus::{Menus, Request};
use crate::speaker::Speaker;
use crate::view::Moment;
use crate::{Controls, Loading, Playing, Progress, Start, View};

const STEPS_PER_SECOND: u32 = 60;
const MAX_STEPS_PER_FRAME: u32 = 4;
/// Drawing time grows with the number of pixels. On a sharper screen the browser enlarges the
/// picture, so a 4K monitor costs no more than this.
const MAX_PIXELS: f64 = 1920.0 * 1200.0;
const FRAMES_PER_MEASURE: u32 = 30;

/// Right after opening, the page is busy making its sounds. Slow frames then say nothing about
/// drawing, and changing the resolution costs a slow frame of its own.
const WARM_UP_MS: f64 = 3000.0;

/// While a fight loads, a frame starts no more work after this. A single part can still take longer.
const LOAD_MS: f64 = 10.0;
/// The same while the player still looks at a menu, which has to stay fluid.
const LOAD_AHEAD_MS: f64 = 4.0;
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
    /// The houses being built or played, as its place in the campaign.
    pub house: usize,
    /// Set until the fight can be seen.
    pub loading: Option<Loading>,
    /// The fight that the player looks at in a menu, or will most likely pick, gets ready before they
    /// start it. With its place in the campaign, and that of the house whose sky it has.
    pub ahead: Option<([usize; 2], Loading)>,
    /// The last fight that the player left, for the same reason.
    pub left: Option<(usize, Sim)>,
    pub speaker: Speaker,
    pub last_time_ms: Option<f64>,
    /// Size of the last picture, if the world stood still in it.
    pub still_picture: Option<(u32, u32)>,
    /// Width and height of the canvas on the page, and the frames until that is measured again.
    shown: [f64; 2],
    measure_in: u32,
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
    // Otherwise the page behind the canvas shines through every cloud of dust.
    let options = WebGlContextAttributes::new();
    options.set_alpha(false);
    // Laptops with two graphics cards should use the fast one.
    options.set_power_preference(WebGlPowerPreference::HighPerformance);
    let context: WebGl2RenderingContext = canvas
        .get_context_with_context_options("webgl2", &options)?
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
        ahead: None,
        left: None,
        menus: Menus::new(&overlay)?,
        speaker: Speaker::default(),
        last_time_ms: None,
        still_picture: None,
        shown: [0.0; 2],
        measure_in: 0,
        steps_ms: 0.0,
        steps_run: 0,
    };
    PAGE.set(Some(page));
    listen_to_player(&window, &document)?;
    listen(&window, "resize", |_: Event| {
        with_page(|page| page.measure_in = 0);
    })?;
    start_frames(window)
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

        // Frames of a paused fight draw nothing, so they say nothing about drawing.
        if time_ms > WARM_UP_MS
            && self.loading.is_none()
            && self.ahead.is_none()
            && self.still_picture.is_none()
        {
            self.resolution
                .frame(elapsed_ms / 1000.0, self.steps_ms / 1000.0);
        }
        self.follow_menus();
        let kit = self.playing.as_ref().map_or(Kit::new([]), |playing| {
            *playing.fight.tools().kit(Owner::You)
        });
        let stands = self.menus.steer(&mut self.controls, &kit);
        if let (Some(item), Some(playing)) = (stands, &mut self.playing) {
            playing.lead.choose(Pick::Tool(Tool::Item(item)));
        }
        self.steps_ms = 0.0;
        if self.loading.is_some() {
            self.load();
        } else if let Some(number) = self.menus.looks_at().or_else(|| self.likely_next()) {
            self.load_ahead(number);
        } else if !self.menus.is_paused() {
            if let Some(playing) = &mut self.playing
                && self.menus.wants_home()
            {
                playing.go_home();
            }
            if let Some(playing) = &mut self.playing {
                for who in self.menus.asks() {
                    playing.ask(who, &self.controls.intent());
                }
            }
            self.run_steps(elapsed_ms / 1000.0 * f64::from(self.pace()));
        }
        self.fit_canvas();
        self.draw((elapsed_ms / 1000.0) as f32);
        self.finish_loading();
        if let Some(playing) = &mut self.playing {
            self.menus.show(playing, &self.controls);
            self.show_help();
        }

        if first_frame {
            // The speed test reads this mark as the load time.
            if let Some(performance) = self.window.performance() {
                let _ = performance.mark("wars:first-frame");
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
            playing.step(&self.controls.intent(), self.speaker.director());
        }
    }

    /// Speed of the world, where 1 is normal.
    fn pace(&self) -> f32 {
        let playing = self.playing.as_ref();
        playing.map_or(1.0, |playing| playing.feel.pace())
    }

    fn show_help(&mut self) {
        let Some(playing) = &mut self.playing else {
            return;
        };
        if let Some(lessons) = playing.guide.take_learnt() {
            self.menus.learnt(lessons);
        }
        let yaw = self.controls.intent().yaw;
        self.menus.show_guide(&playing.help(yaw), playing.way(yaw));
    }

    fn follow_menus(&mut self) {
        for request in self.menus.take_requests() {
            match request {
                Request::Start(number) => self.start_house(number),
                Request::Leave => {
                    if let Some(playing) = self.playing.take() {
                        self.left = Some((self.house, playing.fight.into_sim()));
                    }
                    self.loading = None;
                    self.menus.show_loading(None);
                    self.speaker.leave_house();
                }
                Request::Take(pick) => {
                    let playing = self.playing.as_mut();
                    if let Some(tool) = playing.and_then(|playing| playing.lead.choose(pick)) {
                        self.controls.take(tool);
                    }
                }
                Request::Settings => self.speaker.set_volumes(&self.menus.settings()),
            }
        }
    }

    /// Starts to build a fight afresh, behind a sign.
    fn start_house(&mut self, number: usize) {
        if let Some(playing) = self.playing.take() {
            self.left = Some((self.house, playing.fight.into_sim()));
        }
        self.house = number;
        self.speaker.leave_house();
        let mut loading = self.begin(number);
        loading.start(Start {
            kits: self.menus.kits(number),
            family: self.menus.family(),
            seed: self.steps_run,
            lessons: self.menus.lessons(),
        });
        self.loading = Some(loading);
        self.menus.show_loading(Some(number));
    }

    /// Goes on with the fight that got ready ahead, or begins a new one.
    fn begin(&mut self, number: usize) -> Loading {
        self.resolution.new_fight();
        let sky = self.menus.sky(number);
        if let Some((_, ahead)) = self.ahead.take_if(|(of, _)| *of == [number, sky]) {
            return ahead;
        }
        self.ahead = None;
        let old = self.left.take().filter(|(of, _)| *of == number);
        let sky = &self.menus.house(sky).id;
        Loading::new(sky, old.map(|(_, sim)| sim))
    }

    /// Builds as much of the fight as fits into this frame.
    fn load(&mut self) {
        let Some(mut loading) = self.loading.take() else {
            return;
        };
        if let Some(playing) = self.load_for(&mut loading, self.house, LOAD_MS) {
            self.controls = Controls::default();
            self.playing = Some(playing);
        }
        self.loading = Some(loading);
    }

    /// The fight that the player most likely wants, while a menu hides the picture and they have
    /// not said so. The one they looked at stays ready until they look at another.
    fn likely_next(&self) -> Option<usize> {
        if self.playing.is_some() {
            return None;
        }
        match &self.ahead {
            Some(([number, _], _)) => Some(*number),
            // The first picture and the shaders come first.
            None => self.menus.next_house().filter(|_| self.view.ready()),
        }
    }

    /// Gets a fight ready while the player is in a menu.
    fn load_ahead(&mut self, number: usize) {
        let mut ahead = self.begin(number);
        self.load_for(&mut ahead, number, LOAD_AHEAD_MS);
        self.ahead = Some(([number, self.menus.sky(number)], ahead));
    }

    fn load_for(
        &mut self,
        loading: &mut Loading,
        number: usize,
        most_ms: f64,
    ) -> Option<Box<Playing>> {
        let houses = self.menus.houses(number);
        let end = self.now() + most_ms;
        loop {
            // The last fight stays in sight behind a menu until the next one starts.
            let view = self.playing.is_none().then_some(&mut self.view);
            match loading.step(houses, self.menus.rules(), view) {
                Ok(Progress::More) => {}
                Ok(Progress::Wait) => return None,
                Ok(Progress::Ready(playing)) => return Some(playing),
                Err(error) => report(Err(error)),
            }
            if self.now() >= end {
                return None;
            }
        }
    }

    /// Takes the sign away once the picture behind it is complete.
    fn finish_loading(&mut self) {
        let drawing = self.loading.as_ref().is_some_and(Loading::only_draws);
        if drawing && self.view.ready() {
            self.loading = None;
            self.menus.forget_presses();
            self.menus.show_loading(None);
            if let Some(performance) = self.window.performance() {
                let _ = performance.mark("wars:house-ready");
            }
        }
    }

    /// Whether the player is in a fight and can see it.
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

    fn fit_canvas(&mut self) {
        // To answer, the browser lays the whole page out again. So this asks when the window
        // changes, and now and then in case a page around the game changed it.
        if self.measure_in == 0 {
            self.measure_in = FRAMES_PER_MEASURE;
            self.shown = [self.canvas.client_width(), self.canvas.client_height()].map(f64::from);
        }
        self.measure_in -= 1;
        let [width, height] = self.shown;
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
            self.still_picture = None;
            // The title hides the canvas, so draw only as long as that loads shaders and models. A
            // house that loads does so itself.
            if self.loading.is_none() && !self.view.ready() {
                report(self.view.prepare(size));
            }
            return;
        };
        // The browser goes on showing the last picture, so a paused world needs only one. Another
        // size empties the canvas.
        let paused = self.menus.is_paused();
        if paused && self.still_picture == Some(size) {
            return;
        }
        let complete = self.loading.is_none() && self.view.ready();
        self.still_picture = (paused && complete).then_some(size);
        let intent = self.controls.intent();
        // A paused world keeps its dust in the air.
        let seconds = if paused { 0.0 } else { seconds };
        let Playing {
            fight, feel, hands, ..
        } = &mut **playing;
        feel.frame(seconds);
        let calm = self.menus.settings().reduce_shake;
        let mut sway = feel.sway(calm);
        if !calm {
            let dance = hands.sway();
            sway.right += dance.right;
            sway.up += dance.up;
        }
        let moment = Moment {
            size,
            look: [intent.yaw, intent.pitch],
            blend: self.clock.blend(),
            seconds: seconds * feel.pace(),
            sway,
            hands: hands.hands(fight, intent.tool),
            rich: self.resolution.extras(),
            fine: self.resolution.shapes(),
            clouds: self.resolution.spare(),
            calm: self.menus.settings().reduce_flashing,
        };
        report(self.view.frame(fight, &moment));
    }
}

/// The game goes on after a drawing error, because the next frame may work again.
fn report(drawn: Result<(), String>) {
    if let Err(error) = drawn {
        web_sys::console::error_1(&error.into());
    }
}
