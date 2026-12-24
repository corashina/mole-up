//! The card for new players and the lines for sounds. Like the fight display, it writes to the page only
//! what changed.

use super::build::{add, add_html, add_shape, add_svg, add_text, kick};
use crate::controls::Controls;
use crate::guide::{Caption, GuideView, MAX_CAPTIONS, Side, Tip, Word};
use crate::text::{self, KeyLayout};
use wasm_bindgen::JsValue;
use web_sys::{Element, HtmlElement};

type Drawn = Result<(), JsValue>;

/// Points up, which is ahead. The page turns it.
const ARROW: &str = "M20 3 36 21 26 21 26 37 14 37 14 21 4 21z";
const TICK: &str = "M6 21 16 32 35 8";

pub(super) struct GuideCards {
    shown: Option<GuideView>,
    card: HtmlElement,
    arrow: Element,
    distance: Element,
    title: Element,
    words: HtmlElement,
    lines: [Line; MAX_CAPTIONS],
}

struct Line {
    root: HtmlElement,
    arrow: Element,
    text: Element,
    side: Element,
}

impl GuideCards {
    /// Puts the card into one place of the display, and the lines for sounds into another.
    pub fn new(hints: &Element, messages: &Element) -> Result<Self, JsValue> {
        let card = add_html(hints, "div", "panel tip")?;
        card.set_hidden(true);
        let way = add(&card, "div", "way")?;
        let arrow = add_svg(&way, "arrow", "0 0 40 40")?;
        add_shape(&arrow, "path", &[("class", "a"), ("d", ARROW)])?;
        let distance = add(&way, "b", "")?;
        let tick = add_svg(&card, "tick", "0 0 40 40")?;
        add_shape(&tick, "path", &[("class", "n"), ("d", TICK)])?;
        // Only the words are read out, or a screen reader would never stop about the arrow.
        let says = add(&card, "div", "says")?;
        says.set_attribute("role", "status")?;
        let title = add(&says, "b", "")?;
        let words = add_html(&says, "p", "")?;

        let captions = add(messages, "div", "captions")?;
        let line = || Line::new(&captions);
        Ok(Self {
            shown: None,
            card,
            arrow,
            distance,
            title,
            words,
            lines: [line()?, line()?],
        })
    }

    /// Writes everything again next time, because a key or a setting changed.
    pub fn forget(&mut self) {
        self.shown = None;
    }

    pub fn show(&mut self, view: GuideView, controls: &Controls, layout: &KeyLayout) -> Drawn {
        if self.shown == Some(view) {
            return Ok(());
        }
        let shown = self.shown.replace(view);
        if shown.is_none_or(|shown| shown.tip != view.tip) {
            self.show_tip(view.tip, shown.and_then(|s| s.tip), controls, layout)?;
        }
        let before = shown.unwrap_or_default().captions;
        for ((line, caption), before) in self.lines.iter().zip(view.captions).zip(before) {
            if shown.is_none() || caption != before {
                line.show(caption, before)?;
            }
        }
        Ok(())
    }

    fn show_tip(
        &self,
        tip: Option<Tip>,
        before: Option<Tip>,
        controls: &Controls,
        layout: &KeyLayout,
    ) -> Drawn {
        self.card.set_hidden(tip.is_none());
        let Some(tip) = tip else { return Ok(()) };
        if before.map(|b| (b.title, b.words)) != Some((tip.title, tip.words)) {
            self.title.set_text_content(Some(tip.title));
            self.words.set_text_content(None);
            // Keys in a row stay on one line.
            let mut keys = None;
            for word in tip.words {
                match word {
                    Word::Say(words) => {
                        add_text(&self.words, "span", "", &format!("{words} "))?;
                        keys = None;
                    }
                    Word::Key(action) => {
                        let row = match keys.take() {
                            Some(row) => row,
                            None => add(&self.words, "span", "keys")?,
                        };
                        let key = text::binding(controls.binding(*action), layout);
                        add_text(&row, "kbd", "cap", &key)?;
                        add_text(&row, "span", "", " ")?;
                        keys = Some(row);
                    }
                }
            }
            kick(&self.card)?;
        }
        self.words.set_hidden(tip.brief);
        self.card
            .toggle_attribute_with_force("data-done", tip.done)?;
        self.card
            .toggle_attribute_with_force("data-way", tip.way.is_some())?;
        if let Some(way) = tip.way
            && before.and_then(|b| b.way) != Some(way)
        {
            turn(&self.arrow, way.degrees)?;
            self.distance.set_text_content(Some(&text::way(way)));
        }
        Ok(())
    }
}

impl Line {
    fn new(parent: &Element) -> Result<Self, JsValue> {
        let root = add_html(parent, "p", "caption")?;
        root.set_hidden(true);
        let arrow = add_svg(&root, "arrow", "0 0 40 40")?;
        add_shape(&arrow, "path", &[("class", "y"), ("d", ARROW)])?;
        let text = add(&root, "span", "")?;
        let side = add(&root, "span", "side")?;
        Ok(Self {
            root,
            arrow,
            text,
            side,
        })
    }

    fn show(&self, caption: Option<Caption>, before: Option<Caption>) -> Drawn {
        self.root.set_hidden(caption.is_none());
        let Some(caption) = caption else {
            return Ok(());
        };
        self.text.set_text_content(Some(caption.text));
        self.root
            .toggle_attribute_with_force("data-urgent", caption.urgent)?;
        self.arrow
            .toggle_attribute_with_force("hidden", caption.side.is_none())?;
        self.side.set_text_content(caption.side.map(text::side));
        turn(&self.arrow, caption.side.map_or(0, Side::degrees))?;
        if caption.urgent && before.is_none_or(|before| before.text != caption.text) {
            kick(&self.root)?;
        }
        Ok(())
    }
}

/// Turns a picture, where 0 is as drawn and right is positive.
pub(super) fn turn(picture: &Element, degrees: i16) -> Drawn {
    picture.set_attribute("style", &format!("transform: rotate({degrees}deg)"))
}
