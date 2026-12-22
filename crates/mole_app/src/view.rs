//! Hands the state of a level to the renderer. It knows nothing about the browser.

use mole_levels::{House, PartKind};
use mole_render::{
    Frame, Level as Garden, Piece, PieceKind, PieceMaterial, PieceVertex, Place, Renderer, Soil,
    SoilVertex,
};
use mole_sim::{Pose, Sim, SoilMesh};

use crate::{Level, career};

/// Digging changes a few chunks at a time. The rest wait for the next frame.
const CHUNKS_PER_FRAME: usize = 4;

/// Where the picture is taken from.
#[derive(Clone, Copy, Debug)]
pub struct Camera {
    pub eye: [f32; 3],
    pub yaw: f32,
    pub pitch: f32,
}

pub struct View {
    renderer: Renderer,
    /// Kept between frames, to save memory work.
    mesh: SoilMesh,
    vertices: Vec<SoilVertex>,
    places: Vec<Place>,
    soils: Vec<Soil>,
    was_moving: bool,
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
            soils: Vec::new(),
            was_moving: false,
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
            half: plot_x.max(plot_z) / 2.0,
            // The garden leaves room for a house around the middle.
            house: (2.0 * east.max(-west), 2.0 * south.max(-north)),
        });
        self.soils = level.soils().collect();
        self.was_moving = false;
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
                let Place { position, rotation } = place(piece.slab.pose);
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

    /// Draws one picture. `dig` moves the paws, from 0 to 1.
    ///
    /// # Errors
    /// If the graphics driver refuses a shader or is out of memory.
    pub fn frame(
        &mut self,
        level: &mut Level,
        camera: Camera,
        size: (u32, u32),
        dt: f32,
        dig: f32,
    ) -> Result<(), String> {
        self.draw_soil(level, CHUNKS_PER_FRAME)?;
        for (burst, at, direction) in level.take_dust() {
            self.renderer.burst(burst, at, direction);
        }
        // One more time after the last movement, for the places where the pieces came to rest.
        let moving = level.sim().moving_bodies() > 0;
        self.places.clear();
        if moving || self.was_moving {
            let sim: &Sim = level.sim();
            self.places
                .extend((0..sim.pieces().len()).map(|piece| place(sim.piece_pose(piece))));
        }
        self.was_moving = moving;
        self.renderer.frame(&Frame {
            size,
            eye: camera.eye,
            yaw: camera.yaw,
            pitch: camera.pitch,
            dt,
            dig,
            places: &self.places,
            ..Frame::default()
        })
    }

    /// Whether everything has loaded. Until then the picture may lack shadows, garden or house.
    #[must_use]
    pub fn ready(&self) -> bool {
        self.renderer.ready()
    }
}

fn place(pose: Pose) -> Place {
    Place {
        position: pose.translation.to_array(),
        rotation: pose.rotation.to_array(),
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
