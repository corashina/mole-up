//! A storm to order: the cloud that warns, lightning, rain over one house, and the tornado.

use wars_audio::Sound;
use wars_core::Owner;
use wars_sim::Vector;
use wars_tools::{Item, Moment, Readiness, StormKind};

use super::{Cx, Hum, Running, Used, announces, makes};

/// The tornado walks for so many seconds.
const WALKS: f32 = 9.0;
/// Where the rain and the tornado are heard, in metres above the lawn.
const ROOF: f32 = 4.0;
const WAIST: f32 = 1.5;

/// The call itself is heard like every other one, see `calls`.
pub fn moment(owner: Owner, item: Item, moment: Moment, at: Vector, cx: &mut Cx) {
    let Some(kind) = item.storm() else {
        return;
    };
    let sound = match moment {
        Moment::Warns => Sound::StormRumbles,
        Moment::Fires if kind == StormKind::Thunder => Sound::Lightning,
        Moment::Works => Sound::TornadoLands,
        // Somebody has earned the brighter one.
        Moment::Stopped => return cx.tell(makes(Sound::StormGoes, at, 1.2)),
        Moment::Ends => return cx.tell(makes(Sound::StormGoes, at, 1.0)),
        _ => return,
    };
    cx.tell(if owner == Owner::Neighbour {
        // It is over the player's own house, and the worst is still to come.
        let seconds = match cx.tools.readiness(owner, item) {
            Readiness::OnItsWay(left) => left,
            _ => WALKS,
        };
        announces(sound, at, seconds)
    } else {
        makes(sound, at, 1.0)
    });
}

/// Goes by what is there. A storm rages over the house of the other side.
pub fn hums(used: &mut Used, cx: &Cx) {
    for storm in cx.tools.storms() {
        let owner = Owner::of_side(storm.at.z).other();
        if storm.falls > 0.0 {
            used.now.push(Running {
                id: Hum::Downpour.id(owner),
                sound: Sound::Rain,
                at: storm.at + Vector::Y * ROOF,
                pitch: 0.9,
                level: storm.falls,
            });
        }
        if let Some((foot, there)) = storm.wind {
            used.now.push(Running {
                id: Hum::Tornado.id(owner),
                sound: Sound::Tornado,
                at: foot + Vector::Y * WAIST,
                pitch: 0.75 + 0.25 * there,
                level: there,
            });
        }
    }
}
