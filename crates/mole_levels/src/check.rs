//! Finds mistakes in level data before a player does.

use crate::{
    Campaign, House, Part, Plan, Rules, Support,
    model::{Foundation, GuardKind},
    plan,
    plan::{CLEARANCE, mid},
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
        found.extend(house_problems(campaign, house));
    }
    found
}

/// Everything wrong with one house.
#[must_use]
pub fn house_problems(campaign: &Campaign, house: &House) -> Vec<String> {
    let mut found = Vec::new();
    let mut say = |text: String| found.push(format!("{}: {text}", house.id));
    // Unknown names would make the later checks panic, so they come first.
    let missing = unknown_names(house, &campaign.rules);
    if missing.is_empty() {
        let support = Support::new(house, &campaign.rules);
        building(house, &support, &mut say);
        ground(house, &support.parts, &mut say);
        garden(house, &mut say);
        first_way(campaign, house, &support.parts, &mut say);
        if let Some(route) = claws(campaign, house, &mut say) {
            exposure(house, &support, &route, &mut say);
        }
    } else {
        missing.into_iter().for_each(&mut say);
    }
    found
}

fn unknown_names(house: &House, rules: &Rules) -> Vec<String> {
    let layers = house.ground.layers.iter().map(|l| &l.soil);
    let pockets = house.ground.pockets.iter().map(|p| &p.soil);
    let soils = layers
        .chain(pockets)
        .filter(|s| !rules.soils.contains_key(*s))
        .map(|s| format!("unknown soil {s}"));
    let blocks = house
        .blocks
        .iter()
        .flat_map(|b| [&b.walls, &b.floors, &b.roof.material]);
    let materials = blocks
        .chain(house.chimneys.iter().map(|c| &c.material))
        .filter(|m| !rules.materials.contains_key(*m))
        .map(|m| format!("unknown material {m}"));
    soils.chain(materials).collect()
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
            say(format!("{} falls before anyone digs", part.id));
        }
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

fn ground(house: &House, parts: &[Part], say: &mut impl FnMut(String)) {
    if !house.ground.layers.is_sorted_by(|a, b| a.to < b.to) {
        say("soil layers must go down in order".into());
    }
    let half = house.ground.plot.map(|side| side / 2.0);
    for part in parts {
        if part.max[0] > half[0] - 3.0
            || part.min[0] < 3.0 - half[0]
            || part.max[2] > half[1] - 3.0
            || part.min[2] < 3.0 - half[1]
        {
            say(format!("{} is within 3 m of the garden's edge", part.id));
        }
    }
    let cellars: Vec<([f32; 4], f32)> = house
        .blocks
        .iter()
        .filter_map(|b| match b.foundation {
            Foundation::Cellar { height, .. } => {
                let [w, d] = b.size.map(|s| s / 2.0);
                Some(([b.at[0] - w, b.at[1] - d, b.at[0] + w, b.at[1] + d], height))
            }
            _ => None,
        })
        .collect();
    for utility in &house.utilities {
        if utility.path.len() < 2 {
            say(format!("{} needs at least two points", utility.id));
        }
        for leg in utility.path.windows(2) {
            for step in 0..=40 {
                let t = step as f32 / 40.0;
                let point: [f32; 3] =
                    std::array::from_fn(|i| leg[0][i] + (leg[1][i] - leg[0][i]) * t);
                if house.ground.soil_at(point).is_none() {
                    say(format!("{} leaves the soil", utility.id));
                    break;
                }
                let hits = parts
                    .iter()
                    .filter(|p| p.on_soil)
                    .any(|p| (0..3).all(|i| p.min[i] <= point[i] && point[i] <= p.max[i]));
                let in_cellar = cellars
                    .iter()
                    .any(|(r, h)| within(*r, [point[0], point[2]], 0.0) && point[1] > -h);
                if hits || in_cellar {
                    say(format!(
                        "{} runs through the house's foundation or cellar",
                        utility.id
                    ));
                    break;
                }
            }
        }
    }
}

fn within([x0, z0, x1, z1]: [f32; 4], [x, z]: [f32; 2], margin: f32) -> bool {
    x > x0 - margin && x < x1 + margin && z > z0 - margin && z < z1 + margin
}

fn garden(house: &House, say: &mut impl FnMut(String)) {
    let blocked = house.blocked();
    let half = house.ground.plot.map(|side| side / 2.0);
    let mut check = |what: String, point: [f32; 2]| {
        if point[0].abs() > half[0] - 0.5 || point[1].abs() > half[1] - 0.5 {
            say(format!("{what} is outside the garden"));
        }
        if blocked.iter().any(|r| within(*r, point, 0.5)) {
            say(format!("{what} is inside or against an obstacle"));
        }
    };
    check("the mole's start".into(), house.start);
    for point in &house.viewpoints {
        check("a viewpoint".into(), *point);
    }
    for guard in &house.guards {
        check(format!("the spawn of {:?}", guard.kind), guard.spawn);
        for point in &guard.patrol {
            check(format!("a patrol point of {:?}", guard.kind), *point);
        }
    }
    for guard in &house.guards {
        let gap = (guard.spawn[0] - house.start[0]).hypot(guard.spawn[1] - house.start[1]);
        if guard.joins_at == 0.0 && gap < 6.0 {
            say(format!("{:?} starts {gap:.1} m from the mole", guard.kind));
        }
        if guard.patrol.len() < 2 && guard.kind != GuardKind::PestController {
            say(format!("{:?} needs at least two patrol points", guard.kind));
        }
        for (i, from) in guard.patrol.iter().enumerate() {
            let to = guard.patrol[(i + 1) % guard.patrol.len()];
            let crosses = (0..=100).any(|step| {
                let t = step as f32 / 100.0;
                let point = [
                    from[0] + (to[0] - from[0]) * t,
                    from[1] + (to[1] - from[1]) * t,
                ];
                blocked.iter().any(|r| within(*r, point, 0.3))
            });
            if crosses {
                say(format!(
                    "the patrol of {:?} goes through an obstacle between {from:?} and {to:?}",
                    guard.kind
                ));
            }
        }
        if !(0.0..=1.0).contains(&guard.joins_at) {
            say(format!(
                "{:?} joins at an alertness outside 0 to 1",
                guard.kind
            ));
        }
    }
    if house.viewpoints.is_empty() {
        say("no viewpoint to watch the collapse from".into());
    }
    for (i, a) in blocked.iter().enumerate() {
        for b in &blocked[i + 1..] {
            let dx = (a[0].max(b[0]) - a[2].min(b[2])).max(0.0);
            let dz = (a[1].max(b[1]) - a[3].min(b[3])).max(0.0);
            let gap = dx.hypot(dz);
            if gap > 0.05 && gap < 1.0 {
                say(format!(
                    "a {gap:.1} m gap between obstacles is too narrow for guards"
                ));
            }
        }
    }
}

/// Checks which claws the house needs, and returns the cheapest way to win with them.
fn claws(campaign: &Campaign, house: &House, say: &mut impl FnMut(String)) -> Option<Plan> {
    let mut levels = campaign.shop.claws.iter().enumerate();
    let found = levels.find_map(|(i, c)| {
        Some((
            i + 1,
            plan(house, &campaign.rules, c.max_hardness, c.dig_speed)?,
        ))
    });
    match &found {
        None => say("cannot be won with any claws".into()),
        Some((level, _)) if *level != house.claws_needed => {
            say(format!(
                "needs claws level {level} but says {}",
                house.claws_needed
            ));
        }
        Some(_) => {}
    }
    found.map(|(_, route)| route)
}

/// A new player digs straight to the nearest footing, so no soil on that way may stop
/// the claws that the house asks for.
fn first_way(campaign: &Campaign, house: &House, parts: &[Part], say: &mut impl FnMut(String)) {
    let Some(claws) = house
        .claws_needed
        .checked_sub(1)
        .and_then(|level| campaign.shop.claws.get(level))
    else {
        return;
    };
    let [x, z] = house.start;
    let away = |part: &&Part| (mid(part, 0) - x).hypot(mid(part, 2) - z);
    let nearest = parts
        .iter()
        .filter(|part| part.on_soil)
        .min_by(|a, b| away(a).total_cmp(&away(b)));
    let Some(part) = nearest else {
        return;
    };
    let depth = part.min[1] - CLEARANCE;
    let steps = (away(&part) / 0.25).ceil() as u32;
    let blocking = (0..=steps).find_map(|step| {
        let t = step as f32 / steps as f32;
        let at = [
            x + (mid(part, 0) - x) * t,
            depth,
            z + (mid(part, 2) - z) * t,
        ];
        let soil = house.ground.soil_at(at)?;
        (campaign.rules.soils[soil].hardness > claws.max_hardness).then_some(soil)
    });
    if let Some(soil) = blocking {
        say(format!(
            "{soil} blocks the straight way from the start to {}",
            part.id
        ));
    }
}

/// How far under a house a guard can reach, in metres. Guards stay outdoors, but
/// water and smoke spread through the tunnels to any place.
fn reach(kind: GuardKind) -> f32 {
    match kind {
        GuardKind::Homeowner => 1.5,
        GuardKind::Dog => 2.5,
        GuardKind::Gardener | GuardKind::PestController => f32::INFINITY,
    }
}

/// The cheapest way to win must lead mostly through places a guard can reach.
fn exposure(house: &House, support: &Support, route: &Plan, say: &mut impl FnMut(String)) {
    let Some(reach) = house
        .guards
        .iter()
        .map(|g| reach(g.kind))
        .max_by(f32::total_cmp)
    else {
        return;
    };
    let blocked = house.blocked();
    let covered = |x: f32, z: f32| blocked.iter().any(|r| within(*r, [x, z], 0.01));
    let safe = support
        .parts
        .iter()
        .filter(|part| route.footings.contains(&part.id))
        .filter(|part| {
            let (x, z) = (
                f32::midpoint(part.min[0], part.max[0]),
                f32::midpoint(part.min[2], part.max[2]),
            );
            reach.is_finite()
                && (0..16).all(|step| {
                    let angle = std::f32::consts::TAU * step as f32 / 16.0;
                    covered(x + angle.cos() * reach, z + angle.sin() * reach)
                })
        });
    let (safe, all) = (safe.count(), route.footings.len());
    if safe * 2 > all {
        say(format!(
            "{safe} of the {all} footings in the cheapest way to win are out of every guard's reach"
        ));
    }
}
