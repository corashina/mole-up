//! Draws every level into one page: `cargo run -p mole_levels --example preview`.

use std::{error::Error, fmt::Write, fs, path::Path};

use mole_levels::{
    Axis, Campaign, GuardKind, House, Opening, Part, PartKind, UtilityKind, campaign, plan,
};

const STYLE: &str = include_str!("preview.css");

fn main() -> Result<(), Box<dyn Error>> {
    let campaign = campaign()?;
    let mut page = format!(
        "<!DOCTYPE html>\n<html lang=\"en\"><head><meta charset=\"utf-8\">\
         <meta name=\"viewport\" content=\"width=device-width\"><title>Mole Up levels</title>\n\
         <meta name=\"claude:search\" content=\"Level designs for a cartoon game about a mole that digs under houses. \
         Ten houses drawn to scale from garden shed to mansion, each with a cutaway view, a garden map with guards, \
         pipes and cables, then the prices of all equipment.\">\n<style>{STYLE}</style></head><body>\n"
    );
    page += "<header><h1>Ten houses to bring down</h1>\
             <p>All drawn at the same scale, in playing order. Win a house by dropping 70% of it.</p>";
    street(&campaign, &mut page)?;
    page += "</header>\n<main>\n";
    for (index, house) in campaign.houses.iter().enumerate() {
        level(&campaign, index, house, &mut page)?;
    }
    page += "</main>\n";
    shop(&campaign, &mut page)?;
    page += "</body></html>\n";
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("preview.html");
    fs::write(&path, page)?;
    println!("wrote {}", path.display());
    Ok(())
}

/// All houses side by side.
fn street(campaign: &Campaign, page: &mut String) -> std::fmt::Result {
    let mut x = 2.0;
    let mut houses = String::new();
    for house in &campaign.houses {
        let parts = house.parts(&campaign.rules);
        let left = parts.iter().map(|p| p.min[0]).fold(f32::INFINITY, f32::min);
        let right = parts
            .iter()
            .map(|p| p.max[0])
            .fold(f32::NEG_INFINITY, f32::max);
        write!(houses, "<g transform=\"translate({:.1} 0)\">", x - left)?;
        front(&parts, &[], &mut houses)?;
        houses += "</g>";
        x += right - left + 3.0;
    }
    write!(
        page,
        "<div class=\"scroll\"><svg class=\"street\" viewBox=\"0 -15 {x:.1} 19\" role=\"img\" \
         aria-label=\"The ten houses side by side, growing from shed to mansion\">\
         <rect class=\"topsoil\" width=\"{x:.1}\" height=\"4\"/>{houses}\
         <rect class=\"grass\" y=\"-.12\" width=\"{x:.1}\" height=\".3\"/></svg></div>"
    )
}

fn level(campaign: &Campaign, index: usize, house: &House, page: &mut String) -> std::fmt::Result {
    let claws = &campaign.shop.claws[house.claws_needed - 1];
    let route = plan(house, &campaign.rules, claws.max_hardness, claws.dig_speed)
        .expect("the tests check this");
    let parts = house.parts(&campaign.rules);
    let guards = if house.guards.is_empty() {
        "Nobody".into()
    } else {
        let names: Vec<String> = house
            .guards
            .iter()
            .map(|g| {
                let late = if g.joins_at > 0.0 {
                    " (once alarmed)"
                } else {
                    ""
                };
                format!("{}{late}", guard_name(g.kind))
            })
            .collect();
        names.join(", ")
    };
    write!(
        page,
        "<section id=\"{}\"><div class=\"about\"><h2>{}. {}</h2><p>{}</p><dl>\
         <dt>Guards</dt><dd>{guards}</dd>\
         <dt>Pays</dt><dd>{} to {} coins</dd>\
         <dt>Claws needed</dt><dd>Level {}</dd>\
         <dt>Cheap way to win</dt><dd>Undermine {} of {} footings, about {:.0} seconds of pure digging</dd></dl></div>",
        house.id,
        index + 1,
        text(&house.name),
        text(&house.teaches),
        campaign.rules.payout(house, campaign.rules.win_share, None),
        campaign.rules.payout(house, 1.0, None),
        house.claws_needed,
        route.footings.len(),
        parts.iter().filter(|p| p.on_soil).count(),
        route.dig_seconds,
    )?;
    cutaway(house, &parts, &route.footings, page)?;
    map(house, &parts, &route.footings, page)?;
    *page += "</section>\n";
    Ok(())
}

/// The house from the front, with the soil cut open below it.
fn cutaway(
    house: &House,
    parts: &[Part],
    chosen: &[String],
    page: &mut String,
) -> std::fmt::Result {
    let half = parts
        .iter()
        .map(|p| p.max[0].max(-p.min[0]))
        .fold(0.0, f32::max)
        + 3.0;
    let top = parts.iter().map(|p| p.max[1]).fold(0.0, f32::max) + 1.0;
    write!(
        page,
        "<figure><svg viewBox=\"{:.1} {:.1} {:.1} {:.1}\" role=\"img\" aria-label=\"{} from the front, with the soil below\">",
        -half,
        -top,
        half * 2.0,
        top + 4.5,
        text(&house.name)
    )?;
    // Wider than the view, so wide screens do not show the ends.
    let mut from = 0.0;
    for layer in &house.ground.layers {
        let height = layer.to - from;
        write!(
            page,
            "<rect class=\"{}\" x=\"-99\" y=\"{from:.1}\" width=\"198\" height=\"{height:.1}\"/>",
            layer.soil
        )?;
        from = layer.to;
    }
    for pocket in &house.ground.pockets {
        let y = (-pocket.max[1]).max(0.0);
        write!(
            page,
            "<rect class=\"{}\" x=\"{:.1}\" y=\"{y:.1}\" width=\"{:.1}\" height=\"{:.1}\" rx=\".3\"/>",
            pocket.soil,
            pocket.min[0],
            pocket.max[0] - pocket.min[0],
            -pocket.min[1] - y
        )?;
    }
    front(parts, chosen, page)?;
    for utility in &house.utilities {
        let points = utility.path.iter().map(|p| [p[0], -p[1]]);
        line(utility_class(utility.kind), points, page)?;
    }
    *page += "<rect class=\"grass\" x=\"-99\" y=\"-.12\" width=\"198\" height=\".25\"/></svg>\
              <figcaption>From the front, soil cut open</figcaption></figure>";
    Ok(())
}

/// Every part seen from the south, far ones first.
fn front(parts: &[Part], chosen: &[String], page: &mut String) -> std::fmt::Result {
    let mut order: Vec<&Part> = parts.iter().collect();
    // Footings that matter are drawn last, so the ones in front do not hide them.
    order.sort_by(|a, b| {
        let key = |p: &Part| chosen.contains(&p.id);
        key(a).cmp(&key(b)).then(a.max[2].total_cmp(&b.max[2]))
    });
    for part in order {
        let ([x, y], [w, h]) = (
            [part.min[0], -part.max[1]],
            [part.max[0] - part.min[0], part.max[1] - part.min[1]],
        );
        let class = match part.kind {
            PartKind::Footing | PartKind::Floor if chosen.contains(&part.id) => "weak",
            PartKind::Footing => "footing",
            _ => part.material.as_str(),
        };
        if part.gable == Some(Axis::X) {
            write!(
                page,
                "<path class=\"{class}\" d=\"M{x:.2} {:.2}h{w:.2}L{:.2} {y:.2}z\"/>",
                y + h,
                x + w / 2.0
            )?;
            continue;
        }
        write!(
            page,
            "<rect class=\"{class}\" x=\"{x:.2}\" y=\"{y:.2}\" width=\"{w:.2}\" height=\"{h:.2}\"/>"
        )?;
        let hole = match part.opening {
            Some(Opening::Door) if w > 1.0 => {
                ("door", [x + w / 2.0 - 0.5, y + h - 2.0], [1.0, 2.0])
            }
            Some(Opening::Window) if w > 1.0 => {
                ("window", [x + w * 0.25, y + h * 0.2], [w * 0.5, h * 0.45])
            }
            _ => continue,
        };
        let (class, [x, y], [w, h]) = hole;
        write!(
            page,
            "<rect class=\"{class}\" x=\"{x:.2}\" y=\"{y:.2}\" width=\"{w:.2}\" height=\"{h:.2}\"/>"
        )?;
    }
    Ok(())
}

/// The garden from above, south at the bottom.
fn map(house: &House, parts: &[Part], chosen: &[String], page: &mut String) -> std::fmt::Result {
    let [w, d] = house.ground.plot;
    write!(
        page,
        "<figure><svg viewBox=\"{:.1} {:.1} {w:.1} {d:.1}\" role=\"img\" aria-label=\"Garden of the {} from above\">\
         <rect class=\"lawn\" x=\"{:.1}\" y=\"{:.1}\" width=\"{w:.1}\" height=\"{d:.1}\"/>",
        -w / 2.0,
        -d / 2.0,
        text(&house.name),
        -w / 2.0,
        -d / 2.0
    )?;
    let mut area = |class: &str, [x0, z0, x1, z1]: [f32; 4]| {
        write!(
            page,
            "<rect class=\"{class}\" x=\"{x0:.2}\" y=\"{z0:.2}\" width=\"{:.2}\" height=\"{:.2}\"/>",
            x1 - x0,
            z1 - z0
        )
    };
    for pocket in &house.ground.pockets {
        area(
            &format!("{} faint", pocket.soil),
            [pocket.min[0], pocket.min[2], pocket.max[0], pocket.max[2]],
        )?;
    }
    for obstacle in &house.obstacles {
        area("hedge", *obstacle)?;
    }
    for block in &house.blocks {
        let ([x, z], [w, d]) = (block.at, block.size.map(|s| s / 2.0));
        area("plan", [x - w, z - d, x + w, z + d])?;
    }
    for part in parts.iter().filter(|p| p.on_soil) {
        let class = if chosen.contains(&part.id) {
            "weak"
        } else {
            "footing"
        };
        area(class, [part.min[0], part.min[2], part.max[0], part.max[2]])?;
    }
    for utility in &house.utilities {
        line(
            utility_class(utility.kind),
            utility.path.iter().map(|p| [p[0], p[2]]),
            page,
        )?;
    }
    for guard in &house.guards {
        line(
            "patrol",
            guard.patrol.iter().chain(guard.patrol.first()).copied(),
            page,
        )?;
        let [x, z] = guard.spawn;
        let letter = &guard_name(guard.kind)[..1];
        write!(
            page,
            "<circle class=\"guard\" cx=\"{x}\" cy=\"{z}\" r=\"1.1\"/><text x=\"{x}\" y=\"{z}\">{letter}</text>"
        )?;
    }
    let [x, z] = house.start;
    write!(
        page,
        "<circle class=\"mole\" cx=\"{x}\" cy=\"{z}\" r=\"1.1\"/><text x=\"{x}\" y=\"{z}\">M</text></svg>\
         <figcaption>Garden from above, front door at the bottom</figcaption></figure>"
    )
}

fn shop(campaign: &Campaign, page: &mut String) -> std::fmt::Result {
    *page += "<footer><div><h2>What the money buys</h2><p>Price of each level in coins. \
              Upgrades stay when a house restarts.</p><table><tbody>";
    let shop = &campaign.shop;
    let claws = shop
        .claws
        .iter()
        .map(|c| c.price)
        .filter(|p| *p > 0)
        .collect();
    let prices = |items: &[mole_levels::Priced]| items.iter().map(|i| i.price).collect::<Vec<_>>();
    let rows: [(&str, &str, Vec<u32>); 6] = [
        (
            "Claws",
            "Dig faster, then through gravel, then through rock",
            claws,
        ),
        (
            "Map",
            "Marks the footings that hold up the most",
            prices(&shop.map),
        ),
        (
            "Vibration sensor",
            "Feels footsteps above",
            prices(&shop.vibration_sensor),
        ),
        (
            "Sonar",
            "Shows what is buried, but makes noise",
            prices(&shop.sonar),
        ),
        (
            "Quiet paws",
            "Guards hear less digging",
            prices(&shop.quiet_paws),
        ),
        (
            "Explosives",
            "One to three loud charges per attempt",
            prices(&shop.explosives),
        ),
    ];
    for (name, does, prices) in rows {
        let prices = prices
            .iter()
            .map(u32::to_string)
            .collect::<Vec<_>>()
            .join(", ");
        write!(
            page,
            "<tr><th>{name}</th><td>{does}</td><td>{prices}</td></tr>"
        )?;
    }
    *page += "</tbody></table></div><div><h2>How to read the drawings</h2><ul>\
              <li><b class=\"weak\"></b>A footing in the cheap way to win</li>\
              <li><b class=\"footing\"></b>Another footing</li>\
              <li><b class=\"pipe\"></b>Water pipe: floods the tunnel, softens soil</li>\
              <li><b class=\"cable\"></b>Power cable: blackout</li>\
              <li><b class=\"guard\"></b>Guard: Homeowner, Dog, Gardener, Pest controller</li>\
              <li><b class=\"mole\"></b>M: where the mole starts</li>\
              <li><b class=\"topsoil\"></b>Topsoil <b class=\"clay\"></b>Clay <b class=\"sand\"></b>Sand \
              <b class=\"gravel\"></b>Gravel <b class=\"rock\"></b>Rock</li></ul></div></footer>";
    Ok(())
}

fn line(
    class: &str,
    points: impl Iterator<Item = [f32; 2]>,
    page: &mut String,
) -> std::fmt::Result {
    let points = points
        .map(|[x, y]| format!("{x:.2},{y:.2}"))
        .collect::<Vec<_>>()
        .join(" ");
    write!(page, "<polyline class=\"{class}\" points=\"{points}\"/>")
}

fn utility_class(kind: UtilityKind) -> &'static str {
    match kind {
        UtilityKind::WaterPipe => "pipe",
        UtilityKind::PowerCable => "cable",
    }
}

fn guard_name(kind: GuardKind) -> &'static str {
    match kind {
        GuardKind::Homeowner => "Homeowner",
        GuardKind::Dog => "Dog",
        GuardKind::Gardener => "Gardener",
        GuardKind::PestController => "Pest controller",
    }
}

fn text(raw: &str) -> String {
    raw.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('"', "&quot;")
}
