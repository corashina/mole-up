//! Which screens are open, and what each button does.
//!
//! Screens form a stack. Only the top one takes input, and closing it goes back
//! to the one below with its focus where it was.

use crate::controls::{Binding, GameAction};
use crate::settings::{Settings, Slider, Toggle};
use mole_gear::Equipment;
use mole_gear::save::{Loaded, SaveError};

/// One screen.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Screen {
    /// The first thing the player sees.
    Title,
    /// Picking a house.
    Houses,
    /// Buying equipment.
    Shop,
    /// In a house, with only the HUD showing.
    Playing,
    /// The pause menu.
    Pause,
    /// Volumes, comfort and controls.
    Settings,
    /// Asking before something that can't be undone.
    Confirm(Question),
    /// How the attempt ended.
    Result(Ending),
    /// Something the player should know about their save.
    Notice(Notice),
}

/// What a [`Screen::Confirm`] asks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Question {
    /// Start this house again?
    Restart,
    /// Give up on this house?
    Leave,
    /// Wipe all progress?
    ResetProgress,
    /// The key is taken. Swap the two actions?
    SwapKeys {
        /// The action being bound.
        action: GameAction,
        /// The action that has the key now.
        owner: GameAction,
    },
}

/// How an attempt at a house ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ending {
    /// Enough of it fell down.
    Won,
    /// The guards got the mole three times.
    Caught,
}

/// Trouble with saving that the player must hear about.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Notice {
    /// The browser refuses to store anything.
    CannotSave,
    /// The save belongs to a newer version of the game.
    NewerSave,
    /// The last save was damaged and the one before it was used.
    BackupRestored,
    /// No copy of the save could be read.
    SaveLost,
}

impl Notice {
    /// What to tell the player after loading, if anything.
    pub fn after_load<T>(loaded: &Loaded<T>) -> Option<Self> {
        match loaded {
            Loaded::Nothing | Loaded::Latest(_) => None,
            Loaded::Backup(_) => Some(Self::BackupRestored),
            Loaded::Damaged => Some(Self::SaveLost),
            Loaded::Newer => Some(Self::NewerSave),
        }
    }
}

impl From<&SaveError> for Notice {
    fn from(error: &SaveError) -> Self {
        match error {
            SaveError::Newer => Self::NewerSave,
            SaveError::Store(_) | SaveError::Unwritable(_) => Self::CannotSave,
        }
    }
}

/// What the interface asks the game to do.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UiAction {
    /// Load the house with this id and start playing.
    StartHouse(String),
    /// Put the current house back up and start over.
    RestartHouse,
    /// Unload the current house.
    LeaveHouse,
    /// The world must stand still.
    Pause,
    /// The world may move again.
    Resume,
    /// Enough has collapsed and the player wants the coins. Pay out and call
    /// `Ui::show_result`.
    CashIn,
    /// Buy the next level, save, and call `Ui::show_progress`.
    Buy(Equipment),
    /// Volumes, mouse, comfort or keys changed. They are already saved.
    SettingsChanged,
    /// Wipe the progress, save, and call `Ui::show_progress`.
    ResetProgress,
}

/// What pressing a button in a menu does.
#[derive(Debug, Clone, PartialEq, Eq)]
#[expect(missing_docs, reason = "the names say it all")]
pub enum Command {
    Back,
    OpenHouses,
    OpenShop,
    OpenSettings,
    Start(String),
    Buy(Equipment),
    /// Open a question.
    Ask(Question),
    /// Answer the open question with yes.
    Yes,
    PlayAgain,
    /// From the pause menu, once enough has collapsed.
    CashIn,
    /// From a result: close the house and go to the shop.
    SpendCoins,
    Flip(Toggle),
    Slide(Slider, u16),
    /// Wait for a key or button for this action.
    Listen(GameAction),
    /// The key or button the player pressed.
    Bind(Binding),
    ResetControls,
}

#[derive(Debug, Clone, Copy)]
struct Open {
    screen: Screen,
    focus: Option<usize>,
}

/// The open screens.
#[derive(Debug, Clone)]
pub struct Screens {
    stack: Vec<Open>,
    listening: Option<GameAction>,
}

impl Default for Screens {
    fn default() -> Self {
        let title = Open {
            screen: Screen::Title,
            focus: None,
        };
        Self {
            stack: vec![title],
            listening: None,
        }
    }
}

impl Screens {
    /// The screen that takes input.
    pub fn top(&self) -> Screen {
        self.stack.last().map_or(Screen::Title, |open| open.screen)
    }

    /// The menu to show, dimmed and out of reach, behind a question or notice.
    pub fn behind_top(&self) -> Option<Screen> {
        if !matches!(self.top(), Screen::Confirm(_) | Screen::Notice(_)) {
            return None;
        }
        let below = self.stack.len().checked_sub(2)?;
        Some(self.stack[below].screen).filter(|&screen| screen != Screen::Playing)
    }

    /// Whether a house is loaded, so the HUD should show.
    pub fn in_house(&self) -> bool {
        self.house_position().is_some()
    }

    /// Whether the world must stand still. A result screen lets it move, so the
    /// last pieces can finish falling.
    pub fn is_paused(&self) -> bool {
        self.house_position().is_some_and(|house| {
            self.stack[house + 1..]
                .iter()
                .any(|open| !matches!(open.screen, Screen::Result(_)))
        })
    }

    /// The action waiting for a new key, if any.
    pub fn listening(&self) -> Option<GameAction> {
        self.listening
    }

    /// The control that had the focus when the top screen was last on top.
    pub fn focus(&self) -> Option<usize> {
        self.stack.last()?.focus
    }

    /// Remembers which control of the top screen has the focus.
    pub fn remember_focus(&mut self, index: usize) {
        if let Some(open) = self.stack.last_mut() {
            open.focus = Some(index);
        }
    }

    /// Shows how the attempt ended. Does nothing when no house is loaded.
    pub fn show_result(&mut self, ending: Ending) {
        if let Some(house) = self.house_position() {
            self.stack.truncate(house + 1);
            self.push(Screen::Result(ending));
        }
    }

    /// Shows a notice on top of everything.
    pub fn show_notice(&mut self, notice: Notice) {
        self.push(Screen::Notice(notice));
    }

    /// Carries out a button press or a key like Escape.
    pub fn handle(&mut self, command: Command, settings: &mut Settings) -> Option<UiAction> {
        match command {
            Command::Back => return self.back(),
            Command::OpenHouses => self.push(Screen::Houses),
            Command::OpenShop => self.push(Screen::Shop),
            Command::OpenSettings => self.push(Screen::Settings),
            Command::Ask(question) => self.push(Screen::Confirm(question)),
            Command::Start(id) => {
                self.push(Screen::Playing);
                return Some(UiAction::StartHouse(id));
            }
            Command::Buy(equipment) => return Some(UiAction::Buy(equipment)),
            Command::Yes => return self.accept(settings),
            Command::PlayAgain => {
                self.pop();
                return Some(UiAction::RestartHouse);
            }
            Command::CashIn => return Some(UiAction::CashIn),
            Command::SpendCoins => {
                let action = self.leave_house();
                self.push(Screen::Shop);
                return Some(action);
            }
            Command::Flip(toggle) => {
                settings.flip(toggle);
                return Some(UiAction::SettingsChanged);
            }
            Command::Slide(slider, value) => {
                settings.set_slider(slider, value);
                return Some(UiAction::SettingsChanged);
            }
            Command::Listen(action) => self.listening = Some(action),
            Command::Bind(binding) => {
                let action = self.listening.take()?;
                match settings.controls.rebind(action, binding) {
                    Ok(()) => return Some(UiAction::SettingsChanged),
                    Err(owner) => {
                        self.push(Screen::Confirm(Question::SwapKeys { action, owner }));
                    }
                }
            }
            Command::ResetControls => {
                settings.controls = Default::default();
                return Some(UiAction::SettingsChanged);
            }
        }
        None
    }

    fn back(&mut self) -> Option<UiAction> {
        if self.listening.take().is_some() {
            return None;
        }
        match self.top() {
            Screen::Title => None,
            Screen::Playing => {
                self.push(Screen::Pause);
                Some(UiAction::Pause)
            }
            Screen::Pause => {
                self.pop();
                Some(UiAction::Resume)
            }
            Screen::Result(_) => Some(self.leave_house()),
            _ => {
                self.pop();
                None
            }
        }
    }

    fn accept(&mut self, settings: &mut Settings) -> Option<UiAction> {
        let Screen::Confirm(question) = self.top() else {
            return None;
        };
        self.pop();
        Some(match question {
            Question::Restart => {
                let house = self.house_position()?;
                self.stack.truncate(house + 1);
                UiAction::RestartHouse
            }
            Question::Leave => self.leave_house(),
            Question::ResetProgress => UiAction::ResetProgress,
            Question::SwapKeys { action, owner } => {
                settings.controls.swap(action, owner);
                UiAction::SettingsChanged
            }
        })
    }

    fn leave_house(&mut self) -> UiAction {
        if let Some(house) = self.house_position() {
            self.stack.truncate(house);
        }
        UiAction::LeaveHouse
    }

    fn house_position(&self) -> Option<usize> {
        self.stack
            .iter()
            .position(|open| open.screen == Screen::Playing)
    }

    fn push(&mut self, screen: Screen) {
        self.stack.push(Open {
            screen,
            focus: None,
        });
    }

    fn pop(&mut self) {
        // The title always stays.
        if self.stack.len() > 1 {
            self.stack.pop();
        }
    }
}

/// A house as the player sees it when picking one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HouseCard {
    /// The house's permanent id.
    pub id: String,
    /// Its name.
    pub name: String,
    /// One short line about who guards it, or why it is locked.
    pub remark: String,
    /// How big to draw it, 1 for a shed to 10 for a mansion.
    pub size: u8,
    /// Whether it can't be played yet.
    pub locked: bool,
}

/// The numbers for the result screen.
#[derive(Debug, Clone, PartialEq)]
pub struct HouseReport {
    /// The house's name.
    pub house: String,
    /// How it ended.
    pub ending: Ending,
    /// How much collapsed, 0 to 1.
    pub collapsed: f32,
    /// Coins earned.
    pub payout: u32,
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Player {
        screens: Screens,
        settings: Settings,
    }

    impl Player {
        fn does(&mut self, command: Command) -> Option<UiAction> {
            self.screens.handle(command, &mut self.settings)
        }
    }

    fn at_title() -> Player {
        Player {
            screens: Screens::default(),
            settings: Settings::default(),
        }
    }

    fn in_house() -> Player {
        let mut player = at_title();
        player.does(Command::OpenHouses);
        player.does(Command::Start("shed".to_owned()));
        player
    }

    #[test]
    fn picking_a_house_starts_it() {
        let mut player = at_title();
        player.does(Command::OpenHouses);
        assert_eq!(
            player.does(Command::Start("shed".to_owned())),
            Some(UiAction::StartHouse("shed".to_owned()))
        );
        assert_eq!(player.screens.top(), Screen::Playing);
    }

    #[test]
    fn back_on_the_title_stays_there() {
        let mut player = at_title();
        assert_eq!(player.does(Command::Back), None);
        assert_eq!(player.screens.top(), Screen::Title);
    }

    #[test]
    fn back_while_playing_pauses_and_back_again_resumes() {
        let mut player = in_house();
        assert_eq!(player.does(Command::Back), Some(UiAction::Pause));
        assert!(player.screens.is_paused());
        assert_eq!(player.does(Command::Back), Some(UiAction::Resume));
        assert!(!player.screens.is_paused());
    }

    #[test]
    fn settings_over_pause_go_back_to_pause_and_stay_paused() {
        let mut player = in_house();
        player.does(Command::Back);
        player.does(Command::OpenSettings);
        assert!(player.screens.is_paused());
        player.does(Command::Back);
        assert_eq!(player.screens.top(), Screen::Pause);
    }

    #[test]
    fn focus_comes_back_when_the_screen_above_closes() {
        let mut player = in_house();
        player.does(Command::Back);
        player.screens.remember_focus(2);
        player.does(Command::OpenSettings);
        assert_eq!(player.screens.focus(), None);
        player.does(Command::Back);
        assert_eq!(player.screens.focus(), Some(2));
    }

    #[test]
    fn saying_no_to_leaving_keeps_the_house() {
        let mut player = in_house();
        player.does(Command::Back);
        player.does(Command::Ask(Question::Leave));
        assert_eq!(player.screens.behind_top(), Some(Screen::Pause));
        assert_eq!(player.does(Command::Back), None);
        assert_eq!(player.screens.top(), Screen::Pause);
    }

    #[test]
    fn saying_yes_to_leaving_goes_to_the_houses() {
        let mut player = in_house();
        player.does(Command::Back);
        player.does(Command::Ask(Question::Leave));
        assert_eq!(player.does(Command::Yes), Some(UiAction::LeaveHouse));
        assert_eq!(player.screens.top(), Screen::Houses);
    }

    #[test]
    fn restarting_from_pause_goes_straight_to_playing() {
        let mut player = in_house();
        player.does(Command::Back);
        player.does(Command::Ask(Question::Restart));
        assert_eq!(player.does(Command::Yes), Some(UiAction::RestartHouse));
        assert_eq!(player.screens.top(), Screen::Playing);
    }

    #[test]
    fn result_does_not_pause_the_falling_house() {
        let mut player = in_house();
        player.screens.show_result(Ending::Won);
        assert!(!player.screens.is_paused());
    }

    #[test]
    fn result_leads_to_the_shop_and_then_to_the_houses() {
        let mut player = in_house();
        player.screens.show_result(Ending::Caught);
        assert_eq!(player.does(Command::SpendCoins), Some(UiAction::LeaveHouse));
        assert_eq!(player.screens.top(), Screen::Shop);
        player.does(Command::Back);
        assert_eq!(player.screens.top(), Screen::Houses);
    }

    #[test]
    fn result_without_a_house_is_ignored() {
        let mut player = at_title();
        player.screens.show_result(Ending::Won);
        assert_eq!(player.screens.top(), Screen::Title);
    }

    #[test]
    fn notice_during_play_pauses() {
        let mut player = in_house();
        player.screens.show_notice(Notice::CannotSave);
        assert!(player.screens.is_paused());
    }

    #[test]
    fn taken_key_offers_a_swap_and_yes_swaps() {
        let mut player = at_title();
        player.does(Command::OpenSettings);
        player.does(Command::Listen(GameAction::Sonar));
        player.does(Command::Bind(Binding::Key("KeyM")));
        assert_eq!(
            player.screens.top(),
            Screen::Confirm(Question::SwapKeys {
                action: GameAction::Sonar,
                owner: GameAction::Map
            })
        );
        assert_eq!(player.does(Command::Yes), Some(UiAction::SettingsChanged));
        let controls = &player.settings.controls;
        assert_eq!(controls.binding(GameAction::Sonar), Binding::Key("KeyM"));
        assert_eq!(controls.binding(GameAction::Map), Binding::Key("KeyQ"));
    }

    #[test]
    fn escape_while_waiting_for_a_key_only_stops_waiting() {
        let mut player = at_title();
        player.does(Command::OpenSettings);
        player.does(Command::Listen(GameAction::Sonar));
        player.does(Command::Back);
        assert_eq!(player.screens.listening(), None);
        assert_eq!(player.screens.top(), Screen::Settings);
    }

    #[test]
    fn damaged_save_with_a_backup_tells_the_player() {
        assert_eq!(
            Notice::after_load(&Loaded::Backup(())),
            Some(Notice::BackupRestored)
        );
    }
}
