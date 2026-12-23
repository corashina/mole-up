//! Draws one menu screen. A screen is thrown away and drawn again whenever
//! something on it changes, which only happens when the player presses a button.

use super::build::{Control, Controls, add, add_text};
use super::pictures;
use crate::controls::GameAction;
use crate::screens::{Command, Ending, HouseCard, HouseReport, Notice, Question, Screen};
use crate::settings::{Settings, Slider, Toggle};
use crate::text::{self, KeyLayout, button, heading};
use mole_gear::Progress;
use wasm_bindgen::JsValue;
use web_sys::Element;

/// Everything a menu may show.
pub(super) struct Content {
    pub progress: Progress,
    pub houses: Vec<HouseCard>,
    pub report: Option<HouseReport>,
    pub settings: Settings,
    pub layout: KeyLayout,
    pub listening: Option<GameAction>,
    /// The last key pressed while listening can't be used.
    pub key_refused: bool,
    pub in_house: bool,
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
    controls.button(&signs, "sign main", button::PLAY, Command::OpenHouses)?;
    controls.button(&signs, "sign", button::SETTINGS, Command::OpenSettings)?;
    Ok(())
}

fn houses(parent: &Element, content: &Content, controls: &mut Controls) -> Drawn {
    let page = panel(parent, "board houses", heading::HOUSES)?;
    top_row(&page, heading::HOUSES, content)?;
    let lots = scroller(&page, "lots")?;
    for house in &content.houses {
        let record = content.progress.house(&house.id);
        let flattened = record.is_some_and(|r| r.completed);
        let lot = add(&lots, "button", "lot")?;
        lot.set_attribute("type", "button")?;
        if flattened {
            pictures::rubble(&lot, "house")?;
        } else {
            pictures::house(&lot, "house", house.size)?;
            // The first house still standing is the one to play next.
            if !house.locked && controls.first == 0 {
                controls.first = controls.list.len();
            }
        }
        add_text(&lot, "span", "name", &house.name)?;
        add_text(&lot, "span", "remark", &house.remark)?;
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
            Control::Press(Command::Start(house.id.clone()))
        };
        controls.attach(&lot, control)?;
    }
    let bottom = add(&page, "footer", "row")?;
    controls.button(&bottom, "sign", button::BACK, Command::Back)?;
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
    let (headline, story) = text::result(report);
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
        pictures::icon(&picture, "icon star", pictures::STAR)?;
    }
    let words = add(&middle, "div", "words")?;
    add_text(&words, "p", "", &story)?;
    let bill = add(&words, "dl", "bill")?;
    for (label, value) in [
        (heading::THEIR_HOUSE, text::result_percent(report.theirs)),
        (heading::YOUR_HOUSE, text::result_percent(report.yours)),
        (heading::EARNED, report.payout.to_string()),
        (heading::IN_THE_JAR, content.progress.money.to_string()),
    ] {
        let line = add(&bill, "div", "")?;
        add_text(&line, "dt", "", label)?;
        add_text(&line, "dd", "", &value)?;
    }
    let row = add(&page, "div", "row")?;
    let again = if won {
        button::FLATTEN_AGAIN
    } else {
        button::TRY_AGAIN
    };
    let (again_class, next_class) = if won {
        ("sign", "sign main")
    } else {
        ("sign main", "sign")
    };
    controls.button(&row, again_class, again, Command::PlayAgain)?;
    controls.button(&row, next_class, button::OTHER_HOUSE, Command::Back)?;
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
    let jar = add(&top, "p", "coins")?;
    pictures::icon(&jar, "icon", pictures::COIN)?;
    add_text(&jar, "span", "", &content.progress.money.to_string())?;
    let label = format!("{}: {}", heading::COINS, content.progress.money);
    jar.set_attribute("aria-label", &label)?;
    Ok(())
}
