//! Small helpers for building elements. Text only ever goes in as text.

use super::arsenal::Strip;
use crate::navigation::Choice;
use crate::screens::{Command, Screen};
use crate::settings::Slider;
use wasm_bindgen::{JsCast, JsValue};
use web_sys::{Element, HtmlElement};

const SVG: &str = "http://www.w3.org/2000/svg";

/// What a focusable control does.
#[derive(Debug, Clone)]
pub(super) enum Control {
    Press(Command),
    Slide(Slider),
    /// Can be reached and read, but does nothing: a locked house, say.
    Blocked,
}

/// The controls of the top screen, in reading order. Their position in the list
/// is also their `data-c` attribute.
#[derive(Default)]
pub(super) struct Controls {
    pub list: Vec<(HtmlElement, Control)>,
    /// The one to focus when the screen opens.
    pub first: usize,
    /// Rows of controls where one is chosen, such as the shelves of the shop.
    pub choices: Vec<Choice>,
    /// The screen that they are on.
    pub screen: Screen,
    /// Explains the tool that has the focus.
    pub strip: Option<Strip>,
}

impl Controls {
    /// Makes an element focusable and gives it something to do.
    pub fn attach(&mut self, element: &Element, control: Control) -> Result<(), JsValue> {
        element.set_attribute("data-c", &self.list.len().to_string())?;
        if matches!(control, Control::Blocked) {
            // Not `disabled`: that would drop the focus and hide the reason.
            element.set_attribute("aria-disabled", "true")?;
        }
        let element = element.clone().dyn_into::<HtmlElement>()?;
        self.list.push((element, control));
        Ok(())
    }

    /// Says that everything since the control `first` is one choice, and which of them is chosen.
    pub fn choice(&mut self, first: usize, chosen: usize) {
        self.choices.push(Choice {
            controls: first..self.list.len(),
            chosen: first + chosen,
            then: None,
        });
    }

    pub fn button(
        &mut self,
        parent: &Element,
        class: &str,
        text: &str,
        command: Command,
    ) -> Result<Element, JsValue> {
        let button = add_text(parent, "button", class, text)?;
        button.set_attribute("type", "button")?;
        self.attach(&button, Control::Press(command))?;
        Ok(button)
    }
}

/// Marks the one of a [`Choice`] that is chosen.
pub(super) fn mark_chosen(element: &Element, chosen: bool) -> Result<(), JsValue> {
    if chosen {
        element.set_attribute("aria-current", "true")?;
    }
    Ok(())
}

/// Adds an element and returns it.
pub(super) fn add(parent: &Element, tag: &str, class: &str) -> Result<Element, JsValue> {
    let element = document_of(parent)?.create_element(tag)?;
    if !class.is_empty() {
        element.set_attribute("class", class)?;
    }
    parent.append_child(&element)?;
    Ok(element)
}

/// Adds an element with text in it.
pub(super) fn add_text(
    parent: &Element,
    tag: &str,
    class: &str,
    text: &str,
) -> Result<Element, JsValue> {
    let element = add(parent, tag, class)?;
    element.set_text_content(Some(text));
    Ok(element)
}

/// Like [`add`], for elements whose style changes during a fight.
pub(super) fn add_html(parent: &Element, tag: &str, class: &str) -> Result<HtmlElement, JsValue> {
    Ok(add(parent, tag, class)?.dyn_into()?)
}

/// Adds an SVG picture that screen readers skip.
pub(super) fn add_svg(parent: &Element, class: &str, view_box: &str) -> Result<Element, JsValue> {
    add_shape(
        parent,
        "svg",
        &[
            ("class", class),
            ("viewBox", view_box),
            ("aria-hidden", "true"),
        ],
    )
}

/// Adds a shape or group to an SVG picture.
pub(super) fn add_shape(
    parent: &Element,
    tag: &str,
    attributes: &[(&str, &str)],
) -> Result<Element, JsValue> {
    let shape = document_of(parent)?.create_element_ns(Some(SVG), tag)?;
    for (name, value) in attributes {
        shape.set_attribute(name, value)?;
    }
    parent.append_child(&shape)?;
    Ok(shape)
}

/// Replays an element's `kick` animation. Two identical animations take turns,
/// because switching to a differently named one restarts it without a reflow.
pub(super) fn kick(element: &Element) -> Result<(), JsValue> {
    let odd = element.get_attribute("data-kick").as_deref() == Some("a");
    element.set_attribute("data-kick", if odd { "b" } else { "a" })
}

fn document_of(node: &Element) -> Result<web_sys::Document, JsValue> {
    node.owner_document()
        .ok_or_else(|| JsValue::from_str("element without a document"))
}
