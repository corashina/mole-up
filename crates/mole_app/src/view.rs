//! Hands the state of a level to the renderer. It knows nothing about the browser.

use mole_feel::{Paws, Sway};
use mole_levels::{House, PartKind, UtilityKind};
use mole_render::{
    Charge, Cloud, CloudKind, Frame, Level as Garden, Person, Piece, PieceKind, PieceMaterial,
    PieceVertex, Pipe, Place, Renderer, Service, Soil, SoilVertex, Trap,
};
use mole_sim::{Flood, Pose, SoilMesh, Vector};

use crate::{Level, career};

/// Digging changes a few chunks at a time. The rest wait for the next frame.
const CHUNKS_PER_FRAME: usize = 4;
/// While a level loads, the page looks at the time after this many.
const CHUNKS_PER_LOAD: usize = 32;
/// Strength of the water from a burst pipe. The mole digs in it, so it must see the soil.
const CLEAR_WATER: f32 = 0.3;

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
    charges: Vec<Charge>,
    clouds: Vec<Cloud>,
    soils: Vec<Soil>,
    /// The house whose model the renderer has, by its id.
    house: Option<String>,
    house_due: bool,
    /// Which pipes and cables are shown broken.
    broken: Vec<bool>,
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
            charges: Vec::new(),
            clouds: Vec::new(),
            soils: Vec::new(),
            house: None,
            house_due: false,
            broken: Vec::new(),
        })
    }

    /// Starts to show a new level. [`View::load_next`] does the work.
    pub fn load(&mut self, house: &House, level: &Level) {
        self.soils = level.dust().soils().to_vec();
        if self.house.as_ref() == Some(&house.id) {
            self.renderer.restart();
            self.lay_pipes(house);
            return;
        }
        self.house = Some(house.id.clone());
        self.house_due = true;
        let [plot_x, plot_z] = house.ground.plot;
        let [[west, north], _, [east, south], _] = career::outline(house);
        self.renderer.set_level(Garden {
            half: (plot_x / 2.0, plot_z / 2.0),
            // The garden leaves room for a house around the middle.
            house: (2.0 * east.max(-west), 2.0 * south.max(-north)),
            home: mole_homes::home(house),
        });
        self.lay_pipes(house);
    }

    fn lay_pipes(&mut self, house: &House) {
        let pipes: Vec<Pipe> = house
            .utilities
            .iter()
            .map(|utility| Pipe {
                kind: match utility.kind {
                    UtilityKind::WaterPipe => Service::Water,
                    UtilityKind::PowerCable => Service::PowerCable,
                },
                path: &utility.path,
            })
            .collect();
        self.renderer.set_pipes(&pipes);
        self.broken = vec![false; pipes.len()];
    }

    /// Loads the next part of a level: some of the soil, or the house. Returns whether there was
    /// anything left to load. The garden comes by itself, in the first pictures.
    ///
    /// # Errors
    /// If the graphics card is out of memory.
    pub fn load_next(&mut self, level: &mut Level) -> Result<bool, String> {
        if self.draw_soil(level, CHUNKS_PER_LOAD)? > 0 {
            return Ok(true);
        }
        if std::mem::take(&mut self.house_due) {
            self.load_house(level)?;
            return Ok(true);
        }
        Ok(false)
    }

    fn load_house(&mut self, level: &Level) -> Result<(), String> {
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

    /// Returns how many chunks it drew.
    fn draw_soil(&mut self, level: &mut Level, limit: usize) -> Result<usize, String> {
        let chunks = level.take_changed_chunks(limit);
        for &chunk in &chunks {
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
        Ok(chunks.len())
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
        // Residents first: their number never changes, but guards can join later.
        self.people.extend(level.residents().people(blend));
        self.people.extend(guards.people(blend));
        self.traps.clear();
        self.traps.extend(guards.traps());
        self.charges.clear();
        self.charges.extend(level.gear().charges());
        self.clouds.clear();
        self.clouds.extend(guards.clouds());
        let sim = level.sim();
        self.clouds.extend(sim.floods().iter().map(water));
        for (i, (utility, broken)) in sim.utilities().iter().zip(&mut self.broken).enumerate() {
            if let (Some(at), false) = (utility.broken_at, *broken) {
                self.renderer.break_pipe(i, at.to_array());
                *broken = true;
            }
        }
        self.places.clear();
        self.places.extend((0..sim.pieces().len()).map(|piece| {
            place(
                sim.piece_pose_between(piece, blend),
                sim.piece_cracks(piece),
            )
        }));
        for (piece, pose) in level.residents().open_doors(sim, blend) {
            self.places[piece] = place(pose, sim.piece_cracks(piece));
        }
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
            charges: &self.charges,
            clouds: &self.clouds,
            sonar: level.gear().pulse(),
            blackout: sim.blackout() > 0.0,
        })
    }

    /// Whether everything has loaded. Until then the picture may lack shadows, garden or house.
    #[must_use]
    pub fn ready(&self) -> bool {
        self.renderer.ready()
    }
}

/// Water from a burst pipe. It thins out in its last second.
fn water(flood: &Flood) -> Cloud {
    Cloud {
        kind: CloudKind::Water,
        position: flood.at.to_array(),
        radius: flood.radius,
        strength: flood.left.clamp(0.0, 1.0) * CLEAR_WATER,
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
