//! A preview of the interface, not the game.
//!
//! The menus, HUD, equipment, shop and saves are the real ones. The world behind
//! them is a flat stand-in seen from above, just enough to make every display
//! react.
#![cfg(target_arch = "wasm32")]

mod draw;
mod world;

use mole_gear::kit::UseError;
use mole_gear::progress::HouseResult;
use mole_gear::{Equipment, GearBalance, Progress, shop};
use mole_ui::dom::Ui;
use mole_ui::hud::{AlertStage, HudView};
use mole_ui::screens::{Ending, HouseCard, HouseReport};
use mole_ui::{GameAction, Hint, UiAction};
use std::cell::RefCell;
use std::rc::Rc;
use wasm_bindgen::prelude::*;
use wasm_bindgen::{JsCast, JsValue};
use web_sys::{HtmlElement, console};
use world::{HOUSES, Input, TARGET, World};

/// The world moves in steps of this length, whatever the screen's rate.
const STEP_S: f32 = 1.0 / 60.0;
/// Longest stretch caught up on after a hiccup.
const MAX_LAG_S: f32 = 0.1;

/// The browser's next-frame callback, which has to schedule itself again.
type FrameLoop = Rc<RefCell<Option<Closure<dyn FnMut(f64)>>>>;

struct Preview {
    ui: Ui,
    canvas: draw::Canvas,
    balance: GearBalance,
    progress: Progress,
    world: Option<World>,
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

    let balance = GearBalance::placeholder();
    let ui = Ui::new(&overlay, balance.clone())?;
    let progress = ui.load::<Progress>().unwrap_or_default();
    ui.show_progress(&progress, house_cards(&progress));

    let mut preview = Preview {
        ui,
        canvas,
        balance,
        progress,
        world: None,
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
            self.react(action);
        }
        let Some(world) = &mut self.world else {
            return Ok(());
        };
        if !self.ui.is_paused() {
            self.lag_s = (self.lag_s + passed_s).clamp(0.0, MAX_LAG_S);
            let playing = self.ui.is_playing();
            if playing {
                let [right, up] = self.ui.take_look();
                world.turn(right, up);
                use_devices(&self.ui, world);
            }
            let held = |action| playing && self.ui.held(action);
            let axis = |plus, minus| f32::from(held(plus)) - f32::from(held(minus));
            let input = Input {
                forward: axis(GameAction::Forward, GameAction::Back),
                right: axis(GameAction::Right, GameAction::Left),
                climb: held(GameAction::Up),
                dig: held(GameAction::Dig),
            };
            while self.lag_s >= STEP_S {
                self.lag_s -= STEP_S;
                world.step(STEP_S, &input);
            }
        }
        self.canvas.draw(world)?;
        self.ui.update(&HudView {
            hits_left: world.hits_left,
            alertness: world.alertness,
            stage: match world.alertness {
                a if a < 0.25 => AlertStage::Calm,
                a if a < 0.55 => AlertStage::Curious,
                a if a < 0.85 => AlertStage::Alert,
                _ => AlertStage::Hunting,
            },
            collapsed: world.collapsed(),
            target: TARGET,
            strain: world.strain(),
            depth_m: -world.mole[1],
            hint: world.hint(),
            mole: world.mole,
            heading: world.heading,
            house_outline: &world.outline,
            kit: &world.kit,
        });
        if self.ui.is_playing() && world.hits_left == 0 {
            self.finish(Ending::Caught);
        }
        Ok(())
    }

    fn react(&mut self, action: UiAction) {
        match action {
            UiAction::StartHouse(id) => {
                let house = HOUSES.iter().find(|house| house.id == id);
                self.world = house.map(|h| World::new(h, &self.balance, &self.progress.loadout));
            }
            UiAction::RestartHouse => {
                let house = self.world.as_ref().map(|world| world.house);
                self.world = house.map(|h| World::new(h, &self.balance, &self.progress.loadout));
            }
            UiAction::CashIn => self.finish(Ending::Won),
            UiAction::LeaveHouse => self.world = None,
            UiAction::Buy(equipment) => {
                // The shop only offers what the player can pay for.
                if shop::buy(&self.balance, &mut self.progress, equipment).is_ok() {
                    self.progress_changed();
                }
            }
            UiAction::ResetProgress => {
                self.progress = Progress::default();
                self.progress_changed();
            }
            UiAction::Pause | UiAction::Resume | UiAction::SettingsChanged => {}
        }
    }

    fn finish(&mut self, ending: Ending) {
        let Some(world) = &self.world else { return };
        let collapsed = world.collapsed();
        let payout = (collapsed * world.house.reward as f32) as u32;
        self.progress.finish_house(HouseResult {
            house_id: world.house.id,
            completed: ending == Ending::Won,
            collapsed,
            payout,
        });
        let report = HouseReport {
            house: world.house.name.to_owned(),
            ending,
            collapsed,
            payout,
        };
        self.progress_changed();
        self.ui.show_result(report);
    }

    fn progress_changed(&self) {
        self.ui.save(&self.progress);
        self.ui
            .show_progress(&self.progress, house_cards(&self.progress));
    }
}

fn use_devices(ui: &Ui, world: &mut World) {
    let tell = |equipment, used: Result<(), UseError>| {
        if let Some(hint) = used
            .err()
            .and_then(|error| Hint::for_use_error(equipment, error))
        {
            ui.flash_hint(hint);
        }
    };
    let mole = world.mole;
    if ui.take_pressed(GameAction::Sonar) {
        tell(Equipment::Sonar, world.kit.ping(mole));
    }
    if ui.take_pressed(GameAction::Charge) {
        tell(Equipment::Explosives, world.kit.plant_charge(mole));
    }
}

fn house_cards(progress: &Progress) -> Vec<HouseCard> {
    let mut open = true;
    let mut cards: Vec<_> = HOUSES
        .iter()
        .map(|house| {
            let card = HouseCard {
                id: house.id.to_owned(),
                name: house.name.to_owned(),
                remark: if open {
                    house.remark
                } else {
                    "Sink the one before it first"
                }
                .to_owned(),
                size: house.size,
                locked: !open,
            };
            open = progress.house(house.id).is_some_and(|r| r.completed);
            card
        })
        .collect();
    for (name, size) in [("Bungalow", 5), ("Town house", 7), ("Mansion", 10)] {
        cards.push(HouseCard {
            id: String::new(),
            name: name.to_owned(),
            remark: "Not in this preview".to_owned(),
            size,
            locked: true,
        });
    }
    cards
}
