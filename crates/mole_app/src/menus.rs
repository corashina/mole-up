//! Joins the menus, the displays, the shop and the saves to the game.

use mole_gear::kit::UseError;
use mole_gear::save::{self, Loaded};
use mole_gear::{Equipment, GearBalance, Kit, Progress, shop};
use mole_guide::Lessons;
use mole_levels::{Campaign, House, Rules};
use mole_ui::dom::{LocalStore, Ui};
use mole_ui::guide::GuideView;
use mole_ui::hud::{Hint, HudView};
use mole_ui::screens::{Ending, HouseReport};
use mole_ui::{GameAction, Settings, UiAction};
use wasm_bindgen::JsValue;
use web_sys::HtmlElement;

use crate::{Controls, Level, Situation, career};

/// What the page has to do because of the menus.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Request {
    /// Build this house afresh. Holds its place in the campaign.
    Start(usize),
    /// Forget the house.
    Leave,
    /// Take over the settings.
    Settings,
}

struct Attempt {
    house: usize,
    outline: [[f32; 2]; 4],
}

pub struct Menus {
    ui: Ui,
    campaign: Campaign,
    balance: GearBalance,
    progress: Progress,
    lessons: Lessons,
    attempt: Option<Attempt>,
}

impl Menus {
    /// Shows the title inside an element that covers the canvas.
    pub fn new(overlay: &HtmlElement) -> Result<Self, JsValue> {
        let explain = |error: &dyn std::fmt::Display| JsValue::from_str(&error.to_string());
        let campaign = mole_levels::campaign().map_err(|error| explain(&error))?;
        let balance =
            GearBalance::from_json(mole_levels::EQUIPMENT_JSON).map_err(|error| explain(&error))?;
        let ui = Ui::new(overlay, balance.clone())?;
        let progress = ui.load::<Progress>().unwrap_or_default();
        ui.show_progress(&progress, career::house_cards(&campaign, &progress));
        Ok(Self {
            ui,
            campaign,
            balance,
            progress,
            lessons: load_lessons(),
            attempt: None,
        })
    }

    pub fn house(&self, number: usize) -> &House {
        &self.campaign.houses[number]
    }

    /// Covers the picture while this house is built. `None` shows the picture again.
    pub fn show_loading(&self, number: Option<usize>) {
        self.ui
            .show_loading(number.map(|number| self.house(number).name.as_str()));
    }

    /// What the player owns, packed for this house.
    pub fn kit(&self, house: &House) -> Kit {
        Kit::new(&self.balance, &self.progress.loadout, career::plot(house))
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

    /// Whether the player is in a house, paused or not.
    pub fn in_house(&self) -> bool {
        self.attempt.is_some()
    }

    /// Passes the keys and the mouse on, or lets go of them while a menu is open.
    pub fn steer(&self, controls: &mut Controls) {
        if self.ui.is_playing() {
            controls.turn(self.ui.take_look());
            controls.read(|action| self.ui.held(action));
        } else {
            controls.release_all();
        }
    }

    /// Uses the equipment that has a key of its own, and says so when it does nothing.
    pub fn use_equipment(&self, level: &mut Level) {
        let tell = |equipment, used: Result<(), UseError>| {
            let hint = used
                .err()
                .and_then(|error| Hint::for_use_error(equipment, error));
            if let Some(hint) = hint {
                self.ui.flash_hint(hint);
            }
        };
        if self.ui.take_pressed(GameAction::Sonar) {
            tell(Equipment::Sonar, level.ping());
        }
        if self.ui.take_pressed(GameAction::Charge) {
            tell(Equipment::Explosives, level.plant_charge());
        }
    }

    /// Forgets the keys for equipment that were pressed while a house was built.
    pub fn forget_equipment(&self) {
        self.ui.take_pressed(GameAction::Sonar);
        self.ui.take_pressed(GameAction::Charge);
    }

    /// Handles what the player chose since the last frame. `situation` is how the house stands now.
    pub fn take_requests(&mut self, situation: &Situation) -> Vec<Request> {
        let actions = self.ui.take_actions();
        actions
            .into_iter()
            .filter_map(|action| self.react(action, situation))
            .collect()
    }

    fn react(&mut self, action: UiAction, situation: &Situation) -> Option<Request> {
        match action {
            UiAction::StartHouse(id) => {
                let number = self.campaign.houses.iter().position(|h| h.id == id)?;
                Some(self.start(number))
            }
            UiAction::RestartHouse => {
                let number = self.attempt.as_ref()?.house;
                Some(self.start(number))
            }
            UiAction::CashIn => {
                self.finish(Ending::Won, situation);
                None
            }
            UiAction::LeaveHouse => {
                self.attempt = None;
                Some(Request::Leave)
            }
            UiAction::Buy(equipment) => {
                // The shop only offers what the player can pay for.
                if shop::buy(&self.balance, &mut self.progress, equipment).is_ok() {
                    self.progress_changed();
                }
                None
            }
            UiAction::ResetProgress => {
                self.progress = Progress::default();
                self.learnt(&Lessons::default());
                self.progress_changed();
                None
            }
            UiAction::SettingsChanged => Some(Request::Settings),
            UiAction::Pause | UiAction::Resume => None,
        }
    }

    fn start(&mut self, number: usize) -> Request {
        let house = &self.campaign.houses[number];
        self.attempt = Some(Attempt {
            house: number,
            outline: career::outline(house),
        });
        Request::Start(number)
    }

    /// Shows how the house and the mole are doing. Touches the page only where a visible value
    /// changed.
    pub fn show(&mut self, situation: &Situation, heading: f32, kit: &Kit) {
        let Some(attempt) = &self.attempt else {
            return;
        };
        self.ui.update(&HudView {
            hits_left: situation.hits_left,
            alertness: situation.alertness,
            stage: situation.stage,
            collapsed: situation.collapsed,
            target: self.campaign.rules.win_share,
            strain: situation.strain,
            depth_m: -situation.mole[1],
            hint: situation.hint,
            mole: situation.mole,
            heading,
            house_outline: &attempt.outline,
            kit,
        });
        if situation.hits_left == 0 && self.ui.is_playing() {
            self.finish(Ending::Caught, situation);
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

    pub fn show_guide(&self, view: &GuideView) {
        self.ui.show_guide(view);
    }

    fn finish(&mut self, ending: Ending, situation: &Situation) {
        let Some(attempt) = &self.attempt else {
            return;
        };
        let house = &self.campaign.houses[attempt.house];
        let collapsed = situation.collapsed;
        let won = ending == Ending::Won;
        let payout = career::finish(&self.campaign, &mut self.progress, house, collapsed, won);
        let report = HouseReport {
            house: house.name.clone(),
            ending,
            collapsed,
            payout,
        };
        self.progress_changed();
        self.ui.show_result(report);
    }

    fn progress_changed(&self) {
        self.ui.save(&self.progress);
        let cards = career::house_cards(&self.campaign, &self.progress);
        self.ui.show_progress(&self.progress, cards);
    }
}

/// Losing these only means hearing the hints again, so trouble is not worth a message.
fn load_lessons() -> Lessons {
    match save::load(&LocalStore) {
        Ok(Loaded::Latest(lessons) | Loaded::Backup(lessons)) => lessons,
        _ => Lessons::default(),
    }
}
