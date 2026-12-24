//! The family on the display of a fight: who is here, their keys, and what they do. Above them it
//! says what the player would ask for now, because that depends on what they look at.

use super::build::{add, add_html, add_text, kick};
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
    order: Element,
    rows: [Row; MOST],
}

struct Row {
    root: HtmlElement,
    picture: Element,
    key: Element,
    name: Element,
    task: Element,
}

impl FamilyPanel {
    pub fn new(parent: &Element) -> Result<Self, JsValue> {
        let root = add_html(parent, "div", "panel family")?;
        root.set_hidden(true);
        let head = add(&root, "p", "head")?;
        add_text(&head, "b", "", words::TITLE)?;
        let order = add(&head, "span", "order")?;
        let row = || Row::new(&root);
        let rows = [row()?, row()?];
        Ok(Self { root, order, rows })
    }

    pub fn show_keys(&self, controls: &Controls, layout: &KeyLayout) {
        for (row, who) in self.rows.iter().zip(Relative::ALL) {
            let key = text::binding(controls.binding(GameAction::ask(who)), layout);
            row.key.set_text_content(Some(&key));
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
            let order = now.order.map(words::order);
            let order = order.as_deref().unwrap_or(words::LOOK);
            self.order.set_text_content(Some(order));
            self.root
                .toggle_attribute_with_force("data-order", now.order.is_some())?;
        }
        for (row, who) in self.rows.iter().zip(Relative::ALL) {
            let old = before.map(|before| member(before, who));
            let one = member(now, who);
            if old != Some(one) {
                row.show(one, old.flatten())?;
            }
        }
        Ok(())
    }
}

impl Row {
    fn new(parent: &Element) -> Result<Self, JsValue> {
        let root = add_html(parent, "div", "member")?;
        root.set_hidden(true);
        let picture = add(&root, "span", "ground")?;
        let key = add(&root, "kbd", "cap")?;
        let says = add(&root, "p", "")?;
        let name = add(&says, "b", "")?;
        let task = add(&says, "span", "task")?;
        Ok(Self {
            root,
            picture,
            key,
            name,
            task,
        })
    }

    fn show(&self, now: Option<Member>, before: Option<Member>) -> Drawn {
        self.root.set_hidden(now.is_none());
        let Some(now) = now else { return Ok(()) };
        if before.is_none() {
            self.picture.set_text_content(None);
            pictures::icon(&self.picture, "icon", pictures::tool(now.who.id()))?;
            self.name.set_text_content(Some(words::name(now.who)));
        }
        self.task.set_text_content(Some(words::task(now.task)));
        let state = match now.task {
            Task::Waits => "waits",
            Task::Down => "down",
            Task::Ready => "ready",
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
