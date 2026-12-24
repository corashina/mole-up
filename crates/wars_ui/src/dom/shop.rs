//! The shop. At the left the shelves, in the middle the goods of the open one, and at the right one
//! of them close up, with everything there is to know about it and the button that buys it.

use super::build::{Control, Controls, add, add_text, mark_chosen};
use super::menus::{Content, Drawn, panel, scroller, top_row};
use super::pictures;
use crate::arsenal::Group;
use crate::controls::GameAction;
use crate::screens::Command;
use crate::shelves::Shelves;
use crate::text::{self, arsenal as words, heading};
use wars_gear::shop::{Offer, OfferState};
use web_sys::Element;

pub(super) fn draw(parent: &Element, content: &Content, controls: &mut Controls) -> Drawn {
    let page = panel(parent, "board shop", heading::SHOP)?;
    top_row(&page, heading::SHOP, heading::SHOP_NOTE, content, controls)?;
    let body = scroller(&page, "shelves")?;
    let (open, looks_at) = (content.shelf, content.looks_at.as_deref());
    let progress = content.progress();
    let Some(shelves) = Shelves::new(&content.shop, progress, open, looks_at) else {
        return Ok(());
    };

    let rail = add(&body, "div", "rail")?;
    let first = controls.list.len();
    for (group, for_sale) in &shelves.groups {
        let tab = tab(&rail, words::group(*group), *group == shelves.open)?;
        tab.set_attribute("data-group", group.id())?;
        pictures::icon(&tab, "icon", pictures::group(*group))?;
        if *for_sale > 0 {
            let count = add_text(&tab, "span", "count", &for_sale.to_string())?;
            count.set_attribute("aria-label", &text::can_buy(*for_sale))?;
        }
        controls.attach(&tab, Control::Press(Command::OpenShelf(*group)))?;
    }
    let mut groups = shelves.groups.iter();
    let open = groups.position(|(group, _)| *group == shelves.open);
    controls.choice(first, open.unwrap_or(0));

    let tiles = add(&body, "div", "tiles")?;
    let first = controls.list.len();
    for (index, offer) in shelves.goods.iter().enumerate() {
        tile(&tiles, offer, index == shelves.chosen, controls)?;
    }
    controls.choice(first, shelves.chosen);
    let buy = controls.list.len();
    if let Some(tiles) = controls.choices.last_mut() {
        tiles.then = Some(buy);
    }
    if let Some(offer) = shelves.goods.get(shelves.chosen) {
        close_up(&body, offer, content, controls)?;
    }
    controls.first = buy;
    Ok(())
}

/// One entry of a choice at the left edge of a screen.
pub(super) fn tab(
    parent: &Element,
    label: &str,
    open: bool,
) -> Result<Element, wasm_bindgen::JsValue> {
    let tab = add(parent, "button", "tab")?;
    tab.set_attribute("type", "button")?;
    mark_chosen(&tab, open)?;
    add_text(&tab, "span", "name", label)?;
    Ok(tab)
}

/// The goods in small: what they look like, and whether the player can have them.
fn tile(parent: &Element, offer: &Offer<'_>, chosen: bool, controls: &mut Controls) -> Drawn {
    let goods = offer.goods;
    let tile = add(parent, "button", "tile")?;
    tile.set_attribute("type", "button")?;
    tile.set_attribute("data-group", Group::from(goods.kind).id())?;
    mark_chosen(&tile, chosen)?;
    let ground = add(&tile, "span", "ground")?;
    pictures::icon(&ground, "icon", pictures::tool(&goods.id))?;
    add_text(&tile, "span", "name", &goods.name)?;
    let foot = add(&tile, "span", "state")?;
    let state = match offer.state {
        OfferState::Locked(lock) => {
            pictures::icon(&ground, "mark", pictures::LOCK)?;
            add_text(&foot, "span", "", &text::lock(lock))?;
            "locked"
        }
        OfferState::Finished => {
            pips(&foot, offer)?;
            "mine"
        }
        OfferState::ForSale { price } | OfferState::TooExpensive { price, .. } => {
            if offer.level > 0 {
                pips(&foot, offer)?;
            }
            let cost = add(&foot, "span", "cost")?;
            pictures::icon(&cost, "icon", pictures::COIN)?;
            add_text(&cost, "span", "", &price.to_string())?;
            match offer.state {
                OfferState::ForSale { .. } => "for-sale",
                _ => "poor",
            }
        }
    };
    tile.set_attribute("data-state", state)?;
    let label = format!("{}, {}", goods.name, text::offer(offer).to_lowercase());
    tile.set_attribute("aria-label", &label)?;
    controls.attach(&tile, Control::Press(Command::LookAt(goods.id.clone())))
}

/// One mark for the tool and one for each improvement. The player has the filled ones.
fn pips(parent: &Element, offer: &Offer<'_>) -> Drawn {
    let pips = add(parent, "span", "pips")?;
    for level in 0..=offer.goods.improvements.len() {
        let mine = level < usize::from(offer.level);
        add(&pips, "i", if mine { "pip on" } else { "pip" })?;
    }
    Ok(())
}

fn close_up(
    parent: &Element,
    offer: &Offer<'_>,
    content: &Content,
    controls: &mut Controls,
) -> Drawn {
    let goods = offer.goods;
    let group = Group::from(goods.kind);
    let bought = content.just_bought.as_ref() == Some(&goods.id);
    let class = if bought {
        "close-up bought"
    } else {
        "close-up"
    };
    let card = add(parent, "article", class)?;
    card.set_attribute("data-group", group.id())?;
    let ground = add(&card, "div", "ground")?;
    pictures::icon(&ground, "icon", pictures::tool(&goods.id))?;
    add_text(&card, "h2", "", &goods.name)?;
    let line = add(&card, "p", "level")?;
    pips(&line, offer)?;
    add_text(&line, "span", "", &text::level(offer))?;
    add_text(&card, "p", "", &goods.about)?;
    let [fire, act] = [GameAction::Use, GameAction::Interact].map(|action| content.key(action));
    let how = words::with_keys(&goods.how, &fire, &act);
    add_text(&card, "p", "how", &how)?;
    let next = usize::from(offer.level).checked_sub(1);
    if let Some(next) = next.and_then(|next| goods.improvements.get(next)) {
        let now = content.shop.improvement(content.progress(), &goods.id);
        let improves = text::improvement(goods.kind, now, *next);
        add_text(&card, "p", "improves", &improves)?;
    }

    let label = text::offer(offer);
    let control = match offer.state {
        OfferState::ForSale { .. } => Control::Press(Command::Buy(goods.id.clone())),
        _ => Control::Blocked,
    };
    let button = add(&card, "button", "sign main price")?;
    button.set_attribute("type", "button")?;
    match offer.state {
        OfferState::Finished => None,
        OfferState::Locked(_) => Some(pictures::LOCK),
        _ => Some(pictures::COIN),
    }
    .map(|icon| pictures::icon(&button, "icon", icon))
    .transpose()?;
    add_text(&button, "span", "", &label)?;
    // The name comes first for whoever hears the button instead of seeing the card.
    button.set_attribute("aria-label", &format!("{}: {label}", goods.name))?;
    controls.attach(&button, control)
}
