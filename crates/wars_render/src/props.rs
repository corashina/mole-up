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

#[cfg(test)]
mod tests {
    use super::*;
    use wars_art::soil::Soil;

    /// A flat square of ground, 4 m wide.
    fn square(y: f32) -> (Vec<SoilVertex>, Vec<u32>) {
        let corner = |x, z| SoilVertex {
            position: [x, y, z],
            normal: [0.0, 1.0, 0.0],
            soil: Soil::Topsoil,
        };
        let vertices = vec![
            corner(-2.0, -2.0),
            corner(-2.0, 2.0),
            corner(2.0, 2.0),
            corner(2.0, -2.0),
        ];
        (vertices, vec![0, 1, 2, 0, 2, 3])
    }

    fn settle(props: &mut Props) -> bool {
        (0..120).fold(false, |moved, _| props.fall(1.0 / 60.0) || moved)
    }

    #[test]
    fn things_drop_when_their_ground_goes() {
        let mut props = Props::new(&[Vec2::INFINITY, Vec2::new(0.5, 0.7), Vec2::new(9.0, 0.0)]);
        let ((lawn, i), (floor, _)) = (square(0.0), square(-1.5));
        props.soil(0, &lawn, &i);
        assert!(!settle(&mut props));
        // A tunnel under the lawn changes nothing.
        props.soil(1, &floor, &i);
        assert!(!settle(&mut props));
        props.soil(0, &[], &[]);
        assert!(settle(&mut props));
        let heights: Vec<f32> = props.0.iter().map(|p| p.height).collect();
        assert_eq!(heights, [0.0, -1.5, 0.0]);
        assert!(!settle(&mut props), "it lies still");
    }

    #[test]
    fn things_wait_for_the_ground_below() {
        let mut props = Props::new(&[Vec2::ZERO]);
        let (lawn, i) = square(0.0);
        props.soil(0, &lawn, &i);
        props.soil(0, &[], &[]);
        assert!(!settle(&mut props));
        props.soil(1, &square(-0.8).0, &i);
        assert!(settle(&mut props));
    }

    #[test]
    fn a_dropped_thing_leans_about_its_foot() {
        let mut props = Props::new(&[Vec2::INFINITY, Vec2::new(3.0, 4.0)]);
        props.0[1].height = -1.0;
        let mut texels = [0.0; 16];
        props.write(&mut texels);
        assert_eq!(texels[..8], [0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0]);
        let turn = Quat::from_slice(&texels[12..]);
        let foot = turn * Vec3::new(3.0, 0.0, 4.0) + Vec3::from_slice(&texels[8..11]);
        assert!(foot.distance(Vec3::new(3.0, -1.0, 4.0)) < 1e-5);
        assert!((turn * Vec3::Y).y < 0.97);
    }
}
