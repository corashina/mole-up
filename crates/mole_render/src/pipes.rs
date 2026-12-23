//! Pipes and cables in the ground. Only the lengths that a tunnel has uncovered are drawn.

use glam::Vec3;
use mole_art::mesh::Mesh;
use mole_art::soil::{self, Service};

use crate::SoilVertex;
use crate::gl::Model;

/// Metres between two joints.
const LENGTH: f32 = 1.5;
/// Soil this close to a pipe shows it. Corners of soil are up to about this far apart.
const NEAR_SOIL: f32 = 0.35;
/// Half the hole that a break leaves. The jagged ends reach 0.2 m into it.
const GAP: f32 = 0.3;

/// A water pipe, gas pipe or cable, for [`crate::Renderer::set_pipes`].
#[derive(Clone, Copy, Debug)]
pub struct Pipe<'a> {
    pub kind: Service,
    /// Corners of the run.
    pub path: &'a [[f32; 3]],
}

/// A straight part from joint to joint.
struct Length {
    pipe: usize,
    kind: Service,
    from: Vec3,
    to: Vec3,
    bare: bool,
}

impl Length {
    fn distance(&self, p: Vec3) -> f32 {
        let run = self.to - self.from;
        let along = (p - self.from).dot(run) / run.length_squared().max(1e-6);
        p.distance(self.from + run * along.clamp(0.0, 1.0))
    }

    /// Adds what is left of it. Open ends face the break.
    fn build(&self, broken: Option<Vec3>, mesh: &mut Mesh) {
        let Some(at) = broken.filter(|at| self.distance(*at) < GAP) else {
            mesh.append(&soil::service(self.kind, &[self.from, self.to], false));
            return;
        };
        let run = (self.to - self.from).normalize_or(Vec3::X);
        for (start, away) in [(self.from, run), (self.to, -run)] {
            let left = (at - start).dot(away) - GAP;
            if left > 0.01 {
                let end = start + away * left;
                mesh.append(&soil::service(self.kind, &[start, end], true));
            }
        }
    }
}

#[derive(Default)]
pub struct Pipes {
    lengths: Vec<Length>,
    /// Where each pipe is broken.
    breaks: Vec<Option<Vec3>>,
    changed: bool,
    model: Option<Model>,
}

impl Pipes {
    pub fn set(&mut self, pipes: &[Pipe]) {
        self.lengths.clear();
        for (number, pipe) in pipes.iter().enumerate() {
            for ends in pipe.path.windows(2) {
                let [a, b] = [ends[0], ends[1]].map(Vec3::from);
                let parts = (a.distance(b) / LENGTH).ceil().max(1.0) as u32;
                let at = |i: u32| a.lerp(b, i as f32 / parts as f32);
                self.lengths.extend((0..parts).map(|i| Length {
                    pipe: number,
                    kind: pipe.kind,
                    from: at(i),
                    to: at(i + 1),
                    bare: false,
                }));
            }
        }
        self.breaks = vec![None; pipes.len()];
        self.changed = true;
    }

    /// Call it when a chunk of soil changes.
    pub fn soil(&mut self, vertices: &[SoilVertex]) {
        if self.lengths.is_empty() {
            return;
        }
        let at = |v: &SoilVertex| Vec3::from(v.position);
        let (lo, hi) = vertices
            .iter()
            .fold((Vec3::INFINITY, Vec3::NEG_INFINITY), |(lo, hi), v| {
                (lo.min(at(v)), hi.max(at(v)))
            });
        for length in self.lengths.iter_mut().filter(|l| !l.bare) {
            let near = length.kind.radius() + NEAR_SOIL;
            let apart = length.from.min(length.to).cmpgt(hi + near).any()
                || length.from.max(length.to).cmplt(lo - near).any();
            if !apart && vertices.iter().any(|v| length.distance(at(v)) < near) {
                length.bare = true;
                self.changed = true;
            }
        }
    }

    pub fn burst(&mut self, pipe: usize, at: Vec3) {
        if let Some(broken) = self.breaks.get_mut(pipe) {
            *broken = Some(at);
            self.changed = true;
        }
    }

    fn mesh(&self) -> Mesh {
        let mut mesh = Mesh::new();
        for length in self.lengths.iter().filter(|l| l.bare) {
            length.build(self.breaks[length.pipe], &mut mesh);
        }
        mesh
    }

    /// The uncovered parts, if there are any.
    pub fn model(&mut self, gl: &glow::Context) -> Result<Option<&Model>, String> {
        if std::mem::take(&mut self.changed) {
            let mesh = self.mesh();
            match &mut self.model {
                Some(model) => model.replace(gl, &mesh),
                None if mesh.indices.is_empty() => {}
                None => self.model = Some(Model::new(gl, &mesh)?),
            }
        }
        Ok(self.model.as_ref().filter(|m| m.triangles() > 0))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const PATH: [[f32; 3]; 3] = [[-6.0, -1.4, 0.0], [0.0, -1.4, 0.0], [0.0, -1.4, 3.0]];

    fn pipes() -> Pipes {
        let mut pipes = Pipes::default();
        pipes.set(&[Pipe {
            kind: Service::Water,
            path: &PATH,
        }]);
        pipes
    }

    fn soil(points: &[[f32; 3]]) -> Vec<SoilVertex> {
        let vertex = |&position| SoilVertex {
            position,
            normal: [0.0, 1.0, 0.0],
            soil: soil::Soil::Clay,
        };
        points.iter().map(vertex).collect()
    }

    #[test]
    fn a_pipe_shows_only_where_the_soil_is_open() {
        let mut pipes = pipes();
        pipes.soil(&soil(&[[-6.0, 0.0, -2.0], [2.0, 0.0, 3.0]]));
        assert!(pipes.mesh().vertices.is_empty(), "the lawn hides it");
        pipes.soil(&soil(&[[-4.0, -1.7, 0.1], [-4.0, -2.9, 0.1]]));
        let mesh = pipes.mesh();
        let xs = || mesh.vertices.iter().map(|v| v.pos[0]);
        assert!(!mesh.vertices.is_empty());
        assert!(xs().all(|x| (-4.7..-2.8).contains(&x)));
    }

    #[test]
    fn a_metre_costs_little() {
        for kind in [Service::Water, Service::PowerCable] {
            let length = Length {
                pipe: 0,
                kind,
                from: Vec3::ZERO,
                to: Vec3::X * LENGTH,
                bare: true,
            };
            let mut mesh = Mesh::new();
            length.build(None, &mut mesh);
            let each = mesh.triangle_count() as f32 / LENGTH;
            assert!(each < 200.0, "{kind:?}: {each}");
        }
    }

    #[test]
    fn a_break_leaves_a_hole_with_two_open_ends() {
        let mut pipes = pipes();
        pipes.lengths.iter_mut().for_each(|l| l.bare = true);
        let whole = pipes.mesh().indices.len();
        pipes.burst(0, Vec3::new(-3.75, -1.4, 0.0));
        let mesh = pipes.mesh();
        assert!(mesh.indices.len() > whole, "jagged ends");
        let middle = |v: &&mole_art::mesh::Vertex| (v.pos[0] + 3.75).abs() < 0.01;
        assert_eq!(mesh.vertices.iter().filter(middle).count(), 0);
        // Close to a joint too, both ends are open.
        for x in [-3.0, -3.29, -3.31, -3.45] {
            pipes.burst(0, Vec3::new(x, -1.4, 0.0));
            assert!(pipes.mesh().indices.len() > whole, "{x}");
        }
        pipes.burst(7, Vec3::ZERO);
    }
}
