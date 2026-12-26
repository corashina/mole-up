//! What the game says about itself, for tests and bug reports. Reading it never changes the game.

use wars_core::Owner;
use wars_tools::{Cargo, Item, Supply};
use wasm_bindgen::prelude::*;

use crate::Playing;
use crate::page::{Page, with_page};

/// A JSON object.
#[wasm_bindgen]
#[must_use]
pub fn game_state() -> String {
    let fields = with_page(|page| {
        let mut fields = page_fields(page);
        // Nothing of this without a fight, so that a test cannot read an old one by mistake.
        if let (Some(playing), None) = (&page.playing, &page.loading) {
            fields.extend(fight_fields(playing));
        }
        fields
    })
    .unwrap_or_default();
    let fields: Vec<String> = fields
        .into_iter()
        .map(|(name, value)| format!(r#""{name}":{value}"#))
        .collect();
    format!("{{{}}}", fields.join(","))
}

/// A name and its value as JSON.
type Field = (&'static str, String);

fn page_fields(page: &Page) -> Vec<Field> {
    let intent = page.controls.intent();
    vec![
        ("steps", page.steps_run.to_string()),
        ("forward", intent.forward.to_string()),
        ("right", intent.right.to_string()),
        ("yaw", format!("{:.4}", intent.yaw)),
        ("pitch", format!("{:.4}", intent.pitch)),
        ("jump", intent.jump.to_string()),
        ("fire", intent.fire.to_string()),
        ("act", intent.act.to_string()),
        ("phone", intent.tool.is_phone().to_string()),
        ("house", page.house_is_ready().to_string()),
        ("paused", page.menus.is_paused().to_string()),
        (
            "ahead",
            (page.ahead.as_ref())
                .is_some_and(|(_, loading)| loading.waits())
                .to_string(),
        ),
        ("draw_calls", page.view.stats().draws.to_string()),
        ("triangles", page.view.stats().triangles.to_string()),
        ("limp", page.view.limp().to_string()),
        ("scale", page.resolution.scale().to_string()),
        ("shapes", page.resolution.shapes().to_string()),
        ("extras", page.resolution.extras().to_string()),
        ("sounds", format!("{:.3}", page.speaker.ready())),
        (
            "drawn",
            (page.loading.is_none() && page.view.ready()).to_string(),
        ),
    ]
}

fn fight_fields(playing: &Playing) -> Vec<Field> {
    let fight = &playing.fight;
    let sim = fight.sim();
    let place = |[x, y, z]: [f32; 3]| format!("[{x:.3},{y:.3},{z:.3}]");
    let winner = match fight.winner() {
        None => "null",
        Some((Owner::You, _)) => r#""you""#,
        Some((Owner::Neighbour, _)) => r#""neighbour""#,
    };
    let tools = fight.tools();
    let lying = tools.lying(Owner::You).iter();
    let lying: Vec<String> = lying.map(|one| place(one.at.to_array())).collect();
    // What the player could take, with its name and place.
    let things = sim.furniture().enumerate().filter_map(|(object, one)| {
        let at = sim.furniture_pose(object).translation;
        let yours = Owner::of_side(at.z) == Owner::You && sim.furniture_usable(object);
        yours.then(|| format!(r#"["{}",{}]"#, one.name, place(at.to_array())))
    });
    let things: Vec<String> = things.collect();
    let haul = tools.hauls(Owner::You).map(|haul| {
        let Cargo::Thing(thing) = haul.cargo;
        let known = sim.furniture().nth(thing.object.into());
        format!(r#""{}""#, known.map_or("thing", |one| one.name))
    });
    let carried = Supply::ALL.map(|supply| tools.carries(Owner::You, supply));
    let family = fight.family();
    let family: Vec<String> = family
        .states()
        .zip(family.shown(1.0))
        .map(|(one, shown)| {
            let (who, at) = (one.who.id(), place(shown.seen.at.to_array()));
            let busy = one.command.is_some() && !one.idle;
            format!(
                r#"{{"who":"{who}","at":{at},"asked":{},"busy":{busy}}}"#,
                one.command.is_some()
            )
        })
        .collect();
    let blocks = Owner::BOTH.map(|owner| tools.block_coins(owner));
    let mut attacks = tools.attacks(Owner::You).into_iter();
    let lands = attacks.find(|attack| attack.is_steep());
    let lands = lands.map(|attack| place(attack.lands.to_array()));
    let perfect = tools.cue(Owner::You).is_some_and(|cue| cue.perfect);
    vec![
        // Where the next thing from above comes down.
        ("lands", lands.unwrap_or_else(|| "null".to_owned())),
        // Coins for the blocks of each side, and whether a click now would be a perfect one.
        ("blocks", format!("{blocks:?}")),
        ("perfect", perfect.to_string()),
        ("family", format!("[{}]", family.join(","))),
        ("lying", format!("[{}]", lying.join(","))),
        ("carried", carried.iter().sum::<u32>().to_string()),
        ("stones", tools.catapult(Owner::You).loads.to_string()),
        ("things", format!("[{}]", things.join(","))),
        ("haul", haul.unwrap_or_else(|| "null".to_owned())),
        (
            "waiting",
            tools
                .waiting(Owner::You, Item::Catapult)
                .count()
                .to_string(),
        ),
        ("you", place(sim.person().feet.to_array())),
        ("neighbour", place(fight.neighbour(1.0).at.to_array())),
        ("yours", format!("{:.4}", fight.damage(Owner::You))),
        ("theirs", format!("{:.4}", fight.damage(Owner::Neighbour))),
        ("coins", fight.coins(Owner::You).to_string()),
        ("planks", tools.planks(Owner::You).to_string()),
        ("down", format!("{:.2}", sim.down(Owner::You))),
        ("flying", sim.flying().len().to_string()),
        ("pieces", sim.pieces().len().to_string()),
        ("moving", sim.moving_bodies().to_string()),
        ("winner", winner.to_owned()),
        ("storms", tools.storms().count().to_string()),
    ]
}
