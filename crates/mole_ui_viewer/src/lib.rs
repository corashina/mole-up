//! A preview of the display during a fight, not the game.
//!
//! The menus, display and settings are the real ones. The garden behind them is a toy, just enough
//! to make every part react.
#![cfg(target_arch = "wasm32")]

mod draw;
mod samples;
mod world;

use mole_gear::Progress;
use mole_ui::dom::Ui;
use mole_ui::guide::GuideView;
use mole_ui::screens::{Ending, HouseCard, HouseReport};
use mole_ui::{GameAction, UiAction};
use samples::Sample;
use std::cell::RefCell;
use std::rc::Rc;
use wasm_bindgen::prelude::*;
use wasm_bindgen::{JsCast, JsValue};
use web_sys::{HtmlElement, console};
use world::{Input, World};

/// The world moves in steps of this length, whatever the screen's rate.
const STEP_S: f32 = 1.0 / 60.0;
/// Longest stretch caught up on after a hiccup.
const MAX_LAG_S: f32 = 0.1;
const HOUSE: &str = "Brick cottage";

/// The browser's next-frame callback, which has to schedule itself again.
type FrameLoop = Rc<RefCell<Option<Closure<dyn FnMut(f64)>>>>;

struct Preview {
    ui: Ui,
    canvas: draw::Canvas,
    world: Option<World>,
    /// The page shows only this moment.
    sample: Option<Sample>,
    /// What follows `#` in the address.
    name: String,
    lag_s: f32,
    last_ms: f64,
}

/// Starts the preview.
#[wasm_bindgen(start)]
pub fn start() -> Result<(), JsValue> {
    let window = web_sys::window().ok_or("no window")?;
    let document = window.document().ok_or("no document")?;
    let find = |id: &str| document.get_element_by_id(id).ok_or("page is incomplete");
    let canvas = draw::Canvas::new(find("game")?.dyn_into()?)?;
    let overlay: HtmlElement = find("ui")?.dyn_into()?;

    let ui = Ui::new(&overlay)?;
    let house = HouseCard {
        id: HOUSE.to_owned(),
        name: HOUSE.to_owned(),
        remark: "A toy garden for the preview".to_owned(),
        size: 3,
        locked: false,
    };
    ui.show_progress(&Progress::default(), vec![house]);

    let hash = window.location().hash()?;
    let name = hash.trim_start_matches('#');
    let mut preview = Preview {
        ui,
        canvas,
        world: None,
        sample: Sample::named(name),
        name: name.to_owned(),
        lag_s: 0.0,
        last_ms: 0.0,
    };
    let next = FrameLoop::default();
    let again = next.clone();
    let schedule = move || {
        if let (Some(window), Some(frame)) = (web_sys::window(), again.borrow().as_ref()) {
            // Only fails when the page is closing.
            let _ = window.request_animation_frame(frame.as_ref().unchecked_ref());
        }
    };
    let first = schedule.clone();
    *next.borrow_mut() = Some(Closure::new(move |now_ms: f64| {
        if let Err(error) = preview.frame(now_ms) {
            console::error_1(&error);
        }
        schedule();
    }));
    first();
    Ok(())
}

impl Preview {
    fn frame(&mut self, now_ms: f64) -> Result<(), JsValue> {
        let passed_s = ((now_ms - self.last_ms) / 1000.0) as f32;
        self.last_ms = now_ms;
        for action in self.ui.take_actions() {
            match action {
                UiAction::StartHouse(_) | UiAction::RestartHouse => {
                    self.world = Some(World::new());
                    if self.name == "building" {
                        self.ui.show_loading(Some(HOUSE));
                    }
                    if let Some((ending, theirs, yours)) = samples::result(&self.name) {
                        self.show_result(ending, theirs, yours);
                    }
                }
                UiAction::LeaveHouse => self.world = None,
                _ => {}
            }
        }
        let Some(world) = &mut self.world else {
            return Ok(());
        };
        if let Some(sample) = &self.sample {
            if let Some(refusal) = sample.refusal {
                self.ui.refuse(refusal);
            }
            self.ui.show_guide(&GuideView {
                tip: sample.tip,
                ..GuideView::default()
            });
            self.ui.update_fight(&sample.view);
            return self.canvas.draw(world);
        }
        let playing = self.ui.is_playing();
        if !self.ui.is_paused() {
            self.lag_s = (self.lag_s + passed_s).clamp(0.0, MAX_LAG_S);
            if playing {
                let [right, up] = self.ui.take_look();
                world.turn(right, up);
                for (tool, phone) in [(GameAction::Tool1, false), (GameAction::Tool2, true)] {
                    if self.ui.take_pressed(tool) {
                        world.take_out(phone);
                    }
                }
            }
            let held = |action| playing && self.ui.held(action);
            let axis = |plus, minus| f32::from(held(plus)) - f32::from(held(minus));
            let input = Input {
                forward: axis(GameAction::Forward, GameAction::Back),
                right: axis(GameAction::Right, GameAction::Left),
                fire: held(GameAction::Use),
                using: held(GameAction::Interact),
            };
            while self.lag_s >= STEP_S {
                self.lag_s -= STEP_S;
                world.step(STEP_S, &input);
            }
        }
        if let Some(refusal) = world.take_refusal() {
            self.ui.refuse(refusal);
        }
        self.canvas.draw(world)?;
        let tools = world.tools();
        self.ui.update_fight(&world.view(&tools));
        if playing && world.is_over() {
            let won = world.theirs >= world::TARGET;
            let ending = if won { Ending::Won } else { Ending::Lost };
            let (theirs, yours) = (world.theirs, world.yours);
            self.show_result(ending, theirs, yours);
        }
        Ok(())
    }

    fn show_result(&self, ending: Ending, theirs: f32, yours: f32) {
        self.ui.show_result(HouseReport {
            house: HOUSE.to_owned(),
            ending,
            theirs,
            yours,
            payout: (theirs * 200.0) as u32,
        });
    }
}
