//! Joins the menus, the display and the saves to the game.

use wars_core::{Owner, Relative};
use wars_gear::save::SaveDocument;
use wars_gear::save::{self, Loaded};
use wars_gear::{FreePlay, Progress, Shop};
use wars_guide::Lessons;
use wars_levels::{Campaign, House, Rules};
use wars_tools::{Item, Kit};
use wars_ui::dom::{LocalStore, Ui};
use wars_ui::fight::{FightView, left};
use wars_ui::guide::{GuideView, Tip};
use wars_ui::screens::{Ending, HouseReport, Mode, Pick};
use wars_ui::{GameAction, Settings, UiAction};
use wasm_bindgen::JsValue;
use web_sys::HtmlElement;

use crate::{Controls, Display, Fight, Helper, Playing, career};

/// The player sees the end of the fight for this many seconds before the result covers it.
const SEE_THE_END: f32 = 4.0;

/// What the page has to do because of the menus.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Request {
    /// Build this house afresh. Holds its place in the campaign.
    Start(usize),
    /// Forget the fight.
    Leave,
    /// Take over the settings.
    Settings,
    /// The player chose this among all tools.
    Take(Pick),
}

pub struct Menus {
    ui: Ui,
    campaign: Campaign,
    shop: Shop,
    /// The same goods with the rules of free play.
    free_shop: Shop,
    progress: Progress,
    free: FreePlay,
    mode: Mode,
    lessons: Lessons,
    /// The house being fought at, as its place in the campaign.
    house: Option<usize>,
    /// The result of this fight is saved, and the player sees it or has seen it.
    finished: bool,
}

impl Menus {
    /// Shows the title inside an element that covers the canvas.
    pub fn new(overlay: &HtmlElement) -> Result<Self, JsValue> {
        let explain = |error: &dyn std::fmt::Display| JsValue::from_str(&error.to_string());
        let campaign = wars_levels::campaign().map_err(|error| explain(&error))?;
        let ui = Ui::new(overlay)?;
        let shop = career::shop(&campaign);
        ui.fill_shop(shop.clone());
        let free_shop = shop.clone().for_free_play();
        let progress = ui.load::<Progress>();
        let progress = progress.unwrap_or_else(|| Progress::new(campaign.stock.start_coins));
        ui.show_progress(&progress, career::house_cards(&campaign, &progress));
        let free: FreePlay = load_quietly();
        let menus = Self {
            ui,
            campaign,
            shop,
            free_shop,
            progress,
            free,
            mode: Mode::default(),
            lessons: load_quietly(),
            house: None,
            finished: false,
        };
        menus.free_changed();
        Ok(menus)
    }

    pub fn house(&self, number: usize) -> &House {
        &self.campaign.houses[number]
    }

    /// What you and the neighbour bring into a fight at this place in the campaign.
    pub fn kits(&self, number: usize) -> [Kit; 2] {
        let campaign = &self.campaign;
        let house = &campaign.houses[number];
        match self.mode {
            Mode::Street => career::kits(campaign, &self.shop, &self.progress, house, self.mode),
            Mode::Free => {
                let shop = &self.free_shop;
                career::kits(campaign, shop, &self.free.player(shop), house, self.mode)
            }
        }
    }

    /// Who of the family comes along to the next fight.
    pub fn family(&self) -> Vec<Helper> {
        match self.mode {
            Mode::Street => career::family(&self.shop, &self.progress),
            Mode::Free => career::family(&self.free_shop, &self.free.player(&self.free_shop)),
        }
    }

    /// Yours and then the neighbour's.
    pub fn houses(&self, number: usize) -> [&House; 2] {
        self.campaign.pair(number)
    }

    /// The house whose sky is over the fight at this place, as its own place in the campaign.
    pub fn sky(&self, number: usize) -> usize {
        let chosen = match self.mode {
            Mode::Street => None,
            Mode::Free => self.free.sky.as_ref(),
        };
        let place = |id: &String| self.campaign.houses.iter().position(|h| h.id == *id);
        chosen.and_then(place).unwrap_or(number)
    }

    /// Covers the picture while this house is built. `None` shows the picture again.
    pub fn show_loading(&self, number: Option<usize>) {
        self.ui
            .show_loading(number.map(|number| self.house(number).name.as_str()));
    }

    pub fn rules(&self) -> &Rules {
        &self.campaign.rules
    }

    pub fn settings(&self) -> Settings {
        self.ui.settings()
    }

    /// Whether the world must stand still.
    pub fn is_paused(&self) -> bool {
        self.ui.is_paused()
    }

    /// Whether the player is in a fight, paused or not.
    pub fn in_house(&self) -> bool {
        self.house.is_some()
    }

    /// Passes the keys and the mouse on, or lets go of them while a menu is open. Returns what
    /// stands in the garden and was chosen by its key.
    pub fn steer(&self, controls: &mut Controls, kit: &Kit) -> Option<Item> {
        if self.ui.is_playing() {
            controls.turn(self.ui.take_look());
            controls.read(|action| self.ui.held(action));
            controls.choose(kit, |action| self.ui.take_pressed(action))
        } else {
            controls.release_all();
            None
        }
    }

    /// Whether the player wants to go back to their garden.
    pub fn wants_home(&self) -> bool {
        self.ui.take_pressed(GameAction::Garden)
    }

    /// Who of the family the player has just asked for something.
    pub fn asks(&self) -> impl Iterator<Item = Relative> {
        let pressed = |who: &Relative| self.ui.take_pressed(GameAction::ask(*who));
        Relative::ALL.into_iter().filter(pressed)
    }

    /// Forgets the keys that were pressed while a fight was built.
    pub fn forget_presses(&self) {
        for action in GameAction::ALL {
            self.ui.take_pressed(action);
        }
    }

    /// The house whose neighbour the player looks at before a fight, as its place in the campaign.
    pub fn looks_at(&self) -> Option<usize> {
        let id = self.ui.meets()?;
        self.campaign.houses.iter().position(|h| h.id == id)
    }

    /// The first house of the street that still stands. `None` once the player has won everywhere.
    pub fn next_house(&self) -> Option<usize> {
        let won = |id: &str| self.progress.house(id).is_some_and(|past| past.completed);
        self.campaign.houses.iter().position(|h| !won(&h.id))
    }

    /// Handles what the player chose since the last frame.
    pub fn take_requests(&mut self) -> Vec<Request> {
        let actions = self.ui.take_actions();
        actions
            .into_iter()
            .filter_map(|action| self.react(action))
            .collect()
    }

    fn react(&mut self, action: UiAction) -> Option<Request> {
        match action {
            UiAction::Play(mode) => {
                self.mode = mode;
                None
            }
            UiAction::StartHouse(id) => {
                let number = self.campaign.houses.iter().position(|h| h.id == id)?;
                Some(self.start(number))
            }
            UiAction::RestartHouse => {
                let number = self.house?;
                Some(self.start(number))
            }
            UiAction::LeaveHouse => {
                self.house = None;
                Some(Request::Leave)
            }
            UiAction::Buy(id) => {
                // The button only works when it can be bought.
                if self.shop.buy(&mut self.progress, &id).is_ok() {
                    self.progress_changed();
                }
                None
            }
            UiAction::Pack(id) if self.mode == Mode::Free => {
                let mut player = self.free.player(&self.free_shop);
                if self.free_shop.pack(&mut player, &id).is_ok() {
                    self.free.remember(&self.free_shop, &player);
                    self.ui.save(&self.free);
                    self.free_changed();
                }
                None
            }
            UiAction::ChooseSky(sky) => {
                self.free.sky = sky;
                self.ui.save(&self.free);
                self.free_changed();
                None
            }
            UiAction::Pack(id) => {
                if self.shop.pack(&mut self.progress, &id).is_ok() {
                    self.progress_changed();
                }
                None
            }
            UiAction::ResetProgress => {
                self.progress = Progress::new(self.campaign.stock.start_coins);
                self.learnt(&Lessons::default());
                self.progress_changed();
                None
            }
            UiAction::Take(pick) => Some(Request::Take(pick)),
            UiAction::SettingsChanged => Some(Request::Settings),
            UiAction::Pause | UiAction::Resume => None,
        }
    }

    fn start(&mut self, number: usize) -> Request {
        self.house = Some(number);
        self.finished = false;
        Request::Start(number)
    }

    /// Shows how the fight is going. Touches the page only where a visible value changed.
    pub fn show(&mut self, playing: &mut Playing, controls: &Controls) {
        if self.house.is_none() {
            return;
        }
        if let Some(why) = playing.take_refusal() {
            self.ui.refuse(why);
        }
        if let Some(coins) = playing.take_praise() {
            self.ui.praise(coins);
        }
        if let Some(seconds) = playing.take_paint() {
            self.ui.paint(seconds);
        }
        if self.ui.explains_tools() {
            playing.guide.tools_opened();
        }
        let intent = controls.intent();
        let fight = &playing.fight;
        let display = Display::new(fight, &intent);
        self.ui.update_fight(&FightView {
            leads_to: playing.lead.goal(),
            ..display.view()
        });
        // Whoever pauses now sees the result at once. The pause menu would let them leave without it.
        if let Some((winner, seconds)) = fight.winner()
            && !self.finished
            && (seconds > SEE_THE_END || self.ui.is_paused())
        {
            self.finish(winner, fight);
        }
    }

    /// What the player has learnt so far.
    pub fn lessons(&self) -> Lessons {
        self.lessons.clone()
    }

    pub fn learnt(&mut self, lessons: &Lessons) {
        self.lessons = lessons.clone();
        self.ui.save(lessons);
    }

    /// `way` leads to what the player chose among all tools.
    pub fn show_guide(&self, view: &GuideView, way: Option<Tip>) {
        self.ui.lead(way);
        self.ui.show_guide(view);
    }

    fn finish(&mut self, winner: Owner, fight: &Fight) {
        let Some(number) = self.house else {
            return;
        };
        self.finished = true;
        let house = &self.campaign.houses[number];
        let theirs = fight.damage(Owner::Neighbour);
        let won = winner == Owner::You;
        let mut report = HouseReport {
            house: house.name.clone(),
            ending: if won { Ending::Won } else { Ending::Lost },
            theirs_left: left(theirs, fight.win_share()),
            yours_left: left(fight.damage(Owner::You), fight.win_share()),
            kept: 0,
            prize: 0,
            last: false,
            news: Vec::new(),
        };
        if self.mode == Mode::Free {
            self.ui.show_result(report);
            return;
        }
        let coins = fight.coins(Owner::You);
        let before = self.progress.clone();
        let pay = career::finish(
            &self.campaign,
            &mut self.progress,
            house,
            theirs,
            coins,
            won,
        );
        let news = self.shop.news(&before, &self.progress);
        report.kept = pay.kept;
        report.prize = pay.prize;
        report.last = career::beat_everybody(&self.campaign, &self.progress)
            && !career::beat_everybody(&self.campaign, &before);
        report.news = news.map(|one| [one.id.clone(), one.name.clone()]).collect();
        self.progress_changed();
        self.ui.show_result(report);
    }

    fn free_changed(&self) {
        let player = self.free.player(&self.free_shop);
        let cards = career::free_cards(&self.campaign);
        self.ui
            .show_free_play(&player, cards, self.free.sky.clone());
    }

    fn progress_changed(&self) {
        self.ui.save(&self.progress);
        let cards = career::house_cards(&self.campaign, &self.progress);
        self.ui.show_progress(&self.progress, cards);
    }
}

/// For what is not worth a message when it is lost: the hints already seen, and the tools packed in
/// free play.
fn load_quietly<T: SaveDocument + Default>() -> T {
    match save::load(&LocalStore) {
        Ok(Loaded::Latest(document) | Loaded::Backup(document)) => document,
        _ => T::default(),
    }
}
