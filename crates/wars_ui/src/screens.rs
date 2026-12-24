//! Which screens are open, and what each button does.
//!
//! Screens form a stack. Only the top one takes input, and closing it goes back
//! to the one below with its focus where it was.

use crate::arsenal::Group;
use crate::controls::{Binding, GameAction};
use crate::settings::{Page, Settings, Slider, Toggle};
use wars_gear::save::{Loaded, SaveError};
use wars_tools::Tool;

/// One screen.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Screen {
    /// The first thing the player sees.
    #[default]
    Title,
    /// Picking a neighbour.
    Houses,
    /// Before a fight: who lives there, and what to take along. Holds the place of the house in the
    /// list.
    Meet(usize),
    /// Buying and improving tools.
    Shop,
    /// In a fight, with only the display showing.
    Playing,
    /// Everything that the player has with them, over the fight, which waits.
    Arsenal,
    /// The pause menu.
    Pause,
    /// Volumes, comfort and controls.
    Settings,
    /// Asking before something that can't be undone.
    Confirm(Question),
    /// How the fight ended.
    Result(Ending),
    /// Something the player should know about their save.
    Notice(Notice),
}

/// Which of the two games the player is in.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Mode {
    /// Beat the neighbours one after another, and buy tools with the coins.
    #[default]
    Street,
    /// Every house is open and every tool is there. Nothing counts.
    Free,
}

/// What a [`Screen::Confirm`] asks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Question {
    /// Start this fight again?
    Restart,
    /// Give up on this fight?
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

/// How a fight ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ending {
    /// Enough of the neighbour's house fell down.
    Won,
    /// Enough of the player's house fell down.
    Lost,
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

/// Something in the arsenal that the player wants to use.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pick {
    /// A tool for the hand, or something that stands in the garden.
    Tool(Tool),
    /// The pile of planks.
    Planks,
}

/// What the interface asks the game to do.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UiAction {
    /// What follows belongs to this mode.
    Play(Mode),
    /// Load the house with this id and start playing.
    StartHouse(String),
    /// Put both houses back up and start over.
    RestartHouse,
    /// Buy the tool with this id, or its next improvement, and call `Ui::show_progress`.
    Buy(String),
    /// Take the tool with this id along, or leave it at home, and call `Ui::show_progress`.
    Pack(String),
    /// Take this in the hand, or show the way to it if it stands in the garden.
    Take(Pick),
    /// Unload the current house.
    LeaveHouse,
    /// The world must stand still.
    Pause,
    /// The world may move again.
    Resume,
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
    OpenHouses(Mode),
    OpenShop,
    /// Open another shelf of the shop.
    OpenShelf(Group),
    /// Look closely at the goods with this id.
    LookAt(String),
    OpenArsenal,
    Take(Pick),
    OpenSettings,
    /// Turn to another page of the settings.
    OpenPage(Page),
    /// Get ready for a house, by its place in the list.
    Meet(usize),
    /// Get ready for the last house again.
    MeetAgain,
    Start(String),
    Buy(String),
    Pack(String),
    /// Open a question.
    Ask(Question),
    /// Answer the open question with yes.
    Yes,
    PlayAgain,
    Flip(Toggle),
    Slide(Slider, u16),
    /// Wait for a key or button for this action.
    Listen(GameAction),
    /// The key or button the player pressed.
    Bind(Binding),
    ResetControls,
}

#[derive(Debug, Clone)]
struct Open {
    screen: Screen,
    focus: Option<usize>,
    /// The button that opened the screen above this one.
    left_by: Option<Command>,
}

/// The open screens.
#[derive(Debug, Clone)]
pub struct Screens {
    stack: Vec<Open>,
    listening: Option<GameAction>,
    last_met: usize,
    /// The open shelf of the shop, and the id of what the player looks at there. The shop chooses
    /// for a player who has not.
    shelf: Option<Group>,
    looks_at: Option<String>,
    page: Page,
    mode: Mode,
}

impl Default for Screens {
    fn default() -> Self {
        let title = Open {
            screen: Screen::Title,
            focus: None,
            left_by: None,
        };
        Self {
            stack: vec![title],
            listening: None,
            last_met: 0,
            shelf: None,
            looks_at: None,
            page: Page::default(),
            mode: Mode::default(),
        }
    }
}

impl Screens {
    /// The screen that takes input.
    pub fn top(&self) -> Screen {
        self.stack.last().map_or(Screen::Title, |open| open.screen)
    }

    /// The house that the player may fight at next, as its place in the list.
    pub fn meets(&self) -> Option<usize> {
        self.stack.iter().rev().find_map(|open| match open.screen {
            Screen::Meet(house) => Some(house),
            _ => None,
        })
    }

    /// The mode that the player chose last.
    pub fn mode(&self) -> Mode {
        self.mode
    }

    /// The shelf of the shop that the player has opened, if any.
    pub fn shelf(&self) -> Option<Group> {
        self.shelf
    }

    /// Id of what the player looks at in the shop, if they have chosen something.
    pub fn looks_at(&self) -> Option<&str> {
        self.looks_at.as_deref()
    }

    /// The open page of the settings.
    pub fn page(&self) -> Page {
        self.page
    }

    /// The menu to show, dimmed and out of reach, behind a question or notice.
    pub fn behind_top(&self) -> Option<Screen> {
        if !matches!(self.top(), Screen::Confirm(_) | Screen::Notice(_)) {
            return None;
        }
        let below = self.stack.len().checked_sub(2)?;
        Some(self.stack[below].screen).filter(|&screen| screen != Screen::Playing)
    }

    /// Whether a house is loaded, so the display should show.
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

    /// The button that led away from the top screen, until the focus moves on. A tool from the
    /// shop puts one more control on the screen below, so there its number alone can be wrong.
    pub fn left_by(&self) -> Option<&Command> {
        self.stack.last()?.left_by.as_ref()
    }

    /// Remembers which control of the top screen has the focus.
    pub fn remember_focus(&mut self, index: usize) {
        if let Some(open) = self.stack.last_mut() {
            open.focus = Some(index);
            open.left_by = None;
        }
    }

    /// Shows how the fight ended. Does nothing when no house is loaded.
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
        let button = command.clone();
        match command {
            Command::Back => return self.back(),
            Command::OpenHouses(mode) => {
                self.mode = mode;
                self.open(Screen::Houses, button);
                return Some(UiAction::Play(mode));
            }
            Command::OpenShop => {
                (self.shelf, self.looks_at) = (None, None);
                self.open(Screen::Shop, button);
            }
            Command::OpenShelf(group) => (self.shelf, self.looks_at) = (Some(group), None),
            Command::LookAt(id) => self.looks_at = Some(id),
            Command::OpenArsenal => {
                if self.top() == Screen::Playing {
                    self.push(Screen::Arsenal);
                    return Some(UiAction::Pause);
                }
            }
            Command::Take(pick) => {
                if self.top() == Screen::Arsenal {
                    self.pop();
                    return Some(UiAction::Take(pick));
                }
            }
            Command::OpenSettings => {
                self.page = Page::default();
                self.open(Screen::Settings, button);
            }
            Command::OpenPage(page) => {
                self.listening = None;
                self.page = page;
            }
            Command::Meet(house) => {
                self.last_met = house;
                self.open(Screen::Meet(house), button);
            }
            Command::MeetAgain => self.open(Screen::Meet(self.last_met), button),
            Command::Buy(id) => {
                // The shop must not go on to something else once this is bought.
                self.looks_at = Some(id.clone());
                return Some(UiAction::Buy(id));
            }
            Command::Pack(id) => return Some(UiAction::Pack(id)),
            Command::Ask(question) => self.open(Screen::Confirm(question), button),
            Command::Start(id) => {
                // A fight ends at the list of houses, also one that began after another.
                if let Some(house) = self.house_position() {
                    self.stack.truncate(house);
                }
                if matches!(self.top(), Screen::Meet(_)) {
                    self.pop();
                }
                self.push(Screen::Playing);
                return Some(UiAction::StartHouse(id));
            }
            Command::Yes => return self.accept(settings),
            Command::PlayAgain => {
                self.pop();
                return Some(UiAction::RestartHouse);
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
            Screen::Pause | Screen::Arsenal => {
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

    fn open(&mut self, screen: Screen, button: Command) {
        if let Some(below) = self.stack.last_mut() {
            below.left_by = Some(button);
        }
        self.push(screen);
    }

    fn push(&mut self, screen: Screen) {
        self.stack.push(Open {
            screen,
            focus: None,
            left_by: None,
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
    /// Who lives there, such as "Pensioner".
    pub who: String,
    /// A hint at their weak point.
    pub hint: String,
    /// Id and name of the tool they like best.
    pub favourite: Option<(String, String)>,
    /// Coins for beating them now.
    pub prize: u32,
    /// How big to draw it, 1 for a shed to 10 for a mansion.
    pub size: u8,
    /// Whether it can't be played yet.
    pub locked: bool,
}

/// The numbers for the result screen.
#[derive(Debug, Clone, PartialEq)]
pub struct HouseReport {
    /// The name of the neighbour's house.
    pub house: String,
    /// How it ended.
    pub ending: Ending,
    /// How much of the neighbour's house fell, 0 to 1.
    pub theirs: f32,
    /// How much of the player's house fell, 0 to 1.
    pub yours: f32,
    /// What is left of the coins from the damage.
    pub kept: u32,
    /// Coins for the win.
    pub prize: u32,
    /// This was the last neighbour who was still unbeaten.
    pub last: bool,
    /// Names of what this win brought into the shop.
    pub news: Vec<String>,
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
        player.does(Command::OpenHouses(Mode::Street));
        player.does(Command::Start("cottage".to_owned()));
        player
    }

    #[test]
    fn picking_a_house_starts_it() {
        let mut player = at_title();
        player.does(Command::OpenHouses(Mode::Street));
        assert_eq!(
            player.does(Command::Start("cottage".to_owned())),
            Some(UiAction::StartHouse("cottage".to_owned()))
        );
        assert_eq!(player.screens.top(), Screen::Playing);
    }

    #[test]
    fn the_title_leads_to_both_modes() {
        let mut player = at_title();
        for mode in [Mode::Free, Mode::Street] {
            let action = player.does(Command::OpenHouses(mode));
            assert_eq!(action, Some(UiAction::Play(mode)));
            assert_eq!(player.screens.top(), Screen::Houses);
            assert_eq!(player.screens.mode(), mode);
            player.does(Command::Back);
        }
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
    fn the_fight_waits_while_the_player_looks_through_the_arsenal() {
        let mut player = in_house();
        assert_eq!(player.does(Command::OpenArsenal), Some(UiAction::Pause));
        assert_eq!(player.screens.top(), Screen::Arsenal);
        assert!(player.screens.is_paused());
        let pick = Pick::Tool(Tool::Rocks);
        assert_eq!(player.does(Command::Take(pick)), Some(UiAction::Take(pick)));
        assert_eq!(player.screens.top(), Screen::Playing);
        player.does(Command::OpenArsenal);
        assert_eq!(player.does(Command::Back), Some(UiAction::Resume));
        assert_eq!(player.screens.top(), Screen::Playing);
    }

    #[test]
    fn there_is_no_arsenal_outside_of_a_fight() {
        let mut player = at_title();
        assert_eq!(player.does(Command::OpenArsenal), None);
        assert_eq!(player.screens.top(), Screen::Title);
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
        assert_eq!(player.screens.left_by(), Some(&Command::OpenSettings));
        player.screens.remember_focus(1);
        assert_eq!(player.screens.left_by(), None);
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
    fn closing_a_result_goes_to_the_houses() {
        let mut player = in_house();
        player.screens.show_result(Ending::Lost);
        assert_eq!(player.does(Command::Back), Some(UiAction::LeaveHouse));
        assert_eq!(player.screens.top(), Screen::Houses);
    }

    #[test]
    fn getting_ready_comes_before_a_fight_and_not_after_it() {
        let mut player = at_title();
        player.does(Command::OpenHouses(Mode::Street));
        player.does(Command::Meet(2));
        player.does(Command::OpenShop);
        player.does(Command::Back);
        assert_eq!(player.screens.top(), Screen::Meet(2));
        player.does(Command::Start("cottage".to_owned()));
        assert_eq!(player.screens.top(), Screen::Playing);
        player.screens.show_result(Ending::Won);
        player.does(Command::Back);
        assert_eq!(player.screens.top(), Screen::Houses);
    }

    #[test]
    fn the_shop_stays_with_what_was_bought() {
        let mut player = at_title();
        player.does(Command::OpenHouses(Mode::Street));
        player.does(Command::OpenShop);
        player.does(Command::OpenShelf(Group::Phone));
        assert_eq!(player.screens.shelf(), Some(Group::Phone));
        player.does(Command::Buy("plane".to_owned()));
        assert_eq!(player.screens.looks_at(), Some("plane"));
        player.does(Command::OpenShelf(Group::Hand));
        assert_eq!(player.screens.looks_at(), None);
        player.does(Command::Back);
        player.does(Command::OpenShop);
        assert_eq!(player.screens.shelf(), None, "the shop chooses again");
    }

    #[test]
    fn a_lost_fight_can_be_prepared_again() {
        let mut player = at_title();
        player.does(Command::OpenHouses(Mode::Street));
        player.does(Command::Meet(2));
        player.does(Command::Start("cottage".to_owned()));
        player.screens.show_result(Ending::Lost);
        player.does(Command::MeetAgain);
        assert_eq!(player.screens.top(), Screen::Meet(2));
        assert!(player.screens.is_paused(), "the old fight waits");
        assert_eq!(
            player.does(Command::Start("cottage".to_owned())),
            Some(UiAction::StartHouse("cottage".to_owned()))
        );
        assert_eq!(player.screens.top(), Screen::Playing);
        assert!(!player.screens.is_paused());
        player.screens.show_result(Ending::Won);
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
        player.does(Command::Listen(GameAction::Interact));
        player.does(Command::Bind(Binding::Key("KeyR")));
        assert_eq!(
            player.screens.top(),
            Screen::Confirm(Question::SwapKeys {
                action: GameAction::Interact,
                owner: GameAction::Garden
            })
        );
        assert_eq!(player.does(Command::Yes), Some(UiAction::SettingsChanged));
        let controls = &player.settings.controls;
        assert_eq!(controls.binding(GameAction::Interact), Binding::Key("KeyR"));
        assert_eq!(controls.binding(GameAction::Garden), Binding::Key("KeyE"));
    }

    #[test]
    fn escape_while_waiting_for_a_key_only_stops_waiting() {
        let mut player = at_title();
        player.does(Command::OpenSettings);
        player.does(Command::Listen(GameAction::Interact));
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
