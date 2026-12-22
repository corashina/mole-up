//! Hands the state of a level to the renderer. It knows nothing about the browser.

use mole_feel::{Paws, Sway};
use mole_levels::{House, PartKind};
use mole_render::{
    Cloud, Frame, Level as Garden, Person, Piece, PieceKind, PieceMaterial, PieceVertex, Place,
    Renderer, Soil, SoilVertex, Trap,
};
use mole_sim::{Pose, SoilMesh, Vector};

use crate::{Level, career};

/// Digging changes a few chunks at a time. The rest wait for the next frame.
const CHUNKS_PER_FRAME: usize = 4;

/// What a picture needs to know besides the level.
#[derive(Clone, Copy, Debug)]
pub struct Moment {
    /// Size of the picture in pixels.
    pub size: (u32, u32),
    /// Yaw and pitch of the player's view.
    pub look: [f32; 2],
    /// How far the next step of the simulation is, from 0 to 1. Without it everything would stutter
    /// on a screen that is faster than the simulation.
    pub blend: f32,
    /// Seconds in the world since the last picture.
    pub seconds: f32,
    pub sway: Sway,
    pub paws: Paws,
}

impl Moment {
    /// The eye with the small movements of the camera.
    fn eye(&self, eye: Vector) -> Vector {
        let (sin, cos) = self.look[0].sin_cos();
        let (rise, level) = self.look[1].sin_cos();
        let ahead = Vector::new(sin * level, rise, -cos * level);
        let right = Vector::new(cos, 0.0, sin);
        eye + ahead * self.sway.forward + right * self.sway.right + Vector::Y * self.sway.up
    }
}

pub struct View {
    renderer: Renderer,
    /// Kept between frames, to save memory work.
    mesh: SoilMesh,
    vertices: Vec<SoilVertex>,
    places: Vec<Place>,
    people: Vec<Person>,
    traps: Vec<Trap>,
    clouds: Vec<Cloud>,
    soils: Vec<Soil>,
}

impl View {
    /// # Errors
    /// If the graphics driver refuses a shader.
    pub fn new(gl: glow::Context) -> Result<Self, String> {
        Ok(Self {
            renderer: Renderer::new(gl)?,
            mesh: SoilMesh::default(),
            vertices: Vec::new(),
            places: Vec::new(),
            people: Vec::new(),
            traps: Vec::new(),
            clouds: Vec::new(),
            soils: Vec::new(),
        })
    }

    /// Shows a new level.
    ///
    /// # Errors
    /// If the graphics card is out of memory.
    pub fn load(&mut self, house: &House, level: &mut Level) -> Result<(), String> {
        let [plot_x, plot_z] = house.ground.plot;
        let [[west, north], _, [east, south], _] = career::outline(house);
        self.renderer.set_level(Garden {
            half: (plot_x / 2.0, plot_z / 2.0),
            // The garden leaves room for a house around the middle.
            house: (2.0 * east.max(-west), 2.0 * south.max(-north)),
        });
        self.soils = level.dust().soils().to_vec();
        self.draw_soil(level, usize::MAX)?;

        let sim = level.sim();
        let materials: Vec<PieceMaterial> = sim.materials().map(material).collect();
        let corners: Vec<Vec<PieceVertex>> = sim
            .pieces()
            .iter()
            .map(|piece| {
                let corners = piece.slab.mesh();
                corners
                    .iter()
                    .map(|corner| PieceVertex {
                        position: corner.position.to_array(),
                        normal: corner.normal.to_array(),
                        edge: corner.edge,
                    })
                    .collect()
            })
            .collect();
        let most = corners.iter().map(Vec::len).max().unwrap_or(0);
        let indices: Vec<u32> = (0..most as u32).collect();
        let pieces: Vec<Piece> = sim
            .pieces()
            .iter()
            .zip(&corners)
            .map(|(piece, vertices)| {
                let Place {
                    position, rotation, ..
                } = place(piece.slab.pose, 0.0);
                Piece {
                    vertices,
                    indices: &indices[..vertices.len()],
                    position,
                    rotation,
                    material: materials[piece.material],
                    kind: kind(piece.kind),
                }
            })
            .collect();
        self.renderer.set_pieces(&pieces)
    }

    fn draw_soil(&mut self, level: &mut Level, limit: usize) -> Result<(), String> {
        for chunk in level.take_changed_chunks(limit) {
            level.sim().soil().mesh_chunk(chunk, &mut self.mesh);
            self.vertices.clear();
            self.vertices
                .extend(self.mesh.corners.iter().map(|corner| SoilVertex {
                    position: corner.position.to_array(),
                    normal: corner.normal.to_array(),
                    soil: self.soils[usize::from(corner.kind)],
                }));
            self.renderer
                .set_soil(chunk, &self.vertices, &self.mesh.indices)?;
        }
        Ok(())
    }

    /// Loads the next part and draws an empty garden.
    ///
    /// # Errors
    /// If the graphics driver refuses a shader.
    pub fn prepare(&mut self, size: (u32, u32)) -> Result<(), String> {
        self.renderer.frame(&Frame {
            size,
            ..Frame::default()
        })
    }

    /// Draws one picture.
    ///
    /// # Errors
    /// If the graphics driver refuses a shader or is out of memory.
    pub fn frame(&mut self, level: &mut Level, moment: &Moment) -> Result<(), String> {
        let blend = moment.blend;
        self.draw_soil(level, CHUNKS_PER_FRAME)?;
        for (burst, at, direction) in level.dust_mut().take() {
            self.renderer.burst(burst, at, direction);
        }
        let guards = level.guards();
        self.people.clear();
        self.people.extend(guards.people(blend));
        self.traps.clear();
        self.traps.extend(guards.traps());
        self.clouds.clear();
        self.clouds.extend(guards.clouds());
        let sim = level.sim();
        self.places.clear();
        self.places.extend((0..sim.pieces().len()).map(|piece| {
            place(
                sim.piece_pose_between(piece, blend),
                sim.piece_cracks(piece),
            )
        }));
        self.renderer.frame(&Frame {
            size: moment.size,
            eye: moment.eye(sim.mole().eye_between(blend)).to_array(),
            yaw: moment.look[0] + moment.sway.yaw,
            pitch: moment.look[1] + moment.sway.pitch,
            dt: moment.seconds,
            dig: f32::from(u8::from(moment.paws.digging)),
            scoop: Some(moment.paws.scoop),
            walk: moment.paws.walking,
            stride: moment.paws.stride,
            places: &self.places,
            people: &self.people,
            traps: &self.traps,
            clouds: &self.clouds,
            ..Frame::default()
        })
    }

    /// Whether everything has loaded. Until then the picture may lack shadows, garden or house.
    #[must_use]
    pub fn ready(&self) -> bool {
        self.renderer.ready()
    }
}

fn place(pose: Pose, crack: f32) -> Place {
    Place {
        position: pose.translation.to_array(),
        rotation: pose.rotation.to_array(),
        crack,
    }
}

/// Names come from `mole_levels`. A test checks that this knows all of them.
fn material(name: &str) -> PieceMaterial {
    match name {
        "brick" => PieceMaterial::Brick,
        "stone" => PieceMaterial::Stone,
        "concrete" => PieceMaterial::Concrete,
        "glass" => PieceMaterial::Glass,
        "metal" => PieceMaterial::Metal,
        "roof_tile" => PieceMaterial::RoofTile,
        _ => PieceMaterial::Wood,
    }
}

fn kind(kind: PartKind) -> PieceKind {
    match kind {
        PartKind::Footing => PieceKind::Footing,
        PartKind::Post => PieceKind::Post,
        PartKind::Floor => PieceKind::Floor,
        PartKind::Wall => PieceKind::Wall,
        PartKind::Roof => PieceKind::Roof,
        PartKind::Chimney => PieceKind::Chimney,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_material_has_its_own_look() {
        let rules = mole_levels::campaign().expect("the levels load").rules;
        let mut seen: Vec<PieceMaterial> = Vec::new();
        for name in rules.materials.keys() {
            assert!(!seen.contains(&material(name)), "{name} looks like another");
            seen.push(material(name));
        }
    }
}
