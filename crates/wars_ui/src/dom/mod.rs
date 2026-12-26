//! The interface as HTML elements over the game's canvas.
//!
//! Browser events go straight to the menus, so those work even when the game
//! isn't drawing frames. The game calls [`Ui::update_fight`] once a frame
//! during a fight.

mod arsenal;
mod build;
mod family;
mod fight;
mod goods;
mod guide;
mod loading;
mod menus;
mod pictures;
mod settings;
mod shop;
mod store;
mod tools;

use crate::controls::{Binding, GameAction, PlayInput};
use crate::family::FamilyView;
use crate::fight::{FightView, Refusal};
use crate::guide::{GuideView, Tip};
use crate::navigation::{Area, Nav, arrive, next_focus};
use crate::screens::{
    Command, HouseCard, HouseReport, Mode, Notice, Pick, Screen, Screens, UiAction,
};
use crate::settings::{Settings, Slider};
use crate::shelves;
use crate::text::{self, KeyLayout};
use build::{Control, Controls, add, add_html, kick};
use fight::FightDisplay;
use guide::GuideCards;
use js_sys::{Function, Promise, Reflect};
use loading::Loading;
use menus::{Content, Player};
use std::cell::RefCell;
use std::rc::Rc;
pub use store::LocalStore;
use wars_gear::save::{self, Loaded, SaveDocument};
use wars_gear::{Progress, Shop};
use wasm_bindgen::prelude::Closure;
use wasm_bindgen::{JsCast, JsValue};
use web_sys::{
    Document, Element, Event, EventTarget, HtmlElement, HtmlInputElement, KeyboardEvent,
    MouseEvent, Window, console,
};

const STYLE: &str = concat!(
    include_str!("ui.css"),
    include_str!("guide.css"),
    include_str!("fight.css"),
    include_str!("family.css"),
    include_str!("arsenal.css")
);
/// How long the reason why nothing happened stays.
const REFUSAL_MS: f64 = 2600.0;
/// Escape both releases the mouse, which pauses, and may arrive as a key. Within
/// this time it must not close the pause menu again.
const SAME_ESCAPE_MS: f64 = 150.0;
/// Right after locking the mouse, Chromium can report its jump to the middle of
/// the page as a movement, which would spin the player around.
const LOCK_JUMP_MS: f64 = 60.0;

/// The interface. Make one and keep it for as long as the page lives.
#[derive(Clone)]
pub struct Ui(Rc<RefCell<State>>);

struct State {
    window: Window,
    document: Document,
    root: HtmlElement,
    backdrop: Element,
    loading: Loading,
    menus: HtmlElement,
    /// Everything that shows during a fight.
    hud: HtmlElement,
    fight: FightDisplay,
    guide: GuideCards,
    screens: Screens,
    content: Content,
    controls: Controls,
    input: PlayInput,
    actions: Vec<UiAction>,
    refusal: Option<(Refusal, f64)>,
    /// The way to something that the player asked for. It comes before any other hint.
    lead: Option<Tip>,
    told: Vec<Notice>,
    mouse_locked: bool,
    mouse_locked_at: f64,
    mouse_lost_at: f64,
    /// The mouse press that chose a new key must not also click what is under it.
    swallow_click: bool,
    /// Where the mouse was when it last moved or pressed a button.
    mouse_at: Option<[i32; 2]>,
}

impl Ui {
    /// Fills the shop. Call it once, before `show_progress`.
    pub fn fill_shop(&self, shop: Shop) {
        self.with(|state| {
            state.fight.show_shop(&shop);
            state.content.free_shop = shop.clone().for_free_play();
            state.content.shop = shop;
            Ok(())
        });
    }

    /// Builds the interface inside an element that covers the game's canvas, and
    /// shows the title. Settings are loaded and saved from here on.
    pub fn new(parent: &HtmlElement) -> Result<Self, JsValue> {
        let window = web_sys::window().ok_or_else(|| JsValue::from_str("no window"))?;
        let document = window
            .document()
            .ok_or_else(|| JsValue::from_str("no document"))?;
        let root = add_html(parent, "div", "wars-ui")?;
        add(&root, "style", "")?.set_text_content(Some(STYLE));
        let hud = add_html(&root, "div", "hud")?;
        let fight = FightDisplay::new(&hud)?;
        let guide = GuideCards::new(fight.hints(), fight.sounds())?;
        let backdrop = pictures::backdrop(&root)?;
        // Below the menus, so that the player can still pause or leave.
        let loading = Loading::new(&root)?;
        let menus = add_html(&root, "div", "menus")?;
        let calm = window
            .match_media("(prefers-reduced-motion: reduce)")?
            .is_some_and(|query| query.matches());
        let mut state = State {
            window,
            document,
            root,
            backdrop,
            loading,
            menus,
            hud,
            fight,
            guide,
            screens: Screens::default(),
            content: Content {
                mode: Mode::default(),
                street: Player::default(),
                free: Player::default(),
                shop: Shop::default(),
                free_shop: Shop::default(),
                shelves: Vec::new(),
                looks_at: None,
                arsenal: Vec::new(),
                planks: None,
                family: FamilyView::default(),
                just_bought: None,
                report: None,
                settings: Settings::default(),
                layout: KeyLayout::new(),
                listening: None,
                key_refused: false,
                in_house: false,
            },
            controls: Controls::default(),
            input: PlayInput::default(),
            actions: Vec::new(),
            refusal: None,
            lead: None,
            told: Vec::new(),
            mouse_locked: false,
            mouse_locked_at: f64::NEG_INFINITY,
            mouse_lost_at: f64::NEG_INFINITY,
            swallow_click: false,
            mouse_at: None,
        };
        state.content.settings = state.load().unwrap_or(Settings {
            reduce_shake: calm,
            ..Settings::default()
        });
        state.apply_settings()?;
        state.draw(true)?;
        let ui = Self(Rc::new(RefCell::new(state)));
        ui.listen()?;
        ui.learn_key_layout();
        Ok(ui)
    }

    /// Shows the player's coins, tools and houses. Call it at the start and
    /// whenever the progress changes.
    pub fn show_progress(&self, progress: &Progress, houses: Vec<HouseCard>) {
        self.with(|state| {
            state.content.street = Player {
                progress: progress.clone(),
                houses,
                sky: None,
            };
            state.draw(false)
        });
    }

    /// Shows the tools, houses and sky of free play. Call it at the start and whenever the player
    /// packs other tools or chooses another sky there.
    pub fn show_free_play(&self, progress: &Progress, houses: Vec<HouseCard>, sky: Option<String>) {
        self.with(|state| {
            state.content.free = Player {
                progress: progress.clone(),
                houses,
                sky,
            };
            state.draw(false)
        });
    }

    /// Ends the fight and shows how it went. Call [`show_progress`] first, so
    /// the coins are right.
    ///
    /// [`show_progress`]: Self::show_progress
    pub fn show_result(&self, report: HouseReport) {
        self.with(|state| {
            state.screens.show_result(report.ending);
            state.content.report = Some(report);
            state.changed_screen()
        });
    }

    /// Covers the picture with a sign while the houses are built. `None` takes it away.
    pub fn show_loading(&self, house: Option<&str>) {
        self.with(|state| state.loading.show(house));
    }

    /// Shows this frame of a fight. Cheap when nothing visible changed.
    pub fn update_fight(&self, view: &FightView<'_>) {
        self.with(|state| {
            if !state.screens.in_house() {
                return Ok(());
            }
            let now = state.now();
            state.content.arsenal.clear();
            state.content.arsenal.extend(crate::fight::arsenal(view));
            state.content.planks = view.planks;
            state.content.family = view.family;
            state.refusal = state.refusal.filter(|(_, until)| now < *until);
            let refusal = state.refusal.map(|(refusal, _)| refusal);
            state.fight.update(view, refusal, now)
        });
    }

    /// Says for a moment why nothing happened.
    pub fn refuse(&self, refusal: Refusal) {
        self.with(|state| {
            state.refusal = Some((refusal, state.now() + REFUSAL_MS));
            Ok(())
        });
    }

    /// Praises the player for a block at the right moment, which has paid so many coins.
    pub fn praise(&self, coins: u32) {
        self.with(|state| state.fight.praise(coins));
    }

    /// The player has paint in the eyes for so many seconds.
    pub fn paint(&self, seconds: f32) {
        self.with(|state| {
            let now = state.now();
            state.fight.paint(seconds, now);
            Ok(())
        });
    }

    /// Whether the player looks at the window that explains the tools.
    pub fn explains_tools(&self) -> bool {
        self.read(|state| state.screens.top() == Screen::Arsenal)
    }

    /// Leads the player to something that they chose, also if they want no hints.
    pub fn lead(&self, tip: Option<Tip>) {
        self.with(|state| {
            state.lead = tip;
            Ok(())
        });
    }

    /// Shows this frame's help for new players and its sounds in words, as far as the player wants
    /// them. Cheap when nothing changed.
    pub fn show_guide(&self, view: &GuideView) {
        self.with(|state| {
            let settings = &state.content.settings;
            let view = GuideView {
                tip: state.lead.or(view.tip.filter(|_| settings.hints)),
                captions: view.captions.map(|line| line.filter(|_| settings.captions)),
            };
            let layout = &state.content.layout;
            state.guide.show(view, &settings.controls, layout)
        });
    }

    /// Everything the player asked for since the last call.
    pub fn take_actions(&self) -> Vec<UiAction> {
        self.read(|state| std::mem::take(&mut state.actions))
    }

    /// Whether the world must stand still.
    pub fn is_paused(&self) -> bool {
        self.read(|state| state.screens.is_paused())
    }

    /// Whether the player is in control of the game.
    pub fn is_playing(&self) -> bool {
        self.read(|state| state.screens.top() == Screen::Playing)
    }

    /// The id of the house that the player may fight at next. A game can get it ready.
    pub fn meets(&self) -> Option<String> {
        self.read(|state| {
            let house = state.screens.meets()?;
            Some(state.content.player().houses.get(house)?.id.clone())
        })
    }

    /// The current settings.
    pub fn settings(&self) -> Settings {
        self.read(|state| state.content.settings.clone())
    }

    /// Whether the key for an action is down. Always false in a menu.
    pub fn held(&self, action: GameAction) -> bool {
        self.read(|state| state.input.held(action))
    }

    /// Whether the key for an action was pressed since the last call.
    pub fn take_pressed(&self, action: GameAction) -> bool {
        self.read(|state| state.input.take_pressed(action))
    }

    /// How far to turn the view since the last call, in radians right and up,
    /// with the player's mouse settings applied.
    pub fn take_look(&self) -> [f32; 2] {
        self.read(|state| state.content.settings.look(state.input.take_look()))
    }

    /// Loads a saved document from this browser. Trouble is explained to the
    /// player, and `None` means to start fresh.
    pub fn load<T: SaveDocument>(&self) -> Option<T> {
        self.read(|state| {
            let loaded = state.load();
            report(state.draw(true));
            loaded
        })
    }

    /// Saves a document in this browser. Trouble is explained to the player,
    /// once.
    pub fn save<T: SaveDocument>(&self, document: &T) {
        self.with(|state| {
            state.save(document);
            state.draw(false)
        });
    }

    /// Moves through the menus the way arrow keys do, for a gamepad.
    pub fn navigate(&self, nav: Nav) {
        self.with(|state| state.navigate(nav));
    }

    fn with(&self, change: impl FnOnce(&mut State) -> Result<(), JsValue>) {
        self.read(|state| report(change(state)));
    }

    fn read<T: Default>(&self, read: impl FnOnce(&mut State) -> T) -> T {
        // Never taken twice at once, because nothing in here calls the game.
        match self.0.try_borrow_mut() {
            Ok(mut state) => read(&mut state),
            Err(_) => T::default(),
        }
    }

    fn listen(&self) -> Result<(), JsValue> {
        let state = self.0.borrow();
        let (window, document) = (&state.window, &state.document);
        self.on(window, "keydown", State::key_down)?;
        self.on(window, "keyup", State::key_up)?;
        self.on(window, "mousedown", State::mouse_down)?;
        self.on(window, "mouseup", State::mouse_up)?;
        self.on(window, "mousemove", State::mouse_move)?;
        self.on(&state.root, "mouseover", State::mouse_over)?;
        self.on(window, "contextmenu", State::context_menu)?;
        self.on(window, "blur", |state, _| state.pause())?;
        self.on(&state.root, "click", State::click)?;
        self.on(&state.root, "input", State::slider_moved)?;
        self.on(&state.root, "change", |state, _| state.slider_released())?;
        self.on(document, "pointerlockchange", State::mouse_lock_changed)
    }

    fn on(
        &self,
        target: &EventTarget,
        name: &str,
        handle: impl Fn(&mut State, &Event) -> Result<(), JsValue> + 'static,
    ) -> Result<(), JsValue> {
        let ui = self.clone();
        let listener = Closure::<dyn Fn(Event)>::new(move |event: Event| {
            ui.with(|state| handle(state, &event));
        });
        target.add_event_listener_with_callback(name, listener.as_ref().unchecked_ref())?;
        // The interface lives as long as the page does.
        listener.forget();
        Ok(())
    }

    /// Asks the browser what is printed on the keys. Only Chromium tells, so
    /// elsewhere the names stay those of a US keyboard.
    fn learn_key_layout(&self) {
        let ui = self.clone();
        let learned = Closure::<dyn FnMut(JsValue)>::new(move |map: JsValue| {
            ui.with(|state| {
                let get: Function = Reflect::get(&map, &"get".into())?.dyn_into()?;
                for (code, label) in text::KEYS {
                    // Only letters and signs differ between keyboards.
                    if label.chars().count() != 1 {
                        continue;
                    }
                    if let Some(printed) = get.call1(&map, &(*code).into())?.as_string() {
                        state.content.layout.insert((*code).to_owned(), printed);
                    }
                }
                state.apply_settings()
            });
        });
        let ignored = Closure::<dyn FnMut(JsValue)>::new(|_| {});
        let ask = || -> Result<(), JsValue> {
            let navigator = Reflect::get(&js_sys::global(), &"navigator".into())?;
            let keyboard = Reflect::get(&navigator, &"keyboard".into())?;
            let ask: Function = Reflect::get(&keyboard, &"getLayoutMap".into())?.dyn_into()?;
            let answer: Promise = ask.call0(&keyboard)?.dyn_into()?;
            let _ = answer.then2(&learned, &ignored);
            Ok(())
        };
        if ask().is_ok() {
            learned.forget();
            ignored.forget();
        }
    }
}

/// Where on the player's screen a mouse event happened.
fn mouse_place(event: &Event) -> Option<[i32; 2]> {
    let mouse = event.dyn_ref::<MouseEvent>()?;
    Some([mouse.screen_x(), mouse.screen_y()])
}

/// Which control of the top screen an element belongs to.
fn control_of(element: &Element) -> Option<usize> {
    let control = element.closest(".menus [data-c]").ok()??;
    control.get_attribute("data-c")?.parse().ok()
}

impl State {
    fn now(&self) -> f64 {
        self.window.performance().map_or(0.0, |clock| clock.now())
    }

    // Menus

    fn run(&mut self, command: Command) -> Result<(), JsValue> {
        let before = self.screens.top();
        let action = self.screens.handle(command, &mut self.content.settings);
        self.content.key_refused = false;
        self.content.just_bought = None;
        match &action {
            Some(UiAction::Buy(id)) => self.content.just_bought = Some(id.clone()),
            Some(UiAction::SettingsChanged) => {
                let settings = self.content.settings.clone();
                self.save(&settings);
                self.apply_settings()?;
            }
            Some(UiAction::StartHouse(_) | UiAction::RestartHouse) => {
                self.fight.reset();
                self.refusal = None;
                self.lead = None;
                self.content.arsenal.clear();
            }
            _ => {}
        }
        self.actions.extend(action);
        if self.screens.top() == before {
            self.draw(false)
        } else {
            self.changed_screen()
        }
    }

    fn changed_screen(&mut self) -> Result<(), JsValue> {
        self.input.clear();
        if self.screens.top() == Screen::Playing {
            self.lock_mouse();
        } else if self.mouse_locked {
            self.document.exit_pointer_lock();
        }
        self.draw(true)
    }

    /// Draws the menus again. `entering` plays the entrance of a new screen.
    fn draw(&mut self, entering: bool) -> Result<(), JsValue> {
        let top = self.screens.top();
        let in_house = self.screens.in_house();
        self.content.in_house = in_house;
        self.content.mode = self.screens.mode();
        self.content.looks_at = self.screens.looks_at().map(str::to_owned);
        self.content.listening = self.screens.listening();
        if entering && top == Screen::Shop {
            self.content.shelves = shelves::order(&self.content.shop, self.content.progress());
        }
        let fight_visible = in_house && !matches!(top, Screen::Result(_));
        self.hud.set_hidden(!fight_visible);
        self.backdrop
            .toggle_attribute_with_force("hidden", in_house)?;
        self.root
            .class_list()
            .toggle_with_force("in-house", in_house)?;
        // The window has the tools itself, in the same places.
        self.root
            .class_list()
            .toggle_with_force("tools-open", top == Screen::Arsenal)?;
        self.menus.set_hidden(top == Screen::Playing);

        // A tool that comes along moves to another place, and the focus goes with it.
        let focused = self.screens.focus().filter(|_| !entering);
        let focused = focused.and_then(|index| self.controls.list.get(index));
        let focused = focused.and_then(|(element, _)| element.get_attribute("data-id"));
        let scrolled = self.menus.query_selector(".scroller")?;
        let scrolled = scrolled.filter(|_| !entering).map(|s| s.scroll_top());
        self.menus.set_text_content(None);
        self.controls = Controls::default();
        if let Some(behind) = self.screens.behind_top() {
            let layer = add_html(&self.menus, "div", "layer behind")?;
            layer.set_inert(true);
            menus::draw(&layer, behind, &self.content, &mut Controls::default())?;
        }
        let class = if entering { "layer entering" } else { "layer" };
        let layer = add(&self.menus, "div", class)?;
        menus::draw(&layer, top, &self.content, &mut self.controls)?;
        if let (Some(at), Some(scroller)) = (scrolled, layer.query_selector(".scroller")?) {
            scroller.set_scroll_top(at);
        }
        let left_by = self.screens.left_by().and_then(|button| {
            let is_it = |control: &Control| matches!(control, Control::Press(c) if c == button);
            self.controls.list.iter().position(|(_, c)| is_it(c))
        });
        let again = focused.and_then(|id| {
            let is_it =
                |element: &HtmlElement| element.get_attribute("data-id") == Some(id.clone());
            self.controls.list.iter().position(|(e, _)| is_it(e))
        });
        let focus = left_by.or(again).or(self.screens.focus());
        let focus = focus.unwrap_or(self.controls.first);
        self.focus(focus)
    }

    fn focus(&mut self, index: usize) -> Result<(), JsValue> {
        let last = self.controls.list.len().saturating_sub(1);
        let index = index.min(last);
        if let Some((element, _)) = self.controls.list.get(index) {
            self.screens.remember_focus(index);
            element.focus()?;
        }
        match &self.controls.about {
            Some(about) => about.explain(index),
            None => Ok(()),
        }
    }

    fn navigate(&mut self, nav: Nav) -> Result<(), JsValue> {
        if self.screens.top() == Screen::Playing {
            return if nav == Nav::Back {
                self.pause()
            } else {
                Ok(())
            };
        }
        // The mouse and screen readers move the browser's focus without telling the screens.
        if let Some(index) = self.document.active_element().and_then(|e| control_of(&e)) {
            self.screens.remember_focus(index);
        }
        let current = self.screens.focus().unwrap_or(0);
        match nav {
            Nav::Back => return self.run(Command::Back),
            Nav::Activate => {
                // Pressed again, the chosen one leads on to what the player can do with it.
                let mut choices = self.controls.choices.iter();
                let on = choices.find(|choice| choice.chosen == current);
                return match on.and_then(|choice| choice.then) {
                    Some(next) => self.focus(next),
                    None => self.activate(current),
                };
            }
            Nav::Left | Nav::Right => {
                if let Some((_, Control::Slide(slider))) = self.controls.list.get(current) {
                    return self.step_slider(current, *slider, nav == Nav::Right);
                }
            }
            Nav::Up | Nav::Down => {}
        }
        let areas = self.areas()?;
        let next = next_focus(&areas, current, nav).unwrap_or(current);
        let (next, chooses) = arrive(&self.controls.choices, current, next);
        self.focus(next)?;
        if chooses { self.activate(next) } else { Ok(()) }
    }

    /// Where the controls would be if the window had room for everything. Otherwise the ones that
    /// are scrolled out of view would lie between the buttons below them.
    fn areas(&self) -> Result<Vec<Area>, JsValue> {
        let scroller = self.menus.query_selector(".layer:not(.behind) .scroller")?;
        let hidden = scroller.map(|scroller| {
            let above = f64::from(scroller.scroll_top());
            let all = f64::from(scroller.scroll_height() - scroller.client_height());
            (scroller, above, all - above)
        });
        let area = |element: &HtmlElement| {
            let r = element.get_bounding_client_rect();
            let down = match &hidden {
                Some((scroller, ..)) if scroller.contains(Some(element)) => 0.0,
                Some((scroller, above, _))
                    if r.top() < scroller.get_bounding_client_rect().top() =>
                {
                    -above
                }
                Some((scroller, _, below))
                    if r.bottom() > scroller.get_bounding_client_rect().bottom() =>
                {
                    *below
                }
                _ => 0.0,
            };
            let edges = [r.left(), r.top() + down, r.right(), r.bottom() + down];
            Area(edges.map(|edge| edge as f32))
        };
        let controls = self.controls.list.iter();
        Ok(controls.map(|(element, _)| area(element)).collect())
    }

    fn activate(&mut self, index: usize) -> Result<(), JsValue> {
        match self.controls.list.get(index) {
            Some((_, Control::Press(command))) => {
                let command = command.clone();
                self.run(command)
            }
            // A shake of the head.
            Some((element, Control::Blocked)) => kick(element),
            Some((_, Control::Slide(_))) | None => Ok(()),
        }
    }

    fn step_slider(&mut self, index: usize, slider: Slider, up: bool) -> Result<(), JsValue> {
        let (_, _, step) = slider.range();
        let value = self.content.settings.slider(slider);
        let value = if up {
            value.saturating_add(step)
        } else {
            value.saturating_sub(step)
        };
        self.run(Command::Slide(slider, value))?;
        self.focus(index)
    }

    /// Which control of the top screen an event happened on.
    fn control_at(event: &Event) -> Option<usize> {
        control_of(&event.target()?.dyn_into().ok()?)
    }

    fn click(&mut self, event: &Event) -> Result<(), JsValue> {
        if std::mem::take(&mut self.swallow_click) {
            return Ok(());
        }
        let Some(index) = Self::control_at(event) else {
            return Ok(());
        };
        self.screens.remember_focus(index);
        self.activate(index)
    }

    /// While a slider is dragged only its number changes. Drawing the screen
    /// again would take the slider out of the player's hand.
    fn slider_moved(&mut self, event: &Event) -> Result<(), JsValue> {
        let Some(index) = Self::control_at(event) else {
            return Ok(());
        };
        let Some((element, Control::Slide(slider))) = self.controls.list.get(index) else {
            return Ok(());
        };
        let Some(input) = element.dyn_ref::<HtmlInputElement>() else {
            return Ok(());
        };
        let value = input.value_as_number() as u16;
        let settings = &mut self.content.settings;
        let action = self
            .screens
            .handle(Command::Slide(*slider, value), settings);
        if let Some(output) = element.next_element_sibling() {
            output.set_text_content(Some(&format!("{value}%")));
        }
        self.screens.remember_focus(index);
        // A drag sends dozens of these before the game looks.
        if action != self.actions.last().cloned() {
            self.actions.extend(action);
        }
        Ok(())
    }

    /// Text only grows once the slider is let go, or it would run away from the
    /// mouse.
    fn slider_released(&mut self) -> Result<(), JsValue> {
        let settings = self.content.settings.clone();
        self.save(&settings);
        self.apply_settings()
    }

    // Settings and saves

    fn apply_settings(&mut self) -> Result<(), JsValue> {
        let settings = &self.content.settings;
        let scale = f32::from(settings.text_size) / 100.0;
        let style = self.root.style();
        style.set_property("--text-scale", &scale.to_string())?;
        let classes = self.root.class_list();
        classes.toggle_with_force("calm", settings.reduce_shake)?;
        classes.toggle_with_force("no-flash", settings.reduce_flashing)?;
        self.fight
            .show_keys(&settings.controls, &self.content.layout);
        self.guide.forget();
        Ok(())
    }

    fn load<T: SaveDocument>(&mut self) -> Option<T> {
        let loaded = save::load::<T>(&LocalStore).unwrap_or_else(|error| {
            console::warn_1(&error.to_string().into());
            self.tell(Notice::CannotSave);
            Loaded::Nothing
        });
        if let Some(notice) = Notice::after_load(&loaded) {
            self.tell(notice);
        }
        match loaded {
            Loaded::Latest(document) | Loaded::Backup(document) => Some(document),
            Loaded::Nothing | Loaded::Damaged | Loaded::Newer => None,
        }
    }

    fn save<T: SaveDocument>(&mut self, document: &T) {
        if let Err(error) = save::save(&mut LocalStore, document) {
            console::warn_1(&error.to_string().into());
            self.tell(Notice::from(&error));
        }
    }

    /// Tells the player once. Repeating it after every fight helps nobody.
    fn tell(&mut self, notice: Notice) {
        if !self.told.contains(&notice) {
            self.told.push(notice);
            self.screens.show_notice(notice);
        }
    }

    // Keys and mouse

    fn pause(&mut self) -> Result<(), JsValue> {
        self.input.clear();
        if self.screens.top() == Screen::Playing {
            return self.run(Command::Back);
        }
        Ok(())
    }

    fn key_down(&mut self, event: &Event) -> Result<(), JsValue> {
        let Some(event) = event.dyn_ref::<KeyboardEvent>() else {
            return Ok(());
        };
        // Leave the browser's own shortcuts alone.
        if event.ctrl_key() || event.meta_key() || event.alt_key() {
            return Ok(());
        }
        let code = event.code();
        if self.screens.listening().is_some() {
            return self.key_while_listening(event, &code);
        }
        if self.screens.top() == Screen::Playing {
            return self.key_while_playing(event, &code);
        }
        if self.screens.top() == Screen::Arsenal
            && let Some(action) = self.bound_to(Binding::key(&code))
            && self.key_in_arsenal(event, action)?
        {
            return Ok(());
        }
        let nav = match code.as_str() {
            "ArrowUp" => Nav::Up,
            "ArrowDown" => Nav::Down,
            "ArrowLeft" => Nav::Left,
            "ArrowRight" => Nav::Right,
            "Enter" | "Space" | "NumpadEnter" => Nav::Activate,
            "Escape" => Nav::Back,
            "Tab" => {
                // Everything else is out of reach, so the order just wraps.
                event.prevent_default();
                let count = self.controls.list.len().max(1);
                let step = if event.shift_key() { count - 1 } else { 1 };
                let current = self.screens.focus().unwrap_or(0);
                return self.focus((current + step) % count);
            }
            _ => return Ok(()),
        };
        event.prevent_default();
        // Holding a key may keep moving, but not keep choosing or closing.
        let once = matches!(nav, Nav::Activate | Nav::Back);
        let same_escape =
            nav == Nav::Back && event.time_stamp() - self.mouse_lost_at < SAME_ESCAPE_MS;
        if (once && event.repeat()) || same_escape {
            return Ok(());
        }
        self.navigate(nav)
    }

    fn key_while_listening(&mut self, event: &KeyboardEvent, code: &str) -> Result<(), JsValue> {
        event.prevent_default();
        if event.repeat() {
            return Ok(());
        }
        if code == "Escape" {
            return self.run(Command::Back);
        }
        match Binding::key(code) {
            Some(binding) => self.run(Command::Bind(binding)),
            None => {
                self.content.key_refused = true;
                self.draw(false)
            }
        }
    }

    fn key_while_playing(&mut self, event: &KeyboardEvent, code: &str) -> Result<(), JsValue> {
        if code == "Escape" {
            event.prevent_default();
            return if event.repeat() { Ok(()) } else { self.pause() };
        }
        let Some(action) = self.bound_to(Binding::key(code)) else {
            return Ok(());
        };
        event.prevent_default();
        if event.repeat() {
            return Ok(());
        }
        self.press(action)
    }

    /// A key or button went down during a fight.
    fn press(&mut self, action: GameAction) -> Result<(), JsValue> {
        if action != GameAction::Arsenal {
            self.input.press(action);
            return Ok(());
        }
        // There is nothing in it while the houses are built.
        if self.content.arsenal.is_empty() {
            return Ok(());
        }
        self.run(Command::OpenArsenal)
    }

    /// The keys of the fight also work in the arsenal: one closes it, the numbers take a tool, and
    /// the ones for walking move the focus. Returns whether this was one of them.
    fn key_in_arsenal(
        &mut self,
        event: &KeyboardEvent,
        action: GameAction,
    ) -> Result<bool, JsValue> {
        let nav = match action {
            GameAction::Forward => Nav::Up,
            GameAction::Back => Nav::Down,
            GameAction::Left => Nav::Left,
            GameAction::Right => Nav::Right,
            _ if event.repeat() => return Ok(false),
            GameAction::Arsenal => Nav::Back,
            _ => {
                let mut tools = self.content.arsenal.iter();
                let Some(tool) = tools.find(|one| one.key == Some(action)) else {
                    return Ok(false);
                };
                let pick = Pick::Tool(tool.tool);
                event.prevent_default();
                self.run(Command::Take(pick))?;
                return Ok(true);
            }
        };
        event.prevent_default();
        self.navigate(nav)?;
        Ok(true)
    }

    fn key_up(&mut self, event: &Event) -> Result<(), JsValue> {
        let code = event.dyn_ref::<KeyboardEvent>().map(KeyboardEvent::code);
        if let Some(action) = self.bound_to(code.and_then(|code| Binding::key(&code))) {
            self.input.release(action);
        }
        Ok(())
    }

    fn mouse_down(&mut self, event: &Event) -> Result<(), JsValue> {
        let Some(mouse) = event.dyn_ref::<MouseEvent>() else {
            return Ok(());
        };
        self.swallow_click = false;
        self.mouse_at = mouse_place(event);
        let binding = Binding::mouse(mouse.button());
        if self.screens.listening().is_some() {
            self.swallow_click = mouse.button() == 0;
            event.prevent_default();
            return match binding {
                Some(binding) => self.run(Command::Bind(binding)),
                None => Ok(()),
            };
        }
        if self.screens.top() == Screen::Playing {
            if !self.mouse_locked {
                // The browser may have refused right after Escape. Try again.
                self.lock_mouse();
            }
            if let Some(action) = self.bound_to(binding) {
                event.prevent_default();
                return self.press(action);
            }
        } else if self.screens.top() == Screen::Arsenal
            && (self.bound_to(binding) == Some(GameAction::Arsenal) || Self::is_beside(event))
        {
            event.prevent_default();
            return self.run(Command::Back);
        } else if Self::control_at(event).is_none() {
            // A click beside the buttons must not take the focus away.
            event.prevent_default();
        }
        Ok(())
    }

    fn mouse_up(&mut self, event: &Event) -> Result<(), JsValue> {
        let button = event.dyn_ref::<MouseEvent>().map(MouseEvent::button);
        if let Some(action) = self.bound_to(button.and_then(Binding::mouse)) {
            self.input.release(action);
        }
        Ok(())
    }

    fn mouse_move(&mut self, event: &Event) -> Result<(), JsValue> {
        self.mouse_at = mouse_place(event);
        if self.screens.top() == Screen::Playing
            && event.time_stamp() - self.mouse_locked_at > LOCK_JUMP_MS
            && let Some(mouse) = event.dyn_ref::<MouseEvent>()
        {
            self.input
                .look(mouse.movement_x() as f32, mouse.movement_y() as f32);
        }
        Ok(())
    }

    /// The mouse chooses the tool that the card explains.
    fn mouse_over(&mut self, event: &Event) -> Result<(), JsValue> {
        // A panel that opens under a mouse at rest must not take the focus.
        if self.controls.about.is_none() || mouse_place(event) == self.mouse_at {
            return Ok(());
        }
        match Self::control_at(event) {
            Some(index) if self.screens.focus() != Some(index) => self.focus(index),
            _ => Ok(()),
        }
    }

    /// Whether the mouse is on the fight behind the window with the tools.
    fn is_beside(event: &Event) -> bool {
        let target = event.target().and_then(|t| t.dyn_into::<Element>().ok());
        target.is_some_and(|element| !matches!(element.closest(".panel, .members"), Ok(Some(_))))
    }

    /// The right button is a game button, so no menu may pop up.
    fn context_menu(&mut self, event: &Event) -> Result<(), JsValue> {
        if self.screens.in_house() || self.screens.top() == Screen::Settings {
            event.prevent_default();
        }
        Ok(())
    }

    fn bound_to(&self, binding: Option<Binding>) -> Option<GameAction> {
        self.content.settings.controls.action(binding?)
    }

    /// Losing the mouse is how Escape shows itself while it is locked.
    fn mouse_lock_changed(&mut self, event: &Event) -> Result<(), JsValue> {
        let locked = self.document.pointer_lock_element().is_some();
        let lost = self.mouse_locked && !locked;
        self.mouse_locked = locked;
        if locked {
            self.mouse_locked_at = event.time_stamp();
        }
        if lost && self.screens.top() == Screen::Playing {
            self.mouse_lost_at = event.time_stamp();
            return self.pause();
        }
        if locked && self.screens.top() != Screen::Playing {
            self.document.exit_pointer_lock();
        }
        Ok(())
    }

    /// Hides the pointer and lets the mouse turn without end. If the browser
    /// refuses, the mouse still turns the view while it is over the page.
    fn lock_mouse(&self) {
        // Newer browsers answer with a promise that web-sys doesn't pass on, and
        // a refusal nobody listens to would end up in the console as an error.
        let ask = || -> Result<(), JsValue> {
            let ask = Reflect::get(&self.root, &"requestPointerLock".into())?;
            let answer = ask.dyn_into::<Function>()?.call0(&self.root)?;
            if let Ok(answer) = answer.dyn_into::<Promise>() {
                let refused = Closure::once_into_js(|_: JsValue| {});
                let _ = Reflect::get(&answer, &"catch".into())?
                    .dyn_into::<Function>()?
                    .call1(&answer, &refused)?;
            }
            Ok(())
        };
        // A browser without it is fine too.
        let _ = ask();
    }
}

fn report(result: Result<(), JsValue>) {
    if let Err(error) = result {
        console::error_1(&error);
    }
}
