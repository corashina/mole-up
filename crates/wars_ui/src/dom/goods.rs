//! A tool on a menu: small, as a tile, or close up, with everything there is to know about it. The
//! shop and the screen before a fight show them the same way.

use super::build::{add, add_text};
use super::pictures::{self, Icon};
use crate::arsenal::PLANKS;
use crate::text::arsenal as text;
use wars_levels::{GoodsKind, Role};
use wasm_bindgen::JsValue;
use web_sys::Element;

/// The picture of anything that the player can have.
pub(super) fn icon(id: &str) -> Icon {
    match id {
        PLANKS => pictures::PLANKS,
        _ => pictures::tool(id),
    }
}

/// The sign that says what a tool is for.
pub(super) fn sign(parent: &Element, role: Role) -> Result<Element, JsValue> {
    pictures::icon(parent, "icon role", pictures::role(role))
}

/// A button with a picture, a sign and a name. The caller says what it does.
pub(super) fn tile(
    parent: &Element,
    id: &str,
    name: &str,
    role: Option<Role>,
) -> Result<Element, JsValue> {
    let tile = add(parent, "button", "tile")?;
    tile.set_attribute("type", "button")?;
    tile.set_attribute("data-id", id)?;
    pictures::icon(&tile, "icon", icon(id))?;
    role.map(|role| sign(&tile, role)).transpose()?;
    add_text(&tile, "span", "name", name)?;
    Ok(tile)
}

/// The signs with their words, once for the whole screen.
pub(super) fn legend(parent: &Element) -> Result<(), JsValue> {
    let legend = add(parent, "p", "legend")?;
    for role in [Role::Attack, Role::Defence, Role::Support] {
        let one = add(&legend, "span", "")?;
        sign(&one, role)?;
        add_text(&one, "span", "", text::role(role))?;
    }
    Ok(())
}

/// A card with one tool on it.
pub(super) struct CloseUp {
    pub card: Element,
    /// The caller adds what else there is to say here. It scrolls, so that the button stays in sight.
    pub words: Element,
}

pub(super) fn close_up(
    parent: &Element,
    id: &str,
    name: &str,
    kind: Option<(Role, GoodsKind)>,
) -> Result<CloseUp, JsValue> {
    let card = add(parent, "article", "close-up")?;
    let ground = add(&card, "div", "ground")?;
    pictures::icon(&ground, "icon", icon(id))?;
    add_text(&card, "h2", "", name)?;
    let words = add(&card, "div", "words")?;
    if let Some((role, kind)) = kind {
        let line = add(&words, "p", "what-for")?;
        sign(&line, role)?;
        add_text(&line, "span", "", &text::line(role, kind))?;
    }
    Ok(CloseUp { card, words })
}

/// The button at the bottom of a [`CloseUp`]. The focus stays on it when the screen is drawn again.
pub(super) fn go(card: &Element, class: &str) -> Result<Element, JsValue> {
    let button = add(card, "button", &format!("sign go {class}"))?;
    button.set_attribute("type", "button")?;
    button.set_attribute("data-id", "go")?;
    Ok(button)
}
