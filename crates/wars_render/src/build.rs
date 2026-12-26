//! Works out the model of a house in short parts, so that a page can answer the player in between.
//! It does not touch the graphics card.

use glam::{Quat, Vec3};
use wars_art::ao::Baker;
use wars_art::home::Home;

use crate::dress::{self, Dressed, Piece};
use crate::gl::ball;
use crate::renderer::{Site, VERTICES_AT_ONCE};
use crate::rooms;
use crate::torn::Torn;
use crate::zones::Zones;

/// A house that is being built. The last call of [`Self::step`] completes all fields.
#[derive(Default)]
pub struct Build {
    /// In the space of the house.
    pub pieces: Vec<Piece>,
    /// Where each of them rests on the plot.
    pub places: Vec<Vec3>,
    pub dressed: Dressed,
    /// Middle and radius of a ball around the house, in its own space.
    pub ball: (Vec3, f32),
    /// Where the small shapes are, see [`crate::fine`].
    pub fine: Zones,
    /// What shows where the house breaks.
    pub torn: Torn,
    /// The player walks around this house.
    close: bool,
    stage: Stage,
}

/// The next thing to do.
#[derive(Default)]
enum Stage {
    #[default]
    Dress,
    Shade(Box<Baker>),
    Bend,
    Tear,
    Copy,
}

impl Build {
    /// `pieces` stand on the plot.
    pub fn new(site: &Site, mut pieces: Vec<Piece>) -> Self {
        let turn = site.turn();
        let places = pieces.iter().map(|p| p.position.into()).collect();
        for p in &mut pieces {
            p.position = site.inside(p.position.into()).to_array();
            p.rotation = (turn.conjugate() * Quat::from_array(p.rotation)).to_array();
        }
        Self {
            pieces,
            places,
            close: site.middle > 0.0,
            ..Self::default()
        }
    }

    /// Does the next part. Returns whether there is more to do.
    pub fn step(&mut self, home: &Home) -> bool {
        let mesh = &mut self.dressed.mesh;
        self.stage = match std::mem::take(&mut self.stage) {
            Stage::Dress => {
                self.dressed = dress::pieces(&self.pieces, home, self.close);
                Stage::Shade(Box::new(Baker::new(&self.dressed.mesh, 0.25, 1.2, 0.55)))
            }
            Stage::Shade(mut baker) => {
                if baker.bake(mesh, VERTICES_AT_ONCE) {
                    Stage::Shade(baker)
                } else {
                    Stage::Bend
                }
            }
            Stage::Bend => {
                // Walls have few corners, so full shading would lie on them in large blots.
                for &i in &self.dressed.inner {
                    let shade = &mut mesh.vertices[i as usize].color[3];
                    *shade = 255 - (255 - *shade) / 3;
                }
                if let Some(crook) = &home.crook {
                    crook.bend(mesh);
                }
                self.ball = ball(mesh);
                self.fine = Zones::part(mesh, self.dressed.fine.clone());
                Stage::Tear
            }
            Stage::Tear => {
                if home.age > 0.0 {
                    self.torn = Torn::new(&self.pieces, home);
                }
                Stage::Copy
            }
            Stage::Copy => {
                rooms::add(mesh, &mut self.dressed.rooms);
                return false;
            }
        };
        true
    }
}
