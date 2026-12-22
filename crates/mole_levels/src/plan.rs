//! Finds a cheap way to bring a house down, to compare how hard levels are.

use crate::{
    model::{House, Rules},
    parts::Part,
    support::Support,
};

/// Height of soil to clear under a footing before it stops carrying.
pub(crate) const CLEARANCE: f32 = 0.6;

/// One way to win a house in the rough model of [`Support`]. The game's physics can differ.
#[derive(Clone, Debug)]
pub struct Plan {
    /// Footings to undermine, in digging order.
    pub footings: Vec<String>,
    /// Share of the house down after each footing.
    pub stages: Vec<f32>,
    /// Digging time without guards, mistakes or looking around.
    pub dig_seconds: f32,
}

/// The hardest soil the mole meets on the way to and under a footing.
fn hardness(house: &House, rules: &Rules, part: &Part) -> Option<u32> {
    let bottom = part.min[1] - CLEARANCE;
    let steps = (-bottom / 0.1).ceil() as u32;
    let mut hardest = 0;
    for step in 0..=steps {
        let soil = house.ground.soil_at([
            mid(part, 0),
            bottom * step as f32 / steps as f32,
            mid(part, 2),
        ])?;
        hardest = hardest.max(rules.soils[soil].hardness);
    }
    Some(hardest)
}

pub(crate) fn mid(part: &Part, axis: usize) -> f32 {
    f32::midpoint(part.min[axis], part.max[axis])
}

/// Finds a plan for claws that dig soil up to `claw_hardness` at `claw_speed` times
/// the starting speed. `None` means the house cannot be won with them.
#[must_use]
pub fn plan(house: &House, rules: &Rules, claw_hardness: u32, claw_speed: f32) -> Option<Plan> {
    let support = Support::new(house, rules);
    let reachable: Vec<usize> = support
        .undermineable()
        .filter(|i| hardness(house, rules, &support.parts[*i]).is_some_and(|h| h <= claw_hardness))
        .collect();
    let wins = |set: &[usize]| support.share(&support.collapse(set)) >= rules.win_share;
    if !wins(&reachable) {
        return None;
    }
    // Start from everything and drop footings that turn out not to be needed. Going
    // through them from each side in turn gives plans that attack the other sides.
    let directions = [
        [1.0, 0.0],
        [-1.0, 0.0],
        [0.0, 1.0],
        [0.0, -1.0],
        [1.0, 1.0],
        [-1.0, 1.0],
        [1.0, -1.0],
        [-1.0, -1.0],
    ];
    directions
        .iter()
        .map(|[dx, dz]| {
            let along =
                |i: &usize| mid(&support.parts[*i], 0) * dx + mid(&support.parts[*i], 2) * dz;
            let mut order = reachable.clone();
            order.sort_by(|a, b| along(a).total_cmp(&along(b)));
            let mut chosen = order.clone();
            for candidate in order {
                let without: Vec<usize> =
                    chosen.iter().copied().filter(|i| *i != candidate).collect();
                if wins(&without) {
                    chosen = without;
                }
            }
            tour(house, rules, &support, chosen, claw_speed)
        })
        .min_by(|a, b| a.dig_seconds.total_cmp(&b.dig_seconds))
}

/// Visits the chosen footings nearest first and adds up the digging.
fn tour(house: &House, rules: &Rules, support: &Support, mut left: Vec<usize>, speed: f32) -> Plan {
    let mut at = [house.start[0], 0.0, house.start[1]];
    // Soil removed per metre of tunnel.
    let tunnel = std::f32::consts::PI * rules.tunnel_radius.powi(2);
    let mut done = Vec::new();
    let mut plan = Plan {
        footings: Vec::new(),
        stages: Vec::new(),
        dig_seconds: 0.0,
    };
    let goal = |i: usize| {
        let part = &support.parts[i];
        [mid(part, 0), part.min[1] - CLEARANCE / 2.0, mid(part, 2)]
    };
    let distance =
        |a: [f32; 3], b: [f32; 3]| (0..3).map(|i| (a[i] - b[i]).powi(2)).sum::<f32>().sqrt();
    while let Some(slot) = (0..left.len())
        .min_by(|a, b| distance(at, goal(left[*a])).total_cmp(&distance(at, goal(left[*b]))))
    {
        let index = left.swap_remove(slot);
        let part = &support.parts[index];
        let to = goal(index);
        let soil = house
            .ground
            .soil_at(to)
            .map_or(0.0, |s| rules.soils[s].seconds_per_m3);
        let cleared = (part.max[0] - part.min[0]) * (part.max[2] - part.min[2]) * CLEARANCE;
        plan.dig_seconds += (distance(at, to) * tunnel + cleared) * soil / speed;
        done.push(index);
        plan.footings.push(part.id.clone());
        plan.stages.push(support.share(&support.collapse(&done)));
        at = to;
    }
    plan
}
