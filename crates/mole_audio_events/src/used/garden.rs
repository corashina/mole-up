//! Tools for the hand and the garden: gnomes, bowling ball, frying pan, giant slingshot, fireworks,
//! lawnmower, hose and leaf blower. What lands is heard through the simulation.

use mole_audio::{BigTool, Fight, Ground, Line, Sound};
use mole_core::Owner;
use mole_sim::{MissileKind, Vector};
use mole_tools::{Item, Model, Moment, Part, Tools};

use super::{Cx, Hum, Used, announces, makes};
use crate::{side, steps};

/// From the pull of the cord to the first wall, about, in seconds.
const MOWER_COMES: f32 = 3.0;
/// The fuse of the fireworks, in seconds, when there is nothing to hit.
const FUSE: f32 = 1.5;
/// Top speed of the lawnmower and of a bowling ball, in metres per second.
const MOWER: f32 = 6.0;
const BALL: f32 = 10.0;
/// A thing that is followed is never farther from its last place, in metres.
const NEAR: f32 = 1.5;

pub fn moment(owner: Owner, item: Item, moment: Moment, at: Vector, cx: &mut Cx) {
    match (item, moment) {
        (Item::Gnomes | Item::BowlingBall | Item::FryingPan, Moment::Fires) => {
            let side = side(owner);
            let at = at.into();
            cx.tell(Fight::Throw { side, at });
            if owner == Owner::Neighbour {
                cx.tell(cx.there.fight(Line::Throw));
            }
        }
        (Item::FryingPan, Moment::Stopped) => cx.tell(makes(Sound::PanCaught, at, 1.0)),
        // It hits somebody, or falls down at the feet of who threw it.
        (Item::FryingPan, Moment::Works | Moment::Ends) => {
            cx.tell(makes(Sound::PanHits, at, 1.0));
        }

        (Item::Slingshot, Moment::Warns) => {
            let seconds = left(cx.tools, item).unwrap_or(2.0);
            shout(owner, seconds, cx);
        }
        (Item::Slingshot, Moment::Fires) => {
            cx.tell(makes(Sound::SlingFires, at, 1.0));
            let threats = both(cx.tools, item);
            if let Some(shot) = threats.min_by(|a, b| a.left.total_cmp(&b.left)) {
                let (at, seconds) = (shot.at.into(), shot.left);
                cx.tell(Fight::ComesDown { at, seconds });
            }
        }
        (Item::Slingshot, Moment::Works) => {
            let side = side(owner);
            let at = at.into();
            cx.tell(Fight::Takes { side, at });
        }

        (Item::Fireworks, Moment::Warns) => {
            let seconds = left(cx.tools, item).unwrap_or(FUSE);
            shout(owner, seconds, cx);
            cx.tell(announces(Sound::Fuse, at, seconds));
        }
        (Item::Fireworks, Moment::Fires) => cx.tell(makes(Sound::RocketFlies, at, 1.0)),
        // The bang at a wall comes from the simulation too, and is only heard once.
        (Item::Fireworks, Moment::Works | Moment::Stopped) => {
            cx.tell(makes(Sound::RocketBangs, at, 1.0));
        }

        (Item::Lawnmower, Moment::Warns) => {
            shout(owner, MOWER_COMES, cx);
            cx.tell(announces(Sound::MowerStarts, at, MOWER_COMES));
        }
        (Item::Lawnmower, Moment::Stopped) => cx.tell(makes(Sound::MowerChokes, at, 1.0)),
        // Engines, water and wind go by what is there.
        _ => {}
    }
}

/// The neighbour says that something is coming. The player says nothing.
fn shout(owner: Owner, seconds: f32, cx: &mut Cx) {
    if owner == Owner::Neighbour {
        cx.tell(cx.there.warns(BigTool::Other, seconds));
    }
}

/// What this tool is about to hit, on either side.
fn both(tools: &Tools, item: Item) -> impl Iterator<Item = mole_tools::Threat> {
    let all = Owner::BOTH.into_iter().flat_map(|side| tools.threats(side));
    all.filter(move |threat| threat.item == item)
}

fn left(tools: &Tools, item: Item) -> Option<f32> {
    both(tools, item).map(|threat| threat.left).reduce(f32::max)
}

pub fn hums(used: &mut Used, owner: Owner, cx: &mut Cx) {
    let at_work = |used: &Used, item| {
        let last = used.last(owner, item);
        last.filter(|(moment, _)| matches!(moment, Moment::Fires | Moment::Works))
    };

    // The pull is heard from the first centimetre, and the wait before the shot is a full pull.
    let power = match used.last(owner, Item::Slingshot) {
        Some((Moment::Warns, _)) => Some(1.0),
        _ if cx.tools.holds(owner) == Some(Item::Slingshot) => cx.tools.power(owner),
        _ => None,
    };
    let sling = cx.tools.body(owner, Item::Slingshot);
    if let (Some(power), Some(body)) = (power, sling.filter(|body| !body.broken())) {
        let pitch = 0.8 + 0.6 * power;
        let at = body.middle();
        used.run(Hum::Sling, owner, Sound::SlingStretches, at, pitch);
    }

    let mower = at_work(used, Item::Lawnmower).is_some();
    if let Some((at, speed)) = follow(used, Hum::Mower, owner, Model::Lawnmower, mower) {
        let pitch = 0.85 + 0.3 * (speed / MOWER).min(1.0);
        used.run(Hum::Mower, owner, Sound::MowerRuns, at, pitch);
    }
    let pan = at_work(used, Item::FryingPan).is_some();
    if let Some((at, _)) = follow(used, Hum::Pan, owner, Model::FryingPan, pan) {
        used.run(Hum::Pan, owner, Sound::PanFlies, at, 1.0);
    }

    // The place of a hose or a blower is the head of whoever holds it.
    let head = match owner {
        Owner::You => cx.sim.person().eye(),
        Owner::Neighbour => cx.there.at.into(),
    };
    if at_work(used, Item::Hose).is_some() {
        used.run(Hum::Hose, owner, Sound::HoseSprays, head, 1.0);
        // The tools show what is yours first.
        let yours = used.last(Owner::You, Item::Hose);
        let first = owner == Owner::You || !matches!(yours, Some((Moment::Fires, _)));
        let mut splashes = used.parts.iter().filter(|p| p.model == Model::Splash);
        if let Some(splash) = splashes.nth(usize::from(!first)) {
            let at = splash.at;
            used.run(Hum::Splash, owner, Sound::WaterSplashes, at, 1.0);
        }
    }
    if let Some((_, since)) = at_work(used, Item::LeafBlower) {
        let pitch = 0.6 + 0.4 * (since / 0.4).min(1.0);
        used.run(Hum::Blower, owner, Sound::LeafBlower, head, pitch);
    }

    let mut flying = cx.sim.flying().iter().filter(|one| {
        let ball = one.missile.kind == MissileKind::BowlingBall && one.missile.owner == owner;
        ball && one.lies.is_none() && one.missile.velocity.y == 0.0
    });
    if let Some(ball) = flying.next_back().map(|one| one.missile) {
        let sound = match steps::ground(cx.sim, ball.at) {
            Ground::Lawn => Sound::BallRollsGrass,
            Ground::Floor => Sound::BallRollsFloor,
        };
        let pitch = 0.6 + 0.6 * (ball.velocity.length() / BALL).min(1.0);
        used.run(Hum::Ball, owner, sound, ball.at, pitch);
    }
}

/// Where a thing is that began to move at the place of its [`Moment::Fires`], and its speed. Both
/// sides can have one, and nothing says whose is whose, so this stays with the closest one.
fn follow(
    used: &mut Used,
    hum: Hum,
    owner: Owner,
    model: Model,
    moves: bool,
) -> Option<(Vector, f32)> {
    let place = moves.then(|| used.place(hum, owner)).flatten();
    let place = place.and_then(|from| {
        let far = |part: &Part| part.at.distance_squared(from);
        let all = used.parts.iter().filter(|part| part.model == model);
        let near = all.min_by(|a, b| far(a).total_cmp(&far(b)))?;
        (far(near) < NEAR * NEAR).then_some(near.at)
    });
    let (_, speed, _) = used.speed(hum, owner, place);
    Some((place?, speed))
}
