//! What the picture and the display need to know about animals that somebody let go.

use mole_art::palette;
use mole_render::{Burst, Soil};
use mole_tools::{AnimalKind, Moment};
use mole_ui::fight::Animal;

/// The same animal, as the display calls it.
pub fn shown(kind: AnimalKind) -> Animal {
    match kind {
        AnimalKind::Moles => Animal::Moles,
        AnimalKind::Dog => Animal::Dog,
        AnimalKind::Goats => Animal::Goats,
        AnimalKind::Bees => Animal::Bees,
    }
}

/// What flies around when animals do something.
pub fn dust(what: Moment) -> Option<Burst> {
    match what {
        Moment::Hill | Moment::Digs => Some(Burst::Dig(Soil::Topsoil)),
        Moment::Takes(_) | Moment::Drops(_) | Moment::Bites => {
            Some(Burst::Splinters(palette::WOOD_LIGHT))
        }
        Moment::LetGo
        | Moment::Crosses
        | Moment::Arrives
        | Moment::Swarms
        | Moment::Scared
        | Moment::Home => None,
    }
}
