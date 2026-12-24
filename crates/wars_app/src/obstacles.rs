//! What is in the way of people besides walls and furniture: things in the garden, rails and
//! machines.

use wars_core::Owner;
use wars_sim::{Hold, Solid, Vector};
use wars_tools::{Item, Tools, Way};

/// What stands in a house or garden, as the simulation wants it.
#[must_use]
pub fn solid(of: &wars_homes::Solid) -> Solid {
    let vector = |at: [f32; 3]| Vector::from(at);
    Solid {
        middle: vector(of.middle.to_array()),
        half: vector(of.half.to_array()),
        yaw: of.yaw,
        edge: of.edge,
        hold: of
            .hold
            .map_or(Hold::Ground, |at| Hold::House(vector(at.to_array()))),
    }
}

/// Your machines and shields. You walk through the one that you hold, or you could not get behind it.
pub fn machines(tools: &Tools) -> impl Iterator<Item = Solid> + '_ {
    let you = Owner::You;
    let held = tools.holds(you).or(tools.moves(you));
    let catapult =
        (tools.kit(you).has(Item::Catapult) && held != Some(Item::Catapult)).then(|| {
            let catapult = tools.catapult(you);
            machine(Item::Catapult, catapult.at, catapult.yaw)
        });
    let bodies = tools.bodies();
    let others = bodies
        .filter(move |body| body.owner == you && !body.away && held != Some(body.item))
        // Shields come below, with their real size.
        .filter(|body| body.item.way() != Way::Shield)
        .map(|body| machine(body.item, body.at, body.yaw));
    let shields = tools.solids().filter_map(move |(_, shield)| {
        (shield.owner == you).then_some(Solid {
            middle: shield.at,
            half: shield.half,
            yaw: -shield.yaw,
            edge: 0.0,
            hold: Hold::Ground,
        })
    });
    catapult.into_iter().chain(others).chain(shields)
}

/// `yaw` is a turn to the right, as for everything that people aim.
fn machine(item: Item, at: Vector, yaw: f32) -> Solid {
    // Half the width, height and length of the models, without handles and barrels.
    let half = match item {
        Item::Catapult => Vector::new(0.7, 0.5, 1.2),
        Item::Cannon => Vector::new(0.5, 0.5, 0.6),
        Item::Slingshot => Vector::new(0.5, 0.8, 0.25),
        Item::Lawnmower => Vector::new(0.35, 0.45, 0.5),
        Item::Magnet => Vector::new(0.6, 0.55, 0.65),
        _ => Vector::new(0.45, 0.5, 0.45),
    };
    Solid {
        middle: at + Vector::Y * half.y,
        half,
        yaw: -yaw,
        edge: 0.1,
        hold: Hold::Ground,
    }
}
