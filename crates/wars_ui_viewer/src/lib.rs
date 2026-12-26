//! A preview of the display during a fight and of the menus, not the game.
//!
//! The menus, display and settings are the real ones. The garden behind them is a toy, just enough
//! to make every part react. The shop is the real one, with every tool of the plan, and the player has
//! beaten three neighbours.
#![cfg(target_arch = "wasm32")]

mod draw;
mod samples;
mod world;

use samples::Sample;
use std::cell::RefCell;
use std::rc::Rc;
use wars_gear::progress::HouseRecord;
use wars_gear::{FreePlay, Progress, Shop};
use wars_ui::dom::Ui;
use wars_ui::fight::left;
use wars_ui::guide::GuideView;
use wars_ui::screens::{Ending, HouseCard, HouseReport, Mode, Pick};
use wars_ui::{GameAction, UiAction};
use wasm_bindgen::prelude::*;
use wasm_bindgen::{JsCast, JsValue};
use web_sys::{HtmlElement, console};
use world::{Input, World};

/// The world moves in steps of this length, whatever the screen's rate.
const STEP_S: f32 = 1.0 / 60.0;
/// Longest stretch caught up on after a hiccup.
const MAX_LAG_S: f32 = 0.1;
const HOUSE: &str = "Bungalow";
/// Coins in the jar at the start, and neighbours that are beaten.
const COINS: u32 = 1400;
const BEATEN: usize = 3;

/// The browser's next-frame callback, which has to schedule itself again.
type FrameLoop = Rc<RefCell<Option<Closure<dyn FnMut(f64)>>>>;

struct Preview {
    ui: Ui,
    shop: Shop,
    progress: Progress,
    houses: Vec<HouseCard>,
    /// The tools of free play, where every house is open.
    free: Progress,
    free_houses: Vec<HouseCard>,
    sky: Option<String>,
    mode: Mode,
    canvas: draw::Canvas,
    world: Option<World>,
    /// The page shows only this moment.
    sample: Option<Sample>,
    /// What follows `#` in the address.
    name: String,
    lag_s: f32,
    last_ms: f64,
    praised_ms: f64,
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
    let campaign = wars_levels::campaign().map_err(|error| error.to_string())?;
    let shop = Shop::new(&campaign, |_| true);
    let progress = Progress {
        money: COINS,
        houses: campaign.houses[..BEATEN]
            .iter()
            .map(|house| {
                let won = HouseRecord {
                    completed: true,
                    best_collapse_percent: 74,
                };
                (house.id.clone(), won)
            })
            .collect(),
        ..Progress::default()
    };
    let houses: Vec<HouseCard> = (0..)
        .zip(&campaign.houses)
        .filter_map(|(number, house)| {
            let neighbour = campaign.neighbour(&house.id)?;
            let goods = shop.goods(&neighbour.favourite);
            Some(HouseCard {
                id: house.id.clone(),
                name: house.name.clone(),
                who: neighbour.who.clone(),
                hint: neighbour.hint.clone(),
                favourite: goods.map(|one| (one.id.clone(), one.name.clone())),
                prize: house.payout,
                size: number as u8 + 1,
                locked: number > BEATEN,
            })
        })
        .collect();
    ui.fill_shop(shop.clone());
    ui.show_progress(&progress, houses.clone());
    let free_shop = shop.clone().for_free_play();
    let free = FreePlay::default().player(&free_shop);
    let mut free_houses = houses.clone();
    for house in &mut free_houses {
        house.locked = false;
    }
    ui.show_free_play(&free, free_houses.clone(), None);

    let hash = window.location().hash()?;
    let name = hash.trim_start_matches('#');
    let mut preview = Preview {
        ui,
        shop,
        progress,
        houses,
        free,
        free_houses,
        sky: None,
        mode: Mode::default(),
        canvas,
        world: None,
        sample: Sample::named(name),
        name: name.to_owned(),
        lag_s: 0.0,
        last_ms: 0.0,
        praised_ms: 0.0,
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
    fn show_free_play(&self) {
        let (houses, sky) = (self.free_houses.clone(), self.sky.clone());
        self.ui.show_free_play(&self.free, houses, sky);
    }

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
                UiAction::Buy(id) => {
                    let _ = self.shop.buy(&mut self.progress, &id);
                    self.ui.show_progress(&self.progress, self.houses.clone());
                }
                UiAction::Play(mode) => self.mode = mode,
                UiAction::Pack(id) if self.mode == Mode::Free => {
                    let shop = self.shop.clone().for_free_play();
                    let _ = shop.pack(&mut self.free, &id);
                    self.show_free_play();
                }
                UiAction::ChooseSky(sky) => {
                    self.sky = sky;
                    self.show_free_play();
                }
                UiAction::Pack(id) => {
                    let _ = self.shop.pack(&mut self.progress, &id);
                    self.ui.show_progress(&self.progress, self.houses.clone());
                }
                UiAction::Take(Pick::Tool(tool)) => {
                    if let Some(world) = &mut self.world {
                        world.take_out(tool.is_phone());
                    }
                }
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
            if sample.painted {
                self.ui.paint(1.0);
            }
            // Again and again, to have time to look at it.
            if let Some(coins) = sample.praise
                && now_ms - self.praised_ms > 1500.0
            {
                self.praised_ms = now_ms;
                self.ui.praise(coins);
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
                for (tool, phone) in [(GameAction::Rocks, false), (GameAction::Tool1, true)] {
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
            theirs_left: left(theirs, world::TARGET),
            yours_left: left(yours, world::TARGET),
            kept: (theirs * 500.0) as u32,
            prize: if ending == Ending::Won { 400 } else { 0 },
            last: self.name == "street",
            news: if ending == Ending::Won {
                [["dog", "Dog"], ["hose", "Garden hose"]]
                    .map(|one| one.map(str::to_owned))
                    .to_vec()
            } else {
                Vec::new()
            },
        });
    }
}
