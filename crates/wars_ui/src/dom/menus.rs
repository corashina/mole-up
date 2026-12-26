//! Draws one menu screen. A screen is thrown away and drawn again whenever
//! something on it changes, which only happens when the player presses a button.

use super::build::{Control, Controls, add, add_text};
use super::pictures;
use super::{arsenal, goods, settings, shop};
use crate::controls::GameAction;
use crate::family::FamilyView;
use crate::fight::ToolValues;
use crate::screens::{Command, Ending, HouseCard, HouseReport, Mode, Notice, Question, Screen};
use crate::settings::Settings;
use crate::text::{self, KeyLayout, button, heading};
use wars_gear::{Progress, Shop};
use wasm_bindgen::JsValue;
use web_sys::Element;

/// What the player has in one of the modes.
#[derive(Default)]
pub(super) struct Player {
    pub progress: Progress,
    pub houses: Vec<HouseCard>,
    /// The house whose sky they have chosen for every fight.
    pub sky: Option<String>,
}

/// Everything a menu may show.
pub(super) struct Content {
    pub mode: Mode,
    pub street: Player,
    pub free: Player,
    pub shop: Shop,
    /// The same goods with the rules of free play.
    pub free_shop: Shop,
    /// The ids of the goods in the order in which they stand in the shop, see
    /// [`order`](crate::shelves::order).
    pub shelves: Vec<String>,
    /// The id of what the player looks at in the shop or before a fight.
    pub looks_at: Option<String>,
    /// What the player has with them in this fight, how many planks, and who helps.
    pub arsenal: Vec<ToolValues>,
    pub planks: Option<u8>,
    pub family: FamilyView,
    /// Id of the tool that the player has bought with the last press.
    pub just_bought: Option<String>,
    pub report: Option<HouseReport>,
    pub settings: Settings,
    pub layout: KeyLayout,
    pub listening: Option<GameAction>,
    /// The last key pressed while listening can't be used.
    pub key_refused: bool,
    pub in_house: bool,
}

impl Content {
    pub fn is_free(&self) -> bool {
        self.mode == Mode::Free
    }

    /// The player in the mode that is open.
    pub fn player(&self) -> &Player {
        match self.mode {
            Mode::Street => &self.street,
            Mode::Free => &self.free,
        }
    }

    pub fn progress(&self) -> &Progress {
        &self.player().progress
    }

    /// The shop with the rules of the mode that is open.
    pub fn shop(&self) -> &Shop {
        match self.mode {
            Mode::Street => &self.shop,
            Mode::Free => &self.free_shop,
        }
    }

    /// What is printed on the key for an action.
    pub fn key(&self, action: GameAction) -> String {
        text::binding(self.settings.controls.binding(action), &self.layout)
    }

    /// Puts the player's own keys into a text about a tool.
    pub fn with_keys(&self, how: &str) -> String {
        let keys = text::arsenal::KEYS.map(|(_, action)| self.key(action));
        text::arsenal::with_keys(how, &keys)
    }
}

pub(super) type Drawn = Result<(), JsValue>;

/// Draws a screen into `parent` and fills in its controls.
pub(super) fn draw(
    parent: &Element,
    screen: Screen,
    content: &Content,
    controls: &mut Controls,
) -> Drawn {
    controls.screen = screen;
    match screen {
        Screen::Title => title(parent, controls),
        Screen::Houses => houses(parent, content, controls),
        Screen::Meet(house) => arsenal::meet(parent, house, content, controls),
        Screen::Shop => shop::draw(parent, content, controls),
        Screen::Playing => Ok(()),
        Screen::Arsenal => arsenal::during_a_fight(parent, content, controls),
        Screen::Pause => pause(parent, controls),
        Screen::Settings => settings::draw(parent, content, controls),
        Screen::Confirm(question) => confirm(parent, question, content, controls),
        Screen::Result(_) => result(parent, content, controls),
        Screen::Notice(kind) => notice(parent, kind, controls),
    }
}

fn title(parent: &Element, controls: &mut Controls) -> Drawn {
    let page = panel(parent, "title", text::GAME)?;
    let name = add(&page, "h1", "")?;
    name.set_attribute("aria-label", text::GAME)?;
    pictures::logo(&name)?;
    add_text(&page, "p", "tagline", text::TAGLINE)?;
    let signs = add(&page, "div", "signpost")?;
    for (class, label, note, command) in [
        (
            "sign main",
            button::PLAY,
            text::PLAY_NOTE,
            Command::OpenHouses(Mode::Street),
        ),
        (
            "sign",
            button::FREE_PLAY,
            text::FREE_PLAY_NOTE,
            Command::OpenHouses(Mode::Free),
        ),
        (
            "sign",
            button::SETTINGS,
            text::SETTINGS_NOTE,
            Command::OpenSettings,
        ),
    ] {
        let sign = controls.button(&signs, class, "", command)?;
        add_text(&sign, "b", "", label)?;
        add_text(&sign, "span", "", note)?;
        sign.set_attribute("aria-label", label)?;
        sign.set_attribute("aria-description", note)?;
    }
    Ok(())
}

fn houses(parent: &Element, content: &Content, controls: &mut Controls) -> Drawn {
    let title = if content.is_free() {
        heading::ANY_HOUSE
    } else {
        heading::HOUSES
    };
    let page = panel(parent, "board houses", title)?;
    let (houses, progress) = (&content.player().houses, content.progress());
    let down = |house: &HouseCard| progress.house(&house.id).is_some_and(|r| r.completed);
    let count = houses.iter().filter(|house| down(house)).count();
    let count = text::flattened(count, houses.len());
    top_row(&page, title, &count, content, controls)?;
    let lots = scroller(&page, "lots")?;
    // The first house still standing is the one to play next.
    let next = houses
        .iter()
        .position(|house| !house.locked && !down(house));
    controls.first = controls.list.len() + next.unwrap_or(0);
    for (number, house) in houses.iter().enumerate() {
        let lot = add(&lots, "button", "lot")?;
        lot.set_attribute("type", "button")?;
        if down(house) {
            pictures::rubble(&lot, "house")?;
        } else {
            pictures::house(&lot, "house", house.size)?;
        }
        // The neighbour comes first, as on every other screen.
        add_text(&lot, "span", "name", &house.who)?;
        add_text(&lot, "span", "remark", &house.name)?;
        let is_next = next == Some(number) && !content.is_free();
        lot.toggle_attribute_with_force("data-next", is_next)?;
        let foot = add(&lot, "span", "foot")?;
        if house.locked {
            pictures::icon(&foot, "icon", pictures::LOCK)?;
            foot.set_attribute("role", "img")?;
            foot.set_attribute("aria-label", heading::LOCKED)?;
        } else if is_next {
            pictures::icon(&foot, "icon", pictures::COIN)?;
            add_text(&foot, "span", "", &text::win(house.prize))?;
        } else if down(house) {
            add_text(&foot, "span", "", heading::FLATTENED)?;
        } else if let Some(record) = progress.house(&house.id) {
            let best = text::best_result(record.best_collapse_percent);
            add_text(&foot, "span", "", &best)?;
        }
        let control = if house.locked {
            Control::Blocked
        } else {
            Control::Press(Command::Meet(number))
        };
        controls.attach(&lot, control)?;
    }
    Ok(())
}

fn pause(parent: &Element, controls: &mut Controls) -> Drawn {
    let page = panel(parent, "note pause", heading::PAUSED)?;
    add_text(&page, "h1", "", heading::PAUSED)?;
    add_text(&page, "p", "", heading::PAUSED_NOTE)?;
    let signs = add(&page, "div", "signpost")?;
    for (class, label, command) in [
        ("sign main", button::RESUME, Command::Back),
        ("sign", button::SETTINGS, Command::OpenSettings),
        ("sign", button::RESTART, Command::Ask(Question::Restart)),
        ("sign", button::LEAVE, Command::Ask(Question::Leave)),
    ] {
        controls.button(&signs, class, label, command)?;
    }
    Ok(())
}

fn confirm(
    parent: &Element,
    question: Question,
    content: &Content,
    controls: &mut Controls,
) -> Drawn {
    let key = match question {
        Question::SwapKeys { owner, .. } => {
            text::binding(content.settings.controls.binding(owner), &content.layout)
        }
        _ => String::new(),
    };
    let dialog = text::question(question, &key);
    let page = panel(parent, "note dialog", &dialog.title)?;
    page.set_attribute("role", "alertdialog")?;
    add_text(&page, "h1", "", &dialog.title)?;
    add_text(&page, "p", "", &dialog.body)?;
    let row = add(&page, "div", "row")?;
    // The harmless answer comes first, so a hasty Enter costs nothing.
    controls.button(&row, "sign", dialog.no, Command::Back)?;
    controls.button(&row, "sign main", dialog.yes, Command::Yes)?;
    Ok(())
}

fn notice(parent: &Element, notice: Notice, controls: &mut Controls) -> Drawn {
    let (title, body) = text::notice(notice);
    let page = panel(parent, "note dialog", title)?;
    page.set_attribute("role", "alertdialog")?;
    add_text(&page, "h1", "", title)?;
    add_text(&page, "p", "", body)?;
    let row = add(&page, "div", "row")?;
    controls.button(&row, "sign main", button::UNDERSTOOD, Command::Back)?;
    Ok(())
}

fn result(parent: &Element, content: &Content, controls: &mut Controls) -> Drawn {
    let Some(report) = &content.report else {
        return Ok(());
    };
    let won = report.ending == Ending::Won;
    let (headline, story) = text::result(report, content.mode);
    let class = if won {
        "note result won"
    } else {
        "note result lost"
    };
    let page = panel(parent, class, headline)?;
    let head = add(&page, "header", "head")?;
    add_text(&head, "h1", "", headline)?;
    if won {
        let stars = add(&head, "div", "stars")?;
        for _ in 0..if report.last { 3 } else { 1 } {
            pictures::icon(&stars, "icon star", pictures::STAR)?;
        }
    }
    add_text(&page, "p", "", &story)?;

    // The same two houses, with the same signs and numbers as during the fight.
    let pair = add(&page, "div", "pair")?;
    for (side, name, left, flat) in [
        ("yours", heading::YOUR_HOUSE, report.yours_left, !won),
        ("theirs", heading::THEIR_HOUSE, report.theirs_left, won),
    ] {
        let home = add(&pair, "div", &format!("home {side}"))?;
        let picture = add(&home, "div", "picture")?;
        if flat {
            pictures::rubble(&picture, "scene")?;
        } else {
            pictures::house(&picture, "scene", 5)?;
        }
        let says = add(&home, "p", "")?;
        pictures::icon(&says, "icon", pictures::HOME)?;
        add_text(&says, "b", "", name)?;
        let bar = add(&says, "span", "bar")?;
        add(&bar, "i", "")?.set_attribute("style", &format!("width: {left}%"))?;
        add_text(&says, "b", "share", &text::fight::left(left))?;
    }
    if !content.is_free() {
        let bill = add(&page, "dl", "bill")?;
        for (class, label, coins) in [
            ("", heading::KEPT, report.kept),
            ("plus", heading::PRIZE, report.prize),
            ("sum", heading::IN_THE_JAR, content.progress().money),
        ] {
            let line = add(&bill, "div", class)?;
            add_text(&line, "dt", "", label)?;
            let sum = add(&line, "dd", "")?;
            pictures::icon(&sum, "icon", pictures::COIN)?;
            add_text(&sum, "span", "", &coins.to_string())?;
        }
    }
    if !report.news.is_empty() {
        let news = add(&page, "div", "news")?;
        add_text(&news, "b", "", heading::NEWS)?;
        for [id, name] in &report.news {
            let one = add(&news, "span", "")?;
            pictures::icon(&one, "icon", pictures::tool(id))?;
            add_text(&one, "span", "", name)?;
        }
    }

    // Another choice of tools may help, but only somebody with many of them has a choice.
    let choice = content.shop().tools(content.progress()).count() > content.shop().places();
    let again = if choice {
        Command::MeetAgain
    } else {
        Command::PlayAgain
    };
    let elsewhere = (button::OTHER_HOUSE, Command::Back);
    let shop = (button::SHOP, Command::OpenShop);
    // The way on comes last, at the right: after a win to the shop, or to another house where there
    // is no shop.
    let buttons = match (won, content.is_free()) {
        (true, true) => vec![(button::FLATTEN_AGAIN, again), elsewhere],
        (true, false) => vec![(button::FLATTEN_AGAIN, again), elsewhere, shop],
        (false, true) => vec![elsewhere, (button::TRY_AGAIN, again)],
        (false, false) => vec![elsewhere, shop, (button::TRY_AGAIN, again)],
    };
    controls.first = controls.list.len() + buttons.len() - 1;
    let row = add(&page, "div", "row")?;
    for (index, (label, command)) in buttons.into_iter().enumerate() {
        let class = if index == controls.first {
            "sign main"
        } else {
            "sign"
        };
        controls.button(&row, class, label, command)?;
    }
    Ok(())
}

/// A screen's outermost element, announced by its heading.
pub(super) fn panel(parent: &Element, class: &str, label: &str) -> Result<Element, JsValue> {
    let panel = add(parent, "section", class)?;
    panel.set_attribute("role", "dialog")?;
    panel.set_attribute("aria-label", label)?;
    Ok(panel)
}

/// The part of a screen that scrolls when large text doesn't fit.
pub(super) fn scroller(parent: &Element, class: &str) -> Result<Element, JsValue> {
    let outer = add(parent, "div", "scroller")?;
    add(&outer, "div", class)
}

/// The top of every large menu: the way back at the left, then the name of the screen, and the
/// coins with the way to the shop at the right.
pub(super) fn top_row(
    page: &Element,
    title: &str,
    note: &str,
    content: &Content,
    controls: &mut Controls,
) -> Drawn {
    let top = add(page, "header", "top-row")?;
    let back = controls.button(&top, "sign back", "", Command::Back)?;
    pictures::icon(&back, "icon", pictures::ARROW_LEFT)?;
    add_text(&back, "span", "", button::BACK)?;
    let names = add(&top, "div", "names")?;
    add_text(&names, "h1", "", title)?;
    if !note.is_empty() {
        add_text(&names, "p", "", note)?;
    }
    match controls.screen {
        Screen::Settings => return Ok(()),
        _ if content.is_free() => {
            add_text(&top, "p", "all-yours", text::ALL_YOURS)?;
            return Ok(());
        }
        _ => {}
    }
    if controls.screen == Screen::Shop {
        goods::legend(&top)?;
    }
    let jar = add(&top, "p", "coins")?;
    pictures::icon(&jar, "icon", pictures::COIN)?;
    add_text(&jar, "span", "", &content.progress().money.to_string())?;
    let label = format!("{}: {}", heading::COINS, content.progress().money);
    jar.set_attribute("aria-label", &label)?;
    if controls.screen != Screen::Shop {
        controls.button(&top, "sign", button::SHOP, Command::OpenShop)?;
    }
    Ok(())
}
