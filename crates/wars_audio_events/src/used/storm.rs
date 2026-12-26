//! Weather to order: the cloud that warns, and what comes out of it. That is lightning and rain, hail,
//! a tornado or a cyclone.

use std::f32::consts::TAU;

use wars_audio::{GUST_RISES, Sound};
use wars_core::Owner;
use wars_sim::{STEP, Vector};
use wars_tools::{Item, Moment, Readiness, Storm, StormKind};

use super::{Cx, Hum, Running, Used, announces, makes};

/// Where rain, hail and wind are heard, in metres above the lawn.
const ROOF: f32 = 4.0;
const WAIST: f32 = 1.5;
/// Seconds between the gusts of a cyclone, and until the first one.
const GUSTS_EVERY: f32 = 6.0;
/// A cyclone is heard on two sides of its eye, so many metres from it, and turns once in so many
/// seconds.
const AROUND: f32 = 4.2;
const TURNS_IN: f32 = 7.0;

/// The call itself is heard like every other one, see `calls`.
pub fn moment(owner: Owner, item: Item, moment: Moment, at: Vector, cx: &mut Cx) {
    let Some(kind) = item.storm() else {
        return;
    };
    // For so many seconds the worst is still to come.
    let (sound, seconds) = match (moment, kind) {
        (Moment::Warns, _) => match cx.tools.readiness(owner, item) {
            Readiness::OnItsWay(left) => (Sound::StormRumbles, left),
            _ => (Sound::StormRumbles, 0.0),
        },
        // The next bolt.
        (Moment::Fires, StormKind::Thunder) => (Sound::Lightning, 2.0),
        (Moment::Works, StormKind::Tornado) => (Sound::TornadoLands, 12.0),
        (Moment::Works, StormKind::Cyclone) => (Sound::CycloneLands, 14.0),
        // Somebody has earned the brighter one.
        (Moment::Stopped, _) => return cx.tell(makes(Sound::StormGoes, at, 1.2)),
        (Moment::Ends, _) => return cx.tell(makes(Sound::StormGoes, at, 1.0)),
        // Hail is heard as it falls, and a gust before it comes.
        _ => return,
    };
    tell(owner, sound, at, seconds, cx);
}

/// Over the player's own house it is a warning.
fn tell(owner: Owner, sound: Sound, at: Vector, seconds: f32, cx: &mut Cx) {
    cx.tell(if owner == Owner::Neighbour {
        announces(sound, at, seconds)
    } else {
        makes(sound, at, 1.0)
    });
}

/// Goes by what is there. A storm rages over the house of the other side.
pub fn hums(used: &mut Used, cx: &mut Cx) {
    used.turn = (used.turn + STEP / TURNS_IN).fract();
    for storm in cx.tools.storms() {
        let owner = Owner::of_side(storm.at.z).other();
        if storm.falls > 0.0 {
            let (sound, pitch) = match storm.kind {
                StormKind::Hail => (Sound::Hail, 1.0),
                _ => (Sound::Rain, 0.9),
            };
            used.now.push(Running {
                id: Hum::Downpour.id(owner),
                sound,
                at: storm.at + Vector::Y * ROOF,
                pitch,
                level: storm.falls,
            });
        }
        wind(used, owner, &storm);
        if storm.kind == StormKind::Cyclone && gust_rises(used, owner) {
            tell(owner, Sound::CycloneGust, storm.at, GUST_RISES, cx);
        }
    }
}

fn wind(used: &mut Used, owner: Owner, storm: &Storm) {
    let Some((foot, there)) = storm.wind else {
        return;
    };
    let mut blows = |hum: Hum, sound, at, pitch| {
        used.now.push(Running {
            id: hum.id(owner),
            sound,
            at: at + Vector::Y * WAIST,
            pitch: pitch * (0.75 + 0.25 * there),
            level: there,
        });
    };
    if storm.kind == StormKind::Cyclone {
        let (z, x) = (used.turn * TAU).sin_cos();
        let out = Vector::new(x, 0.0, z) * AROUND;
        blows(Hum::Wind, Sound::Cyclone, foot + out, 1.0);
        // Slower, so that the two never become one.
        blows(Hum::WindBehind, Sound::Cyclone, foot - out, 0.8);
    } else {
        blows(Hum::Wind, Sound::Tornado, foot, 1.0);
    }
}

/// Whether the next gust is just far enough away to be heard as it climbs.
fn gust_rises(used: &Used, owner: Owner) -> bool {
    let Some((Moment::Works | Moment::Fires, since)) = used.last(owner, Item::Cyclone) else {
        return false;
    };
    (since - (GUSTS_EVERY - GUST_RISES)).abs() < STEP * 0.5
}
