//! The arsenal: what stands in the garden, what the hand holds and what the player calls, side by
//! side as on the display of the fight. A strip below explains the tool under the mouse or the focus. One screen shows it before a fight, and another one lays it over the fight.

use super::build::{Control, Controls, add, add_text, mark_chosen};
use super::menus::{Content, Drawn, panel, scroller, top_row};
use super::pictures::{self, Icon};
use crate::arsenal::{self, Cell, CellState, Group};
use crate::controls::GameAction;
use crate::fight::{Place, Readiness, STEPS};
use crate::screens::Command;
use crate::text::fight::ammo as loads;
use crate::text::{self, arsenal as words, button};
use wasm_bindgen::JsValue;
use web_sys::Element;

/// The strip, and what it says about each cell.
pub(super) struct Strip {
    root: Element,
    picture: Element,
    name: Element,
    state: Element,
    about: Element,
    how: Element,
    /// The number of a control, and its cell.
    cells: Vec<(usize, Cell)>,
    /// The player's keys, see [`words::KEYS`].
    keys: [String; words::KEYS.len()],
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
            root,
            picture,
            name,
            state,
            about,
            how,
            cells: Vec::new(),
            keys: words::KEYS.map(|(_, action)| content.key(action)),
        })
    }

    /// Puts it into its place at the bottom, from where it explains the controls.
    fn place(self, parent: &Element, controls: &mut Controls) -> Drawn {
        parent.append_child(&self.root)?;
        controls.strip = Some(self);
        Ok(())
    }

    /// Explains the cell of this control. Any other control leaves the strip as it is.
    pub fn explain(&self, control: usize) -> Drawn {
        let Some((_, cell)) = self.cells.iter().find(|(number, _)| *number == control) else {
            return Ok(());
        };
        self.picture.set_attribute("data-group", cell.group.id())?;
        self.picture.set_text_content(None);
        pictures::icon(&self.picture, "icon", icon(cell))?;
        self.name.set_text_content(Some(&cell.name));
        let mut state = words::state(&cell.state);
        if cell.price > 0 {
            state = format!("{state}. {}", words::price(cell.price));
        }
        self.state.set_text_content(Some(&state));
        self.about.set_text_content(Some(&cell.about));
        let how = words::with_keys(&cell.how, &self.keys);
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

/// Before a fight: who lives there, and the choice of tools.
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
    top_row(&page, &title, &house.name, content, controls)?;
    let camp = scroller(&page, "camp")?;

    let about = add(&camp, "div", "neighbour")?;
    pictures::house(&about, "house", house.size)?;
    let says = add(&about, "div", "says")?;
    add_text(&says, "p", "", &text::hint(&house.hint))?;
    if !content.is_free() {
        add_text(&says, "p", "small", &text::prize(house.prize))?;
    }
    if let Some((id, name)) = &house.favourite {
        let line = add(&about, "p", "loves")?;
        pictures::icon(&line, "icon", pictures::tool(id))?;
        add_text(&line, "span", "", &text::favourite(name))?;
    }

    if content.is_free() {
        skies(&camp, &house.id, content, controls)?;
    }
    let (progress, shop) = (content.progress(), content.shop());
    let head = add(&camp, "div", "along")?;
    add_text(&head, "h2", "", words::ALONG)?;
    let slots = add(&head, "div", "slots")?;
    slots.set_attribute("aria-hidden", "true")?;
    let packed: Vec<_> = shop.packed(progress).collect();
    for place in 0..shop.places() {
        let slot = add(&slots, "i", "slot")?;
        if let Some(goods) = packed.get(place) {
            slot.set_attribute("data-group", Group::from(goods.kind).id())?;
            pictures::icon(&slot, "icon", pictures::tool(&goods.id))?;
        }
    }
    let first_choice = shop.first_choice(progress);
    let taken = if first_choice {
        words::first_choice(progress.money)
    } else {
        words::places(packed.len(), shop.places(), content.is_free())
    };
    add_text(&head, "p", "taken", &taken)?.set_attribute("role", "status")?;
    let cells = arsenal::before_a_fight(shop, progress);
    let strip = show(&camp, cells, content, controls)?;

    let bottom = add(&page, "footer", "bottom")?;
    strip.place(&bottom, controls)?;
    let start = Command::Start(house.id.clone());
    if first_choice {
        controls.button(&bottom, "sign", button::FIGHT, start)?;
        controls.first = controls.list.len();
        controls.button(&bottom, "sign main", words::CHOOSE, Command::OpenShop)?;
    } else {
        controls.first = controls.list.len();
        controls.button(&bottom, "sign main", button::FIGHT, start)?;
    }
    Ok(())
}

/// The choice of the sky over the fight, in free play.
fn skies(parent: &Element, house: &str, content: &Content, controls: &mut Controls) -> Drawn {
    let row = add(parent, "div", "along")?;
    add_text(&row, "h2", "", words::SKY)?;
    let all = add(&row, "div", "slots skies")?;
    let chosen = content.player().sky.as_deref();
    let first = controls.list.len();
    let usual = Command::ChooseSky(None);
    let usual = controls.button(&all, "usual", words::USUAL_SKY, usual)?;
    mark_chosen(&usual, chosen.is_none())?;
    for (id, name) in words::SKIES {
        let choose = Command::ChooseSky(Some(id.to_owned()));
        let sky = controls.button(&all, "sky", "", choose)?;
        sky.set_attribute("data-sky", id)?;
        sky.set_attribute("aria-label", name)?;
        sky.set_attribute("title", name)?;
        mark_chosen(&sky, chosen == Some(id))?;
    }
    let place = words::SKIES.iter().position(|(id, _)| chosen == Some(id));
    controls.choice(first, place.map_or(0, |place| place + 1));
    let name = words::sky(chosen.unwrap_or(house));
    add_text(&row, "p", "taken", name)?.set_attribute("role", "status")
}

/// During a fight: everything that the player has with them.
pub(super) fn during_a_fight(
    parent: &Element,
    content: &Content,
    controls: &mut Controls,
) -> Drawn {
    let page = panel(parent, "over-fight", words::TITLE)?;
    let head = add(&page, "header", "top-row")?;
    let names = add(&head, "div", "names")?;
    add_text(&names, "h1", "", words::TITLE)?;
    add_text(&names, "p", "", words::WAITING)?;
    let camp = scroller(&page, "camp")?;
    let cells = arsenal::in_a_fight(content.shop(), &content.arsenal, content.planks);
    let strip = show(&camp, cells, content, controls)?;
    let mut cells = strip.cells.iter();
    let in_use = cells.find(|(_, cell)| cell.in_use());
    controls.first = in_use.map_or(0, |(number, _)| *number);
    let bottom = add(&page, "footer", "bottom")?;
    strip.place(&bottom, controls)?;
    let close = controls.button(&bottom, "sign close", "", Command::Back)?;
    add_text(&close, "kbd", "cap", &content.key(GameAction::Arsenal))?;
    add_text(&close, "span", "", words::CLOSE)?;
    Ok(())
}

/// The tools in the three places where they stand during a fight. Returns what the strip says.
fn show(
    parent: &Element,
    cells: Vec<Cell>,
    content: &Content,
    controls: &mut Controls,
) -> Result<Strip, JsValue> {
    let yards = add(parent, "div", "yards")?;
    let mut strip = Strip::new(parent, content)?;
    for place in [Place::Garden, Place::Hand, Place::Call] {
        let yard = add(&yards, "div", "yard")?;
        yard.set_attribute("role", "group")?;
        yard.set_attribute("aria-label", words::place(place))?;
        let head = add(&yard, "div", "head")?;
        add_text(&head, "h2", "", words::place(place))?;
        add_text(&head, "p", "", words::place_note(place))?;
        let mut empty = true;
        for group in Group::ALL.into_iter().filter(|one| one.place() == place) {
            let inside: Vec<&Cell> = cells.iter().filter(|cell| cell.group == group).collect();
            if inside.is_empty() {
                continue;
            }
            empty = false;
            let line = add(&yard, "h3", "")?;
            pictures::icon(&line, "icon", pictures::group(group))?;
            add_text(&line, "span", "", words::group(group))?;
            let row = add(&yard, "div", "cells")?;
            for cell in inside {
                strip.cells.push((controls.list.len(), cell.clone()));
                draw_cell(&row, cell, content, controls)?;
            }
        }
        if empty {
            add_text(&yard, "p", "nothing", words::NOTHING)?;
        }
    }
    Ok(strip)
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
        CellState::Fight {
            readiness,
            too_expensive,
            ammo,
            ..
        } => match readiness {
            Readiness::Broken => ("broken", None, 0),
            Readiness::Empty => ("empty", ammo.map(loads), 0),
            Readiness::Off => ("off", Some(text::fight::OFF.to_owned()), 0),
            Readiness::Waiting(left) => ("waiting", ammo.map(loads), *left),
            Readiness::OnItsWay(seconds) => ("coming", Some(format!("{seconds} s")), 0),
            Readiness::Ready if *too_expensive => ("poor", Some(cell.price.to_string()), 0),
            Readiness::Ready if cell.price > 0 => ("ready", Some(cell.price.to_string()), 0),
            Readiness::Ready => ("ready", ammo.map(loads), 0),
        },
        CellState::Planks(count) => ("ready", Some(format!("\u{d7}{count}")), 0),
    };
    button.set_attribute("data-state", state)?;
    button.set_attribute("data-group", cell.group.id())?;
    if matches!(
        cell.state,
        CellState::Comes | CellState::Stays | CellState::NoRoom
    ) {
        let comes = cell.state == CellState::Comes;
        button.set_attribute("aria-pressed", if comes { "true" } else { "false" })?;
    }
    button.toggle_attribute_with_force("data-in-use", cell.in_use())?;
    let ground = add(&button, "span", "ground")?;
    pictures::icon(&ground, "icon", icon(cell))?;
    if covered > 0 {
        let cover = add(&ground, "i", "cover")?;
        let part = f32::from(covered) / f32::from(STEPS) * 100.0;
        cover.set_attribute("style", &format!("height: {part}%"))?;
    }
    match state {
        "broken" => drop(pictures::icon(&ground, "icon mark", pictures::HAMMER)?),
        "comes" | "always" => drop(add_text(&ground, "span", "tick", "\u{2713}")?),
        _ => {}
    }
    if let Some(note) = note {
        let badge = add(&ground, "span", "note-tag")?;
        if state == "poor" || cell.price > 0 && state == "ready" {
            pictures::icon(&badge, "icon", pictures::COIN)?;
        }
        add_text(&badge, "span", "", &note)?;
    }
    if let Some(key) = cell.key.and_then(|key| GameAction::TOOLS.get(key)) {
        add_text(&ground, "kbd", "", &content.key(*key))?;
    }
    add_text(&button, "span", "name", &cell.name)?;
    controls.attach(
        &button,
        cell.command().map_or(Control::Blocked, Control::Press),
    )
}
