//! What the picture shows of animals that somebody let go.

use mole_art::palette;
use mole_render::{Burst, Soil};
use mole_tools::{Item, Moment};

/// What flies around when animals do something.
pub fn dust(item: Item, moment: Moment) -> Option<Burst> {
    match (item, moment) {
        (Item::Moles, Moment::Warns | Moment::Works) => Some(Burst::Dig(Soil::Topsoil)),
        (Item::Dog | Item::Goats, Moment::Works) => Some(Burst::Splinters(palette::WOOD_LIGHT)),
        _ => None,
    }
}
