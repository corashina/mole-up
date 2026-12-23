//! Finds mistakes in the data before a player does.

use crate::{
    Campaign, House, Part, PartKind, Rules, Side, Support, plan::plan_problems, shop::shop_problems,
};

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
    found.extend(shop_problems(campaign));
    found
}

/// Everything wrong with one house.
#[must_use]
pub fn house_problems(rules: &Rules, house: &House) -> Vec<String> {
    let mut found = Vec::new();
    let mut say = |text: String| found.push(format!("{}: {text}", house.id));
    // Unknown names would make the later checks panic, so they come first.
    let mut missing = unknown_materials(house, rules);
    let planned = house.blocks.iter().filter(|b| !b.plan.is_empty());
    missing.extend(planned.flat_map(plan_problems));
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
    let storeys = house.blocks.iter().flat_map(|b| &b.plan);
    let rooms = storeys.flat_map(|s| &s.rooms);
    blocks
        .chain(rooms.filter_map(|r| r.walls.as_ref()))
        .chain(house.chimneys.iter().map(|c| &c.material))
        .filter(|m| !rules.materials.contains_key(*m))
        .map(|m| format!("unknown material {m}"))
        .collect()
}

/// Whether two boxes share a piece of an upright face.
fn beside(a: &Part, b: &Part) -> bool {
    let shared = |i: usize| a.max[i].min(b.max[i]) - a.min[i].max(b.min[i]);
    shared(1) > 0.1
        && [(0, 2), (2, 0)]
            .iter()
            .any(|&(i, k)| shared(i).abs() < 0.02 && shared(k) > 0.3)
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
    let fallen = support.collapse(&[]);
    // Steps and the floor beside the stairs have nothing below them. What stands beside them holds
    // them, which `Support` does not know.
    let hangs = |part: &Part| {
        let mut others = parts.iter().zip(&fallen);
        part.kind == PartKind::Floor && others.any(|(p, down)| !down && beside(part, p))
    };
    for (part, fallen) in parts.iter().zip(&fallen) {
        if *fallen && !hangs(part) && !part.id.contains(".step") {
            say(format!("{} falls before anyone throws", part.id));
        }
    }
    let plain = house.blocks.iter().flat_map(|b| &b.doors).map(|d| d.side);
    let planned = house
        .blocks
        .iter()
        .flat_map(|b| b.garden_doors().map(|d| d.side));
    if !plain.chain(planned).any(|side| side == Side::South) {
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
