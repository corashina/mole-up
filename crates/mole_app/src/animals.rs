//! What the picture shows of animals that somebody let go.

use mole_art::palette;
use mole_render::{Animal, AnimalAction, AnimalKind, Burst, JUMP_SECONDS, Loot, Soil};
use mole_tools::{self as rules, Item, Moment};

/// What flies around when animals do something.
pub fn dust(item: Item, moment: Moment) -> Option<Burst> {
    match (item, moment) {
        (Item::Moles, Moment::Warns | Moment::Works) => Some(Burst::Dig(Soil::Topsoil)),
        (Item::Dog | Item::Goats, Moment::Works) => Some(Burst::Splinters(palette::WOOD_LIGHT)),
        _ => None,
    }
}

/// One animal for the renderer.
pub fn animal(from: &rules::Animal) -> Animal {
    let jumps = from.action == rules::AnimalAction::Jump;
    Animal {
        kind: match from.kind {
            rules::AnimalKind::Mole => AnimalKind::Mole,
            rules::AnimalKind::Dog => AnimalKind::Dog,
            rules::AnimalKind::Goat => AnimalKind::Goat,
            rules::AnimalKind::Bees => AnimalKind::Bees,
        },
        action: match from.action {
            rules::AnimalAction::Walk => AnimalAction::Walk,
            rules::AnimalAction::Run => AnimalAction::Run,
            rules::AnimalAction::Jump => AnimalAction::Jump,
            rules::AnimalAction::Eat => AnimalAction::Eat,
            rules::AnimalAction::Dig => AnimalAction::Dig,
            rules::AnimalAction::Peek => AnimalAction::Peek,
            rules::AnimalAction::Startled => AnimalAction::Startled,
        },
        // Slow animals take longer for the same jump.
        seconds: if jumps {
            from.jumped() * JUMP_SECONDS
        } else {
            from.seconds
        },
        // The models rise by themselves in a jump.
        position: match from.kind {
            rules::AnimalKind::Bees => from.at,
            _ => from.at.with_y(0.0),
        }
        .to_array(),
        yaw: from.yaw,
        carries: from.carries.map(|loot| match loot.item {
            None => Loot::Plank,
            Some(_) => Loot::Part,
        }),
    }
}
