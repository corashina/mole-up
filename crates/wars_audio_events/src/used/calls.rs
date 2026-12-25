//! Who comes when somebody phones: the crane, the water truck and the pizza courier. The storm has
//! a file of its own, but its phone call is here.

use wars_audio::{BigTool, Fight, Line, Sound};
use wars_core::Owner;
use wars_sim::Vector;
use wars_tools::{Item, Model, Moment, Readiness};

use super::{Cx, Hum, Used, announces, makes};
use crate::side;

/// The doorbell rings again after this many seconds.
const RINGS: f32 = 2.4;
/// Slower than this, in metres per second, is standing.
const STANDS: f32 = 0.5;
/// Speed of a truck at full pitch, in metres per second.
const FAST: f32 = 14.0;

pub fn moment(owner: Owner, item: Item, moment: Moment, at: Vector, cx: &mut Cx) {
    match (item, moment) {
        (_, Moment::Called) => {
            if owner == Owner::Neighbour {
                let left = match cx.tools.readiness(owner, item) {
                    Readiness::OnItsWay(left) => left,
                    _ => 0.0,
                };
                // A pizza is no attack, only a very good joke.
                cx.tell(if item == Item::Pizza {
                    cx.there.fight(Line::Laugh)
                } else {
                    cx.there.warns(BigTool::Other, left)
                });
            }
            cx.tell(Fight::PhoneCall {
                side: side(owner),
                at: at.into(),
            });
        }
        (Item::Crane, Moment::Fires) => cx.tell(makes(Sound::CraneSwings, at, 1.0)),
        (Item::Crane, Moment::Works) => cx.tell(makes(Sound::WreckingBall, at, 1.0)),
        (Item::Pizza, Moment::Works) => cx.tell(makes(Sound::Courier, at, 1.0)),
        // Vehicles, water and the doorbell go by what is there.
        _ => {}
    }
}

pub fn vehicles(used: &mut Used, owner: Owner, cx: &mut Cx) {
    for (item, model) in [
        (Item::Crane, Model::Crane),
        (Item::WaterTruck, Model::WaterTruck),
    ] {
        // Whose it is shows in the direction: everybody's vehicles drive away from them.
        let mine = |yaw: f32| (yaw.abs() < 1.0) == (owner == Owner::You);
        let found = used.parts.iter().find(|p| p.model == model && mine(p.yaw));
        let place = found.map(|part| part.at);
        let (hum, speed, before) = match item {
            Item::Crane => used.speed(Hum::Crane, owner, place),
            _ => used.speed(Hum::Truck, owner, place),
        };
        let Some(place) = place else { continue };
        let at = place + Vector::Y;
        let pitch = 0.75 + 0.4 * (speed / FAST).min(1.0);
        used.run(hum, owner, Sound::TruckRuns, at, pitch);

        let stands = speed < STANDS;
        let coming = matches!(
            used.last(owner, item),
            Some((Moment::Called | Moment::Warns, _))
        );
        if stands && coming && before >= STANDS {
            let threats = cx.tools.threats(owner.other());
            let left = threats.filter(|threat| threat.item == item).map(|t| t.left);
            let left = left.fold(f32::INFINITY, f32::min);
            cx.tell(announces(Sound::TruckBrakes, at, left));
        }
        if item == Item::Crane {
            if stands && coming {
                let high = at + Vector::Y * 3.0;
                used.run(Hum::Beeps, owner, Sound::CraneBeeps, high, 1.0);
            }
            continue;
        }
        // The jet comes from the top, and its last drop is where it lands.
        let shown = used.parts.iter().skip_while(|p| p.at != place);
        let water = shown.skip(1).take_while(|p| p.model == Model::Water);
        if let Some(lands) = water.last().map(|part| part.at) {
            let nozzle = at + Vector::Y * 2.0;
            used.run(Hum::Jet, owner, Sound::HoseSprays, nozzle, 0.75);
            used.run(Hum::Flood, owner, Sound::WaterSplashes, lands, 0.65);
        }
    }
}

pub fn courier(used: &mut Used, owner: Owner, cx: &mut Cx) {
    let mine = |yaw: f32| (yaw > 0.0) == (owner == Owner::You);
    let mut couriers = used.parts.iter().filter(|p| p.model == Model::Courier);
    let place = couriers.find(|part| mine(part.yaw)).map(|part| part.at);
    let (hum, speed, _) = used.speed(Hum::Scooter, owner, place);
    let Some(at) = place else { return };
    if speed >= STANDS {
        used.run(hum, owner, Sound::ScooterRuns, at, 1.0);
    }
    if let Some((Moment::Warns, since)) = used.last(owner, Item::Pizza)
        && since % RINGS < wars_sim::STEP
    {
        // Whoever is at home must hear it, wherever they are.
        let bell = at + Vector::Y * 1.4;
        cx.tell(if owner == Owner::Neighbour {
            announces(Sound::Doorbell, bell, 0.0)
        } else {
            makes(Sound::Doorbell, bell, 1.0)
        });
    }
}
