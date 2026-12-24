//! The settings: a few pages, with their names at the left.

use super::build::{Control, Controls, add, add_text};
use super::menus::{Content, Drawn, panel, scroller, top_row};
use super::{pictures, shop};
use crate::controls::GameAction;
use crate::screens::{Command, Question};
use crate::settings::{Page, Slider, Toggle};
use crate::text::{self, button, heading};
use web_sys::Element;

pub(super) fn draw(parent: &Element, content: &Content, controls: &mut Controls) -> Drawn {
    let page = panel(parent, "board settings", heading::SETTINGS)?;
    top_row(&page, heading::SETTINGS, "", content, controls)?;
    let body = scroller(&page, "pages")?;
    let rail = add(&body, "div", "rail")?;
    let first = controls.list.len();
    for one in Page::ALL {
        let tab = shop::tab(&rail, text::page(one), one == content.page)?;
        pictures::icon(&tab, "icon", pictures::page(one))?;
        controls.attach(&tab, Control::Press(Command::OpenPage(one)))?;
    }
    let open = Page::ALL.iter().position(|one| *one == content.page);
    controls.choice(first, open.unwrap_or(0));
    controls.first = first + open.unwrap_or(0);

    let sheet = add(&body, "div", "sheet")?;
    add_text(&sheet, "h2", "", text::page(content.page))?;
    match content.page {
        Page::Sound => {
            for one in [
                Slider::MasterVolume,
                Slider::MusicVolume,
                Slider::EffectsVolume,
            ] {
                slider(&sheet, one, content, controls)?;
            }
            toggle(&sheet, Toggle::Captions, content, controls)
        }
        Page::Comfort => {
            slider(&sheet, Slider::MouseSensitivity, content, controls)?;
            slider(&sheet, Slider::TextSize, content, controls)?;
            for one in [
                Toggle::InvertLook,
                Toggle::ReduceShake,
                Toggle::ReduceFlashing,
            ] {
                toggle(&sheet, one, content, controls)?;
            }
            Ok(())
        }
        Page::Keys => {
            let keys = add(&sheet, "div", "keys")?;
            for action in GameAction::ALL {
                key(&keys, action, content, controls)?;
            }
            add_text(&sheet, "p", "small", heading::CONTROLS_NOTE)?;
            let reset = Command::ResetControls;
            controls.button(&sheet, "sign small", button::RESET_CONTROLS, reset)?;
            Ok(())
        }
        Page::Game => {
            toggle(&sheet, Toggle::Hints, content, controls)?;
            // Not during a fight, which still has to add its coins.
            if !content.in_house {
                let ask = Command::Ask(Question::ResetProgress);
                controls.button(&sheet, "sign small", button::RESET_PROGRESS, ask)?;
            }
            Ok(())
        }
    }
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
