//! Finds mistakes in the data before a player does.

use crate::{Campaign, House, Rules, Side, Support};

/// Everything wrong with the campaign, in plain words. Empty when it is fine.
#[must_use]
pub fn problems(campaign: &Campaign) -> Vec<String> {
    let mut found = Vec::new();
    let mut ids: Vec<&str> = campaign.houses.iter().map(|h| h.id.as_str()).collect();
    ids.sort_unstable();
    ids.dedup();
    if ids.len() != campaign.houses.len() {
        found.push("two houses share an id".into());
    }
    for house in &campaign.houses {
        found.extend(house_problems(&campaign.rules, house));
    }
    found
}

/// Everything wrong with one house.
#[must_use]
pub fn house_problems(rules: &Rules, house: &House) -> Vec<String> {
    let mut found = Vec::new();
    let mut say = |text: String| found.push(format!("{}: {text}", house.id));
    // Unknown names would make the later checks panic, so they come first.
    let missing = unknown_materials(house, rules);
    if missing.is_empty() {
        building(house, &Support::new(house, rules), &mut say);
    } else {
        missing.into_iter().for_each(&mut say);
    }
    found
}

fn unknown_materials(house: &House, rules: &Rules) -> Vec<String> {
    let blocks = house
        .blocks
        .iter()
        .flat_map(|b| [&b.walls, &b.floors, &b.roof.material]);
    blocks
        .chain(house.chimneys.iter().map(|c| &c.material))
        .filter(|m| !rules.materials.contains_key(*m))
        .map(|m| format!("unknown material {m}"))
        .collect()
}

fn building(house: &House, support: &Support, say: &mut impl FnMut(String)) {
    let parts = &support.parts;
    for (i, a) in parts.iter().enumerate() {
        if (0..3).any(|axis| a.max[axis] - a.min[axis] < 0.05) {
            say(format!("{} is too thin", a.id));
        }
        for b in &parts[i + 1..] {
            if (0..3).all(|axis| a.max[axis].min(b.max[axis]) - a.min[axis].max(b.min[axis]) > 0.02)
            {
                say(format!("{} and {} overlap", a.id, b.id));
            }
        }
    }
    for (part, fallen) in parts.iter().zip(support.collapse(&[])) {
        if fallen {
            say(format!("{} falls before anyone throws", part.id));
        }
    }
    let doors = house.blocks.iter().flat_map(|b| &b.doors);
    if !doors.into_iter().any(|door| door.side == Side::South) {
        say("needs a door to the south, where the fence is".into());
    }
    for spot in &house.soft_spots {
        if !parts.iter().any(|p| p.id == spot.part) {
            say(format!("soft spot on missing part {}", spot.part));
        }
        if spot.strength <= 0.0 || spot.strength >= 1.0 {
            say(format!(
                "soft spot {} needs a strength between 0 and 1",
                spot.part
            ));
        }
    }
}
