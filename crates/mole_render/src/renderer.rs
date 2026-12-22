//! What is drawn, and in which order.

use glam::camera::rh::{proj::opengl, view};
use glam::{EulerRot, Mat4, Quat, Vec3};
use mole_art::characters::{self, Action, Character, Kind};
use mole_art::effects::{Burst, Effects};
use mole_art::garden::{self, Turf};
use mole_art::mesh::Mesh;
use mole_art::shader::{self, MAX_JOINTS, Mood, Placing};
use mole_art::{ao, palette};

use crate::dress::{self, Piece, SoilVertex};
use crate::gl::{Fixed, Model, Pending, Poses, Program, floats};
use crate::ground::Ground;

/// Height of the picture as an angle.
const FIELD_OF_VIEW: f32 = 1.2;
/// The mole's paws have their own, because a wide view would stretch them.
const PAWS_VIEW: f32 = 1.2;
const NEAR: f32 = 0.06;
const FAR: f32 = 130.0;
/// The pulse is drawn as a ring that fades over this distance.
const SONAR_REACH: f32 = 14.0;

/// Sizes that the garden around the house is built from.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Level {
    /// From the middle of the lawn to its edge, along x and z.
    pub half: (f32, f32),
    /// Footprint of the house: width, depth.
    pub house: (f32, f32),
}

/// Where a house piece is now.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Place {
    pub position: [f32; 3],
    /// x, y, z, w.
    pub rotation: [f32; 4],
    /// How cracked it looks, from 0 to 1.
    pub crack: f32,
}

/// A guard or resident.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Person {
    pub kind: Kind,
    pub action: Action,
    /// Since the action began.
    pub seconds: f32,
    /// Feet.
    pub position: [f32; 3],
    /// At 0 they face +Z, at a quarter turn (+PI / 2) they face +X.
    pub yaw: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sonar {
    pub from: [f32; 3],
    /// How far the pulse has travelled.
    pub radius: f32,
}

/// Everything that changes from one frame to the next.
#[derive(Clone, Copy, Debug)]
pub struct Frame<'a> {
    /// In pixels.
    pub size: (u32, u32),
    pub eye: [f32; 3],
    /// 0 looks along -Z. A positive yaw turns right.
    pub yaw: f32,
    /// A positive pitch looks up.
    pub pitch: f32,
    /// Seconds since the last frame. Moves dust and paws.
    pub dt: f32,
    /// 0 rests the paws, 1 digs at full strength.
    pub dig: f32,
    /// In the order of [`Renderer::set_pieces`]. Pieces that did not move cost very little. Empty
    /// keeps the last places.
    pub places: &'a [Place],
    pub people: &'a [Person],
    pub sonar: Option<Sonar>,
}

impl Default for Frame<'_> {
    fn default() -> Self {
        Self {
            size: (1, 1),
            eye: [0.0, 1.0, 0.0],
            yaw: 0.0,
            pitch: 0.0,
            dt: 0.0,
            dig: 0.0,
            places: &[],
            people: &[],
            sonar: None,
        }
    }
}

/// What the last frame cost.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Stats {
    pub draws: u32,
    pub triangles: u32,
}

impl Stats {
    fn add(&mut self, (draws, triangles): (u32, u32)) {
        self.draws += draws;
        self.triangles += triangles;
    }
}

/// The programs that the first frame can do without.
struct Later {
    shadow: Program,
    piece: Program,
    piece_shadow: Program,
    sprite: Program,
}

struct House {
    model: Model,
    poses: Poses,
    /// Resting places, which the model's vertices already contain.
    rest: Vec<(Vec3, Quat)>,
    texels: Vec<f32>,
}

/// Work that is spread over the frames after the first one.
enum Stage {
    Compile,
    Link(Vec<Pending>),
    Paws,
    Ready,
}

pub struct Renderer {
    gl: glow::Context,
    fixed: Fixed,
    solid: Program,
    sky: Program,
    later: Option<Later>,
    stage: Stage,
    level: Level,
    turf: Option<Turf>,
    /// Built by [`Self::frame`] once the first picture is on the screen.
    garden: Option<Model>,
    garden_due: bool,
    ground: Ground,
    house: Option<House>,
    cast: Vec<(Character, Model)>,
    paws: Option<(Character, Model)>,
    effects: Effects,
    /// Seconds, for the idle movement of the paws.
    clock: f32,
    /// Seconds of digging, so that a scoop goes on where it stopped.
    dig_clock: f32,
    dig: f32,
    shadows_due: bool,
    shadow_view: Mat4,
    stats: Stats,
}

impl Renderer {
    /// Prepares to draw soil and sky. The rest compiles during the first frames.
    ///
    /// # Errors
    /// If the graphics driver refuses a shader or is out of memory.
    pub fn new(gl: glow::Context) -> Result<Self, String> {
        let solid = Program::start(
            &gl,
            &shader::solid_vertex(Placing::Joints),
            shader::SOLID_FRAGMENT,
        )?;
        let sky = Program::start(&gl, shader::SKY_VERTEX, shader::SKY_FRAGMENT)?;
        Ok(Self {
            fixed: Fixed::new(&gl)?,
            ground: Ground::new(&gl)?,
            solid: solid.finish(&gl)?,
            sky: sky.finish(&gl)?,
            gl,
            later: None,
            stage: Stage::Compile,
            level: Level {
                half: (12.0, 12.0),
                house: (0.0, 0.0),
            },
            turf: None,
            garden: None,
            garden_due: false,
            house: None,
            cast: Vec::new(),
            paws: None,
            effects: Effects::default(),
            clock: 0.0,
            dig_clock: 0.0,
            dig: 0.0,
            shadows_due: true,
            shadow_view: Mat4::IDENTITY,
            stats: Stats::default(),
        })
    }

    /// Starts a level: removes the old soil, house and garden. Call it before the setters below.
    pub fn set_level(&mut self, level: Level) {
        self.ground.clear();
        if let Some(garden) = self.garden.take() {
            garden.free(&self.gl);
        }
        self.remove_house();
        self.level = level;
        self.turf = Some(Turf::new(level.half, level.house));
        self.garden_due = true;
        self.effects = Effects::default();
        self.shadows_due = true;
    }

    /// Sets or replaces one chunk of soil. No triangles removes it.
    ///
    /// # Errors
    /// If the graphics card is out of memory.
    pub fn set_soil(
        &mut self,
        chunk: usize,
        vertices: &[SoilVertex],
        indices: &[u32],
    ) -> Result<(), String> {
        self.shadows_due = true;
        let mesh = dress::soil(vertices, indices, self.turf.as_ref());
        self.ground.set(&self.gl, chunk, &mesh)
    }

    /// Loads the pieces of a house, standing where they rest. Any number draws in one call, up to
    /// 65,535.
    ///
    /// # Errors
    /// If the graphics card is out of memory.
    pub fn set_pieces(&mut self, pieces: &[Piece]) -> Result<(), String> {
        self.remove_house();
        self.shadows_due = true;
        if pieces.is_empty() {
            return Ok(());
        }
        let mut mesh = dress::pieces(pieces);
        ao::bake(&mut mesh, 0.25, 1.2, 0.55);
        let poses = Poses::new(&self.gl, pieces.len())?;
        let mut house = House {
            model: Model::new(&self.gl, &mesh)?,
            texels: vec![0.0; poses.len()],
            poses,
            rest: pieces
                .iter()
                .map(|p| (Vec3::from(p.position), Quat::from_array(p.rotation)))
                .collect(),
        };
        let standing: Vec<Place> = pieces
            .iter()
            .map(|p| Place {
                position: p.position,
                rotation: p.rotation,
                crack: 0.0,
            })
            .collect();
        house.move_to(&self.gl, &standing);
        self.house = Some(house);
        Ok(())
    }

    /// Makes dust, chips, sparks or water at a point, thrown along `direction`.
    pub fn burst(&mut self, what: Burst, at: [f32; 3], direction: [f32; 3]) {
        self.effects.burst(what, at.into(), direction.into());
    }

    #[must_use]
    pub fn stats(&self) -> Stats {
        self.stats
    }

    /// Whether everything has loaded. Until then a frame may lack shadows, garden or house.
    #[must_use]
    pub fn ready(&self) -> bool {
        matches!(self.stage, Stage::Ready) && !self.garden_due
    }

    /// Draws one picture into the current framebuffer.
    ///
    /// # Errors
    /// If the graphics driver refuses a shader or is out of memory.
    pub fn frame(&mut self, frame: &Frame) -> Result<(), String> {
        self.stats = Stats::default();
        self.clock += frame.dt;
        self.effects.update(frame.dt);
        if let Some(house) = &mut self.house
            && !frame.places.is_empty()
        {
            self.shadows_due |= house.move_to(&self.gl, frame.places);
        }
        for person in frame.people {
            self.invite(person.kind)?;
        }
        if self.later.is_some() && (self.shadows_due || !frame.people.is_empty()) {
            self.draw_shadows(frame.people);
            self.shadows_due = false;
        }
        self.draw_picture(frame);
        // Prepare the next part only now, so that this picture did not wait for it.
        self.prepare()
    }

    fn remove_house(&mut self) {
        if let Some(house) = self.house.take() {
            house.model.free(&self.gl);
            house.poses.free(&self.gl);
        }
    }

    /// One step of the loading work.
    fn prepare(&mut self) -> Result<(), String> {
        let gl = &self.gl;
        self.stage = match std::mem::replace(&mut self.stage, Stage::Ready) {
            Stage::Compile => {
                let shadow =
                    |p| Program::start(gl, &shader::shadow_vertex(p), shader::SHADOW_FRAGMENT);
                Stage::Link(vec![
                    shadow(Placing::Joints)?,
                    Program::start(
                        gl,
                        &shader::solid_vertex(Placing::Pieces),
                        shader::SOLID_FRAGMENT,
                    )?,
                    shadow(Placing::Pieces)?,
                    Program::start(gl, shader::SPRITE_VERTEX, shader::SPRITE_FRAGMENT)?,
                ])
            }
            Stage::Link(pending) => {
                let done: Vec<Program> = pending
                    .into_iter()
                    .map(|p| p.finish(gl))
                    .collect::<Result<_, _>>()?;
                let [shadow, piece, piece_shadow, sprite] =
                    done.try_into().map_err(|_| "a shader is missing")?;
                self.later = Some(Later {
                    shadow,
                    piece,
                    piece_shadow,
                    sprite,
                });
                Stage::Paws
            }
            Stage::Paws => {
                let paws = characters::build(Kind::MolePaws);
                let model = Model::new(gl, &paws.mesh)?;
                self.paws = Some((paws, model));
                Stage::Ready
            }
            Stage::Ready if self.garden_due => {
                let mut mesh: Mesh = garden::surroundings(self.level.half, self.level.house);
                ao::bake(&mut mesh, 0.25, 1.2, 0.7);
                self.garden = Some(Model::new(gl, &mesh)?);
                self.garden_due = false;
                self.shadows_due = true;
                Stage::Ready
            }
            Stage::Ready => Stage::Ready,
        };
        Ok(())
    }

    fn invite(&mut self, kind: Kind) -> Result<(), String> {
        if !self.cast.iter().any(|(c, _)| c.kind == kind) {
            let character = characters::build(kind);
            let model = Model::new(&self.gl, &character.mesh)?;
            self.cast.push((character, model));
        }
        Ok(())
    }

    fn draw_shadows(&mut self, people: &[Person]) {
        let Some(later) = &self.later else { return };
        let gl = &self.gl;
        let sun = Mood::garden().sun_dir;
        // The house and its fall matter most, so the map covers them and not the far hedges.
        let radius = (self.level.house.0.max(self.level.house.1) * 0.5 + 6.0)
            .min(self.level.half.0.max(self.level.half.1));
        let middle = Vec3::Y * 1.0;
        let look = view::look_at_mat4(middle + sun * radius * 2.0, middle, Vec3::Y);
        self.shadow_view =
            opengl::orthographic(-radius, radius, -radius, radius, 0.1, radius * 4.0) * look;
        let matrix = self.shadow_view.to_cols_array();
        self.fixed.begin_shadows(gl);
        later.shadow.bind(gl, &[]);
        later.shadow.set(gl, "u_shadow_proj", &matrix);
        later
            .shadow
            .set(gl, "u_joints", floats(&[Mat4::IDENTITY; MAX_JOINTS]));
        self.stats.add(self.ground.draw(gl, &self.shadow_view));
        if let Some(garden) = &self.garden {
            count(&mut self.stats, garden).draw(gl);
        }
        for (joints, model) in posed(&self.cast, people) {
            later.shadow.set(gl, "u_joints", floats(&joints));
            count(&mut self.stats, model).draw(gl);
        }
        if let Some(house) = &self.house {
            later.piece_shadow.bind(gl, &[("u_poses", 2)]);
            later.piece_shadow.set(gl, "u_shadow_proj", &matrix);
            count(&mut self.stats, &house.model).draw(gl);
        }
        self.fixed.end_shadows(gl);
    }

    fn draw_picture(&mut self, frame: &Frame) {
        let gl = &self.gl;
        let eye = Vec3::from(frame.eye);
        let turn = Quat::from_euler(EulerRot::YXZ, -frame.yaw, frame.pitch, 0.0);
        let forward = turn * Vec3::NEG_Z;
        let aspect = frame.size.0 as f32 / frame.size.1.max(1) as f32;
        let look = view::look_to_mat4(eye, forward, turn * Vec3::Y);
        let camera = opengl::perspective(FIELD_OF_VIEW, aspect, NEAR, FAR) * look;

        // The eye decides on fog and lamp; each surface decides on its own daylight.
        let under = ((-0.25 - eye.y) / 0.9).clamp(0.0, 1.0);
        let (garden, tunnel) = (Mood::garden(), Mood::tunnel());
        let mood = Mood {
            fog: garden.mix(tunnel, under).fog,
            lamp: garden.mix(tunnel, under.max(0.25)).lamp,
            ..garden
        };
        let deep = tunnel.sky;
        let (ring, ring_color) = sonar_ring(frame.sonar);

        let light = |p: &Program| {
            let samplers = [("u_pattern", 0), ("u_shadow", 1), ("u_poses", 2)];
            p.bind(gl, &samplers);
            p.set(gl, "u_view_proj", &camera.to_cols_array());
            p.set(gl, "u_shadow_proj", &self.shadow_view.to_cols_array());
            p.set(gl, "u_eye", &eye.to_array());
            p.set(gl, "u_sun_dir", &mood.sun_dir.to_array());
            p.set(gl, "u_sun", &mood.sun);
            p.set(gl, "u_sky", &mood.sky);
            p.set(gl, "u_ground", &mood.ground);
            p.set(gl, "u_fog", &mood.fog);
            p.set(gl, "u_lamp_dir", &forward.to_array());
            p.set(gl, "u_lamp", &mood.lamp);
            p.set(gl, "u_deep", &[deep[0], deep[1], deep[2], 1.0]);
            p.set(gl, "u_sonar", &ring);
            p.set(gl, "u_sonar_color", &ring_color);
        };

        self.fixed
            .begin_picture(gl, frame.size, [0, 1, 2].map(|i| mood.fog[i].sqrt()));
        if let (Some(house), Some(later)) = (&self.house, &self.later) {
            light(&later.piece);
            count(&mut self.stats, &house.model).draw(gl);
        }
        light(&self.solid);
        self.solid
            .set(gl, "u_joints", floats(&[Mat4::IDENTITY; MAX_JOINTS]));
        self.stats.add(self.ground.draw(gl, &camera));
        if let Some(garden) = &self.garden {
            count(&mut self.stats, garden).draw(gl);
        }
        for (joints, model) in posed(&self.cast, frame.people) {
            self.solid.set(gl, "u_joints", floats(&joints));
            count(&mut self.stats, model).draw(gl);
        }

        self.sky.bind(gl, &[]);
        self.sky
            .set(gl, "u_inverse_view_proj", &camera.inverse().to_cols_array());
        self.sky.set(gl, "u_sun_dir", &mood.sun_dir.to_array());
        self.sky.set(gl, "u_top", &palette::SKY_TOP.linear());
        self.sky
            .set(gl, "u_horizon", &palette::SKY_HORIZON.linear());
        self.fixed.draw_sky(gl);
        self.stats.draws += 1;

        let sprites = self.effects.sprites(eye);
        if let (Some(later), false) = (&self.later, sprites.is_empty()) {
            let [day, night] = [garden, tunnel].map(|m| {
                Vec3::from(m.sun) * 0.7
                    + Vec3::from(m.sky)
                    + Vec3::new(m.lamp[0], m.lamp[1], m.lamp[2]) * 0.25
            });
            later.sprite.bind(gl, &[("u_pattern", 0)]);
            later.sprite.set(gl, "u_view_proj", &camera.to_cols_array());
            later
                .sprite
                .set(gl, "u_right", &(turn * Vec3::X).to_array());
            later.sprite.set(gl, "u_up", &(turn * Vec3::Y).to_array());
            later
                .sprite
                .set(gl, "u_light", &day.lerp(night, under).to_array());
            self.fixed.draw_sprites(gl, sprites);
            self.stats.draws += 1;
        }

        // Paws last and on top, so that they never sink into a tunnel wall.
        self.dig += (frame.dig.clamp(0.0, 1.0) - self.dig) * (frame.dt * 12.0).min(1.0);
        self.dig_clock += frame.dt * self.dig;
        if let Some((paws, model)) = &self.paws {
            let hands = opengl::perspective(PAWS_VIEW, aspect, NEAR, FAR) * look;
            // Resting paws stay low, out of the way of the view.
            let low = Vec3::new(0.0, -0.13, 0.05) * (1.0 - self.dig);
            let place = look.inverse() * Mat4::from_translation(low);
            let rest = paws.pose(Action::Idle, self.clock, place);
            let work = paws.pose(Action::Work, self.dig_clock, place);
            let joints: [Mat4; MAX_JOINTS] =
                std::array::from_fn(|i| rest[i] + (work[i] - rest[i]) * self.dig);
            self.fixed.begin_paws(gl);
            light(&self.solid);
            self.solid.set(gl, "u_view_proj", &hands.to_cols_array());
            self.solid.set(gl, "u_joints", floats(&joints));
            count(&mut self.stats, model).draw(gl);
        }
    }
}

impl House {
    /// Returns whether a piece moved. More cracks alone do not count.
    fn move_to(&mut self, gl: &glow::Context, places: &[Place]) -> bool {
        let (mut moved, mut changed) = (false, false);
        for ((place, (at, turn)), out) in places
            .iter()
            .zip(&self.rest)
            .zip(self.texels.chunks_exact_mut(8))
        {
            // The vertices are in the resting place already, so take that back out.
            let rotation = Quat::from_array(place.rotation) * turn.conjugate();
            let shift = Vec3::from(place.position) - rotation * *at;
            let [x, y, z] = shift.to_array();
            let [i, j, k, w] = rotation.to_array();
            let new = [x, y, z, place.crack, i, j, k, w];
            moved |= new[..3] != out[..3] || new[4..] != out[4..];
            changed |= new != out;
            out.copy_from_slice(&new);
        }
        if changed {
            self.poses.write(gl, &self.texels);
        }
        moved
    }
}

fn count<'a>(stats: &mut Stats, model: &'a Model) -> &'a Model {
    stats.draws += 1;
    stats.triangles += model.triangles();
    model
}

fn posed<'a>(
    cast: &'a [(Character, Model)],
    people: &'a [Person],
) -> impl Iterator<Item = ([Mat4; MAX_JOINTS], &'a Model)> {
    people.iter().filter_map(|p| {
        let (character, model) = cast.iter().find(|(c, _)| c.kind == p.kind)?;
        let place =
            Mat4::from_rotation_translation(Quat::from_rotation_y(p.yaw), p.position.into());
        Some((character.pose(p.action, p.seconds, place), model))
    })
}

/// Uniforms for the pulse: centre and radius, then colour.
fn sonar_ring(sonar: Option<Sonar>) -> ([f32; 4], [f32; 3]) {
    let Some(s) = sonar else {
        return ([0.0, -999.0, 0.0, 0.0], [0.0; 3]);
    };
    let strength = 1.4 * (1.0 - s.radius / SONAR_REACH).max(0.0);
    let [x, y, z] = s.from;
    let color = palette::SONAR.linear().map(|c| c * strength);
    ([x, y, z, s.radius], color)
}
