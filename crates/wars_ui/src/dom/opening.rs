//! The scene before a fight and the time to get ready. It writes to the page only what changed.

use super::build::{add, add_html, add_text};
use crate::controls::{Controls, GameAction};
use crate::opening::OpeningView;
use crate::text::{self, KeyLayout, opening as words};
use wasm_bindgen::JsValue;
use web_sys::{Element, HtmlElement};

type Drawn = Result<(), JsValue>;

pub(super) struct Opening {
    /// The dark bars, the words and the key that ends the scene.
    scene: HtmlElement,
    key: Element,
    line: HtmlElement,
    who: Element,
    says: Element,
    sign: HtmlElement,
    title: Element,
    rest: Element,
    /// What is on the page, as text.
    shown: Option<Words>,
}

#[derive(PartialEq)]
struct Words {
    scene: bool,
    line: Option<(String, String)>,
    sign: Option<(String, String)>,
    begins: bool,
}

impl Words {
    fn of(view: OpeningView<'_>) -> Self {
        let own = |(a, b): (Option<&str>, &str)| (a.unwrap_or_default().to_owned(), b.to_owned());
        Self {
            scene: matches!(view, OpeningView::Scene(_)),
            line: match view {
                OpeningView::Scene(line) => line.map(|line| own(words::line(line))),
                _ => None,
            },
            sign: match view {
                OpeningView::GettingReady { seconds, waiting } => {
                    Some(words::getting_ready(seconds, waiting))
                }
                OpeningView::Begins => Some((words::BEGINS.to_owned(), String::new())),
                _ => None,
            },
            begins: view == OpeningView::Begins,
        }
    }
}

impl Opening {
    /// The scene covers `hud`, and the sign goes into the lane `top`.
    pub fn new(hud: &Element, top: &Element) -> Result<Self, JsValue> {
        let root = add_html(hud, "div", "opening")?;
        root.set_hidden(true);
        add(&root, "div", "bar above")?;
        add(&root, "div", "bar below")?;
        let skip = add(&root, "p", "skip")?;
        let key = add(&skip, "kbd", "cap")?;
        add_text(&skip, "span", "", words::SKIP)?;
        let line = add_html(&root, "p", "panel line")?;
        line.set_attribute("role", "status")?;
        let who = add(&line, "b", "")?;
        let says = add(&line, "span", "")?;
        let sign = add_html(top, "div", "panel get-ready")?;
        sign.set_hidden(true);
        let title = add(&sign, "b", "")?;
        let rest = add(&sign, "p", "")?;
        Ok(Self {
            scene: root,
            key,
            line,
            who,
            says,
            sign,
            title,
            rest,
            shown: None,
        })
    }

    pub fn show(&mut self, view: OpeningView<'_>, keys: &Controls, layout: &KeyLayout) -> Drawn {
        let words = Words::of(view);
        if self.shown.as_ref() == Some(&words) {
            return Ok(());
        }
        let before = self.shown.take();
        let before = before.as_ref();
        if before.is_none_or(|shown| shown.scene != words.scene) {
            self.scene.set_hidden(!words.scene);
            let key = text::binding(keys.binding(GameAction::Jump), layout);
            self.key.set_text_content(Some(&key));
        }
        if before.is_none_or(|shown| shown.line != words.line) {
            self.line.set_hidden(words.line.is_none());
            if let Some((who, says)) = &words.line {
                self.who.set_text_content(Some(who));
                self.says.set_text_content(Some(says));
            }
        }
        if before.is_none_or(|shown| shown.sign.is_some() != words.sign.is_some()) {
            self.sign.set_hidden(words.sign.is_none());
        }
        if before.is_none_or(|shown| shown.begins != words.begins) {
            self.sign
                .toggle_attribute_with_force("data-begins", words.begins)?;
        }
        if let Some((title, rest)) = &words.sign {
            let shown = before.and_then(|shown| shown.sign.as_ref());
            self.title.set_text_content(Some(title));
            if shown.is_none_or(|(_, shown)| shown != rest) {
                self.rest.set_text_content(Some(rest));
            }
        }
        self.shown = Some(words);
        Ok(())
    }
}
