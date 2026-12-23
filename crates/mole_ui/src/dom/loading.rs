//! The sign that covers the picture while a house is built.
//!
//! It moves only by CSS transforms. Browsers run those beside the page, so the sign keeps moving
//! while the page works.

use super::build::{add, add_text};
use super::pictures;
use crate::text;
use wasm_bindgen::JsValue;
use web_sys::Element;

pub(super) struct Loading {
    root: Element,
    title: Element,
}

impl Loading {
    pub fn new(parent: &Element) -> Result<Self, JsValue> {
        let root = add(parent, "div", "loading")?;
        root.set_attribute("role", "status")?;
        let paws = add(&root, "div", "paws")?;
        paws.set_attribute("aria-hidden", "true")?;
        for class in ["paw left", "paw right"] {
            // Not every browser moves an SVG picture beside the page, but all can move its frame.
            let paw = add(&paws, "div", class)?;
            pictures::icon(&paw, "icon", pictures::PAW)?;
        }
        let title = add_text(&root, "p", "", "")?;
        Ok(Self { root, title })
    }

    /// Shows the sign for a house, or takes it away.
    pub fn show(&self, house: Option<&str>) -> Result<(), JsValue> {
        if let Some(house) = house {
            self.title.set_text_content(Some(&text::loading(house)));
        }
        self.root
            .toggle_attribute_with_force("data-shown", house.is_some())?;
        Ok(())
    }
}
