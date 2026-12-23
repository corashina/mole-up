//! Turns the short house descriptions into the boxes the game builds.

use crate::{
    model::{Axis, Block, Chimney, Foundation, House, RoofShape, Rules, Side},
    plan,
};

pub(crate) const FLOOR: f32 = 0.2;
/// Extra footing width on each side of the wall it carries.
pub(crate) const FOOTING_LIP: f32 = 0.15;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PartKind {
    Footing,
    Post,
    Floor,
    Wall,
    Roof,
    Chimney,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Opening {
    Door,
    Window,
    /// An inner doorway without a door in it.
    Passage,
}

/// One box of a house. Boxes touch but never overlap.
#[derive(Clone, Debug, PartialEq)]
pub struct Part {
    pub id: String,
    pub kind: PartKind,
    pub material: String,
    pub min: [f32; 3],
    pub max: [f32; 3],
    pub opening: Option<Opening>,
    /// Set on gable roof sections: the direction the slope runs.
    pub gable: Option<Axis>,
    /// Lies on soil, so it falls when the soil goes.
    pub on_soil: bool,
}

/// The narrowest wall with a door or window in it.
pub(crate) const OPENING: f32 = 1.4;

impl Part {
    /// The hole for the door or window, as the lowest and the highest corner. It goes all the way
    /// through the wall.
    #[must_use]
    pub fn hole(&self) -> Option<([f32; 3], [f32; 3])> {
        let opening = self.opening?;
        let size: [f32; 3] = std::array::from_fn(|i| self.max[i] - self.min[i]);
        let along = if size[0] > size[2] { 0 } else { 2 };
        if size[along] < OPENING {
            return None;
        }
        let (floor, top) = (self.min[1], self.max[1]);
        let (half, low, high) = match opening {
            Opening::Door | Opening::Passage => (0.5, floor, (floor + 2.0).min(top - 0.2)),
            Opening::Window => (
                (size[along] * 0.22).min(0.8),
                floor + size[1] * 0.33,
                floor + size[1] * 0.78,
            ),
        };
        let middle = f32::midpoint(self.min[along], self.max[along]);
        let (mut min, mut max) = (self.min, self.max);
        (min[along], max[along]) = (middle - half, middle + half);
        (min[1], max[1]) = (low, high);
        Some((min, max))
    }

    /// Solid volume, allowing for openings and sloping roofs.
    #[must_use]
    pub fn volume(&self) -> f32 {
        let full: f32 = (0..3).map(|i| self.max[i] - self.min[i]).product();
        let filled = match (self.kind, self.opening) {
            // A roof is a shell, not a solid block.
            (PartKind::Roof, _) => {
                let area = (self.max[0] - self.min[0]) * (self.max[2] - self.min[2]);
                let slope = if self.gable.is_some() { 1.25 } else { 1.0 };
                return area * 0.15 * slope;
            }
            (_, Some(Opening::Door | Opening::Passage)) => 0.6,
            (_, Some(Opening::Window)) => 0.75,
            _ => 1.0,
        };
        full * filled
    }
}

impl House {
    /// Every box of the house, in a fixed order.
    ///
    /// # Panics
    /// If a material is missing from `rules`. [`crate::problems`] reports that first.
    #[must_use]
    pub fn parts(&self, rules: &Rules) -> Vec<Part> {
        let mut parts = Vec::new();
        for block in &self.blocks {
            let thickness = rules.materials[&block.walls].wall_thickness;
            if !block.plan.is_empty() {
                plan::build(block, thickness, &mut parts);
                continue;
            }
            Builder {
                block,
                thickness,
                parts: &mut parts,
            }
            .build();
        }
        for chimney in &self.chimneys {
            push_chimney(chimney, &mut parts);
        }
        parts
    }

    /// The ground that each block and chimney stands on: x min, z min, x max, z max.
    #[must_use]
    pub fn footprints(&self) -> Vec<[f32; 4]> {
        let around = |[x, z]: [f32; 2], [w, d]: [f32; 2]| {
            [x - w / 2.0, z - d / 2.0, x + w / 2.0, z + d / 2.0]
        };
        let blocks = self.blocks.iter().map(|b| around(b.at, b.size));
        let chimneys = self.chimneys.iter().map(|c| around(c.at, c.size));
        blocks.chain(chimneys).collect()
    }

    /// The box around all of [`House::footprints`].
    #[must_use]
    pub fn outline(&self) -> [f32; 4] {
        let start = [
            f32::INFINITY,
            f32::INFINITY,
            f32::NEG_INFINITY,
            f32::NEG_INFINITY,
        ];
        self.footprints().iter().fold(start, |all, one| {
            [
                all[0].min(one[0]),
                all[1].min(one[1]),
                all[2].max(one[2]),
                all[3].max(one[3]),
            ]
        })
    }
}

pub(crate) fn snap(value: f32) -> f32 {
    (value * 100.0).round() / 100.0
}

fn push_chimney(chimney: &Chimney, parts: &mut Vec<Part>) {
    let [x, z] = chimney.at;
    let [w, d] = chimney.size;
    let mut push = |name: &str, kind, material: &str, bottom, top, on_soil| {
        parts.push(Part {
            id: format!("{}.{name}", chimney.id),
            kind,
            material: material.into(),
            min: [snap(x - w / 2.0), bottom, snap(z - d / 2.0)],
            max: [snap(x + w / 2.0), top, snap(z + d / 2.0)],
            opening: None,
            gable: None,
            on_soil,
        });
    };
    push(
        "footing",
        PartKind::Footing,
        "concrete",
        -chimney.depth,
        0.0,
        true,
    );
    push(
        "stack",
        PartKind::Chimney,
        &chimney.material,
        0.0,
        chimney.height,
        false,
    );
}

/// Works in local directions: `u` runs across the bays, `v` along the span.
struct Builder<'a> {
    block: &'a Block,
    thickness: f32,
    parts: &'a mut Vec<Part>,
}

impl Builder<'_> {
    fn lengths(&self) -> (f32, f32) {
        let [w, d] = self.block.size;
        match self.block.span {
            Axis::Z => (w, d),
            Axis::X => (d, w),
        }
    }

    fn bay(&self, i: u32) -> f32 {
        snap(self.lengths().0 * i as f32 / self.block.bays as f32)
    }

    /// Places a box given in local `u` and `v` ranges.
    fn push(
        &mut self,
        id: String,
        kind: PartKind,
        material: &str,
        u: [f32; 2],
        y: [f32; 2],
        v: [f32; 2],
    ) -> &mut Part {
        let [cx, cz] = self.block.at;
        let [w, d] = self.block.size;
        let (x, z) = match self.block.span {
            Axis::Z => (u, v),
            Axis::X => (v, u),
        };
        self.parts.push(Part {
            id: format!("{}.{id}", self.block.id),
            kind,
            material: material.into(),
            min: [
                snap(x[0] + cx - w / 2.0),
                snap(y[0]),
                snap(z[0] + cz - d / 2.0),
            ],
            max: [
                snap(x[1] + cx - w / 2.0),
                snap(y[1]),
                snap(z[1] + cz - d / 2.0),
            ],
            opening: None,
            gable: None,
            on_soil: kind == PartKind::Footing,
        });
        self.parts.last_mut().expect("just pushed")
    }

    /// Centre lines of the walls that carry the floors, as `v` positions.
    fn support_lines(&self) -> Vec<f32> {
        let half = self.thickness / 2.0;
        let mut lines = vec![half];
        lines.extend(&self.block.inner_walls);
        lines.push(self.lengths().1 - half);
        lines
    }

    fn build(mut self) {
        let base = self.foundation();
        let cellar = matches!(self.block.foundation, Foundation::Cellar { .. });
        let mut y = base;
        if let Foundation::Cellar { height, .. } = self.block.foundation {
            self.floor("c", y);
            self.walls("c", y + FLOOR, height - FLOOR, false);
            y += height;
        }
        for storey in 0..self.block.storeys {
            self.floor(&storey.to_string(), y);
            if storey == 0 && !cellar && matches!(self.block.foundation, Foundation::Slab) {
                for part in self
                    .parts
                    .iter_mut()
                    .rev()
                    .take_while(|p| p.kind == PartKind::Floor)
                {
                    part.on_soil = true;
                }
            }
            self.walls(
                &storey.to_string(),
                y + FLOOR,
                self.block.storey_height - FLOOR,
                true,
            );
            y += self.block.storey_height;
        }
        self.roof(y);
    }

    /// Returns the height at which the lowest floor starts.
    fn foundation(&mut self) -> f32 {
        match self.block.foundation {
            Foundation::Slab => 0.0,
            Foundation::Pads { size, depth } => {
                self.pads(size, depth, 0.0);
                0.0
            }
            Foundation::Stilts {
                size,
                depth,
                height,
            } => {
                self.pads(size, depth, height);
                height
            }
            Foundation::Strip { depth } => {
                self.strips(0.0, depth);
                0.0
            }
            Foundation::Cellar { height, depth } => {
                self.strips(-height, depth);
                -height
            }
        }
    }

    fn pads(&mut self, size: f32, depth: f32, posts: f32) {
        let (length, span) = self.lengths();
        let post = 0.2_f32.min(size);
        for (row, line) in self.support_lines().into_iter().enumerate() {
            for i in 0..=self.block.bays {
                // Keep the outer pads flush with the house.
                let u = self.bay(i).clamp(size / 2.0, length - size / 2.0);
                let v = line.clamp(size / 2.0, span - size / 2.0);
                let around = |s: f32| ([u - s / 2.0, u + s / 2.0], [v - s / 2.0, v + s / 2.0]);
                let (pu, pv) = around(size);
                self.push(
                    format!("pad{row}{i}"),
                    PartKind::Footing,
                    "concrete",
                    pu,
                    [-depth, 0.0],
                    pv,
                );
                if posts > 0.0 {
                    let (pu, pv) = around(post);
                    self.push(
                        format!("post{row}{i}"),
                        PartKind::Post,
                        "wood",
                        pu,
                        [0.0, posts],
                        pv,
                    );
                }
            }
        }
    }

    fn strips(&mut self, top: f32, depth: f32) {
        let half = self.thickness / 2.0 + FOOTING_LIP;
        let y = [top - depth, top];
        let lines = self.support_lines();
        for (row, line) in lines.iter().enumerate() {
            for i in 0..self.block.bays {
                let u = [self.bay(i), self.bay(i + 1)];
                self.push(
                    format!("footing{row}{i}"),
                    PartKind::Footing,
                    "concrete",
                    u,
                    y,
                    [line - half, line + half],
                );
            }
        }
        let length = self.lengths().0;
        for (gap, pair) in lines.windows(2).enumerate() {
            let v = [pair[0] + half, pair[1] - half];
            let width = self.thickness + FOOTING_LIP;
            for (end, u) in [("a", [0.0, width]), ("b", [length - width, length])] {
                self.push(
                    format!("footing_{end}{gap}"),
                    PartKind::Footing,
                    "concrete",
                    u,
                    y,
                    v,
                );
            }
        }
    }

    fn floor(&mut self, storey: &str, y: f32) {
        let span = self.lengths().1;
        let mut edges = vec![0.0];
        edges.extend(&self.block.inner_walls);
        edges.push(span);
        let slab = matches!(self.block.foundation, Foundation::Slab) && storey == "0";
        let material = if slab || storey == "c" {
            "concrete".into()
        } else {
            self.block.floors.clone()
        };
        for i in 0..self.block.bays {
            for (gap, v) in edges.windows(2).enumerate() {
                let u = [self.bay(i), self.bay(i + 1)];
                self.push(
                    format!("s{storey}.floor{gap}{i}"),
                    PartKind::Floor,
                    &material,
                    u,
                    [y, y + FLOOR],
                    [v[0], v[1]],
                );
            }
        }
    }

    fn walls(&mut self, storey: &str, y: f32, height: f32, openings: bool) {
        let material = self.block.walls.clone();
        let (length, span) = self.lengths();
        let t = self.thickness;
        let y = [y, y + height];
        let (low, high) = match self.block.span {
            Axis::Z => (Side::North, Side::South),
            Axis::X => (Side::West, Side::East),
        };
        let lines = self.support_lines();
        let last = lines.len() - 1;
        for (row, line) in lines.iter().enumerate() {
            for i in 0..self.block.bays {
                // Inner walls stop at the side walls. Outer ones reach the corners.
                let inner = row != 0 && row != last;
                let mut u = [self.bay(i), self.bay(i + 1)];
                if inner {
                    u = [u[0].max(t), u[1].min(length - t)];
                }
                let opening = match (inner, openings) {
                    (false, true) => self.opening(if row == 0 { low } else { high }, i, storey),
                    _ => None,
                };
                let id = format!("s{storey}.wall{row}{i}");
                self.push(
                    id,
                    PartKind::Wall,
                    &material,
                    u,
                    y,
                    [line - t / 2.0, line + t / 2.0],
                )
                .opening = opening;
            }
        }
        let (a, b) = match self.block.span {
            Axis::Z => (Side::West, Side::East),
            Axis::X => (Side::North, Side::South),
        };
        let mut edges = vec![t];
        for line in &lines[1..last] {
            edges.extend([line - t / 2.0, line + t / 2.0]);
        }
        edges.push(span - t);
        // Side walls run between the inner walls, and fill the gap where those meet them.
        for (side, name, u) in [(a, "a", [0.0, t]), (b, "b", [length - t, length])] {
            for (i, v) in edges.windows(2).enumerate() {
                let opening = if openings && i % 2 == 0 {
                    self.opening(side, i as u32 / 2, storey)
                } else {
                    None
                };
                let id = format!("s{storey}.side_{name}{i}");
                self.push(id, PartKind::Wall, &material, u, y, [v[0], v[1]])
                    .opening = opening;
            }
        }
    }

    fn opening(&self, side: Side, bay: u32, storey: &str) -> Option<Opening> {
        if storey == "0"
            && self
                .block
                .doors
                .iter()
                .any(|d| d.side == side && d.bay == bay)
        {
            return Some(Opening::Door);
        }
        (bay % 2 == 1 || side == Side::East).then_some(Opening::Window)
    }

    fn roof(&mut self, y: f32) {
        let span = self.lengths().1;
        let gable = (self.block.roof.shape == RoofShape::Gable).then_some(self.block.span);
        let material = self.block.roof.material.clone();
        let top = y + self.block.roof.height;
        for i in 0..self.block.bays {
            let u = [self.bay(i), self.bay(i + 1)];
            self.push(
                format!("roof{i}"),
                PartKind::Roof,
                &material,
                u,
                [y, top],
                [0.0, span],
            )
            .gable = gable;
        }
    }
}
