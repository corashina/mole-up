//! Nets, rugs, cardboard, grills and speakers in somebody's hands. The rules say only roughly where
//! they are. Here they go to where the hands are, which differs from body to body.

use std::f32::consts::PI;

use wars_core::{Owner, Who};
use wars_render::{
    Action, Carried, Hands, Hold, NET_SWING, Person, Thing, ThingKind, held_at, in_net,
};
use wars_sim::{Rotation, Vector};
use wars_tools::{Item, Model, Part, Tools};

use crate::things::thing;

/// What somebody holds is at most this far from their feet or eyes, in metres. A string can be longer.
const NEAR: f32 = 2.2;
/// What lies in a net is at most this far from its hoop, in metres.
const DEEP: f32 = 0.5;
/// While you turn, the rules are a step behind what you see. So less than this is no swing, in
/// radians.
const LAGS: f32 = 0.06;

/// What a tool shows only while somebody has it in both hands.
fn carried(model: Model) -> Option<(Item, Carried)> {
    Some(match model {
        Model::ButterflyNet => (Item::ButterflyNet, Carried::Net),
        Model::RugRolled => (Item::Rug, Carried::Rug),
        Model::Cord => (Item::Rug, Carried::Cord),
        Model::CardboardFolded => (Item::CardboardHouse, Carried::Cardboard),
        Model::GrillFolded => (Item::Barbecue, Carried::Grill),
        Model::RemoteControl => (Item::RemoteCar, Carried::Remote),
        Model::PartySpeaker => (Item::PartySpeaker, Carried::Speaker),
        _ => return None,
    })
}

/// Takes what `who` carries out of the list, who is at `at`.
fn take(parts: &mut Vec<Part>, tools: &Tools, who: Who, at: Vector) -> Option<(Carried, Part)> {
    let side = who.side();
    let found = parts.iter().enumerate().find_map(|(number, part)| {
        let (item, what) = carried(part.model)?;
        // A net can reach over the fence.
        let close = match what {
            Carried::Cord => Owner::of_side(part.at.z) == side,
            _ => part.at.distance(at) < NEAR,
        };
        (close && tools.user(side, item) == Some(who)).then_some((number, what))
    });
    let (number, what) = found?;
    Some((what, parts.remove(number)))
}

/// Moves what lies in a net. `to` gets a place seen from the hoop, with the handle along Z.
fn refill(parts: &mut [Part], net: &Part, to: impl Fn(Vector) -> Vector) {
    let level = Rotation::from_rotation_y(net.yaw);
    for part in parts {
        let caught = matches!(part.model, Model::Caught(_) | Model::CaughtBees);
        if caught && part.at.distance(net.at) < DEEP {
            part.at = to(level * (part.at - net.at));
        }
    }
}

/// Your own hands with what you carry, which they draw themselves.
pub fn yours(
    parts: &mut Vec<Part>,
    tools: &Tools,
    hands: Option<Hands>,
    eye: Vector,
    look: [f32; 2],
) -> Option<Hands> {
    let Some((what, part)) = take(parts, tools, Who::You, eye) else {
        return hands;
    };
    let hands = hands?;
    let hold = match (what, hands.hold) {
        (Carried::Net, Hold::Tool { kind, on }) => {
            let aside = (look[0] - part.yaw + PI).rem_euclid(2.0 * PI) - PI;
            let on = on + (aside - LAGS).max(0.0) / NET_SWING;
            refill(parts, &part, |at| {
                in_net(on, eye.to_array(), look, at.to_array()).into()
            });
            Hold::Tool { kind, on }
        }
        (Carried::Cord, Hold::Tool { .. }) => Hold::Cord {
            to: part.at.to_array(),
        },
        // It jumps on every beat.
        (Carried::Speaker, Hold::Tool { kind, .. }) => Hold::Tool {
            kind,
            on: part.stretch - 1.0,
        },
        (_, hold) => hold,
    };
    Some(Hands { hold, ..hands })
}

/// Gives somebody else what they carry, and the pose for it.
pub fn theirs(
    parts: &mut Vec<Part>,
    things: &mut Vec<Thing>,
    tools: &Tools,
    who: Who,
    runs: bool,
    person: &mut Person,
) {
    let Some((what, part)) = take(parts, tools, who, person.position.into()) else {
        return;
    };
    let Some((at, turn)) = held_at(person.kind, what) else {
        return;
    };
    person.action = Action::Carry { what, runs };
    if what == Carried::Net {
        // They swing it with their whole body.
        person.yaw = PI - part.yaw;
    }
    let body = Rotation::from_rotation_y(person.yaw);
    let at = Vector::from(person.position) + body * Vector::from(at.to_array());
    if what == Carried::Cord {
        parts.push(Part::between(Model::Cord, part.at, at));
        return;
    }
    let turn = body * Rotation::from_array(turn.to_array());
    refill(parts, &part, |inside| at + turn * inside);
    things.push(Thing {
        position: at.to_array(),
        rotation: turn.to_array(),
        ..thing(&part)
    });
}

/// The model that you have in both hands with this tool, if it is one of these.
#[must_use]
pub fn kind(item: Item) -> Option<ThingKind> {
    Some(match item {
        Item::ButterflyNet => ThingKind::ButterflyNet,
        Item::Rug => ThingKind::RugRolled,
        Item::CardboardHouse => ThingKind::CardboardFolded,
        Item::Barbecue => ThingKind::GrillFolded,
        Item::RemoteCar => ThingKind::RemoteControl,
        Item::PartySpeaker => ThingKind::PartySpeaker,
        _ => return None,
    })
}
