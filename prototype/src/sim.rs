//! Game state without any browser code, so that it can be tested natively.
use crate::house::{House, Mat, V};
use crate::terrain::*;
use rapier3d::prelude::*;
use std::sync::Mutex;

pub const DT: f32 = 1.0 / 60.0;
pub const RADIUS: f32 = 0.32;
const GRAVITY: f32 = 11.0;
/// Newtons per square metre of footing.
const SOIL_BEARING: f32 = 90_000.0;
const SOIL_STIFFNESS: f32 = 4_000_000.0;
/// How fast an overloaded bond gives way.
const HULK_WEAKNESS: f32 = 1.6;
/// Bond strength broken by each newton-second of impact.
const SHATTER: f32 = 16.0;
const FATIGUE: f32 = 0.75;

#[derive(Clone, Copy, Default)]
pub struct Input {
    pub forward: f32,
    pub right: f32,
    pub up: bool,
    pub dig: bool,
    pub yaw: f32,
    pub pitch: f32,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Event {
    Dig(Vector),
    Crack(Vector, f32),
    Impact(Vector, f32),
    Fall(Vector, f32),
}

struct Impacts(Mutex<Vec<(ColliderHandle, f32)>>);

impl EventHandler for Impacts {
    fn handle_collision_event(&self, _: &RigidBodySet, _: &ColliderSet, _: CollisionEvent, _: Option<&ContactPair>) {}
    fn handle_contact_force_event(&self, dt: Real, _: &RigidBodySet, _: &ColliderSet, pair: &ContactPair, force: Real) {
        let mut v = self.0.lock().unwrap();
        v.push((pair.collider1, force * dt));
        v.push((pair.collider2, force * dt));
    }
    fn handle_soft_body_tear_event(&self, _: &SoftBodySet, _: &SoftBodyTearEvent) {}
}

/// Where one house piece is drawn.
#[derive(Clone, Copy)]
pub struct Placed {
    pub pos: Vector,
    pub rot: Rotation,
    pub crack: f32,
}

pub struct Sim {
    pub terrain: Terrain,
    pub house: House,
    pub world: PhysicsWorld,
    soil: ColliderHandle,
    base: RigidBodyHandle,
    colliders: Vec<ColliderHandle>,
    links: Vec<Vec<usize>>,
    body: Vec<RigidBodyHandle>,
    pub sag: Vec<f32>,
    footing: Vec<f32>,
    footing_worn: Vec<f32>,
    settle: Vec<f32>,
    rest: Vec<f32>,
    /// Seconds for which a fallen piece still counts as resting on something.
    touch: Vec<f32>,
    /// Fallen chunks big enough to go on breaking under their own weight.
    hulk: Vec<bool>,
    pub pos: Vector,
    pub vel: Vector,
    pub burrowed: bool,
    grounded: bool,
    dig_clock: f32,
    pub events: Vec<Event>,
    /// 0 is relaxed; 1 means that something is about to snap.
    pub strain: f32,
    pub ruined: f32,
    pub time: f32,
}

impl Sim {
    pub fn new() -> Self {
        let house = House::shed();
        let mut terrain = Terrain::new(&house.slots);
        for i in 0..11 {
            let t = i as f32 / 10.0;
            let p = Vector::new(0.0, 0.2 - 1.5 * t, 7.2 - 2.0 * t);
            for _ in 0..4 {
                terrain.dig(p, 0.8, 1.0, |_| {});
            }
        }
        let mut world = PhysicsWorld::default();
        world.gravity = Vector::new(0.0, -GRAVITY, 0.0);
        world.integration_parameters.num_solver_iterations = 3;
        let soil = world.colliders.insert(
            ColliderBuilder::voxels(Vector::splat(CELL), &terrain.solid_voxels())
                .translation(Vector::from(ORIGIN) - Vector::splat(CELL * 0.5))
                .friction(0.9),
        );
        let base = world.bodies.insert(RigidBodyBuilder::fixed());
        let mut colliders = Vec::new();
        for (i, p) in house.pieces.iter().enumerate() {
            let c = ColliderBuilder::cuboid(p.half.x, p.half.y, p.half.z)
                .translation(p.center)
                .mass(p.mass)
                .friction(0.7)
                .restitution(0.05)
                .user_data(i as u128)
                .active_events(ActiveEvents::CONTACT_FORCE_EVENTS)
                .contact_force_event_threshold(6.0 * p.mass);
            colliders.push(world.colliders.insert_with_parent(c, base, &mut world.bodies));
        }
        let n = house.pieces.len();
        let mut links = vec![Vec::new(); n];
        for (i, b) in house.bonds.iter().enumerate() {
            links[b.a].push(i);
            links[b.b].push(i);
        }
        let mut s = Self {
            terrain,
            world,
            soil,
            base,
            colliders,
            links,
            body: vec![base; n],
            sag: vec![0.0; n],
            footing: vec![0.0; n],
            footing_worn: vec![0.0; n],
            settle: vec![0.0; n],
            rest: vec![0.0; n],
            touch: vec![0.0; n],
            hulk: vec![false; n],
            house,
            pos: Vector::new(1.4, 0.5, 9.4),
            vel: Vector::ZERO,
            burrowed: false,
            grounded: false,
            dig_clock: 0.0,
            events: Vec::new(),
            strain: 0.0,
            ruined: 0.0,
            time: 0.0,
        };
        s.find_footing();
        for _ in 0..60 {
            s.relax(20);
        }
        s.rest = s.sag.clone();
        // The shed was built to carry its own weight, so only extra load strains it.
        for b in &mut s.house.bonds {
            b.rest = b.stiffness * (s.sag[b.a] - s.sag[b.b]);
        }
        s
    }

    pub fn dig(&mut self, c: Vector, r: f32, amount: f32) -> f32 {
        let vox = self.world.colliders.get_mut(self.soil).unwrap();
        let mut opened = Vec::new();
        let removed = self.terrain.dig(c, r, amount, |k| opened.push(k));
        if !opened.is_empty() {
            let shape = vox.shape_mut().as_voxels_mut().unwrap();
            for k in &opened {
                shape.set_voxel(*k, false);
            }
            // Sleeping rubble must notice that its floor has gone.
            for (_, b) in self.world.bodies.iter_mut() {
                if b.is_dynamic() && b.is_sleeping() && (b.center_of_mass() - c).length() < 3.5 {
                    b.wake_up(true);
                }
            }
            self.find_footing();
        }
        removed
    }

    /// Measures how much soil is left under each foundation piece.
    fn find_footing(&mut self) {
        for (i, p) in self.house.pieces.iter().enumerate() {
            if p.feet.is_empty() {
                continue;
            }
            let mut held = 0.0;
            for f in &p.feet {
                let mut column = 1.0f32;
                for (depth, share) in [(0.3, 0.7), (0.55, 0.4), (0.8, 0.2)] {
                    if self.terrain.sample(*f - Vector::Y * depth) < 0.0 {
                        column -= share;
                    }
                }
                held += column.max(0.0);
            }
            self.footing[i] = held * 2.0 * V * V * (1.0 - self.footing_worn[i]);
        }
    }

    fn standing(&self, i: usize) -> bool {
        self.body[i] == self.base
    }

    /// Solves for how far each standing piece sinks under the load it carries.
    fn relax(&mut self, rounds: usize) {
        let h = &self.house;
        for round in 0..rounds {
            for k in 0..h.pieces.len() {
                let i = if round % 2 == 0 { k } else { h.pieces.len() - 1 - k };
                let mut num = h.pieces[i].mass * GRAVITY;
                let mut den = if self.body[i] == self.base {
                    self.footing[i] * SOIL_STIFFNESS
                } else if self.hulk[i] {
                    if self.touch[i] > 0.0 { 0.05 * SOIL_STIFFNESS } else { 0.0 }
                } else {
                    continue;
                };
                for &l in &self.links[i] {
                    let b = &h.bonds[l];
                    if !b.broken {
                        num += b.stiffness * self.sag[if b.a == i { b.b } else { b.a }];
                        den += b.stiffness;
                    }
                }
                if den > 0.0 {
                    let target = (num / den).min(0.6);
                    self.sag[i] += (target - self.sag[i]) * 1.5;
                }
            }
        }
    }

    fn load_house(&mut self) {
        self.relax(14);
        let mut worst = 0.0f32;
        let mut broke = Vec::new();
        for l in 0..self.house.bonds.len() {
            let b = &mut self.house.bonds[l];
            let standing = self.body[b.a] == self.base;
            if b.broken || !(standing || self.hulk[b.a]) {
                continue;
            }
            if !standing {
                // Out of true, a chunk no longer carries itself the way it was built to.
                b.rest *= 0.97;
            }
            let force = b.stiffness * (self.sag[b.a] - self.sag[b.b]) - b.rest;
            let limit = b.strength * if b.stacked == 0.0 { 1.0 } else if force * b.stacked > 0.0 { 5.0 } else { 0.8 };
            let stress = force.abs() / limit * if standing { 1.0 } else { HULK_WEAKNESS };
            if self.house.pieces[b.a].mat != Mat::Glass && self.house.pieces[b.b].mat != Mat::Glass {
                worst = worst.max(stress.min(1.0) * 0.6 + b.damage * 0.4);
            }
            if stress > 0.85 {
                b.damage += (stress - 0.75).min(3.0) * FATIGUE * DT;
                if b.damage >= 1.0 {
                    b.broken = true;
                    broke.push((l, limit));
                }
            }
        }
        self.strain += (worst - self.strain) * 0.1;
        let mut sank = false;
        for i in 0..self.footing.len() {
            if self.footing[i] <= 0.0 || !self.standing(i) {
                continue;
            }
            let stress = self.footing[i] * SOIL_STIFFNESS * self.sag[i] / (self.footing[i] * SOIL_BEARING);
            if stress > 1.0 {
                self.footing_worn[i] = (self.footing_worn[i] + (stress - 0.9).min(3.0) * 0.5 * DT).min(1.0);
                sank = true;
            }
        }
        if sank {
            self.find_footing();
        }
        for &(l, limit) in &broke {
            let b = &self.house.bonds[l];
            let at = (self.house.pieces[b.a].center + self.house.pieces[b.b].center) * 0.5;
            self.events.push(Event::Crack(at, limit));
        }
        if !broke.is_empty() || sank || self.time < 0.1 {
            self.release_loose();
        }
        let mut split: Vec<RigidBodyHandle> = Vec::new();
        for (l, _) in broke {
            let h = self.body[self.house.bonds[l].a];
            if h != self.base && !split.contains(&h) {
                split.push(h);
            }
        }
        self.split(split);
    }

    fn groups(&self, of: impl Fn(usize) -> bool) -> Vec<Vec<usize>> {
        let n = self.house.pieces.len();
        let mut seen = vec![false; n];
        let mut out = Vec::new();
        for s in 0..n {
            if seen[s] || !of(s) {
                continue;
            }
            seen[s] = true;
            let mut g = vec![s];
            let mut k = 0;
            while k < g.len() {
                let i = g[k];
                k += 1;
                for &l in &self.links[i] {
                    let b = &self.house.bonds[l];
                    let j = if b.a == i { b.b } else { b.a };
                    if !b.broken && !seen[j] && of(j) {
                        seen[j] = true;
                        g.push(j);
                    }
                }
            }
            out.push(g);
        }
        out
    }

    /// Turns parts that nothing holds up any more into falling bodies.
    fn release_loose(&mut self) {
        for g in self.groups(|i| self.standing(i)) {
            let held: f32 = g.iter().map(|&i| self.footing[i]).sum();
            let weight: f32 = g.iter().map(|&i| self.house.pieces[i].mass * GRAVITY).sum();
            if held * SOIL_BEARING > weight * 0.5 {
                continue;
            }
            let mean = g.iter().map(|&i| self.sag[i] - self.rest[i]).sum::<f32>() / g.len() as f32;
            for &i in &g {
                self.settle[i] = self.sag[i] - self.rest[i] - mean;
            }
            // A hanging section has already been strained, so it comes down in chunks.
            for &i in &g {
                for &l in &self.links[i] {
                    let b = &mut self.house.bonds[l];
                    b.damage = b.damage.max(0.45);
                }
            }
            self.spawn(&g, Pose::from_translation(Vector::new(0.0, -mean, 0.0)), None);
            let c = g.iter().map(|&i| self.house.pieces[i].center).sum::<Vector>() / g.len() as f32;
            self.events.push(Event::Fall(c, weight / GRAVITY));
        }
    }

    fn spawn(&mut self, g: &[usize], pose: Pose, from: Option<RigidBodyHandle>) {
        let handle = self.world.bodies.insert(RigidBodyBuilder::dynamic().pose(pose).linear_damping(0.05).angular_damping(0.4));
        let mut com = Vector::ZERO;
        let mut mass = 0.0;
        for &i in g {
            self.world.colliders.set_parent(self.colliders[i], Some(handle), &mut self.world.bodies);
            self.world.colliders[self.colliders[i]].set_position_wrt_parent(Pose::from_translation(self.house.pieces[i].center));
            self.body[i] = handle;
            self.hulk[i] = g.len() > 10;
            com += self.house.pieces[i].center * self.house.pieces[i].mass;
            mass += self.house.pieces[i].mass;
        }
        let com = pose.transform_point(com / mass);
        let (v, w) = match from {
            Some(f) => (self.world.bodies[f].velocity_at_point(com), self.world.bodies[f].angvel()),
            None => {
                let r = |k| hash(g[0] as i32, k, g.len() as i32) - 0.5;
                (Vector::new(0.0, -0.3, 0.0), Vector::new(r(1), r(2) * 0.4, r(3)) * 0.5)
            }
        };
        let b = &mut self.world.bodies[handle];
        b.recompute_mass_properties_from_colliders(&self.world.colliders);
        b.set_linvel(v, true);
        b.set_angvel(w, true);
    }

    /// Breaks bonds outwards from each hard hit.
    fn shatter(&mut self, hits: Vec<(ColliderHandle, f32)>) {
        let mut touched: Vec<RigidBodyHandle> = Vec::new();
        let mut budget_left = 60;
        let mut strongest: Option<(Vector, f32)> = None;
        for (c, impulse) in hits {
            let Some(col) = self.world.colliders.get(c) else { continue };
            if c == self.soil {
                continue;
            }
            let start = col.user_data as usize;
            let at = col.position().translation;
            self.touch[start] = 0.25;
            // Resting contacts also report forces, so subtract the weight that gravity adds each step.
            let resting = if self.standing(start) { self.house.pieces[start].mass * 3.0 } else { self.world.bodies[self.body[start]].mass() * 2.0 };
            let push = impulse - resting * GRAVITY * DT;
            if push <= 0.0 {
                continue;
            }
            if strongest.is_none_or(|s| s.1 < push) {
                strongest = Some((at, push));
            }
            if self.standing(start) && push < 40.0 {
                continue;
            }
            let mut energy = push * SHATTER;
            let mut front = vec![start];
            let mut seen = vec![start];
            while let Some(i) = front.pop() {
                for l in self.links[i].clone() {
                    let b = &mut self.house.bonds[l];
                    if b.broken || budget_left == 0 {
                        continue;
                    }
                    let cost = b.strength * b.tough * (1.0 - b.damage * 0.8);
                    if energy < cost {
                        b.damage = (b.damage + 0.2 * energy / cost).min(0.95);
                        continue;
                    }
                    energy -= cost;
                    b.broken = true;
                    budget_left -= 1;
                    let j = if b.a == i { b.b } else { b.a };
                    if !seen.contains(&j) {
                        seen.push(j);
                        front.insert(0, j);
                    }
                    let h = self.body[i];
                    if h != self.base && !touched.contains(&h) {
                        touched.push(h);
                    }
                }
            }
        }
        if let Some((at, push)) = strongest {
            if push > 12.0 {
                self.events.push(Event::Impact(at, push));
            }
        }
        self.split(touched);
    }

    /// Gives each part of a broken body a body of its own.
    fn split(&mut self, touched: Vec<RigidBodyHandle>) {
        for h in touched {
            let mut g = self.groups(|i| self.body[i] == h);
            if g.len() < 2 {
                continue;
            }
            g.sort_by_key(|g| std::cmp::Reverse(g.len()));
            let pose = *self.world.bodies[h].position();
            for part in &g[1..] {
                self.spawn(part, pose, Some(h));
            }
            self.world.bodies[h].recompute_mass_properties_from_colliders(&self.world.colliders);
            for &i in &g[0] {
                self.hulk[i] = g[0].len() > 10;
            }
        }
    }

    pub fn step(&mut self, input: &Input) {
        self.time += DT;
        self.move_mole(input);
        self.load_house();
        let impacts = Impacts(Mutex::new(Vec::new()));
        self.world.step_with_events(&(), &impacts);
        self.shatter(impacts.0.into_inner().unwrap());
        for s in &mut self.settle {
            *s *= 0.93;
        }
        for t in &mut self.touch {
            *t -= DT;
        }
        let (mut down, mut total) = (0.0, 0.0);
        for (i, p) in self.house.pieces.iter().enumerate() {
            if p.mat == Mat::Concrete {
                continue;
            }
            total += p.mass;
            if !self.standing(i) {
                let q = self.world.bodies[self.body[i]].position();
                let drop = p.center.y - q.transform_point(p.center).y;
                let tilt = (q.rotation * Vector::Y).y;
                if drop > 0.35 || tilt < 0.85 {
                    down += p.mass;
                }
            }
        }
        self.ruined = self.ruined.max(down / total);
    }

    pub fn eye(&self) -> Vector {
        self.pos + Vector::Y * 0.12
    }

    pub fn look(yaw: f32, pitch: f32) -> Vector {
        Vector::new(yaw.sin() * pitch.cos(), pitch.sin(), -yaw.cos() * pitch.cos())
    }

    fn move_mole(&mut self, input: &Input) {
        let look = Self::look(input.yaw, input.pitch);
        let side = Vector::new(input.yaw.cos(), 0.0, input.yaw.sin());
        if input.dig {
            let c = self.eye() + look * 0.6;
            let got = self.dig(c, 1.0, 9.0 * DT) + self.dig(self.pos + look * 0.15, 0.75, 7.0 * DT);
            self.dig_clock -= DT;
            if got > 0.0 && self.dig_clock <= 0.0 {
                self.dig_clock = 0.16;
                self.events.push(Event::Dig(c));
            }
        }
        let lawn = surface(self.pos.x, self.pos.z);
        self.burrowed = self.pos.y < lawn - 0.12 && self.terrain.sample(self.pos - self.terrain.normal(self.pos) * 1.2) > -0.6;
        let ahead = if self.burrowed { look } else { Vector::new(input.yaw.sin(), 0.0, -input.yaw.cos()) };
        let mut want = ahead * input.forward + side * input.right;
        if want.length() > 1.0 {
            want = want.normalize();
        }
        if self.burrowed {
            if input.up {
                want.y += 1.0;
            }
            // Claws grip the tunnel wall, so the mole can crawl in any direction.
            let target = want * if input.dig { 2.3 } else { 3.4 };
            self.vel += (target - self.vel) * 0.22;
            if want.length() < 0.05 {
                self.vel.y -= 1.5 * DT;
            }
        } else {
            let grip = if self.grounded { 0.22 } else { 0.06 };
            let target = want * 4.2;
            self.vel.x += (target.x - self.vel.x) * grip;
            self.vel.z += (target.z - self.vel.z) * grip;
            self.vel.y -= 13.0 * DT;
            if input.up && self.grounded {
                self.vel.y = 5.0;
            }
        }
        self.pos += self.vel * DT;
        self.grounded = false;
        let soil = self.soil;
        for _ in 0..4 {
            let mut push = Vector::ZERO;
            let filter = QueryFilter::default().exclude_collider(soil);
            let hit = {
                let w = &self.world;
                w.broad_phase
                    .as_query_pipeline(w.narrow_phase.query_dispatcher(), &w.bodies, &w.colliders, filter)
                    .project_point(self.pos, RADIUS, false)
            };
            if let Some((c, p)) = hit {
                let away = self.pos - p.point;
                let d = away.length().max(1e-4);
                if p.is_inside {
                    push -= away / d * (d + RADIUS).min(0.12);
                } else if d < RADIUS {
                    push += away / d * (RADIUS - d);
                }
                if push != Vector::ZERO {
                    let h = self.world.colliders[c].parent().unwrap();
                    let b = &mut self.world.bodies[h];
                    if b.is_dynamic() && b.mass() < 60.0 {
                        b.apply_impulse_at_point(-push.normalize() * b.mass() * 0.25, p.point, true);
                    }
                }
            }
            let mut moved = push;
            self.pos += push;
            let s = self.terrain.sample(self.pos);
            // Density falls by about one per cell, clamped at one cell from the surface.
            let gap = -s * CELL;
            if gap < RADIUS {
                let n = self.terrain.normal(self.pos);
                // Measure where the density is not clamped: at the mole's skin.
                let skin = self.terrain.sample(self.pos - n * (RADIUS - 0.1));
                let depth = skin * CELL + 0.1;
                if depth > 0.0 {
                    self.pos += n * depth.min(0.1);
                    moved += n * depth;
                }
            }
            if moved.length() < 1e-4 {
                break;
            }
            let n = moved.normalize();
            if n.y > 0.45 {
                self.grounded = true;
            }
            let into = self.vel.dot(n);
            if into < 0.0 {
                self.vel -= n * into;
            }
        }
        for a in [0, 2] {
            self.pos[a] = self.pos[a].clamp(-10.9, 10.9);
        }
        self.pos.y = self.pos.y.max(ORIGIN[1] + 1.2);
    }

    pub fn placed(&self, i: usize) -> Placed {
        let crack = self.links[i].iter().map(|&l| {
            let b = &self.house.bonds[l];
            if b.broken { 1.0 } else { b.damage * 0.8 }
        });
        let crack = crack.fold(0.0f32, f32::max);
        if self.standing(i) {
            return Placed { pos: Vector::Y * (self.rest[i] - self.sag[i]), rot: Rotation::IDENTITY, crack };
        }
        let q = self.world.bodies[self.body[i]].position();
        Placed { pos: q.translation - q.rotation * Vector::Y * self.settle[i], rot: q.rotation, crack }
    }

    pub fn bodies(&self) -> usize {
        self.world.bodies.len() - 1
    }

    pub fn intact(&self) -> usize {
        self.body.iter().filter(|&&b| b == self.base).count()
    }
}

impl Default for Sim {
    fn default() -> Self {
        Self::new()
    }
}

impl Sim {
    pub fn report(&self) -> String {
        let w: f32 = self.house.pieces.iter().map(|p| p.mass * GRAVITY).sum();
        let a: f32 = self.footing.iter().sum();
        let mut s: Vec<(f32, String)> = self.house.bonds.iter().filter(|b| !b.broken && self.standing(b.a) && self.standing(b.b)).map(|b| {
            let f = b.stiffness * (self.sag[b.a] - self.sag[b.b]) - b.rest;
            let limit = b.strength * if b.stacked == 0.0 { 1.0 } else if f * b.stacked > 0.0 { 5.0 } else { 0.8 };
            let (p, q) = (&self.house.pieces[b.a], &self.house.pieces[b.b]);
            (f.abs() / limit, format!("{:?}-{:?} f{:.0}/{:.0} st{} at {:.1}", p.mat, q.mat, f, limit, b.stacked, p.center))
        }).collect();
        s.sort_by(|a, b| b.0.total_cmp(&a.0));
        let over = s.iter().filter(|x| x.0 > 1.0).count();
        format!("weight {w:.0} footing {a:.2} m2, bearing {:.0}; over {over}; {:#?}", a * SOIL_BEARING, &s[..s.len().min(14)])
    }
}

impl Sim {
    /// Whether any part of the shed is moving or giving way.
    pub fn moving(&self) -> bool {
        self.strain > 0.02 && self.intact() > 0 && self.ruined == 0.0 || self.world.bodies.iter().any(|(_, b)| b.is_dynamic() && !b.is_sleeping())
    }

    /// Sizes of the biggest fallen chunks, in pieces.
    pub fn chunks(&self) -> Vec<usize> {
        let mut n: Vec<usize> = self.groups(|i| !self.standing(i)).iter().map(|g| g.len()).collect();
        n.sort_by(|a, b| b.cmp(a));
        n.truncate(6);
        n
    }

    /// The furthest that any standing piece has sunk.
    pub fn sinking(&self) -> f32 {
        (0..self.sag.len()).filter(|&i| self.standing(i)).map(|i| self.sag[i] - self.rest[i]).fold(0.0, f32::max)
    }
}
