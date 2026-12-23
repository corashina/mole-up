//! What the game says about itself, for tests and bug reports. Reading it never changes the game.

use wasm_bindgen::prelude::*;

use crate::Playing;
use crate::page::{Page, with_page};

/// A JSON object.
#[wasm_bindgen]
#[must_use]
pub fn game_state() -> String {
    let fields = with_page(|page| {
        let mut fields = page_fields(page);
        // Nothing of this without a house, so that a test cannot read an old one by mistake.
        if let (Some(playing), None) = (&page.playing, &page.loading) {
            fields.extend(house_fields(playing));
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
        ("dig", intent.dig.to_string()),
        ("climb", intent.climb.to_string()),
        ("surface", intent.surface.to_string()),
        ("house", page.house_is_ready().to_string()),
        ("paused", page.menus.is_paused().to_string()),
        ("scale", page.resolution.scale().to_string()),
        ("sounds", format!("{:.3}", page.speaker.ready())),
        (
            "drawn",
            (page.loading.is_none() && page.view.ready()).to_string(),
        ),
    ]
}

fn house_fields(playing: &Playing) -> Vec<Field> {
    let level = &playing.level;
    let sim = level.sim();
    let squad = level.guards().squad();
    let guards: Vec<String> = squad
        .guards()
        .map(|guard| format!("[{:.2},{:.2}]", guard.at.x, guard.at.z))
        .collect();
    let residents: Vec<String> = level
        .residents()
        .people(1.0)
        .map(|person| format!("[{:.2},{:.2}]", person.position[0], person.position[2]))
        .collect();
    let mole = level.mole_position();
    let kit = level.gear().kit();
    let echoes = kit.sonar().map_or(0, |sonar| sonar.echoes().len());
    let weak_points = kit.map().map_or(0, |map| map.marks().len());
    vec![
        (
            "mole",
            format!("[{:.3},{:.3},{:.3}]", mole.x, mole.y, mole.z),
        ),
        ("collapsed", format!("{:.4}", sim.damage_share())),
        ("strain", format!("{:.3}", sim.strain().worst)),
        ("floods", sim.floods().len().to_string()),
        ("blackout", format!("{:.1}", sim.blackout())),
        ("moving", sim.moving_bodies().to_string()),
        ("won", level.won().to_string()),
        ("hits_left", squad.hits_left().to_string()),
        ("alertness", format!("{:.3}", squad.alertness())),
        ("guards", format!("[{}]", guards.join(","))),
        ("residents", format!("[{}]", residents.join(","))),
        ("echoes", echoes.to_string()),
        ("weak_points", weak_points.to_string()),
    ]
}
