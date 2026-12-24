//! Lets the things in the garden drop into holes that are dug under them.

use glam::{Quat, Vec2, Vec3};

use crate::SoilVertex;

const GRAVITY: f32 = 11.0;
/// How far a thing leans after a drop of a metre or more, in radians.
const LEAN: f32 = 0.3;

struct Prop {
    foot: Vec2,
    /// The highest ground under the foot, for each chunk that has some.
    grounds: Vec<(usize, f32)>,
    /// Where it lies now and where it should lie. The lawn is at 0.
    height: f32,
    goal: f32,
    speed: f32,
}

#[derive(Default)]
pub struct Props(Vec<Prop>);

impl Props {
    pub fn new(feet: &[Vec2]) -> Self {
        let prop = |&foot| Prop {
            foot,
            grounds: Vec::new(),
            height: 0.0,
            goal: 0.0,
            speed: 0.0,
        };
        Self(feet.iter().map(prop).collect())
    }

    /// Puts everything back on an untouched lawn.
    pub fn reset(&mut self) {
        let feet: Vec<Vec2> = self.0.iter().map(|prop| prop.foot).collect();
        *self = Self::new(&feet);
    }

    pub fn len(&self) -> usize {
        self.0.len()
    }

    /// Call it when a chunk of soil changes.
    pub fn soil(&mut self, chunk: usize, vertices: &[SoilVertex], indices: &[u32]) {
        let at = |v: &SoilVertex| Vec2::new(v.position[0], v.position[2]);
        let (lo, hi) = vertices
            .iter()
            .fold((Vec2::INFINITY, Vec2::NEG_INFINITY), |(lo, hi), v| {
                (lo.min(at(v)), hi.max(at(v)))
            });
        for prop in &mut self.0 {
            let foot = prop.foot;
            let before = prop.grounds.len();
            prop.grounds.retain(|(c, _)| *c != chunk);
            let inside = foot.cmpge(lo).all() && foot.cmple(hi).all();
            if !inside && before == prop.grounds.len() {
                continue;
            }
            let top = if inside {
                ground(foot, vertices, indices)
            } else {
                None
            };
            prop.grounds.extend(top.map(|y| (chunk, y)));
            // Without any ground, the chunk below has not arrived yet. Stay until it does.
            let highest = prop.grounds.iter().map(|(_, y)| *y).reduce(f32::max);
            prop.goal = highest.map_or(prop.goal, |y| if y > -0.03 { 0.0 } else { y });
        }
    }

    /// Moves falling things on. Returns whether one moved.
    pub fn fall(&mut self, dt: f32) -> bool {
        let mut moved = false;
        for prop in self.0.iter_mut().filter(|p| p.height != p.goal) {
            prop.speed += GRAVITY * dt;
            prop.height -= prop.speed * dt;
            if prop.height <= prop.goal {
                (prop.height, prop.speed) = (prop.goal, 0.0);
            }
            moved = true;
        }
        moved
    }

    /// Two texels for each thing: its shift, no cracks, and its turn.
    pub fn write(&self, texels: &mut [f32]) {
        for (i, (prop, out)) in self.0.iter().zip(texels.chunks_exact_mut(8)).enumerate() {
            let lean = LEAN * (-prop.height).clamp(0.0, 1.0);
            let around = i as f32 * 2.4;
            let turn = Quat::from_axis_angle(Vec3::new(around.cos(), 0.0, around.sin()), lean);
            // The land beyond the fence has no foot and never moves.
            let foot = if prop.foot.is_finite() {
                Vec3::new(prop.foot.x, 0.0, prop.foot.y)
            } else {
                Vec3::ZERO
            };
            let [x, y, z] = (foot - turn * foot).to_array();
            out[..4].copy_from_slice(&[x, y + prop.height, z, 0.0]);
            out[4..].copy_from_slice(&turn.to_array());
        }
    }
}

/// The highest ground at a point that something can lie on.
fn ground(at: Vec2, vertices: &[SoilVertex], indices: &[u32]) -> Option<f32> {
    let mut top: Option<f32> = None;
    for t in indices.chunks_exact(3) {
        let [a, b, c] = [t[0], t[1], t[2]].map(|i| Vec3::from(vertices[i as usize].position));
        let normal = (b - a).cross(c - a);
        if normal.y <= 1e-6 {
            continue;
        }
        let side = |p: Vec3, q: Vec3| {
            let (p, q) = (Vec2::new(p.x, p.z), Vec2::new(q.x, q.z));
            (q - p).perp_dot(at - p)
        };
        // Seen from the air, x runs right and z runs down, so the sign is turned.
        if side(a, b) <= 1e-6 && side(b, c) <= 1e-6 && side(c, a) <= 1e-6 {
            let y = a.y - (normal.x * (at.x - a.x) + normal.z * (at.y - a.z)) / normal.y;
            top = Some(top.map_or(y, |top| top.max(y)));
        }
    }
    top
}
