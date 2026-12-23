//! What the picture shows of animals that somebody let go.

use std::f32::consts::PI;

use mole_art::palette;
use mole_render::{Action, Burst, Kind, Person, Soil, Thing, ThingKind};
use mole_tools::{Animal, AnimalAction, AnimalKind, Item, Moment, Vec3};

use crate::things::turned;

/// How high above the lawn the dog carries something, and how far ahead of its middle, in metres.
const MOUTH: Vec3 = Vec3::new(0.0, 0.72, 0.6);

/// What flies around when animals do something.
pub fn dust(item: Item, moment: Moment) -> Option<Burst> {
    match (item, moment) {
        (Item::Moles, Moment::Warns | Moment::Works) => Some(Burst::Dig(Soil::Topsoil)),
        (Item::Dog | Item::Goats, Moment::Works) => Some(Burst::Splinters(palette::WOOD_LIGHT)),
        _ => None,
    }
}

/// The dog has a model that moves like people do.
pub fn dog(animal: &Animal) -> Option<Person> {
    (animal.kind == AnimalKind::Dog).then(|| Person {
        kind: Kind::Dog,
        action: match animal.action {
            AnimalAction::Walk => Action::Walk,
            AnimalAction::Run | AnimalAction::Jump => Action::Run,
            AnimalAction::Eat | AnimalAction::Dig | AnimalAction::Peek => Action::Work,
            AnimalAction::Startled => Action::Alert,
        },
        seconds: animal.seconds,
        position: animal.at.to_array(),
        // The models face the other way.
        yaw: PI - animal.yaw,
    })
}

/// The other animals, and what the dog carries.
pub fn thing(animal: &Animal) -> Option<Thing> {
    let t = animal.seconds;
    let eats = animal.action == AnimalAction::Eat;
    let walks = matches!(animal.action, AnimalAction::Walk | AnimalAction::Run);
    let (kind, up, yaw, pitch) = match animal.kind {
        AnimalKind::Dog => {
            animal.carries?;
            let (sin, cos) = animal.yaw.sin_cos();
            let ahead = Vec3::new(sin, 0.0, -cos) * MOUTH.z;
            let at = animal.at + ahead + Vec3::Y * MOUTH.y;
            return Some(Thing {
                kind: ThingKind::Plank,
                position: at.to_array(),
                rotation: turned([animal.yaw, 0.0, 0.0]),
                stretch: 1.0,
            });
        }
        // It looks out of the newest hill, and bobs while it digs.
        AnimalKind::Mole => {
            let dig = f32::from(animal.action == AnimalAction::Dig);
            let out = (t * 6.0).min(1.0) - 1.0;
            let bob = 0.05 * (t * (3.0 + 9.0 * dig)).sin();
            (
                ThingKind::Mole,
                0.22 + 0.3 * out + bob,
                (t * 1.7).sin(),
                0.0,
            )
        }
        // Stiff legs, so it hops along. It pulls at the wall with its whole body.
        AnimalKind::Goat => {
            let hop = 0.09 * (t * 11.0).sin().abs() * f32::from(walks);
            let nod = 0.14 * (t * 9.0).sin() * f32::from(eats);
            (ThingKind::Goat, hop, 0.0, nod)
        }
        AnimalKind::Bees => (ThingKind::Bees, 0.08 * (t * 4.0).sin(), t * 4.0, 0.0),
    };
    Some(Thing {
        kind,
        position: (animal.at + Vec3::Y * up).to_array(),
        rotation: turned([animal.yaw + yaw, pitch, 0.0]),
        stretch: 1.0,
    })
}
