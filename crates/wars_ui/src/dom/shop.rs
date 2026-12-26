//! The shop: all goods in one grid, and at the right one of them close up, with everything there is to
//! know about it and the button that buys it.

use super::build::{Control, Controls, add, add_text, mark_chosen};
use super::goods::{self, CloseUp};
use super::menus::{Content, Drawn, panel, scroller, top_row};
use super::pictures;
use crate::screens::Command;
use crate::shelves;
use crate::text::{self, heading};
use wars_gear::shop::{Offer, OfferState};
use web_sys::Element;

pub(super) fn draw(parent: &Element, content: &Content, controls: &mut Controls) -> Drawn {
    let page = panel(parent, "board shop", heading::SHOP)?;
    top_row(&page, heading::SHOP, "", content, controls)?;
    let body = add(&page, "div", "with-close-up")?;

    let mut offers: Vec<_> = content.shop.offers(content.progress()).collect();
    let place = |offer: &Offer<'_>| content.shelves.iter().position(|id| *id == offer.goods.id);
    offers.sort_by_key(place);
    let chosen = shelves::chosen(&offers, content.looks_at.as_deref());

    let tiles = scroller(&body, "tiles")?;
    let first = controls.list.len();
    for (index, offer) in offers.iter().enumerate() {
        tile(&tiles, offer, index == chosen, controls)?;
    }
    controls.choice(first, chosen);
    let buy = controls.list.len();
    if let Some(tiles) = controls.choices.last_mut() {
        tiles.then = Some(buy);
    }
    if let Some(offer) = offers.get(chosen) {
        close_up(&body, offer, content, controls)?;
    }
    controls.first = buy;
    Ok(())
}

/// The goods in small: what they look like, and whether the player can have them.
fn tile(parent: &Element, offer: &Offer<'_>, chosen: bool, controls: &mut Controls) -> Drawn {
    let goods = offer.goods;
    let tile = goods::tile(parent, &goods.id, &goods.name, Some(goods.role))?;
    mark_chosen(&tile, chosen)?;
    let foot = add(&tile, "span", "foot")?;
    let state = match offer.state {
        OfferState::Locked(_) => {
            pictures::icon(&foot, "icon", pictures::LOCK)?;
            "locked"
        }
        // The price of an improvement is on the card.
        _ if offer.level > 0 => {
            pips(&foot, offer)?;
            "mine"
        }
        OfferState::Finished => "mine",
        OfferState::ForSale { price } | OfferState::TooExpensive { price, .. } => {
            pictures::icon(&foot, "icon", pictures::COIN)?;
            add_text(&foot, "span", "", &price.to_string())?;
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
    let kind = Some((goods.role, goods.kind));
    let CloseUp { card, words } = goods::close_up(parent, &goods.id, &goods.name, kind)?;
    if content.just_bought.as_ref() == Some(&goods.id) {
        card.class_list().add_1("bought")?;
    }
    add_text(&words, "p", "", &goods.about)?;
    add_text(&words, "p", "how", &content.with_keys(&goods.how))?;
    if offer.level > 0 {
        let line = add(&words, "p", "level")?;
        pips(&line, offer)?;
        add_text(&line, "span", "", &text::level(offer))?;
    }
    let next = usize::from(offer.level).checked_sub(1);
    if let Some(next) = next.and_then(|next| goods.improvements.get(next)) {
        let now = content.shop.improvement(content.progress(), &goods.id);
        let improves = text::improvement(goods.kind, now, *next);
        add_text(&words, "p", "improves", &improves)?;
    }

    let label = text::offer(offer);
    let control = match offer.state {
        OfferState::ForSale { .. } => Control::Press(Command::Buy(goods.id.clone())),
        _ => Control::Blocked,
    };
    let button = goods::go(&card, "main")?;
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
