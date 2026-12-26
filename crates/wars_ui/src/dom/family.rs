//! The family on the display of a fight: who is here, their keys, and what they do. Above them it
//! says what the player would ask for now, because that depends on what they look at.

use super::build::{add, add_html, kick};
use super::pictures;
use crate::controls::{Controls, GameAction};
use crate::family::{FamilyView, MOST, Member, Task};
use crate::text::{self, KeyLayout, family as words};
use wars_core::Relative;
use wasm_bindgen::JsValue;
use web_sys::{Element, HtmlElement};

type Drawn = Result<(), JsValue>;

pub(super) struct FamilyPanel {
    root: HtmlElement,
    order: HtmlElement,
    tiles: [Tile; MOST],
}

struct Tile {
    root: HtmlElement,
    picture: Element,
    key: Element,
}

impl FamilyPanel {
    pub fn new(parent: &Element) -> Result<Self, JsValue> {
        let root = add_html(parent, "div", "family")?;
        root.set_hidden(true);
        let order = add_html(&root, "p", "panel order")?;
        order.set_hidden(true);
        let row = add(&root, "div", "members")?;
        let tile = || Tile::new(&row);
        let tiles = [tile()?, tile()?];
        Ok(Self { root, order, tiles })
    }

    pub fn show_keys(&self, controls: &Controls, layout: &KeyLayout) {
        for (tile, who) in self.tiles.iter().zip(Relative::ALL) {
            let key = text::binding(controls.binding(GameAction::ask(who)), layout);
            tile.key.set_text_content(Some(&key));
        }
    }

    pub fn show(&self, now: FamilyView, before: Option<FamilyView>) -> Drawn {
        let member = |view: FamilyView, who| {
            let mut all = view.members.into_iter().flatten();
            all.find(|one| one.who == who)
        };
        self.root
            .set_hidden(now.members.iter().all(Option::is_none));
        if before.map(|before| before.order) != Some(now.order) {
            self.order.set_hidden(now.order.is_none());
            let order = now.order.map(words::order);
            self.order.set_text_content(order.as_deref());
        }
        for (tile, who) in self.tiles.iter().zip(Relative::ALL) {
            let old = before.map(|before| member(before, who));
            let one = member(now, who);
            if old != Some(one) {
                tile.show(one, old.flatten())?;
            }
        }
        Ok(())
    }
}

impl Tile {
    fn new(parent: &Element) -> Result<Self, JsValue> {
        let root = add_html(parent, "div", "member")?;
        root.set_hidden(true);
        root.set_attribute("role", "img")?;
        let picture = add(&root, "span", "")?;
        let key = add(&root, "kbd", "")?;
        add(&root, "i", "waits")?;
        Ok(Self { root, picture, key })
    }

    fn show(&self, now: Option<Member>, before: Option<Member>) -> Drawn {
        self.root.set_hidden(now.is_none());
        let Some(now) = now else { return Ok(()) };
        if before.is_none() {
            self.picture.set_text_content(None);
            pictures::icon(&self.picture, "icon", pictures::tool(now.who.id()))?;
        }
        let label = format!("{}: {}", words::name(now.who), words::task(now.task));
        self.root.set_attribute("aria-label", &label)?;
        let state = match now.task {
            Task::Waits => "waits",
            Task::Down => "down",
            Task::Does(_) => "does",
            Task::Done(_) => "done",
        };
        self.root.set_attribute("data-state", state)?;
        // They wait for the player again.
        if now.task == Task::Waits && before.is_some() {
            kick(&self.root)?;
        }
        Ok(())
    }
}
