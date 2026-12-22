//! A quick estimate of what falls when footings are undermined.
//!
//! The game's physics decides what really happens. This model exists so a test
//! can tell, in milliseconds, whether a house can be brought down at all, and so
//! the map can mark weak points. Loads run straight down through touching boxes.
//! A box falls when it is overloaded or when its weight is no longer above
//! what holds it up. Falling debris hitting other parts is ignored, so the
//! real collapse should usually be larger.

use crate::{
    model::{House, Rules},
    parts::{Part, PartKind},
};

const TOUCH: f32 = 0.03;

struct Contact {
    /// Index of the box underneath.
    below: usize,
    /// Overlap rectangle: x min, z min, x max, z max.
    patch: [f32; 4],
}

impl Contact {
    fn area(&self) -> f32 {
        let [x0, z0, x1, z1] = self.patch;
        (x1 - x0) * (z1 - z0)
    }

    fn centre(&self) -> [f32; 2] {
        let [x0, z0, x1, z1] = self.patch;
        [f32::midpoint(x0, x1), f32::midpoint(z0, z1)]
    }
}

pub struct Support {
    pub parts: Vec<Part>,
    mass: Vec<f32>,
    contacts: Vec<Vec<Contact>>,
    /// Part indices from the top of the house down.
    order: Vec<usize>,
    capacity: Vec<f32>,
}

/// A footing and the share of the house that falls when only it is undermined.
#[derive(Clone, Debug)]
pub struct WeakPoint {
    pub part: usize,
    pub share: f32,
}

impl Support {
    #[must_use]
    pub fn new(house: &House, rules: &Rules) -> Self {
        let parts = house.parts(rules);
        let mass = parts
            .iter()
            .map(|p| p.volume() * rules.materials[&p.material].density)
            .collect::<Vec<_>>();
        let contacts = parts
            .iter()
            .map(|part| contacts_below(part, &parts))
            .collect();
        let mut order: Vec<usize> = (0..parts.len()).collect();
        order.sort_by(|a, b| parts[*b].min[1].total_cmp(&parts[*a].min[1]));
        let mut support = Self {
            mass,
            contacts,
            order,
            capacity: vec![f32::INFINITY; parts.len()],
            parts,
        };

        let (load, _) = support.pass(&vec![false; support.parts.len()], &[]);
        support.capacity = support
            .parts
            .iter()
            .zip(&load)
            .map(|(part, load)| {
                let soft = house
                    .soft_spots
                    .iter()
                    .find(|s| s.part == part.id)
                    .map_or(1.0, |s| s.strength);
                load * (rules.materials[&part.material].safety * soft).max(1.01)
            })
            .collect();
        support
    }

    /// Indices of the parts the mole can undermine.
    pub fn undermineable(&self) -> impl Iterator<Item = usize> + '_ {
        (0..self.parts.len()).filter(|i| self.parts[*i].on_soil)
    }

    /// Which parts fall once the soil under `undermined` is gone.
    #[must_use]
    pub fn collapse(&self, undermined: &[usize]) -> Vec<bool> {
        let mut fallen = vec![false; self.parts.len()];
        loop {
            let (_, next) = self.pass(&fallen, undermined);
            if next == fallen {
                return fallen;
            }
            fallen = next;
        }
    }

    /// Share of the building's mass that has fallen. Footings do not count.
    #[must_use]
    pub fn share(&self, fallen: &[bool]) -> f32 {
        let counted = |i: &usize| self.parts[*i].kind != PartKind::Footing;
        let total: f32 = (0..self.parts.len())
            .filter(counted)
            .map(|i| self.mass[i])
            .sum();
        let down: f32 = (0..self.parts.len())
            .filter(counted)
            .filter(|i| fallen[*i])
            .map(|i| self.mass[i])
            .sum();
        down / total
    }

    /// Footings ordered by how much falls when each is undermined alone.
    #[must_use]
    pub fn weak_points(&self) -> Vec<WeakPoint> {
        let mut points: Vec<_> = self
            .undermineable()
            .map(|part| WeakPoint {
                part,
                share: self.share(&self.collapse(&[part])),
            })
            .collect();
        points.sort_by(|a, b| b.share.total_cmp(&a.share));
        points
    }

    /// One top-down sweep: the load on each part, and what has fallen after it.
    fn pass(&self, fallen: &[bool], undermined: &[usize]) -> (Vec<f32>, Vec<bool>) {
        let mut load = self.mass.clone();
        let mut moment: Vec<[f32; 2]> = self
            .parts
            .iter()
            .zip(&self.mass)
            .map(|(p, m)| {
                [
                    f32::midpoint(p.min[0], p.max[0]) * m,
                    f32::midpoint(p.min[2], p.max[2]) * m,
                ]
            })
            .collect();
        let mut next = fallen.to_vec();
        for &i in &self.order {
            if next[i] {
                continue;
            }
            if load[i] > self.capacity[i] {
                next[i] = true;
                continue;
            }
            if self.parts[i].on_soil {
                next[i] = undermined.contains(&i);
                continue;
            }
            let held: Vec<&Contact> = self.contacts[i].iter().filter(|c| !next[c.below]).collect();
            let centre = [moment[i][0] / load[i], moment[i][1] / load[i]];
            if !balanced(centre, &held) {
                next[i] = true;
                continue;
            }
            let area: f32 = held.iter().map(|c| c.area()).sum();
            for contact in held {
                let carried = load[i] * contact.area() / area;
                let [x, z] = contact.centre();
                load[contact.below] += carried;
                moment[contact.below][0] += carried * x;
                moment[contact.below][1] += carried * z;
            }
        }
        (load, next)
    }
}

fn contacts_below(part: &Part, parts: &[Part]) -> Vec<Contact> {
    parts
        .iter()
        .enumerate()
        .filter(|(_, below)| (below.max[1] - part.min[1]).abs() < TOUCH)
        .filter_map(|(index, below)| {
            let patch = [
                part.min[0].max(below.min[0]),
                part.min[2].max(below.min[2]),
                part.max[0].min(below.max[0]),
                part.max[2].min(below.max[2]),
            ];
            (patch[2] - patch[0] > 0.01 && patch[3] - patch[1] > 0.01).then_some(Contact {
                below: index,
                patch,
            })
        })
        .collect()
}

/// Whether `point` lies above the area spanned by the contact patches.
fn balanced(point: [f32; 2], contacts: &[&Contact]) -> bool {
    let mut corners: Vec<[f32; 2]> = contacts
        .iter()
        .flat_map(|c| {
            let [x0, z0, x1, z1] = c.patch;
            [[x0, z0], [x1, z0], [x0, z1], [x1, z1]]
        })
        .collect();
    corners.sort_by(|a, b| a[0].total_cmp(&b[0]).then(a[1].total_cmp(&b[1])));
    let lower = half_hull(corners.iter());
    let upper = half_hull(corners.iter().rev());
    // Both halves run anticlockwise, so the point must be left of every edge.
    // The margin forgives rounding for boxes balanced exactly on an edge.
    !corners.is_empty()
        && lower.windows(2).chain(upper.windows(2)).all(|edge| {
            let length = (edge[1][0] - edge[0][0]).hypot(edge[1][1] - edge[0][1]);
            turn(edge[0], edge[1], point) >= -0.02 * length
        })
}

fn half_hull<'a>(corners: impl Iterator<Item = &'a [f32; 2]>) -> Vec<[f32; 2]> {
    let mut hull: Vec<[f32; 2]> = Vec::new();
    for corner in corners {
        while hull.len() >= 2 && turn(hull[hull.len() - 2], hull[hull.len() - 1], *corner) <= 0.0 {
            hull.pop();
        }
        hull.push(*corner);
    }
    hull
}

/// Positive when `c` lies to the left of the line from `a` to `b`.
fn turn(a: [f32; 2], b: [f32; 2], c: [f32; 2]) -> f32 {
    (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0])
}
