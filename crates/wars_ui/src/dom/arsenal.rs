//! The arsenal as a grid of pictures, with a strip below it that explains the tool under the mouse
//! or the focus. One screen shows it before a fight, and another one lays it over the fight.

use super::build::{Control, Controls, add, add_text};
use super::menus::{Content, Drawn, panel, scroller, top_row};
use super::pictures::{self, Icon};
use crate::arsenal::{self, Cell, CellState, Group};
use crate::controls::GameAction;
use crate::fight::{Readiness, STEPS};
use crate::screens::Command;
use crate::text::fight::ammo as loads;
use crate::text::{self, arsenal as words, button};
use wasm_bindgen::JsValue;
use web_sys::Element;

/// The strip, and what it says about each cell.
pub(super) struct Strip {
    picture: Element,
    name: Element,
    state: Element,
    about: Element,
    how: Element,
    /// The number of a control, and its cell.
    cells: Vec<(usize, Cell)>,
    /// The player's keys for throwing and for repairing.
    keys: [String; 2],
}

impl Strip {
    fn new(parent: &Element, content: &Content) -> Result<Self, JsValue> {
        let root = add(parent, "div", "strip")?;
        root.set_attribute("role", "status")?;
        let picture = add(&root, "div", "picture")?;
        let says = add(&root, "div", "says")?;
        let head = add(&says, "p", "head")?;
        let name = add(&head, "b", "")?;
        let state = add(&head, "span", "state")?;
        let about = add_text(&says, "p", "what", words::LOOK)?;
        let how = add(&says, "p", "how")?;
        Ok(Self {
            picture,
            name,
            state,
            about,
            how,
            cells: Vec::new(),
            keys: [GameAction::Use, GameAction::Interact].map(|action| content.key(action)),
        })
    }

    /// Explains the cell of this control. Any other control leaves the strip as it is.
    pub fn explain(&self, control: usize) -> Drawn {
        let Some((_, cell)) = self.cells.iter().find(|(number, _)| *number == control) else {
            return Ok(());
        };
        self.picture.set_text_content(None);
        pictures::icon(&self.picture, "icon", icon(cell))?;
        self.name.set_text_content(Some(&cell.name));
        let mut state = words::state(&cell.state);
        if cell.price > 0 {
            state = format!("{state}. {}", words::price(cell.price));
        }
        self.state.set_text_content(Some(&state));
        self.about.set_text_content(Some(&cell.about));
        let [fire, act] = &self.keys;
        let how = words::with_keys(&cell.how, fire, act);
        self.how.set_text_content(Some(&how));
        Ok(())
    }
}

fn icon(cell: &Cell) -> Icon {
    if cell.id == arsenal::PLANKS {
        return pictures::PLANKS;
    }
    pictures::tool(&cell.id)
}

/// Before a fight: what is known about the neighbour, and the choice of tools.
pub(super) fn meet(
    parent: &Element,
    number: usize,
    content: &Content,
    controls: &mut Controls,
) -> Drawn {
    let Some(house) = content.player().houses.get(number) else {
        return Ok(());
    };
    let title = text::next_door(&house.who);
    let page = panel(parent, "board meet", &title)?;
    top_row(&page, &title, content)?;
    let sheets = scroller(&page, "camp")?;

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

    let (progress, shop) = (content.progress(), content.shop());
    let bag = add(&sheets, "div", "sheet arsenal")?;
    let head = add(&bag, "div", "head")?;
    add_text(&head, "h2", "", words::TITLE)?;
    let slots = add(&head, "div", "slots")?;
    slots.set_attribute("aria-hidden", "true")?;
    let packed: Vec<&str> = shop.packed(progress).map(|one| one.id.as_str()).collect();
    for place in 0..shop.places() {
        let slot = add(&slots, "i", "slot")?;
        if let Some(id) = packed.get(place) {
            pictures::icon(&slot, "icon", pictures::tool(id))?;
        }
    }
    let taken = words::places(packed.len(), shop.places(), content.is_free());
    add_text(&head, "p", "taken", &taken)?.set_attribute("role", "status")?;
    show(
        &bag,
        arsenal::before_a_fight(shop, progress),
        content,
        controls,
    )?;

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

/// During a fight: everything that the player has with them.
pub(super) fn during_a_fight(
    parent: &Element,
    content: &Content,
    controls: &mut Controls,
) -> Drawn {
    let page = panel(parent, "arsenal over-fight", words::TITLE)?;
    let head = add(&page, "header", "head")?;
    add_text(&head, "h1", "", words::TITLE)?;
    add_text(&head, "p", "taken", words::WAITING)?;
    let inside = scroller(&page, "inside")?;
    let cells = arsenal::in_a_fight(content.shop(), &content.arsenal, content.planks);
    show(&inside, cells, content, controls)?;
    let strip = controls.strip.as_ref();
    let in_use = strip.and_then(|strip| {
        let mut cells = strip.cells.iter();
        cells.find(|(_, cell)| cell.in_use())
    });
    controls.first = in_use.map_or(0, |(number, _)| *number);
    let foot = add(&page, "footer", "foot")?;
    let close = controls.button(&foot, "close", "", Command::Back)?;
    add_text(&close, "kbd", "cap", &content.key(GameAction::Arsenal))?;
    add_text(&close, "span", "", words::CLOSE)?;
    Ok(())
}

/// The groups and the strip below them.
fn show(parent: &Element, cells: Vec<Cell>, content: &Content, controls: &mut Controls) -> Drawn {
    let groups = add(parent, "div", "groups")?;
    let mut strip = Strip::new(parent, content)?;
    for group in Group::ALL {
        let inside: Vec<&Cell> = cells.iter().filter(|cell| cell.group == group).collect();
        if inside.is_empty() {
            continue;
        }
        let section = add(&groups, "div", "group")?;
        section.set_attribute("role", "group")?;
        section.set_attribute("aria-label", words::group(group))?;
        add_text(&section, "h3", "", words::group(group))?;
        let row = add(&section, "div", "cells")?;
        for cell in inside {
            strip.cells.push((controls.list.len(), cell.clone()));
            draw_cell(&row, cell, content, controls)?;
        }
    }
    controls.strip = Some(strip);
    Ok(())
}

fn draw_cell(parent: &Element, cell: &Cell, content: &Content, controls: &mut Controls) -> Drawn {
    let button = add(parent, "button", "cell")?;
    button.set_attribute("type", "button")?;
    button.set_attribute("aria-label", &words::cell(cell))?;
    let (state, note, covered) = match &cell.state {
        CellState::Comes => ("comes", None, 0),
        CellState::Stays => ("stays", None, 0),
        CellState::NoRoom => ("no-room", None, 0),
        CellState::Always => ("always", None, 0),
        CellState::ForSale { price, .. } => ("for-sale", Some(price.to_string()), 0),
        CellState::Locked(_) => ("locked", None, 0),
        CellState::Fight {
            readiness,
            too_expensive,
            ammo,
            ..
        } => match readiness {
            Readiness::Broken => ("broken", None, 0),
            Readiness::Empty => ("empty", ammo.map(loads), 0),
            Readiness::Off | Readiness::Stowed => ("off", None, 0),
            Readiness::Waiting(left) => ("waiting", ammo.map(loads), *left),
            Readiness::OnItsWay(seconds) => ("coming", Some(format!("{seconds} s")), 0),
            Readiness::Ready if *too_expensive => ("poor", Some(cell.price.to_string()), 0),
            Readiness::Ready if cell.price > 0 => ("ready", Some(cell.price.to_string()), 0),
            Readiness::Ready => ("ready", ammo.map(loads), 0),
        },
        CellState::Planks(count) => ("ready", Some(format!("\u{d7}{count}")), 0),
    };
    button.set_attribute("data-state", state)?;
    if matches!(
        cell.state,
        CellState::Comes | CellState::Stays | CellState::NoRoom
    ) {
        let comes = cell.state == CellState::Comes;
        button.set_attribute("aria-pressed", if comes { "true" } else { "false" })?;
    }
    button.toggle_attribute_with_force("data-in-use", cell.in_use())?;
    pictures::icon(&button, "icon", icon(cell))?;
    if covered > 0 {
        let cover = add(&button, "i", "cover")?;
        let part = f32::from(covered) / f32::from(STEPS) * 100.0;
        cover.set_attribute("style", &format!("height: {part}%"))?;
    }
    match state {
        "locked" => drop(pictures::icon(&button, "icon mark", pictures::LOCK)?),
        "broken" => drop(pictures::icon(&button, "icon mark", pictures::HAMMER)?),
        "comes" => drop(add_text(&button, "span", "tick", "\u{2713}")?),
        _ => {}
    }
    if let Some(note) = note {
        let badge = add(&button, "span", "note-tag")?;
        if matches!(state, "for-sale" | "poor") || cell.price > 0 && state == "ready" {
            pictures::icon(&badge, "icon", pictures::COIN)?;
        }
        add_text(&badge, "span", "", &note)?;
    }
    if let Some(key) = cell.key.and_then(|key| GameAction::TOOLS.get(key)) {
        add_text(&button, "kbd", "", &content.key(*key))?;
    }
    controls.attach(
        &button,
        cell.command().map_or(Control::Blocked, Control::Press),
    )
}
