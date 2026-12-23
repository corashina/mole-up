//! What is drawn, and in which order.

use glam::camera::rh::{proj::opengl, view};
use glam::{EulerRot, Mat4, Quat, Vec3};
use mole_art::characters::{self, Action, Character, Kind};
use mole_art::effects::{Burst, Effects};
use mole_art::garden::{self, Turf};
use mole_art::home::Home;
use mole_art::mesh::Mesh;
use mole_art::shader::{self, MAX_JOINTS, Mood, Placing};
use mole_art::{ao, charge, coarse, palette, trap};

use crate::cast::Cast;
use crate::dress::{self, Dressed, Piece, SoilVertex};
use crate::gl::{Fixed, Model, Pending, Poses, Program, ball_seen, floats};
use crate::ground::Ground;
use crate::pipes::{Pipe, Pipes};
use crate::props::Props;
use crate::shadows::Shadows;

/// Metres from which people are drawn with fewer triangles.
const DISTANT: f32 = 22.0;
/// In a crowd, everybody but the nearest few is drawn that way from nearer on.
const CROWD: usize = 2;
const CROWD_DISTANT: f32 = 7.0;
/// Height of the picture as an angle.
const FIELD_OF_VIEW: f32 = 1.2;
/// The mole's paws have their own, because a wide view would stretch them.
const PAWS_VIEW: f32 = 1.2;
const NEAR: f32 = 0.06;
const FAR: f32 = 130.0;
/// Pieces that settle by less than this keep their shadow (metres, or parts of a turn), because a
/// new shadow of the house costs as much as the house.
const STEADY: f32 = 0.004;
/// The pulse is drawn as a ring that fades over this distance: the reach of the best sonar.
const SONAR_REACH: f32 = 20.0;
/// Seconds between two sparks of a fuse.
const FUSE_SPARK: f32 = 0.05;

/// Sizes that the garden around the house is built from.
#[derive(Clone, Debug)]
pub struct Level {
    /// From the middle of the lawn to its edge, along x and z.
    pub half: (f32, f32),
    /// Footprint of the house: width, depth.
    pub house: (f32, f32),
    /// Colours, rooms, garden and time of day.
    pub home: Home,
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

/// A snap trap, lying in the soil or on the lawn.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Trap {
    pub position: [f32; 3],
    /// 0 while its jaws are shut, 1 when it can snap.
    pub armed: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CloudKind {
    Smoke,
    Water,
}

/// Smoke or water that fills a round part of the tunnels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cloud {
    pub kind: CloudKind,
    pub position: [f32; 3],
    pub radius: f32,
    /// From 0, gone, to 1, thick. Let it fall at the end of the cloud's life.
    pub strength: f32,
}

/// Clouds that show at once. The nearest win.
const MAX_CLOUDS: usize = 4;

/// An explosive that will go off.
#[derive(Clone, Copy, Debug)]
pub struct Charge {
    /// The middle of the mole that left it. The charge lies on the floor, 0.32 m lower.
    pub position: [f32; 3],
    /// How much of the fuse is left: 1 when it is lit and 0 at the bang.
    pub fuse: f32,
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
    /// Seconds into `Action::Work`, to move the paws in time with the soil. None digs at the
    /// usual pace.
    pub scoop: Option<f32>,
    /// 0 stands still, 1 paddles along.
    pub walk: f32,
    /// Seconds into `Action::Walk`.
    pub stride: f32,
    /// In the order of [`Renderer::set_pieces`]. Pieces that did not move cost very little. Empty
    /// keeps the last places.
    pub places: &'a [Place],
    /// Keep the same order from frame to frame: a change of action blends by place in this list.
    pub people: &'a [Person],
    pub sonar: Option<Sonar>,
    /// Turns off everything that glows in the house: windows, lanterns and lamps.
    pub blackout: bool,
    pub traps: &'a [Trap],
    pub charges: &'a [Charge],
    /// Only the four nearest show.
    pub clouds: &'a [Cloud],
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
            scoop: None,
            walk: 0.0,
            stride: 0.0,
            places: &[],
            people: &[],
            sonar: None,
            blackout: false,
            traps: &[],
            charges: &[],
            clouds: &[],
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

/// One kind of person.
struct Actor {
    character: Character,
    model: Model,
    /// From [`DISTANT`] or [`CROWD_DISTANT`] metres on.
    coarse: Model,
    shadow: Model,
}

struct Garden {
    model: Model,
    shadow: Model,
    /// Things that stand in the garden drop when the soil under them goes.
    poses: Poses,
    texels: Vec<f32>,
}

impl Garden {
    fn place(&mut self, gl: &glow::Context, props: &Props) {
        props.write(&mut self.texels);
        self.poses.write(gl, &self.texels);
    }
}

struct House {
    model: Model,
    /// The triangles that throw the shadow, first in the model.
    shadow: u32,
    /// The triangles that show while the house is whole.
    outside: u32,
    /// A piece has moved, so the rooms may show.
    open: bool,
    poses: Poses,
    /// Resting places, which the model's vertices already contain.
    rest: Vec<Rest>,
    texels: Vec<f32>,
    /// The same when the last shadow was drawn.
    cast: Vec<f32>,
}

/// Where a piece stands in the whole house.
struct Rest {
    at: Vec3,
    /// The same point in the bent model.
    drawn: Vec3,
    turn: Quat,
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
    garden: Option<Garden>,
    /// The shapes of the garden until then.
    garden_due: Option<Mesh>,
    /// Whether the things in the garden lie where the soil of a new level leaves them.
    garden_settled: bool,
    props: Props,
    pipes: Pipes,
    ground: Ground,
    house: Option<House>,
    models: Vec<Actor>,
    cast: Cast,
    paws: Option<(Character, Model)>,
    trap: Option<Model>,
    charge: Option<Model>,
    lights: Lights,
    /// Seconds until the fuses throw their next spark.
    spark_due: f32,
    effects: Effects,
    /// Seconds, for the idle movement of the paws.
    clock: f32,
    /// Seconds of digging, so that a scoop goes on where it stopped.
    dig_clock: f32,
    dig: f32,
    shadows: Shadows,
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
                home: Home::default(),
            },
            turf: None,
            garden: None,
            garden_due: None,
            garden_settled: true,
            props: Props::default(),
            pipes: Pipes::default(),
            house: None,
            models: Vec::new(),
            cast: Cast::default(),
            paws: None,
            trap: None,
            charge: None,
            lights: Lights::default(),
            spark_due: 0.0,
            effects: Effects::default(),
            clock: 0.0,
            dig_clock: 0.0,
            dig: 0.0,
            shadows: Shadows::default(),
            shadow_view: Mat4::IDENTITY,
            stats: Stats::default(),
        })
    }

    /// Starts a level: removes the old soil, house and garden. Call it before the setters below.
    pub fn set_level(&mut self, level: Level) {
        self.ground.clear();
        if let Some(garden) = self.garden.take() {
            garden.model.free(&self.gl);
            garden.shadow.free(&self.gl);
            garden.poses.free(&self.gl);
        }
        self.remove_house();
        self.level = level;
        let level = &self.level;
        let sun = level.home.light.mood.sun_dir;
        // The house and its fall matter most, so the map covers them and not the far hedges.
        let radius =
            (level.house.0.max(level.house.1) * 0.5 + 6.0).min(level.half.0.max(level.half.1));
        let middle = Vec3::Y * 1.0;
        let look = view::look_at_mat4(middle + sun * radius * 2.0, middle, Vec3::Y);
        self.shadow_view =
            opengl::orthographic(-radius, radius, -radius, radius, 0.1, radius * 4.0) * look;
        let grounds = &level.home.grounds;
        self.turf = Some(Turf::new(level.half, level.house, grounds));
        let mut garden = garden::surroundings(level.half, level.house, grounds);
        for thing in &level.home.things {
            garden.place(&thing.mesh, thing.at[0], thing.at[1], thing.yaw);
        }
        self.props = Props::new(&garden.feet);
        self.garden_due = Some(garden.mesh);
        self.garden_settled = false;
        self.pipes.set(&[]);
        self.effects = Effects::default();
        self.lights = Lights::default();
        self.shadows.changed = true;
    }

    /// Starts the same level again. The house and the garden stay, because building them takes
    /// most of the time. Only the soil and the pipes have to be set again.
    pub fn restart(&mut self) {
        self.ground.clear();
        self.props.reset();
        self.garden_settled = false;
        self.pipes.set(&[]);
        self.cast = Cast::default();
        if let Some(house) = &mut self.house {
            house.open = false;
        }
        self.effects = Effects::default();
        self.shadows = Shadows::default();
    }

    /// Lays the pipes and cables of a level. Call it before [`Self::set_soil`]: digging shows them.
    pub fn set_pipes(&mut self, pipes: &[Pipe]) {
        self.pipes.set(pipes);
    }

    /// Breaks a pipe, by its number in [`Self::set_pipes`]. A pipe has one break at most.
    pub fn break_pipe(&mut self, pipe: usize, at: [f32; 3]) {
        self.pipes.burst(pipe, at.into());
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
        self.shadows.changed = true;
        self.props.soil(chunk, vertices, indices);
        self.pipes.soil(vertices);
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
        self.shadows.changed = true;
        if pieces.is_empty() {
            return Ok(());
        }
        let home = &self.level.home;
        let Dressed {
            mut mesh,
            shadow,
            outside,
        } = dress::pieces(pieces, home);
        ao::bake(&mut mesh, 0.25, 1.2, 0.55);
        let bend = |p: Vec3| home.crook.map_or(p, |c| c.apply(p));
        if let Some(crook) = &home.crook {
            crook.bend(&mut mesh);
        }
        let poses = Poses::new(&self.gl, pieces.len())?;
        let mut house = House {
            model: Model::new(&self.gl, &mesh)?,
            shadow,
            outside,
            open: false,
            texels: vec![0.0; poses.len()],
            cast: vec![0.0; poses.len()],
            poses,
            rest: pieces
                .iter()
                .map(|p| Rest {
                    at: p.position.into(),
                    drawn: bend(p.position.into()),
                    turn: Quat::from_array(p.rotation),
                })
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
        matches!(self.stage, Stage::Ready) && self.garden_settled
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
            self.shadows
                .house(house.move_to(&self.gl, frame.places), frame.dt);
        }
        if let Some(garden) = &mut self.garden
            && self.props.fall(frame.dt)
        {
            garden.place(&self.gl, &self.props);
            self.shadows.changed = true;
        }
        for person in frame.people {
            self.invite(person.kind)?;
        }
        if self.trap.is_none() && !frame.traps.is_empty() {
            self.trap = Some(Model::new(&self.gl, &trap::build())?);
        }
        if self.charge.is_none() && !frame.charges.is_empty() {
            self.charge = Some(Model::new(&self.gl, &charge::build())?);
        }
        self.lights.follow(!frame.blackout, frame.dt);
        self.spark_due -= frame.dt;
        if self.spark_due <= 0.0 {
            self.spark_due = FUSE_SPARK;
            for c in frame.charges {
                let flame = Vec3::from(c.position) + charge::flame(c.fuse);
                self.effects.burst(Burst::Fuse, flame, Vec3::Y);
            }
        }
        self.cast.follow(frame.people, frame.dt);
        let people: Vec<_> = frame
            .people
            .iter()
            .enumerate()
            .filter_map(|(i, p)| {
                let model = self
                    .models
                    .iter()
                    .position(|a| a.character.kind == p.kind)?;
                Some(Posed {
                    joints: self.cast.pose(i, p, &self.models[model].character),
                    model,
                    middle: Vec3::from(p.position) + Vec3::Y,
                })
            })
            .collect();
        if self.later.is_some() {
            self.draw_shadows(&people, frame.dt);
        }
        self.draw_picture(frame, &people)?;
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
            Stage::Ready => {
                if let Some(mut mesh) = self.garden_due.take() {
                    ao::bake(&mut mesh, 0.25, 1.2, 0.7);
                    let poses = Poses::new(gl, self.props.len())?;
                    self.garden = Some(Garden {
                        model: Model::new(gl, &mesh)?,
                        shadow: Model::new(gl, &coarse::coarse(&mesh, 0.2))?,
                        texels: vec![0.0; poses.len()],
                        poses,
                    });
                }
                if let (Some(garden), false) = (&mut self.garden, self.garden_settled) {
                    // What hangs over a hole already lies in it.
                    self.props.fall(60.0);
                    garden.place(gl, &self.props);
                    self.garden_settled = true;
                    self.shadows.changed = true;
                }
                Stage::Ready
            }
        };
        Ok(())
    }

    fn invite(&mut self, kind: Kind) -> Result<(), String> {
        if !self.models.iter().any(|a| a.character.kind == kind) {
            let character = characters::build(kind);
            self.models.push(Actor {
                model: Model::new(&self.gl, &character.mesh)?,
                coarse: Model::new(&self.gl, &coarse::far(&character))?,
                shadow: Model::new(&self.gl, &coarse::coarse(&character.mesh, 0.15))?,
                character,
            });
        }
        Ok(())
    }

    fn draw_shadows(&mut self, people: &[Posed], dt: f32) {
        let Some(later) = &self.later else { return };
        let (still, moving) = self.shadows.due(!people.is_empty(), dt);
        let gl = &self.gl;
        let matrix = self.shadow_view.to_cols_array();
        let begin = |p: &Program| {
            p.bind(gl, &[("u_poses", 2)]);
            p.set(gl, "u_shadow_proj", &matrix);
        };
        if still {
            self.fixed.begin_still_shadows(gl);
            begin(&later.shadow);
            later
                .shadow
                .set(gl, "u_joints", floats(&[Mat4::IDENTITY; MAX_JOINTS]));
            self.stats.add(self.ground.draw(gl, &self.shadow_view));
            if let Some(garden) = &self.garden {
                begin(&later.piece_shadow);
                garden.poses.bind(gl);
                count(&mut self.stats, &garden.shadow).draw(gl);
            }
        }
        // The house is in one map or the other.
        let house = |stats: &mut Stats| {
            if let Some(house) = &self.house {
                begin(&later.piece_shadow);
                house.poses.bind(gl);
                stats.add((1, house.shadow));
                house.model.draw_first(gl, house.shadow);
            }
        };
        if still && self.shadows.house_is_still {
            house(&mut self.stats);
        }
        if still || moving {
            self.fixed.begin_moving_shadows(gl);
            if !self.shadows.house_is_still {
                house(&mut self.stats);
            }
            begin(&later.shadow);
            for p in people.iter().filter(|p| p.seen(&self.shadow_view)) {
                later.shadow.set(gl, "u_joints", floats(&p.joints));
                count(&mut self.stats, &self.models[p.model].shadow).draw(gl);
            }
            self.fixed.end_shadows(gl);
        }
    }

    fn draw_picture(&mut self, frame: &Frame, people: &[Posed]) -> Result<(), String> {
        let gl = &self.gl;
        let eye = Vec3::from(frame.eye);
        let turn = Quat::from_euler(EulerRot::YXZ, -frame.yaw, frame.pitch, 0.0);
        let forward = turn * Vec3::NEG_Z;
        let aspect = frame.size.0 as f32 / frame.size.1.max(1) as f32;
        let look = view::look_to_mat4(eye, forward, turn * Vec3::Y);
        let camera = opengl::perspective(FIELD_OF_VIEW, aspect, NEAR, FAR) * look;

        // The eye decides on fog and lamp; each surface decides on its own daylight.
        let under = ((-0.25 - eye.y) / 0.9).clamp(0.0, 1.0);
        let light = &self.level.home.light;
        let (garden, tunnel) = (light.mood, Mood::tunnel());
        let sky = [light.sky_top, light.sky_horizon].map(|c| c.linear());
        let mood = Mood {
            fog: garden.mix(tunnel, under).fog,
            lamp: garden.mix(tunnel, under.max(0.25)).lamp,
            ..garden
        };
        let deep = tunnel.sky;
        let (ring, ring_color) = sonar_ring(frame.sonar);
        let (clouds, strengths) = nearest_clouds(frame.clouds, eye);
        // Smoke and water shine a little by themselves, or a tunnel would hide them.
        let cloud_light = 0.95 - 0.3 * under;
        let [smoke, water] =
            [palette::SMOKE, palette::PIPE_WATER].map(|c| c.linear().map(|c| c * cloud_light));
        let drift = [self.clock * 0.021 % 1.0, self.clock * 0.013 % 1.0, 0.0];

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
            p.set(gl, "u_glow", &shader::GLOW);
            p.set(gl, "u_sonar", &ring);
            p.set(gl, "u_sonar_color", &ring_color);
            p.set(gl, "u_clouds", &clouds);
            p.set(gl, "u_cloud_strength", &strengths);
            p.set(gl, "u_smoke", &smoke);
            p.set(gl, "u_water", &water);
            p.set(gl, "u_drift", &drift);
        };

        self.fixed
            .begin_picture(gl, frame.size, [0, 1, 2].map(|i| mood.fog[i].sqrt()));
        if let Some(later) = &self.later {
            light(&later.piece);
            if let Some(house) = &self.house {
                let inside = house.open || self.level.home.holds(eye);
                let triangles = if inside {
                    house.model.triangles()
                } else {
                    house.outside
                };
                house.poses.bind(gl);
                later.piece.set(gl, "u_glow", &self.lights.glow());
                self.stats.add((1, triangles));
                house.model.draw_first(gl, triangles);
                later.piece.set(gl, "u_glow", &shader::GLOW);
            }
            if let Some(garden) = &self.garden {
                garden.poses.bind(gl);
                count(&mut self.stats, &garden.model).draw(gl);
            }
        }
        light(&self.solid);
        self.solid
            .set(gl, "u_joints", floats(&[Mat4::IDENTITY; MAX_JOINTS]));
        self.stats.add(self.ground.draw(gl, &camera));
        if let Some(pipes) = self.pipes.model(gl)? {
            count(&mut self.stats, pipes).draw(gl);
        }
        let mut seen: Vec<_> = people
            .iter()
            .filter(|p| p.seen(&camera))
            .map(|p| (p.middle.distance(eye), p))
            .collect();
        seen.sort_by(|a, b| a.0.total_cmp(&b.0));
        for (i, (distance, p)) in seen.into_iter().enumerate() {
            let actor = &self.models[p.model];
            let near = distance < if i < CROWD { DISTANT } else { CROWD_DISTANT };
            self.solid.set(gl, "u_joints", floats(&p.joints));
            count(
                &mut self.stats,
                if near { &actor.model } else { &actor.coarse },
            )
            .draw(gl);
        }

        if let Some(model) = &self.trap {
            let seen = |t: &&Trap| ball_seen(&camera, t.position.into(), 0.6);
            for t in frame.traps.iter().filter(seen) {
                let joints = trap::pose(t.armed, Mat4::from_translation(t.position.into()));
                self.solid.set(gl, "u_joints", floats(&joints));
                count(&mut self.stats, model).draw(gl);
            }
        }

        if let Some(model) = &self.charge {
            let seen = |c: &&Charge| ball_seen(&camera, c.position.into(), 0.6);
            for c in frame.charges.iter().filter(seen) {
                let joints = charge::pose(c.fuse, Mat4::from_translation(c.position.into()));
                self.solid.set(gl, "u_joints", floats(&joints));
                count(&mut self.stats, model).draw(gl);
            }
        }

        self.sky.bind(gl, &[]);
        self.sky
            .set(gl, "u_inverse_view_proj", &camera.inverse().to_cols_array());
        self.sky.set(gl, "u_sun_dir", &mood.sun_dir.to_array());
        self.sky.set(gl, "u_top", &sky[0]);
        self.sky.set(gl, "u_horizon", &sky[1]);
        self.sky.set(gl, "u_sun", &mood.sun);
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
            let walk = paws.pose(Action::Walk, frame.stride, place);
            let scoop = frame.scoop.unwrap_or(self.dig_clock);
            let work = paws.pose(Action::Work, scoop, place);
            let joints: [Mat4; MAX_JOINTS] = std::array::from_fn(|i| {
                let calm = rest[i] + (walk[i] - rest[i]) * frame.walk.clamp(0.0, 1.0);
                calm + (work[i] - calm) * self.dig
            });
            self.fixed.begin_paws(gl);
            light(&self.solid);
            self.solid.set(gl, "u_view_proj", &hands.to_cols_array());
            self.solid.set(gl, "u_joints", floats(&joints));
            count(&mut self.stats, model).draw(gl);
        }
        Ok(())
    }
}

/// The lamps in the house. They blink once before they go out or come back.
struct Lights {
    on: bool,
    /// Seconds since that changed.
    since: f32,
}

impl Default for Lights {
    fn default() -> Self {
        Self {
            on: true,
            since: f32::INFINITY,
        }
    }
}

impl Lights {
    fn follow(&mut self, on: bool, dt: f32) {
        self.since += dt;
        if self.on != on {
            (self.on, self.since) = (on, 0.0);
        }
    }

    fn glow(&self) -> [f32; 3] {
        let blink = (0.08..0.22).contains(&self.since);
        if self.on != blink {
            shader::GLOW
        } else {
            shader::NO_GLOW
        }
    }
}

/// One person in this frame.
struct Posed {
    joints: [Mat4; MAX_JOINTS],
    /// Number in [`Renderer::models`].
    model: usize,
    middle: Vec3,
}

impl Posed {
    fn seen(&self, view_proj: &Mat4) -> bool {
        // Wide enough for a raised shovel.
        ball_seen(view_proj, self.middle, 1.9)
    }
}

impl House {
    /// Returns whether a piece moved enough for a new shadow. More cracks alone do not count.
    fn move_to(&mut self, gl: &glow::Context, places: &[Place]) -> bool {
        let (mut moved, mut changed) = (false, false);
        for (((place, rest), out), cast) in places
            .iter()
            .zip(&self.rest)
            .zip(self.texels.chunks_exact_mut(8))
            .zip(self.cast.chunks_exact(8))
        {
            // The vertices are in the resting place already, so take that back out.
            let rotation = Quat::from_array(place.rotation) * rest.turn.conjugate();
            let place_at = Vec3::from(place.position);
            // The bend of the house fades while a piece moves away, so that it lands where the
            // simulation has it.
            let bent = (rest.drawn - rest.at) * (1.0 - place_at.distance(rest.at)).max(0.0);
            let shift = place_at + bent - rotation * rest.drawn;
            let [x, y, z] = shift.to_array();
            let [i, j, k, w] = rotation.to_array();
            let new = [x, y, z, place.crack, i, j, k, w];
            moved |= (0..8).any(|i| i != 3 && (new[i] - cast[i]).abs() > STEADY);
            changed |= new != out;
            self.open |= place_at.distance(rest.at) > 0.05;
            out.copy_from_slice(&new);
        }
        if changed {
            self.poses.write(gl, &self.texels);
        }
        if moved {
            self.cast.copy_from_slice(&self.texels);
        }
        moved
    }
}

fn count<'a>(stats: &mut Stats, model: &'a Model) -> &'a Model {
    stats.draws += 1;
    stats.triangles += model.triangles();
    model
}

/// Uniforms for the clouds: middle and radius of each, then the strengths, below 0 for water.
fn nearest_clouds(clouds: &[Cloud], eye: Vec3) -> ([f32; 16], [f32; MAX_CLOUDS]) {
    let gap = |c: &Cloud| eye.distance(c.position.into()) - c.radius;
    let mut near: Vec<&Cloud> = clouds.iter().filter(|c| c.strength > 0.0).collect();
    near.sort_unstable_by(|a, b| gap(a).total_cmp(&gap(b)));
    let (mut places, mut strengths) = ([0.0; 16], [0.0; MAX_CLOUDS]);
    for ((c, place), strength) in near
        .into_iter()
        .zip(places.chunks_exact_mut(4))
        .zip(&mut strengths)
    {
        place[..3].copy_from_slice(&c.position);
        place[3] = c.radius.max(0.01);
        *strength = match c.kind {
            CloudKind::Smoke => c.strength,
            CloudKind::Water => -c.strength,
        };
    }
    (places, strengths)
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_nearest_clouds_show() {
        let cloud = |x: f32, kind, strength| Cloud {
            kind,
            position: [x, 0.0, 0.0],
            radius: 1.0,
            strength,
        };
        let all = [
            cloud(9.0, CloudKind::Smoke, 1.0),
            cloud(2.0, CloudKind::Water, 0.5),
            cloud(1.0, CloudKind::Smoke, 0.0),
            cloud(8.0, CloudKind::Smoke, 1.0),
            cloud(7.0, CloudKind::Smoke, 1.0),
            cloud(6.0, CloudKind::Smoke, 1.0),
        ];
        let (places, strengths) = nearest_clouds(&all, Vec3::ZERO);
        assert_eq!(strengths, [-0.5, 1.0, 1.0, 1.0]);
        assert_eq!([places[0], places[4], places[12]], [2.0, 6.0, 8.0]);
    }
    #[test]
    fn lamps_blink_once_and_go_out() {
        let mut lights = Lights::default();
        lights.follow(true, 0.02);
        assert_eq!(lights.glow(), shader::GLOW);
        let mut turns = 0;
        let mut before = lights.glow();
        for _ in 0..60 {
            lights.follow(false, 0.02);
            turns += u32::from(before != lights.glow());
            before = lights.glow();
        }
        assert_eq!((before, turns), (shader::NO_GLOW, 3));
    }
}
