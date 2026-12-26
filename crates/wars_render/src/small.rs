//! The small shapes of one house that only fast PCs draw. A PC gets them after the fight has begun
//! and only once it draws them, so nobody waits for them.

use glam::Vec3;
use wars_art::ao::Baker;
use wars_art::home::{Coat, Home};
use wars_art::mesh::Mesh;

use crate::dress::{self, Piece};
use crate::fine::{Maker, Walls};
use crate::gl::Model;
use crate::renderer::Place;
use crate::torn::Torn;
use crate::trim::{Crowd, Openings, Standing};
use crate::zones::Zones;

/// So many pieces get torn edges in one frame, and so many corners their shade. Each takes about 5 ms.
const PIECES: usize = 90;
const CORNERS: usize = 6000;

/// The pieces of a house and what one can find out about them.
pub struct Plan {
    pub pieces: Vec<Piece>,
    pub standing: Vec<Standing>,
    pub openings: Openings,
}

/// The next thing to do.
#[derive(Default)]
enum Stage {
    #[default]
    Done,
    Plan(Vec<Piece>),
    Shapes(Box<Plan>, Maker, Mesh),
    Shade(Box<Plan>, Mesh),
    Tear(Box<Plan>),
}

#[derive(Default)]
pub struct Small {
    stage: Stage,
    /// The shade of the plain house.
    baker: Option<Box<Baker>>,
    /// What lies on whole walls and roofs.
    pub fine: Option<(Model, Zones)>,
    /// How far that has grown, from 0 to 1.
    pub grown: f32,
    /// What sticks out where the house broke.
    pub torn: Option<Model>,
    edges: Torn,
}

impl Small {
    /// Up to `most` triangles of torn edges show at once.
    pub fn new(pieces: Vec<Piece>, baker: Option<Box<Baker>>, most: usize) -> Self {
        Self {
            stage: Stage::Plan(pieces),
            baker,
            edges: Torn::new(most),
            ..Self::default()
        }
    }

    /// Does the next part, some milliseconds of work. `close` says that the player walks around this
    /// house. Returns whether there was anything left to do.
    pub fn step(&mut self, gl: &glow::Context, home: &Home, close: bool) -> Result<bool, String> {
        self.stage = match std::mem::take(&mut self.stage) {
            Stage::Done => return Ok(false),
            Stage::Plan(pieces) => {
                let plan = Plan {
                    standing: Standing::all(&pieces),
                    openings: Openings::find(&pieces),
                    pieces,
                };
                Stage::Shapes(Box::new(plan), Maker::default(), Mesh::new())
            }
            Stage::Shapes(plan, mut maker, mut mesh) => {
                let walls = Walls {
                    pieces: &plan.pieces,
                    openings: &plan.openings,
                    all: &plan.standing,
                    crowd: &Crowd::new(&plan.standing),
                    home,
                };
                let plain = [Coat::default()];
                let coats = if home.coats.is_empty() {
                    &plain[..]
                } else {
                    &home.coats
                };
                let more = maker.step(
                    &walls,
                    |at: Vec3| *dress::coat(coats, at),
                    close,
                    |number, bit: &Mesh| {
                        let from = mesh.vertices.len();
                        mesh.append(bit);
                        dress::set_number(&mut mesh, from, number);
                    },
                );
                if more {
                    Stage::Shapes(plan, maker, mesh)
                } else {
                    Stage::Shade(plan, mesh)
                }
            }
            Stage::Shade(plan, mut mesh) => {
                let more = |b: &mut Box<Baker>| b.bake(&mut mesh, CORNERS);
                if self.baker.as_mut().is_some_and(more) {
                    Stage::Shade(plan, mesh)
                } else {
                    self.baker = None;
                    if let Some(crook) = &home.crook {
                        crook.bend(&mut mesh);
                    }
                    let zones = Zones::only(&mut mesh);
                    self.fine = Some((Model::new(gl, &mesh)?, zones));
                    Stage::Tear(plan)
                }
            }
            Stage::Tear(plan) => {
                if self.edges.step(&plan, home, PIECES) {
                    Stage::Tear(plan)
                } else {
                    let mut model = Model::new(gl, &self.edges.mesh)?;
                    model.set_indices(gl, &[]);
                    // They are on the graphics card now.
                    self.edges.mesh.vertices = Vec::new();
                    self.torn = Some(model);
                    Stage::Done
                }
            }
        };
        Ok(true)
    }

    /// Shows the edges of the pieces that have lost a neighbour. `rest` are the places in the whole
    /// house.
    pub fn tear(&mut self, gl: &glow::Context, places: &[Place], rest: impl Fn(usize) -> Vec3) {
        if let Some(model) = &mut self.torn
            && let Some(indices) = self.edges.shown(places, rest)
        {
            model.set_indices(gl, &indices);
        }
    }

    pub fn free(self, gl: &glow::Context) {
        let fine = self.fine.map(|(model, _)| model);
        for model in fine.into_iter().chain(self.torn) {
            model.free(gl);
        }
    }
}
