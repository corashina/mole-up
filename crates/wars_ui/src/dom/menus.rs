//! Draws one menu screen. A screen is thrown away and drawn again whenever
//! something on it changes, which only happens when the player presses a button.

use super::build::{Control, Controls, add, add_text};
use super::pictures;
use crate::controls::GameAction;
use crate::screens::{Command, Ending, HouseCard, HouseReport, Mode, Notice, Question, Screen};
use crate::settings::{Settings, Slider, Toggle};
use crate::text::{self, KeyLayout, button, heading};
use wars_gear::shop::{Lock, Offer, OfferState};
use wars_gear::{Progress, Shop};
use wars_levels::Goods;
use wasm_bindgen::JsValue;
use web_sys::Element;

/// What the player has in one of the modes.
#[derive(Default)]
pub(super) struct Player {
    pub progress: Progress,
    pub houses: Vec<HouseCard>,
}

/// Everything a menu may show.
pub(super) struct Content {
    pub mode: Mode,
    pub street: Player,
    pub free: Player,
    pub shop: Shop,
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
    fn is_free(&self) -> bool {
        self.mode == Mode::Free
    }

    /// The player in the mode that is open.
    pub fn player(&self) -> &Player {
        match self.mode {
            Mode::Street => &self.street,
            Mode::Free => &self.free,
        }
    }

    fn progress(&self) -> &Progress {
        &self.player().progress
    }
}

type Drawn = Result<(), JsValue>;

/// Draws a screen into `parent` and fills in its controls.
pub(super) fn draw(
    parent: &Element,
    screen: Screen,
    content: &Content,
    controls: &mut Controls,
) -> Drawn {
    match screen {
        Screen::Title => title(parent, controls),
        Screen::Houses => houses(parent, content, controls),
        Screen::Meet(house) => meet(parent, house, content, controls),
        Screen::Shop => shop(parent, content, controls),
        Screen::Playing => Ok(()),
        Screen::Pause => pause(parent, controls),
        Screen::Settings => settings(parent, content, controls),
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
    let street = Command::OpenHouses(Mode::Street);
    controls.button(&signs, "sign main", button::PLAY, street)?;
    let free = Command::OpenHouses(Mode::Free);
    controls.button(&signs, "sign", button::FREE_PLAY, free)?;
    controls.button(&signs, "sign", button::SETTINGS, Command::OpenSettings)?;
    Ok(())
}

fn houses(parent: &Element, content: &Content, controls: &mut Controls) -> Drawn {
    let title = if content.is_free() {
        heading::ANY_HOUSE
    } else {
        heading::HOUSES
    };
    let page = panel(parent, "board houses", title)?;
    top_row(&page, title, content)?;
    let lots = scroller(&page, "lots")?;
    let mut next = None;
    for (number, house) in content.player().houses.iter().enumerate() {
        let record = content.progress().house(&house.id);
        let flattened = record.is_some_and(|r| r.completed);
        let lot = add(&lots, "button", "lot")?;
        lot.set_attribute("type", "button")?;
        if flattened {
            pictures::rubble(&lot, "house")?;
        } else {
            pictures::house(&lot, "house", house.size)?;
            // The first house still standing is the one to play next.
            if !house.locked {
                next = next.or(Some(controls.list.len()));
            }
        }
        add_text(&lot, "span", "name", &house.name)?;
        add_text(&lot, "span", "remark", &house.who)?;
        if let Some(record) = record {
            let best = text::best_result(record.best_collapse_percent);
            add_text(&lot, "span", "best", &best)?;
        }
        if flattened {
            add_text(&lot, "span", "stamp", heading::FLATTENED)?;
        }
        let control = if house.locked {
            let badge = add(&lot, "span", "badge")?;
            pictures::icon(&badge, "icon", pictures::LOCK)?;
            add_text(&badge, "span", "", heading::LOCKED)?;
            Control::Blocked
        } else {
            Control::Press(Command::Meet(number))
        };
        controls.attach(&lot, control)?;
    }
    controls.first = next.unwrap_or(0);
    let bottom = add(&page, "footer", "row")?;
    controls.button(&bottom, "sign", button::BACK, Command::Back)?;
    if !content.is_free() {
        controls.button(&bottom, "sign", button::SHOP, Command::OpenShop)?;
    }
    Ok(())
}

/// Before a fight: what is known about the neighbour, and the choice of tools.
fn meet(parent: &Element, number: usize, content: &Content, controls: &mut Controls) -> Drawn {
    let Some(house) = content.player().houses.get(number) else {
        return Ok(());
    };
    let title = text::next_door(&house.who);
    let class = if content.is_free() {
        "board meet free"
    } else {
        "board meet"
    };
    let page = panel(parent, class, &title)?;
    top_row(&page, &title, content)?;
    let sheets = scroller(&page, "sheets")?;

    let about = add(&sheets, "div", "sheet about")?;
    pictures::house(&about, "house", house.size)?;
    add_text(&about, "h2", "", &house.name)?;
    if let Some((id, name)) = &house.favourite {
        let line = add(&about, "p", "loves")?;
        pictures::icon(&line, "icon", pictures::tool(id))?;
        add_text(&line, "span", "", &text::favourite(name))?;
    }
    add_text(&about, "p", "", &text::hint(&house.hint))?;
    if !content.is_free() {
        add_text(&about, "p", "small", &text::prize(house.prize))?;
    }

    let bag = add(&sheets, "div", "sheet")?;
    add_text(&bag, "h2", "", heading::TAKE_ALONG)?;
    let (progress, shop) = (content.progress(), &content.shop);
    let packed: Vec<&str> = shop.packed(progress).map(|one| one.id.as_str()).collect();
    let taken = text::places(packed.len(), shop.places());
    add_text(&bag, "p", "small", &taken)?.set_attribute("role", "status")?;
    let list = add(&bag, "div", "bag")?;
    for tool in shop.tools(progress) {
        let comes = packed.contains(&tool.id.as_str());
        let full = !comes && packed.len() >= shop.places();
        let row = add(&list, "button", "packing")?;
        row.set_attribute("type", "button")?;
        row.set_attribute("aria-pressed", if comes { "true" } else { "false" })?;
        pictures::icon(&row, "icon", pictures::tool(&tool.id))?;
        add_text(&row, "span", "name", &tool.name)?;
        let word = match (comes, full) {
            (true, _) => heading::COMES,
            (false, false) => heading::STAYS,
            (false, true) => heading::NO_ROOM,
        };
        add_text(&row, "span", "word", word)?;
        // Without the shop, this is the only place that says what a tool does.
        if content.is_free() {
            add_text(&row, "span", "about", &tool.about)?;
        }
        let control = if full {
            Control::Blocked
        } else {
            Control::Press(Command::Pack(tool.id.clone()))
        };
        controls.attach(&row, control)?;
    }
    let always = add(&bag, "p", "always")?;
    add_text(&always, "span", "", heading::ALWAYS)?;
    let shields = shop.shields(progress);
    let shields = shields.map(|one| (one.id.as_str(), one.name.as_str()));
    for (id, name) in [("rocks", text::ROCKS)].into_iter().chain(shields) {
        let one = add(&always, "span", "one")?;
        pictures::icon(&one, "icon", pictures::tool(id))?;
        add_text(&one, "span", "", name)?;
    }

    let bottom = add(&page, "footer", "row")?;
    controls.button(&bottom, "sign", button::BACK, Command::Back)?;
    if !content.is_free() {
        controls.button(&bottom, "sign", button::SHOP, Command::OpenShop)?;
    }
    controls.first = controls.list.len();
    let start = Command::Start(house.id.clone());
    controls.button(&bottom, "sign main", button::FIGHT, start)?;
    Ok(())
}

fn shop(parent: &Element, content: &Content, controls: &mut Controls) -> Drawn {
    let page = panel(parent, "board shop", heading::SHOP)?;
    top_row(&page, heading::SHOP, content)?;
    let shelves = scroller(&page, "shelves")?;
    let mut locked = Vec::new();
    let pegs = add(&shelves, "div", "pegs")?;
    let mut first = None;
    for offer in content.shop.offers(content.progress()) {
        if let OfferState::Locked(lock) = offer.state {
            locked.push((offer.goods, lock));
            continue;
        }
        if matches!(offer.state, OfferState::ForSale { .. }) {
            first = first.or(Some(controls.list.len()));
        }
        tag(&pegs, &offer, content, controls)?;
    }
    not_yet(&shelves, &locked)?;
    let bottom = add(&page, "footer", "row")?;
    // With nothing to buy, the way out comes first.
    controls.first = first.unwrap_or(controls.list.len());
    controls.button(&bottom, "sign", button::BACK, Command::Back)?;
    Ok(())
}

/// One of the goods, as a tag on a hook.
fn tag(pegs: &Element, offer: &Offer<'_>, content: &Content, controls: &mut Controls) -> Drawn {
    let goods = offer.goods;
    let bought = content.just_bought.as_ref() == Some(&goods.id);
    let tag = add(pegs, "article", if bought { "tag bought" } else { "tag" })?;
    pictures::icon(&tag, "icon tool", pictures::tool(&goods.id))?;
    add_text(&tag, "h2", "", &goods.name)?;
    let line = add(&tag, "p", "level")?;
    let pips = add(&line, "span", "pips")?;
    for level in 0..=goods.improvements.len() {
        let mine = level < usize::from(offer.level);
        add(&pips, "i", if mine { "pip on" } else { "pip" })?;
    }
    add_text(&line, "span", "", &text::level(offer))?;
    add_text(&tag, "p", "about", &goods.about)?;
    let next = usize::from(offer.level).checked_sub(1);
    if let Some(next) = next.and_then(|next| goods.improvements.get(next)) {
        let now = content.shop.improvement(content.progress(), &goods.id);
        let improves = text::improvement(goods.kind, now, *next);
        add_text(&tag, "p", "improves", &improves)?;
    }
    let (label, control) = match offer.state {
        OfferState::ForSale { price } => (
            text::buy(offer.level, price),
            Control::Press(Command::Buy(goods.id.clone())),
        ),
        OfferState::TooExpensive { price, missing } => {
            (text::too_expensive(price, missing), Control::Blocked)
        }
        OfferState::Finished | OfferState::Locked(_) => {
            (text::FINISHED.to_owned(), Control::Blocked)
        }
    };
    let button = add(&tag, "button", "price")?;
    button.set_attribute("type", "button")?;
    if offer.state != OfferState::Finished {
        pictures::icon(&button, "icon", pictures::COIN)?;
    }
    add_text(&button, "span", "", &label)?;
    // The name comes first for whoever hears the button instead of seeing the tag.
    button.set_attribute("aria-label", &format!("{}: {label}", goods.name))?;
    controls.attach(&button, control)
}

/// What the player can look forward to.
fn not_yet(shelves: &Element, locked: &[(&Goods, Lock<'_>)]) -> Drawn {
    if locked.is_empty() {
        return Ok(());
    }
    let sheet = add(shelves, "div", "sheet not-yet")?;
    add_text(&sheet, "h2", "", heading::NOT_YET)?;
    let list = add(&sheet, "ul", "")?;
    for (goods, lock) in locked {
        let line = add(&list, "li", "")?;
        pictures::icon(&line, "icon", pictures::tool(&goods.id))?;
        add_text(&line, "b", "", &goods.name)?;
        add_text(&line, "span", "", &text::lock(*lock))?;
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

fn settings(parent: &Element, content: &Content, controls: &mut Controls) -> Drawn {
    let page = panel(parent, "board settings", heading::SETTINGS)?;
    let top = add(&page, "header", "row")?;
    add_text(&top, "h1", "", heading::SETTINGS)?;
    let sheets = scroller(&page, "sheets")?;

    let left = add(&sheets, "div", "sheet")?;
    add_text(&left, "h2", "", heading::SOUND)?;
    for slider in [
        Slider::MasterVolume,
        Slider::MusicVolume,
        Slider::EffectsVolume,
    ] {
        slider_row(&left, slider, content, controls)?;
    }
    add_text(&left, "h2", "", heading::COMFORT)?;
    slider_row(&left, Slider::MouseSensitivity, content, controls)?;
    slider_row(&left, Slider::TextSize, content, controls)?;
    for toggle in [
        Toggle::InvertLook,
        Toggle::ReduceShake,
        Toggle::ReduceFlashing,
    ] {
        toggle_row(&left, toggle, content, controls)?;
    }
    add_text(&left, "h2", "", heading::HELP)?;
    for toggle in [Toggle::Hints, Toggle::Captions] {
        toggle_row(&left, toggle, content, controls)?;
    }

    let right = add(&sheets, "div", "sheet")?;
    add_text(&right, "h2", "", heading::CONTROLS)?;
    for action in GameAction::ALL {
        key_row(&right, action, content, controls)?;
    }
    add_text(&right, "p", "small", heading::CONTROLS_NOTE)?;
    controls.button(
        &right,
        "sign small",
        button::RESET_CONTROLS,
        Command::ResetControls,
    )?;

    let bottom = add(&page, "footer", "row")?;
    controls.button(&bottom, "sign main", button::BACK, Command::Back)?;
    // Not during a fight, which still has to add its coins.
    if !content.in_house {
        let ask = Command::Ask(Question::ResetProgress);
        controls.button(&bottom, "sign", button::RESET_PROGRESS, ask)?;
    }
    Ok(())
}

fn slider_row(
    parent: &Element,
    slider: Slider,
    content: &Content,
    controls: &mut Controls,
) -> Drawn {
    let row = add(parent, "label", "setting")?;
    add_text(&row, "span", "", text::slider(slider))?;
    let value = content.settings.slider(slider);
    let input = add(&row, "input", "")?;
    let (low, high, step) = slider.range();
    // The range has to be set before the value, or the browser clips it.
    for (name, value) in [
        ("type", "range".to_owned()),
        ("min", low.to_string()),
        ("max", high.to_string()),
        ("step", step.to_string()),
        ("value", value.to_string()),
    ] {
        input.set_attribute(name, &value)?;
    }
    controls.attach(&input, Control::Slide(slider))?;
    add_text(&row, "output", "", &format!("{value}%"))?;
    Ok(())
}

fn toggle_row(
    parent: &Element,
    toggle: Toggle,
    content: &Content,
    controls: &mut Controls,
) -> Drawn {
    let on = content.settings.toggle(toggle);
    let row = add(parent, "button", "setting toggle")?;
    row.set_attribute("type", "button")?;
    row.set_attribute("role", "switch")?;
    row.set_attribute("aria-checked", if on { "true" } else { "false" })?;
    add_text(&row, "span", "", text::toggle(toggle))?;
    let knob = add(&row, "span", "switch")?;
    add(&knob, "i", "")?;
    let word = if on { heading::ON } else { heading::OFF };
    add_text(&row, "span", "word", word)?;
    controls.attach(&row, Control::Press(Command::Flip(toggle)))
}

fn key_row(
    parent: &Element,
    action: GameAction,
    content: &Content,
    controls: &mut Controls,
) -> Drawn {
    let row = add(parent, "button", "setting key")?;
    row.set_attribute("type", "button")?;
    add_text(&row, "span", "", text::game_action(action))?;
    let listening = content.listening == Some(action);
    let label = match (listening, content.key_refused) {
        (true, true) => heading::KEY_REFUSED.to_owned(),
        (true, false) => heading::LISTENING.to_owned(),
        _ => text::binding(content.settings.controls.binding(action), &content.layout),
    };
    let class = if listening { "cap listening" } else { "cap" };
    let cap = add_text(&row, "kbd", class, &label)?;
    if listening {
        cap.set_attribute("role", "status")?;
    }
    controls.attach(&row, Control::Press(Command::Listen(action)))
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
    add_text(&page, "h1", "", headline)?;
    let middle = add(&page, "div", "middle")?;
    let picture = add(&middle, "div", "picture")?;
    pictures::rubble(&picture, "scene")?;
    if won {
        for _ in 0..if report.last { 3 } else { 1 } {
            pictures::icon(&picture, "icon star", pictures::STAR)?;
        }
    }
    let words = add(&middle, "div", "words")?;
    add_text(&words, "p", "", &story)?;
    let bill = add(&words, "dl", "bill")?;
    let houses = [
        (heading::THEIR_HOUSE, text::result_percent(report.theirs)),
        (heading::YOUR_HOUSE, text::result_percent(report.yours)),
    ];
    let coins = [
        (heading::KEPT, report.kept),
        (heading::PRIZE, report.prize),
        (heading::IN_THE_JAR, content.progress().money),
    ];
    let coins = coins.map(|(label, coins)| (label, coins.to_string()));
    let coins = coins.into_iter().filter(|_| !content.is_free());
    for (label, value) in houses.into_iter().chain(coins) {
        let line = add(&bill, "div", "")?;
        add_text(&line, "dt", "", label)?;
        add_text(&line, "dd", "", &value)?;
    }
    if !report.news.is_empty() {
        add_text(&words, "p", "news", &text::news(&report.news))?;
    }
    let row = add(&page, "div", "row")?;
    let (label, class) = if won {
        (button::FLATTEN_AGAIN, "sign")
    } else {
        (button::TRY_AGAIN, "sign main")
    };
    // Another choice of tools may help, but only somebody with many of them has a choice.
    let choice = content.shop.tools(content.progress()).count() > content.shop.places();
    let again = if choice {
        Command::MeetAgain
    } else {
        Command::PlayAgain
    };
    controls.button(&row, class, label, again)?;
    // After a win the way on comes first: the shop, or another house where there is no shop.
    let on = if won { "sign main" } else { "sign" };
    if content.is_free() {
        controls.button(&row, on, button::OTHER_HOUSE, Command::Back)?;
    } else {
        controls.button(&row, on, button::SHOP, Command::OpenShop)?;
        controls.button(&row, "sign", button::OTHER_HOUSE, Command::Back)?;
    }
    controls.first = usize::from(won);
    Ok(())
}

/// A screen's outermost element, announced by its heading.
fn panel(parent: &Element, class: &str, label: &str) -> Result<Element, JsValue> {
    let panel = add(parent, "section", class)?;
    panel.set_attribute("role", "dialog")?;
    panel.set_attribute("aria-label", label)?;
    Ok(panel)
}

/// The part of a screen that scrolls when large text doesn't fit.
fn scroller(parent: &Element, class: &str) -> Result<Element, JsValue> {
    let outer = add(parent, "div", "scroller")?;
    add(&outer, "div", class)
}

fn top_row(page: &Element, title: &str, content: &Content) -> Drawn {
    let top = add(page, "header", "row")?;
    add_text(&top, "h1", "", title)?;
    if content.is_free() {
        add_text(&top, "p", "all-yours", text::ALL_YOURS)?;
        return Ok(());
    }
    let jar = add(&top, "p", "coins")?;
    pictures::icon(&jar, "icon", pictures::COIN)?;
    add_text(&jar, "span", "", &content.progress().money.to_string())?;
    let label = format!("{}: {}", heading::COINS, content.progress().money);
    jar.set_attribute("aria-label", &label)?;
    Ok(())
}
