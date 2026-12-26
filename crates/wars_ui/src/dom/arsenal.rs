//! What the player takes along before a fight, and the window that explains the tools during one. In
//! both, the tools stand in one row at the bottom, in the order of their keys.

use super::build::{Control, Controls, add, add_text, mark_chosen};
use super::fight::Place;
use super::goods::{self, CloseUp};
use super::menus::{Content, Drawn, panel, scroller, top_row};
use super::pictures;
use crate::arsenal::{Arsenal, Cell, CellState};
use crate::controls::GameAction;
use crate::screens::{Command, HouseCard};
use crate::text::{self, arsenal as words, button, family as family_words};
use wasm_bindgen::JsValue;
use web_sys::Element;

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
    let page = panel(parent, "board meet", words::READY)?;
    top_row(&page, words::READY, "", content, controls)?;

    let (progress, shop) = (content.progress(), content.shop());
    let arsenal = Arsenal::before_a_fight(shop, progress);
    let looks_at = content.looks_at.as_deref();
    let mut all = arsenal.before();
    let chosen = all
        .position(|cell| looks_at == Some(cell.id.as_str()))
        .or_else(|| arsenal.before().position(|cell| cell.key.is_some()))
        .unwrap_or(0);
    let is_chosen = |cell: &Cell| arsenal.before().nth(chosen) == Some(cell);

    let body = add(&page, "div", "with-close-up")?;
    let left = scroller(&body, "camp")?;
    neighbour(&left, house, content)?;
    if content.is_free() {
        skies(&left, &house.id, content, controls)?;
    }
    let first = controls.list.len();
    if !(arsenal.others.is_empty() && arsenal.home.is_empty()) {
        let title = if content.is_free() {
            words::ALSO
        } else {
            words::AT_HOME
        };
        add_text(&left, "h2", "", title)?;
        let tiles = add(&left, "div", "tiles")?;
        for cell in arsenal.others.iter().chain(&arsenal.home) {
            tile(&tiles, cell, is_chosen(cell), content, controls)?;
        }
    }

    let bottom = add(&page, "footer", "luggage")?;
    let head = add(&bottom, "div", "head")?;
    add_text(&head, "h2", "", words::ALONG)?;
    let taken = shop.packed(progress).count();
    let taken = words::places(taken, shop.places(), content.is_free());
    add_text(&head, "p", "taken", &taken)?.set_attribute("role", "status")?;
    let row = add(&bottom, "div", "packed")?;
    for cell in &arsenal.row {
        tile(&row, cell, is_chosen(cell), content, controls)?;
    }
    for _ in arsenal.row.len()..GameAction::TOOLS.len() {
        add(&row, "i", "slot")?;
    }
    for cell in &arsenal.family {
        let tile = tile(&row, cell, is_chosen(cell), content, controls)?;
        tile.class_list().add_1("relative")?;
    }
    if arsenal.before().next().is_some() {
        controls.choice(first, chosen);
    }

    match arsenal.before().nth(chosen) {
        Some(cell) => chosen_tool(&body, cell, content, controls)?,
        None => no_tools(&body, content)?,
    }
    let ways = add(&bottom, "div", "ways")?;
    let start = Command::Start(house.id.clone());
    if shop.first_choice(progress) {
        controls.button(&ways, "sign", button::FIGHT, start)?;
        controls.first = controls.list.len();
        controls.button(&ways, "sign main", words::CHOOSE, Command::OpenShop)?;
    } else {
        controls.first = controls.list.len();
        controls.button(&ways, "sign main", button::FIGHT, start)?;
    }
    Ok(())
}

/// The choice of the sky over the fight, in free play.
fn skies(parent: &Element, house: &str, content: &Content, controls: &mut Controls) -> Drawn {
    let row = add(parent, "div", "skies")?;
    add_text(&row, "h2", "", words::SKY)?;
    let chosen = content.player().sky.as_deref();
    let first = controls.list.len();
    let usual = Command::ChooseSky(None);
    let usual = controls.button(&row, "usual", words::USUAL_SKY, usual)?;
    mark_chosen(&usual, chosen.is_none())?;
    for (id, name) in words::SKIES {
        let choose = Command::ChooseSky(Some(id.to_owned()));
        let sky = controls.button(&row, "sky", "", choose)?;
        sky.set_attribute("data-sky", id)?;
        sky.set_attribute("aria-label", name)?;
        sky.set_attribute("title", name)?;
        mark_chosen(&sky, chosen == Some(id))?;
    }
    let place = words::SKIES.iter().position(|(id, _)| chosen == Some(id));
    controls.choice(first, place.map_or(0, |place| place + 1));
    let name = words::sky(chosen.unwrap_or(house));
    add_text(&row, "p", "", name)?.set_attribute("role", "status")
}

fn neighbour(parent: &Element, house: &HouseCard, content: &Content) -> Drawn {
    let card = add(parent, "div", "neighbour")?;
    let picture = add(&card, "div", "picture")?;
    pictures::house(&picture, "scene", house.size)?;
    let says = add(&card, "div", "says")?;
    add_text(&says, "h2", "", &house.who)?;
    add_text(&says, "p", "quiet", &house.name)?;
    add_text(&says, "p", "hint", &text::hint(&house.hint))?;
    if let Some((id, name)) = &house.favourite {
        let line = add(&says, "p", "loves")?;
        pictures::icon(&line, "icon", goods::icon(id))?;
        add_text(&line, "span", "", &text::favourite(name))?;
    }
    if !content.is_free() {
        let line = add(&says, "p", "win")?;
        pictures::icon(&line, "icon", pictures::COIN)?;
        add_text(&line, "span", "", &text::win(house.prize))?;
    }
    Ok(())
}

/// A tool before a fight. The first click shows it close up, and a second one takes it along or
/// leaves it at home.
fn tile(
    parent: &Element,
    cell: &Cell,
    chosen: bool,
    content: &Content,
    controls: &mut Controls,
) -> Result<Element, JsValue> {
    let tile = goods::tile(parent, &cell.id, &cell.name, cell.role)?;
    tile.set_attribute("aria-label", &words::cell(cell))?;
    mark_chosen(&tile, chosen)?;
    let state = match cell.state {
        CellState::Comes => "comes",
        CellState::Stays => "stays",
        CellState::NoPlace | CellState::NoGarden => "no-room",
        _ => "always",
    };
    tile.set_attribute("data-state", state)?;
    if state != "always" {
        let comes = if state == "comes" { "true" } else { "false" };
        tile.set_attribute("aria-pressed", comes)?;
    }
    if let Some(key) = cell.key {
        add_text(&tile, "kbd", "", &content.key(key))?;
    }
    let control = match cell.command() {
        _ if !chosen => Control::Press(Command::LookAt(cell.id.clone())),
        Some(command) => Control::Press(command),
        None => Control::Blocked,
    };
    controls.attach(&tile, control)?;
    Ok(tile)
}

fn chosen_tool(parent: &Element, cell: &Cell, content: &Content, controls: &mut Controls) -> Drawn {
    let CloseUp { card, words } =
        goods::close_up(parent, &cell.id, &cell.name, cell.role.zip(cell.kind))?;
    add_text(&words, "p", "", &cell.about)?;
    add_text(&words, "p", "how", &content.with_keys(&cell.how))?;
    let label = match &cell.state {
        CellState::Comes => words::LEAVE.to_owned(),
        CellState::Stays => words::TAKE.to_owned(),
        state => words::state(state),
    };
    let button = goods::go(&card, "")?;
    add_text(&button, "span", "", &label)?;
    button.set_attribute("aria-label", &format!("{}: {label}", cell.name))?;
    let control = cell.command().map_or(Control::Blocked, Control::Press);
    controls.attach(&button, control)
}

/// Instead of a tool, for a player who has none.
fn no_tools(parent: &Element, content: &Content) -> Drawn {
    let CloseUp { words, .. } = goods::close_up(parent, "rocks", words::NO_TOOLS, None)?;
    let progress = content.progress();
    let advice = if content.shop().first_choice(progress) {
        words::first_choice(progress.money)
    } else {
        words::EARN_FIRST.to_owned()
    };
    add_text(&words, "p", "", &advice)?;
    Ok(())
}

/// The card of the window over a fight, and what it says about each thing.
pub(super) struct About {
    picture: Element,
    name: Element,
    line: Element,
    about: Element,
    how: Element,
    state: Element,
    /// The number of a control, and its cell. What it does with its keys is already in words.
    cells: Vec<(usize, Cell)>,
}

impl About {
    fn new(parent: &Element) -> Result<Self, JsValue> {
        let card = add(parent, "article", "about-tool")?;
        card.set_attribute("role", "status")?;
        let picture = add(&card, "div", "ground")?;
        let says = add(&card, "div", "says")?;
        let name = add(&says, "h2", "")?;
        let words = add(&says, "div", "words")?;
        let foot = add(&says, "div", "foot")?;
        Ok(Self {
            picture,
            name,
            line: add(&words, "p", "what-for")?,
            about: add(&words, "p", "")?,
            how: add(&words, "p", "how")?,
            state: add(&foot, "p", "state")?,
            cells: Vec::new(),
        })
    }

    /// Explains the thing of this control. Any other control leaves the card as it is.
    pub fn explain(&self, control: usize) -> Drawn {
        let Some((_, cell)) = self.cells.iter().find(|(number, _)| *number == control) else {
            return Ok(());
        };
        self.picture.set_text_content(None);
        pictures::icon(&self.picture, "icon", goods::icon(&cell.id))?;
        self.name.set_text_content(Some(&cell.name));
        self.line.set_text_content(None);
        if let Some((role, kind)) = cell.role.zip(cell.kind) {
            goods::sign(&self.line, role)?;
            add_text(&self.line, "span", "", &words::line(role, kind))?;
        }
        self.about.set_text_content(Some(&cell.about));
        self.how.set_text_content(Some(&cell.how));
        self.state
            .set_text_content(Some(&words::state(&cell.state)));
        self.state
            .toggle_attribute_with_force("data-trouble", words::is_trouble(&cell.state))?;
        Ok(())
    }
}

/// During a fight: every tool where it stands on the display anyway, and a card above them that
/// explains the one under the mouse or the focus.
pub(super) fn during_a_fight(
    parent: &Element,
    content: &Content,
    controls: &mut Controls,
) -> Drawn {
    let page = panel(parent, "tools-window", words::TITLE)?;
    let lower = add(&page, "div", "lower")?;
    let family = add(&lower, "div", "family")?;
    let middle = add(&lower, "div", "middle")?;
    let corner = add(&lower, "div", "corner")?;
    let sheet = add(&middle, "div", "panel sheet-of-tools")?;
    let row = add(&middle, "div", "panel row-of-tools")?;

    let (tools, planks) = (&content.arsenal, content.planks);
    let arsenal = Arsenal::in_a_fight(content.shop(), tools, planks, content.family);
    let mut cells = Vec::new();
    let mut know = |cell: &Cell, number: usize| {
        let how = content.with_keys(&cell.how);
        cells.push((
            number,
            Cell {
                how,
                ..cell.clone()
            },
        ));
    };
    let control = |cell: &Cell| cell.command().map_or(Control::Blocked, Control::Press);

    if !arsenal.others.is_empty() {
        let others = scroller(&sheet, "tiles")?;
        for cell in &arsenal.others {
            let tile = goods::tile(&others, &cell.id, &cell.name, cell.role)?;
            tile.set_attribute("aria-label", &words::cell(cell))?;
            tile.toggle_attribute_with_force("data-in-use", cell.in_use())?;
            tile.toggle_attribute_with_force("data-trouble", words::is_trouble(&cell.state))?;
            know(cell, controls.list.len());
            controls.attach(&tile, control(cell))?;
        }
    }
    for cell in &arsenal.row {
        let CellState::Fight(values) = cell.state else {
            continue;
        };
        if values.in_use {
            controls.first = controls.list.len();
        }
        let key = values.key.map(|key| content.key(key));
        let place = Place::new(&row, "button")?;
        place.show(Some(values), None, key.as_deref(), cell.role)?;
        know(cell, controls.list.len());
        controls.attach(&place.root, control(cell))?;
    }
    let members = add(&family, "div", "members")?;
    for cell in &arsenal.family {
        let member = add(&members, "button", "member")?;
        member.set_attribute("type", "button")?;
        member.set_attribute("aria-label", &words::cell(cell))?;
        pictures::icon(&member, "icon", goods::icon(&cell.id))?;
        if let CellState::Helps(task) = cell.state {
            add(&member, "i", "waits")?;
            member.set_attribute("data-state", family_words::state(task))?;
        }
        if let Some(key) = cell.key {
            add_text(&member, "kbd", "", &content.key(key))?;
        }
        know(cell, controls.list.len());
        controls.attach(&member, control(cell))?;
    }
    if let (Some(cell), Some(count)) = (&arsenal.planks, planks) {
        let stock = add(&corner, "button", "panel stock")?;
        stock.set_attribute("type", "button")?;
        stock.set_attribute("aria-label", &words::cell(cell))?;
        let kind = add(&stock, "span", "supply")?;
        pictures::icon(&kind, "icon", pictures::PLANKS)?;
        add_text(&kind, "b", "", &count.to_string())?;
        know(cell, controls.list.len());
        controls.attach(&stock, control(cell))?;
    }

    let about = About::new(&sheet)?;

    let foot = about.state.parent_element();
    controls.about = Some(About { cells, ..about });
    if let Some(foot) = foot {
        controls.button(&foot, "sign small", words::CLOSE, Command::Back)?;
    }
    Ok(())
}
