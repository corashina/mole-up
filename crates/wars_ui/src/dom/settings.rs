//! The settings, all on one page: what is heard, seen and played at the left, the keys at the right.

use super::build::{Control, Controls, add, add_text};
use super::menus::{Content, Drawn, panel, scroller, top_row};
use crate::controls::GameAction;
use crate::screens::{Command, Question};
use crate::settings::{Slider, Toggle};
use crate::text::{self, button, heading};
use wasm_bindgen::JsValue;
use web_sys::Element;

pub(super) fn draw(parent: &Element, content: &Content, controls: &mut Controls) -> Drawn {
    let page = panel(parent, "board settings", heading::SETTINGS)?;
    top_row(&page, heading::SETTINGS, "", content, controls)?;
    let body = scroller(&page, "sheets")?;
    controls.first = controls.list.len();

    let left = add(&body, "div", "column")?;
    let sound = sheet(&left, heading::SOUND)?;
    for one in [
        Slider::MasterVolume,
        Slider::MusicVolume,
        Slider::EffectsVolume,
    ] {
        slider(&sound, one, content, controls)?;
    }
    toggle(&sound, Toggle::Captions, content, controls)?;

    let comfort = sheet(&left, heading::COMFORT)?;
    slider(&comfort, Slider::MouseSensitivity, content, controls)?;
    slider(&comfort, Slider::TextSize, content, controls)?;
    for one in [
        Toggle::InvertLook,
        Toggle::ReduceShake,
        Toggle::ReduceFlashing,
    ] {
        toggle(&comfort, one, content, controls)?;
    }

    let game = sheet(&left, heading::GAME)?;
    toggle(&game, Toggle::Hints, content, controls)?;
    // Not during a fight, which still has to add its coins.
    if !content.in_house {
        let ask = Command::Ask(Question::ResetProgress);
        controls.button(&game, "sign small", button::RESET_PROGRESS, ask)?;
    }

    let right = sheet(&body, heading::KEYS)?;
    let keys = add(&right, "div", "keys")?;
    for action in GameAction::ALL {
        key(&keys, action, content, controls)?;
    }
    add_text(&right, "p", "small", heading::CONTROLS_NOTE)?;
    let reset = Command::ResetControls;
    controls.button(&right, "sign small", button::RESET_CONTROLS, reset)?;
    Ok(())
}

fn sheet(parent: &Element, title: &str) -> Result<Element, JsValue> {
    let sheet = add(parent, "div", "sheet")?;
    add_text(&sheet, "h2", "", title)?;
    Ok(sheet)
}

fn slider(parent: &Element, slider: Slider, content: &Content, controls: &mut Controls) -> Drawn {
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

fn toggle(parent: &Element, toggle: Toggle, content: &Content, controls: &mut Controls) -> Drawn {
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

fn key(parent: &Element, action: GameAction, content: &Content, controls: &mut Controls) -> Drawn {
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
