//! What the picture shows of animals that somebody let go.

use mole_art::palette;
use mole_render::{Animal, AnimalAction, AnimalKind, Burst, JUMP_SECONDS, Loot, Soil};
use mole_tools::{self as rules, Item, Moment, Vec3};

/// What flies around when animals do something.
pub fn dust(item: Item, moment: Moment) -> Option<Burst> {
    match (item, moment) {
        (Item::Moles, Moment::Warns | Moment::Works) => Some(Burst::Dig(Soil::Topsoil)),
        (Item::Dog | Item::Goats, Moment::Works) => Some(Burst::Splinters(palette::WOOD_LIGHT)),
        _ => None,
    }
}

/// Bees around your head are drawn this far in front of you, in metres. Closer ones hide the fight.
const CLOSEST: f32 = 1.9;

/// One animal for the renderer. `eye` is where you look from.
pub fn animal(from: &rules::Animal, eye: Vec3) -> Animal {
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
            rules::AnimalKind::Bees => clear_of(eye, from.at),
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

/// Moves a swarm away from the eye when it is too close. It keeps its side of you, and its height.
fn clear_of(eye: Vec3, at: Vec3) -> Vec3 {
    // Towards the houses when it is exactly here, because that is where you look.
    let way = (at - eye).with_y(0.0) + Vec3::NEG_Z * 0.3;
    let away = eye + way.normalize_or(Vec3::NEG_Z) * way.length().max(CLOSEST);
    away.with_y(at.y)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bees_stay_out_of_your_eyes() {
        let eye = Vec3::new(1.0, 1.6, 4.0);
        for way in [
            Vec3::ZERO,
            Vec3::X,
            Vec3::new(0.2, 0.1, 0.3),
            Vec3::NEG_Z * 1.5,
        ] {
            let at = clear_of(eye, eye + way);
            assert!(at.with_y(eye.y).distance(eye) > CLOSEST - 0.01, "{at}");
        }
        let far = Vec3::new(4.0, 1.5, -3.0);
        assert!(clear_of(eye, far).distance(far) < 0.4);
    }
}
