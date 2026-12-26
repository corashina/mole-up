//! What is drawn, and in which order.

use glam::camera::rh::{proj::opengl, view};
use glam::{EulerRot, IVec3, Mat3, Mat4, Quat, Vec2, Vec3};
use wars_art::ao::Baker;
use wars_art::characters::{self, Action, Character, Kind, Limp};
use wars_art::daylight::OPEN;
use wars_art::effects::{Burst, Effects};
use wars_art::foliage;
use wars_art::garden::{self, Lot, Turf};
use wars_art::home::Home;
use wars_art::mesh::Mesh;
use wars_art::palette::{self, Rgb};
use wars_art::shader::{self, MAX_JOINTS, Mood, PATCHED, Placing};
use wars_art::sky::Sky;
use wars_art::weather::{FALL_FRAGMENT, fall_vertex};
use wars_art::yard;

use crate::build::Build;
use crate::cast::Cast;
use crate::daylight::{Days, MOVED, Solid, Stands};
use crate::dress::{self, Dressed, Piece, Skin, SoilVertex};
use crate::finish::{Air, Finish};
use crate::gl::{
    CRACKS, Fixed, Model, Pending, Poses, Program, TURF, Volume, YARD, ball_seen, floats,
};
use crate::ground::Ground;
use crate::lamps::{self, Lamp};
use crate::limp::{self, Bodies};
use crate::props::Props;
use crate::rooms::{self, Furnished};
use crate::shadows::{PARTS, Shadows};
use crate::sky::{AFTER, Painter};
use crate::small::Small;
use crate::sward::Meadow;
use crate::tools::{
    Animal, Catapult, Drawn, Hands, Mark, Plane, Shape, Shed, Thing, draw_tools, held, marks,
};
use crate::trim::{self, Filling};

use crate::weather::{self, Fall, Shelter, Storm};
use crate::zones::Zones;

/// Metres from which people are drawn with fewer triangles.
const DISTANT: f32 = 22.0;
/// In a crowd, everybody but the nearest few is drawn that way from nearer on.
const CROWD: usize = 2;
const CROWD_DISTANT: f32 = 7.0;
/// Height of the picture as an angle.
const FIELD_OF_VIEW: f32 = 1.2;
/// How much of a window one sees from inside, against what is behind it.
const GLASS: f32 = 0.22;
/// Metres from which on the haze begins, and how much the sun colours it.
const HAZE: [f32; 2] = [9.0, 0.16];
/// The eye in smoke: the density per metre of the haze around it, and how much of the sky is gone.
const SMOKE: [f32; 2] = [0.17, 0.85];
/// The shader begins with the haze so many metres later.
const LATE: f32 = 6.0;
const NEAR: f32 = 0.06;
const FAR: f32 = 130.0;
/// Pieces that settle by less than this keep their shadow (metres, or parts of a turn), because a
/// new shadow of the house costs as much as the house.
const STEADY: f32 = 0.004;
/// A piece that moves by more than this leaves a gap that one can see into (metres).
const GAP: f32 = 0.01;
/// Things in the garden that are not higher than this throw no shadow (metres).
const FLAT: f32 = 0.08;

/// How many corners get their shade in one part of the loading work.
pub(crate) const VERTICES_AT_ONCE: usize = 24_000;

/// The plot with both houses on it.
#[derive(Clone, Debug)]
pub struct Level {
    /// From the middle of the fence to the edge of the plot, along x and z.
    pub half: (f32, f32),
    pub fence_height: f32,
    /// Yours and then the neighbour's. The neighbour's gives the time of day.
    pub sites: [Site; 2],
}

/// A house in its garden. Its front looks at the fence, which runs along x at `z = 0`.
#[derive(Clone, Debug, Default)]
pub struct Site {
    /// Footprint of the house: width, depth.
    pub house: (f32, f32),
    /// Where the middle of the house is along z. On the side of +Z the house is turned by half a
    /// turn.
    pub middle: f32,
    /// Colours, rooms and garden, in the space of the house.
    pub home: Home,
}

impl Site {
    fn lot(&self) -> Lot<'_> {
        Lot {
            house: self.house,
            grounds: &self.home.grounds,
            middle: self.middle,
        }
    }

    /// From the space of the house to the plot: first the turn, then the shift.
    pub(crate) fn turn(&self) -> Quat {
        self.lot().turn()
    }

    /// From the plot to the space of the house.
    pub(crate) fn inside(&self, p: Vec3) -> Vec3 {
        self.turn().conjugate() * (p - Vec3::Z * self.middle)
    }

    /// The other way.
    fn outside(&self, p: Vec3) -> Vec3 {
        self.turn() * p + Vec3::Z * self.middle
    }
}

/// Where a house piece is now.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Place {
    pub position: [f32; 3],
    /// x, y, z, w.
    pub rotation: [f32; 4],
    /// How cracked it looks, from 0 to 1. Below 0 it glows instead, most of all at -1.
    pub crack: f32,
    /// Share of its full size, around the middle.
    pub size: f32,
}

/// A person, or the dog.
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
    /// Their body while somebody else moves it. Then only this counts, and not the action.
    pub limp: Option<Limp>,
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
    /// Seconds since the last frame. Moves dust.
    pub dt: f32,
    /// The pieces of your house and of the neighbour's, in the order of [`Renderer::set_pieces`].
    /// Then the furniture of your house and of the neighbour's, in the order of
    /// [`wars_art::home::Home::bodies`]. What did not move costs very little, and an empty list
    /// costs nothing. What the list leaves out keeps its last place.
    pub places: &'a [Place],
    /// Keep the same order from frame to frame: a change of action blends by place in this list.
    pub people: &'a [Person],
    pub things: &'a [Thing],
    /// Keep the same order here too.
    pub catapults: &'a [Catapult],
    pub planes: &'a [Plane],
    /// And here.
    pub animals: &'a [Animal],
    /// Where large things are about to land. The four nearest ones show.
    pub marks: &'a [Mark],
    /// The player's own hands, on top of the picture.
    pub hands: Option<Hands>,
    /// Light in the air and a glow on top, for a PC that has time to spare.
    pub rich: bool,
    /// Grass, leaves and small parts of the houses near the eye, for a PC that has even more.
    pub fine: bool,
    /// How much time there is for painting clouds, from 0 to 1.
    pub clouds: f32,
    /// How deep the eye is in thick smoke, from 0 to 1. One still sees dimly out. It costs nothing.
    pub smoke: f32,
    /// Storms over one house each. Keep the same order from frame to frame.
    pub storms: &'a [Storm],
}

impl Default for Frame<'_> {
    fn default() -> Self {
        Self {
            size: (1, 1),
            eye: [0.0, 1.0, 0.0],
            yaw: 0.0,
            pitch: 0.0,
            dt: 0.0,
            places: &[],
            people: &[],
            things: &[],
            catapults: &[],
            planes: &[],
            animals: &[],
            marks: &[],
            hands: None,
            rich: false,
            fine: false,
            clouds: 1.0,
            smoke: 0.0,
            storms: &[],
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
    fall: Program,
    finish: Finish,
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
    zones: Zones,
    /// Loose leaves near the eye.
    leaves: (Model, Zones),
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

/// One house in one model, in the space of the house. The poses move it to the plot.
struct House {
    model: Model,
    skin: Skin,
    small: Small,
    /// For the light. `looked` holds where each piece was when the light last changed for it, and
    /// `broke` whether one has moved on since.
    solid: Solid,
    looked: Vec<Vec3>,
    broke: bool,
    lamps: Vec<Lamp>,
    shelter: Shelter,
    rooms: Vec<Furnished>,
    /// A piece has moved, so the rooms may show and rubble may lie anywhere.
    open: bool,
    /// No piece has moved enough for a gap.
    tight: bool,
    /// Which pieces are doors, and whether one of them stands open now.
    doors: Vec<bool>,
    ajar: bool,
    /// The share of the pieces that are where they were built.
    stands: f32,
    /// Middle and radius of a ball around the whole house on the plot.
    ball: (Vec3, f32),
    poses: Poses,
    /// Resting places of the pieces and then of the furniture, which the model's vertices already
    /// contain.
    rest: Vec<Rest>,
    /// How many of them are pieces.
    pieces: usize,
    texels: Vec<f32>,
    /// What `texels` was made from. Empty at first.
    places: Vec<Place>,
    /// Nailed planks took the place of these pieces.
    patched: Vec<bool>,
    /// `texels` when the last shadow was drawn.
    cast: Vec<f32>,
}

/// Where a piece or a piece of furniture stands in the whole house.
struct Rest {
    /// On the plot.
    at: Vec3,
    /// From there to the same point in the bent house, on the plot.
    bent: Vec3,
    /// That point and the turn of the piece in the model.
    drawn: Vec3,
    turn: Quat,
}

/// Small shapes of your own house stand out in full up to the first distance and are gone at the
/// second, in metres.
const FINE: [f32; 2] = [6.0, 9.0];
/// Shares of a house that still stand. Below the first it has no small shapes, from the second on it
/// has all.
const RUBBLE: [f32; 2] = [0.5, 0.75];
/// Triangles of torn edges, for your own house and for the one that is always far away.
const TORN: [usize; 2] = [16_000, 11_000];

/// Work that is spread over the frames after the first one.
enum Stage {
    Compile,
    Link(Vec<Pending>),
    Ready,
}

pub struct Renderer {
    gl: glow::Context,
    fixed: Fixed,
    solid: Program,
    /// The plain one, for houses without a painted sky.
    painter: Painter,
    /// The sky of the level, and the light that it gives.
    sky: Sky,
    mood: Mood,
    later: Option<Later>,
    stage: Stage,
    sites: [Site; 2],
    turf: Option<Turf>,
    /// Built by [`Self::frame`] once the first picture is on the screen.
    garden: Option<Garden>,
    /// The shapes of the garden until then.
    garden_due: Option<(Mesh, Baker)>,
    /// The shade that the garden and the houses lay on the lawn is still to come.
    yard_due: bool,
    /// Whether the things in the garden lie where the soil of a new level leaves them.
    garden_settled: bool,
    /// All close-up detail is there.
    detailed: bool,
    props: Props,
    ground: Ground,
    /// Blades of grass near the eye.
    meadow: Meadow,
    /// How far everything small near the eye has grown, from 0 to 1.
    grown: f32,
    houses: Vec<House>,
    /// The next house, until it is ready.
    building: Option<Build>,
    models: Vec<Actor>,
    /// The tools of the fight.
    shed: Shed,
    /// All of them are there.
    tooled: bool,
    cast: Cast<Kind, Action>,
    bodies: Bodies,
    effects: Effects,
    shadows: Shadows,
    shadow_view: Mat4,
    /// How much of the sky each place sees, once a level is there.
    days: Option<Days>,
    volume: Volume,
    /// Half the size of the plot.
    half: Vec2,
    /// Moves leaves, clouds, rain and storms, in seconds.
    time: f32,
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
            &shader::solid_fragment(),
        )?;
        // Open sky everywhere, until the first look at the plot is done.
        let volume = Volume::new(&gl, IVec3::ONE, &OPEN)?;
        Ok(Self {
            fixed: Fixed::new(&gl)?,
            ground: Ground::new(&gl)?,
            meadow: Meadow::new(&gl)?,
            grown: 0.0,
            solid: solid.finish(&gl)?,
            painter: Painter::new(&gl)?,
            sky: Sky::default(),
            mood: Sky::default().mood(),
            gl,
            later: None,
            stage: Stage::Compile,
            sites: Default::default(),
            turf: None,
            garden: None,
            garden_due: None,
            yard_due: false,
            garden_settled: true,
            detailed: false,
            props: Props::default(),
            houses: Vec::new(),
            building: None,
            models: Vec::new(),
            shed: Shed::default(),
            tooled: false,
            cast: Cast::default(),
            bodies: Bodies::default(),
            effects: Effects::default(),
            shadows: Shadows::default(),
            shadow_view: Mat4::IDENTITY,
            days: None,
            volume,
            half: Vec2::ONE,
            time: 0.0,
            stats: Stats::default(),
        })
    }

    /// Starts a level: removes the old soil, house and garden. Call it before the setters below.
    pub fn set_level(&mut self, level: Level) {
        self.ground.clear();
        self.meadow.clear();
        if let Some(garden) = self.garden.take() {
            garden.model.free(&self.gl);
            garden.leaves.0.free(&self.gl);
            garden.shadow.free(&self.gl);
            garden.poses.free(&self.gl);
        }
        self.remove_houses();
        let (half, fence) = (level.half, level.fence_height);
        self.sites = level.sites;
        self.half = half.into();
        self.sky = self.sites[1].home.sky;
        self.mood = self.sky.mood();
        self.painter.choose(&self.gl, self.sky);
        self.shadow_view = shadow_view(&self.sites, self.mood.sun_dir, half.0);
        self.days = Some(Days::new(
            self.half,
            self.mood.sun_dir,
            self.sites.each_ref().map(|s| (s.middle, s.house)),
        ));
        let lots = self.sites.each_ref().map(Site::lot);
        self.turf = Some(Turf::new(half, &lots));
        let mut garden = garden::surroundings(half, &lots, fence);
        for (site, lot) in self.sites.iter().zip(&lots) {
            for thing in &site.home.things {
                let (at, yaw) = lot.on_plot(thing.at.into(), thing.yaw);
                // A thing outside belongs to a larger garden.
                if Vec2::from(half).cmpgt(at.abs() + 0.5).all()
                    && (at.y > 0.0) == (site.middle > 0.0)
                {
                    garden.place(&thing.mesh, at.x, at.y, yaw);
                }
            }
        }
        self.props = Props::new(&garden.feet);
        let baker = Baker::new(&garden.mesh, 0.25, 1.2, 0.7);
        self.garden_due = Some((garden.mesh, baker));
        self.yard_due = true;
        self.garden_settled = false;
        self.effects = Effects::default();
        self.shadows.changed = true;
    }

    /// Starts the same level again. The house and the garden stay, because building them takes
    /// most of the time. Only the soil has to be set again.
    pub fn restart(&mut self) {
        self.ground.clear();
        self.meadow.restart();
        self.props.reset();
        self.garden_settled = false;
        self.cast = Cast::default();
        self.bodies = Bodies::default();
        for house in &mut self.houses {
            (house.open, house.tight, house.ajar) = (false, true, false);
            house.stands = 1.0;
            house.patched.fill(false);
        }
        self.effects = Effects::default();
        self.shadows = Shadows::default();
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
        self.meadow.soil(chunk, vertices);
        let mesh = dress::soil(vertices, indices, self.turf.as_ref());
        self.ground.set(&self.gl, chunk, &mesh)
    }

    /// Loads the pieces of both houses, standing where they rest on the plot: yours, then the
    /// neighbour's. Each house draws in one call, with up to 65,535 pieces.
    ///
    /// # Errors
    /// If the graphics card is out of memory.
    pub fn set_pieces(&mut self, houses: [Vec<Piece>; 2]) -> Result<(), String> {
        self.remove_houses();
        for pieces in houses {
            self.add_house(pieces);
            while self.building.is_some() {
                self.build()?;
            }
        }
        Ok(())
    }

    /// Starts to build the next house, in the order of [`Level::sites`]. [`Self::build`] does the
    /// work. Call [`Self::set_level`] before the first, and finish one before the next.
    pub fn add_house(&mut self, pieces: Vec<Piece>) {
        self.building = Some(Build::new(&self.sites[self.houses.len()], pieces));
    }

    /// Does the next part of the house or of the garden, which takes some milliseconds. Returns
    /// whether there was anything left to do. [`Self::frame`] does one part too.
    ///
    /// # Errors
    /// If the graphics card is out of memory.
    pub fn build(&mut self) -> Result<bool, String> {
        let gl = &self.gl;
        if let Some(mut building) = self.building.take() {
            let site = &self.sites[self.houses.len()];
            if building.step(&site.home) {
                self.building = Some(building);
            } else {
                self.houses.push(House::new(gl, site, building)?);
                self.shadows.changed = true;
            }
            return Ok(true);
        }
        let Some((mut mesh, mut baker)) = self.garden_due.take() else {
            return match &mut self.days {
                Some(days) => days.load(gl, &mut self.volume, &self.houses),
                None => Ok(false),
            };
        };
        if std::mem::take(&mut self.yard_due) {
            let houses = self
                .sites
                .each_ref()
                .map(|s| (s.middle, Vec2::from(s.house) * 0.5));
            let shade = yard::bake(self.half, &mesh, &houses);
            self.fixed.set_yard(gl, &shade);
            if let Some(turf) = &self.turf {
                self.meadow.plant(self.half, turf, &mesh, &houses);
            }
            if let Some(days) = &mut self.days {
                days.plant(&mesh);
            }
            self.garden_due = Some((mesh, baker));
            return Ok(true);
        }
        if baker.bake(&mut mesh, VERTICES_AT_ONCE) {
            self.garden_due = Some((mesh, baker));
            return Ok(true);
        }
        let poses = Poses::new(gl, self.props.len())?;
        // What lies flat, or beyond the shadow map, throws no shadow that shows.
        let shadow = wars_art::coarse::shadow(&mesh, 0.25, |middle, top| {
            top > FLAT && ball_seen(&self.shadow_view, middle, 0.5)
        });
        let mut leaves = foliage::leaves(&mesh);
        let near = Zones::only(&mut leaves);
        let zones = Zones::sort(&mut mesh);
        self.garden = Some(Garden {
            zones,
            model: Model::new(gl, &mesh)?,
            leaves: (Model::new(gl, &leaves)?, near),
            shadow: Model::new(gl, &shadow)?,
            texels: vec![0.0; poses.len()],
            poses,
        });
        Ok(true)
    }

    /// Makes the model of a person before a picture needs it.
    ///
    /// # Errors
    /// If the graphics card is out of memory.
    pub fn expect(&mut self, kind: Kind) -> Result<(), String> {
        self.invite(kind)
    }

    /// Shows a piece as rough planks from the next frame with places on, until [`Self::restart`].
    /// The number counts over both houses, like [`Frame::places`].
    pub fn patch(&mut self, piece: usize) {
        let all = self.houses.iter_mut().flat_map(|h| &mut h.patched);
        if let Some(patched) = all.into_iter().nth(piece) {
            *patched = true;
        }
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
        matches!(self.stage, Stage::Ready)
            && self.building.is_none()
            && self.days.as_ref().is_none_or(Days::ready)
            && self.garden_settled
            && self.detailed
            && self.tooled
            && self.painter.ready()
    }

    /// Draws one picture into the current framebuffer.
    ///
    /// # Errors
    /// If the graphics driver refuses a shader or is out of memory.
    pub fn frame(&mut self, frame: &Frame) -> Result<(), String> {
        self.stats = Stats::default();
        self.effects.update(frame.dt);
        // Every wave starts again after an hour, before the numbers get too coarse for a shader.
        self.time = (self.time + frame.dt) % 3600.0;
        let mut moved = false;
        if !frame.places.is_empty() {
            let mut left = frame.places;
            let mut next = |count: usize| {
                let (own, others) = left.split_at(count.min(left.len()));
                left = others;
                own
            };
            let pieces: Vec<_> = self.houses.iter().map(|h| next(h.pieces)).collect();
            for (house, pieces) in self.houses.iter_mut().zip(pieces) {
                let furniture = next(house.rest.len() - house.pieces);
                moved |= house.move_to(&self.gl, pieces, furniture);
            }
        }
        self.shadows.house(moved, frame.dt);
        if let Some(days) = &mut self.days {
            for (number, house) in self.houses.iter_mut().enumerate() {
                if std::mem::take(&mut house.broke) {
                    days.broke(number);
                }
            }
            days.follow(&self.gl, &self.volume, &self.houses, frame.dt, frame.rich);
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
        self.tooled = self.tooled || self.shed.make(&self.gl)?;
        self.shed.pass(frame.dt);
        let mut tools = self
            .shed
            .outside(frame.things, frame.catapults, frame.planes, frame.dt);
        for paint in tools.iter_mut().filter(|one| one.is_paint()) {
            paint.shift(self.bent(paint.joints[0].w_axis.truncate()));
        }
        tools.extend(self.shed.animals(frame.animals, frame.dt));
        tools.extend(frame.storms.iter().map(|s| s.drawn(self.time)));
        self.cast.follow(frame.people, frame.dt);
        self.bodies.follow(frame.people, frame.dt);
        let people: Vec<_> = frame
            .people
            .iter()
            .enumerate()
            .filter_map(|(i, p)| {
                let model = self
                    .models
                    .iter()
                    .position(|a| a.character.kind == p.kind)?;
                let character = &self.models[model].character;
                let joints = self.cast.pose(i, p, character);
                let joints = self.bodies.pose(i, character, joints);
                if let Some(thing) = p.action.holds(p.seconds).filter(|_| p.limp.is_none())
                    && let Some(hand) = character.in_hand(&joints)
                {
                    tools.push(held(thing, hand));
                }
                Some(Posed {
                    joints,
                    model,
                    middle: limp::middle(p),
                })
            })
            .collect();
        if self.later.is_some() {
            self.draw_shadows(&people, &tools, frame.dt);
        }
        let rich = frame.rich && self.ready();
        // What is small grows and shrinks slowly enough that nobody sees a jump.
        let goal = f32::from(u8::from(frame.fine && self.ready()));
        self.grown += (goal - self.grown).clamp(-frame.dt, frame.dt);
        if self.grown > 0.0 && self.ready() {
            for (house, site) in self.houses.iter_mut().zip(&self.sites) {
                if house.small.step(&self.gl, &site.home, site.middle > 0.0)? {
                    house.tear(&self.gl);
                    break;
                }
            }
        }
        for house in &mut self.houses {
            let more = if house.small.fine.is_some() {
                frame.dt
            } else {
                0.0
            };
            house.small.grown = (house.small.grown + more).min(self.grown);
        }
        self.fixed.detail.sharpen(&self.gl, frame.rich);
        if let Some(later) = &mut self.later {
            if rich {
                later.finish.begin(&self.gl, frame.size)?;
            } else {
                later.finish.free(&self.gl);
            }
        }
        let eye = Vec3::from(frame.eye);
        let clear: Vec<f32> = tools.iter_mut().map(|t| t.bring_near(eye)).collect();
        let camera = self.draw_picture(frame, &people, (&tools, &clear));
        if let Some(hands) = &frame.hands {
            self.draw_hands(frame, hands);
        }
        if let (Some(later), true) = (&self.later, rich) {
            let eye = Vec3::from(frame.eye);
            let sites = || self.sites.iter();
            let tall = (FIELD_OF_VIEW * 0.5).tan();
            let wide = frame.size.0 as f32 / frame.size.1.max(1) as f32;
            self.stats.draws += later.finish.end(
                &self.gl,
                self.fixed.empty,
                &Air {
                    camera: &camera,
                    shadow_view: &self.shadow_view,
                    eye,
                    mood: &self.mood,
                    sun_at: self.sky.sun_at(),
                    inside: sites().any(|site| site.home.holds(site.inside(eye))),
                    under: under(eye),
                    lens: [2.0 * tall * wide, 2.0 * tall, NEAR, FAR],
                },
            );
        }
        // Prepare the next part only now, so that this picture did not wait for it.
        self.stats.draws +=
            self.painter
                .work(&self.gl, self.fixed.empty, frame.dt, frame.clouds)?;
        self.prepare()
    }

    /// How far a place on a house is drawn from where the simulation has it.
    fn bent(&self, at: Vec3) -> Vec3 {
        let nearest = |site: &&Site| (at.z - site.middle).abs();
        let site = self
            .sites
            .iter()
            .min_by(|a, b| nearest(a).total_cmp(&nearest(b)));
        site.and_then(|site| Some((site, site.home.crook?)))
            .map_or(Vec3::ZERO, |(site, crook)| {
                site.outside(crook.apply(site.inside(at))) - at
            })
    }

    fn remove_houses(&mut self) {
        self.building = None;
        for house in self.houses.drain(..) {
            house.model.free(&self.gl);
            house.small.free(&self.gl);
            house.poses.free(&self.gl);
        }
    }

    /// One step of the loading work.
    fn prepare(&mut self) -> Result<(), String> {
        let gl = &self.gl;
        // Both every time, so no short cut.
        self.detailed = self.fixed.detail.make(gl, 1) & self.fixed.cracks.make(gl, 64);
        self.stage = match std::mem::replace(&mut self.stage, Stage::Ready) {
            Stage::Compile => {
                let shadow =
                    |p| Program::start(gl, &shader::shadow_vertex(p), shader::SHADOW_FRAGMENT);
                let mut pending = vec![
                    shadow(Placing::Joints)?,
                    Program::start(
                        gl,
                        &shader::solid_vertex(Placing::Pieces),
                        &shader::solid_fragment(),
                    )?,
                    shadow(Placing::Pieces)?,
                    Program::start(gl, shader::SPRITE_VERTEX, shader::SPRITE_FRAGMENT)?,
                    Program::start(gl, &fall_vertex(), FALL_FRAGMENT)?,
                ];
                pending.extend(Finish::start(gl)?);
                pending.extend(Painter::start(gl)?);
                Stage::Link(pending)
            }
            Stage::Link(pending) => {
                let done: Vec<Program> = pending
                    .into_iter()
                    .map(|p| p.finish(gl))
                    .collect::<Result<_, _>>()?;
                let [
                    shadow,
                    piece,
                    piece_shadow,
                    sprite,
                    fall,
                    air,
                    corners,
                    smooth,
                    blur,
                    join,
                    paint,
                    draw,
                ] = done.try_into().map_err(|_| "a shader is missing")?;
                self.later = Some(Later {
                    shadow,
                    piece,
                    piece_shadow,
                    sprite,
                    fall,
                    finish: Finish::new([air, corners, smooth, blur, join]),
                });
                self.painter.compiled([paint, draw]);
                Stage::Ready
            }
            Stage::Ready => {
                self.build()?;
                if let (Some(garden), false) = (&mut self.garden, self.garden_settled) {
                    // What hangs over a hole already lies in it.
                    self.props.fall(60.0);
                    garden.place(&self.gl, &self.props);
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
                coarse: Model::new(&self.gl, &wars_art::coarse::far(&character))?,
                shadow: Model::new(&self.gl, &wars_art::coarse::coarse(&character.mesh, 0.15))?,
                character,
            });
        }
        Ok(())
    }

    fn draw_shadows(&mut self, people: &[Posed], tools: &[Drawn], dt: f32) {
        let Some(later) = &self.later else { return };
        let (parts, moving) = self
            .shadows
            .due(!people.is_empty() || !tools.is_empty(), dt);
        let gl = &self.gl;
        let matrix = self.shadow_view.to_cols_array();
        let begin = |p: &Program| {
            p.bind(gl, &[("u_poses", 2)]);
            p.set(gl, "u_shadow_proj", &matrix);
        };
        let last = parts.contains(&(PARTS - 1));
        if !parts.is_empty() {
            self.fixed.begin_still_shadows(gl, parts.start == 0);
        }
        for part in parts.clone() {
            if part < PARTS - 1 {
                begin(&later.shadow);
                let still = [Mat4::IDENTITY; MAX_JOINTS];
                later.shadow.set(gl, "u_joints", floats(&still));
                let ground = &self.ground;
                self.stats
                    .add(ground.draw_shadow(gl, &self.shadow_view, part > 0));
            } else if let Some(garden) = &self.garden {
                begin(&later.piece_shadow);
                garden.poses.bind(gl);
                count(&mut self.stats, &garden.shadow).draw(gl);
            }
        }
        // The houses are in one map or the other.
        let houses = |stats: &mut Stats| {
            begin(&later.piece_shadow);
            for house in &self.houses {
                house.poses.bind(gl);
                stats.add((1, house.skin.shadow));
                house.model.draw_first(gl, house.skin.shadow);
            }
        };
        if last && self.shadows.house_is_still {
            houses(&mut self.stats);
        }
        if moving {
            self.fixed.begin_moving_shadows(gl);
            if !self.shadows.house_is_still {
                houses(&mut self.stats);
            }
            begin(&later.shadow);
            for p in people.iter().filter(|p| p.seen(&self.shadow_view)) {
                later.shadow.set(gl, "u_joints", floats(&p.joints));
                count(&mut self.stats, &self.models[p.model].shadow).draw(gl);
            }
            let seen = tools
                .iter()
                .filter(|t| !matches!(t.shape, Shape::Storm(_)))
                .filter(|t| ball_seen(&self.shadow_view, t.ball.0, t.ball.1))
                .filter_map(|t| Some((self.shed.shadow(t.shape)?, t)));
            self.stats.add(draw_tools(gl, &later.shadow, seen));
            let shades: Vec<Drawn> = tools
                .iter()
                .filter(|t| matches!(t.shape, Shape::Storm(_)))
                .map(|t| weather::shade(t, &self.shadow_view))
                .collect();
            let seen = shades
                .iter()
                .filter_map(|t| Some((self.shed.shadow(t.shape)?, t)));
            self.stats.add(draw_tools(gl, &later.shadow, seen));
        }
        if moving || !parts.is_empty() {
            self.fixed.end_shadows(gl);
        }
    }

    /// `clear` is how clearly one sees each of the `tools`, from 0 to 1. Returns the camera.
    fn draw_picture<'a>(
        &mut self,
        frame: &Frame,
        people: &[Posed],
        (tools, clear): (&'a [Drawn], &[f32]),
    ) -> Mat4 {
        let gl = &self.gl;
        let eye = Vec3::from(frame.eye);
        let turn = look(frame);
        let forward = turn * Vec3::NEG_Z;
        let aspect = frame.size.0 as f32 / frame.size.1.max(1) as f32;
        let camera = opengl::perspective(FIELD_OF_VIEW, aspect, NEAR, FAR)
            * view::look_to_mat4(eye, forward, turn * Vec3::Y);
        let marks = marks(frame.marks, eye).to_cols_array();
        let lamps = lamps::nearest(self.houses.iter().flat_map(|h| &h.lamps), eye);

        // The eye decides on fog and lamp; each surface decides on its own daylight.
        let under = under(eye);
        let (garden, tunnel) = (self.mood, Mood::tunnel());
        let sky = [self.sky.air.top, self.sky.air.away].map(Rgb::linear);
        let smoke = frame.smoke.clamp(0.0, 1.0) * (1.0 - under);
        let grey = palette::HAIR_GREY.linear();
        // At night it is as dim as what is around it.
        let grey = grey.map(|c| c * (1.0 - 0.75 * self.sky.daylight.dark));
        let thick = |[r, g, b, density]: [f32; 4]| {
            let k = |from: f32, to: f32| from + (to - from) * smoke;
            [
                k(r, grey[0]),
                k(g, grey[1]),
                k(b, grey[2]),
                k(density, SMOKE[0]),
            ]
        };
        let mood = Mood {
            fog: thick(garden.mix(tunnel, under).fog),
            lamp: garden.mix(tunnel, under.max(0.25)).lamp,
            ..garden
        };
        let deep = tunnel.sky;
        let dark = self.sky.daylight.dark;
        self.painter.show(gl);
        let [toward, side] = self.sky.haze();
        let toward = {
            let [r, g, b, _] = thick([toward[0], toward[1], toward[2], 0.0]);
            [r, g, b, toward[3]]
        };
        let half = self.half;
        // What is near stays clear in daylight. A tunnel is dim from the eye on.
        let [hazy, glow] = HAZE.map(|k| k * (1.0 - under) * (1.0 - smoke));
        // Smoke begins right at the eye, and the shader adds this to where it begins.
        let hazy = hazy - LATE * smoke;
        let air = [hazy, glow, self.time, dark];
        let roofs = weather::roofs(self.houses.iter().map(|h| &h.shelter));
        let stands = [0, 1].map(|i| self.houses.get(i).map_or(1.0, |h| h.stands));
        let (low, scale) = self
            .days
            .as_ref()
            .map_or((Vec3::ZERO, Vec3::ZERO), Days::frame);
        let light = |p: &Program| {
            let samplers = [
                ("u_pattern", 0),
                ("u_shadow", 1),
                ("u_poses", 2),
                ("u_detail", 3),
                ("u_yard", YARD as i32),
                ("u_cracks", CRACKS as i32),
                ("u_clouds", AFTER as i32),
                ("u_turf", TURF as i32),
                ("u_daylight", Volume::SLOT as i32),
            ];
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
            p.set(gl, "u_marks", &marks);
            p.set(gl, "u_rooms", lamps.as_flattened());
            p.set(gl, "u_air", &air);
            p.set(gl, "u_toward", &toward);
            p.set(gl, "u_sunside", &side);
            p.set(gl, "u_zenith", &sky[0]);
            p.set(gl, "u_horizon", &sky[1]);
            p.set(gl, "u_plot", &[half.x, half.y, stands[0], stands[1]]);
            p.set(
                gl,
                "u_near",
                &[
                    if frame.rich { 5.0 } else { 0.0 },
                    if frame.fine { 2.2 } else { 0.0 },
                    0.0,
                    0.0,
                ],
            );
            p.set(gl, "u_grow", &[0.0; 4]);
            p.set(gl, "u_house", &[0.0; 4]);
            p.set(gl, "u_wind", &[air[2], 0.0, half.x, half.y]);
            p.set(gl, "u_day_low", &low.to_array());
            p.set(gl, "u_day_scale", &scale.to_array());
        };

        self.fixed
            .begin_picture(gl, frame.size, [0, 1, 2].map(|i| mood.fog[i].sqrt()));
        if let Some(later) = &self.later {
            light(&later.piece);
            for (house, site) in self.houses.iter().zip(&self.sites) {
                if !house.open && !ball_seen(&camera, house.ball.0, house.ball.1) {
                    continue;
                }
                let eye = site.inside(eye);
                let inside = site.home.holds(eye);
                let rooms = if inside || house.open || house.ajar {
                    &house.rooms[..]
                } else {
                    &[]
                };
                // From inside one sees through the windows.
                let solid = house
                    .skin
                    .seen(house.tight && !house.ajar && !inside, !inside);
                house.poses.bind(gl);
                let (w, d) = site.house;
                let old = [w * 0.5, d * 0.5, site.home.age, 0.0];
                later.piece.set(gl, "u_house", &old);
                let seen = |middle: Vec3, radius: f32| {
                    let on_plot = site.turn() * middle + Vec3::Z * site.middle;
                    ball_seen(&camera, on_plot, radius)
                };
                for range in rooms::visible(rooms, solid, eye, !house.open, seen) {
                    self.stats.add((1, range.len() as u32));
                    house.model.draw_range(gl, range);
                }
                if self.grown > 0.0 {
                    // The other house is never close, so its larger shapes always show.
                    let [near, far] = if site.middle > 0.0 {
                        FINE
                    } else {
                        [60.0, 80.0]
                    };
                    // Rubble does without them. They shrink while the house comes down.
                    let whole = ((house.stands - RUBBLE[0]) / (RUBBLE[1] - RUBBLE[0])).min(1.0);
                    let grown = house.small.grown.min(whole);
                    later.piece.set(gl, "u_grow", &[near, far, grown, 0.0]);
                    let place = Mat4::from_rotation_translation(site.turn(), Vec3::Z * site.middle);
                    if grown > 0.0
                        && let Some((model, zones)) = &house.small.fine
                    {
                        for range in zones.near(&(camera * place), eye, far) {
                            self.stats.add((1, range.len() as u32));
                            model.draw_range(gl, range);
                        }
                    }
                    later.piece.set(gl, "u_grow", &[0.0; 4]);
                    if house.open
                        && let Some(torn) = &house.small.torn
                        && torn.triangles() > 0
                    {
                        count(&mut self.stats, torn).draw(gl);
                    }
                }
            }
            if let Some(garden) = &self.garden {
                garden.poses.bind(gl);
                later.piece.set(gl, "u_house", &[0.0; 4]);
                let wind = [air[2], 1.0, half.x, half.y];
                later.piece.set(gl, "u_wind", &wind);
                for range in garden.zones.seen(&camera, eye) {
                    self.stats.add((1, range.len() as u32));
                    garden.model.draw_range(gl, range);
                }
                if self.grown > 0.0 {
                    let [near, far] = foliage::REACH;
                    later.piece.set(gl, "u_grow", &[near, far, self.grown, 0.0]);
                    self.fixed.both_sides(gl, true);
                    for range in garden.leaves.1.near(&camera, eye, far) {
                        self.stats.add((1, range.len() as u32));
                        garden.leaves.0.draw_range(gl, range);
                    }
                    self.fixed.both_sides(gl, false);
                }
            }
        }
        light(&self.solid);
        self.solid
            .set(gl, "u_joints", floats(&[Mat4::IDENTITY; MAX_JOINTS]));
        self.stats.add(self.ground.draw(gl, &camera));
        self.stats
            .add(self.meadow.draw(gl, &self.solid, &camera, eye, self.grown));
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

        let seen = |t: &'a Drawn| {
            let model = self.shed.model(t, eye)?;
            ball_seen(&camera, t.ball.0, t.ball.1).then_some((model, t))
        };
        let tools = || tools.iter().zip(clear);
        let (storms, others): (Vec<_>, Vec<_>) = tools()
            .filter(|(_, clear)| **clear >= 1.0)
            .filter_map(|(t, _)| seen(t))
            .partition(|(_, t)| matches!(t.shape, Shape::Storm(_)));
        self.stats.add(draw_tools(gl, &self.solid, others));
        if !storms.is_empty() {
            // Something that is about to land draws no ring on a cloud.
            self.solid.set(gl, "u_marks", &[0.0; 16]);
            self.stats.add(draw_tools(gl, &self.solid, storms));
            self.solid.set(gl, "u_marks", &marks);
        }

        let veil = [grey[0], grey[1], grey[2], SMOKE[1] * smoke];
        if self.painter.begin(gl, &camera, veil) {
            self.fixed.draw_sky(gl);
            self.stats.draws += 1;
        }

        // The sky shows through a plane in the haze.
        for (t, clear) in tools().filter(|(_, clear)| (0.01..1.0).contains(*clear)) {
            self.solid.bind(gl, &[]);
            self.fixed.begin_glass(gl, *clear);
            self.stats.add(draw_tools(gl, &self.solid, seen(t)));
            self.fixed.end_glass(gl);
        }

        if let Some(later) = &self.later {
            for (house, site) in self.houses.iter().zip(&self.sites) {
                if site.home.holds(site.inside(eye)) {
                    self.fixed.begin_glass(gl, GLASS);
                    later.piece.bind(gl, &[]);
                    house.poses.bind(gl);
                    let glass = house.skin.glass..house.skin.outside;
                    self.stats.add((1, glass.len() as u32));
                    house.model.draw_range(gl, glass);
                    self.fixed.end_glass(gl);
                }
            }
        }

        self.effects.float(eye, dark, self.time, under == 0.0);
        let sprites = self.effects.sprites(eye);
        if let Some(later) = &self.later {
            let [day, night] = [garden, tunnel].map(|m| {
                Vec3::from(m.sun) * 0.7
                    + Vec3::from(m.sky)
                    + Vec3::new(m.lamp[0], m.lamp[1], m.lamp[2]) * 0.25
            });
            let lit = day.lerp(night, under);
            let drops = weather::fall(
                gl,
                &later.fall,
                self.fixed.empty,
                &Fall {
                    storms: frame.storms,
                    camera: &camera,
                    eye,
                    light: lit,
                    roofs: &roofs,
                    clock: self.time,
                },
            );
            self.stats.add((u32::from(drops > 0), drops));
            if sprites.is_empty() {
                return camera;
            }
            later.sprite.bind(gl, &[("u_pattern", 0)]);
            later.sprite.set(gl, "u_view_proj", &camera.to_cols_array());
            later
                .sprite
                .set(gl, "u_right", &(turn * Vec3::X).to_array());
            later.sprite.set(gl, "u_up", &(turn * Vec3::Y).to_array());
            later.sprite.set(gl, "u_light", &lit.to_array());
            self.fixed.draw_sprites(gl, sprites);
            self.stats.draws += 1;
        }
        camera
    }

    /// Comes last. The program keeps its light from [`Self::draw_picture`].
    fn draw_hands(&mut self, frame: &Frame, hands: &Hands) {
        let gl = &self.gl;
        let eye = Mat4::from_rotation_translation(look(frame), frame.eye.into());
        self.fixed.begin_hands(gl);
        self.solid.bind(gl, &[]);
        for t in self.shed.hands(hands, eye) {
            if let Some(model) = self.shed.model(&t, frame.eye.into()) {
                self.solid.set(gl, "u_joints", floats(&t.joints));
                count(&mut self.stats, model).draw(gl);
            }
        }
        self.fixed.end_hands(gl);
    }
}

/// How far the eye is below the lawn: 0 in daylight, 1 in the gloom of a hole.
fn under(eye: Vec3) -> f32 {
    ((-0.25 - eye.y) / 0.9).clamp(0.0, 1.0)
}

/// Turns the eye, which looks along -Z.
fn look(frame: &Frame) -> Quat {
    Quat::from_euler(EulerRot::YXZ, -frame.yaw, frame.pitch, 0.0)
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

/// The sun's view of both houses and the lawn between them. Things farther out throw no shadow,
/// so that the map stays sharp.
fn shadow_view(sites: &[Site; 2], sun: Vec3, half_width: f32) -> Mat4 {
    /// Rubble lands at most this far from a house.
    const AROUND: f32 = 3.0;
    /// The highest chimney.
    const TOP: f32 = 10.0;
    let long = sites
        .iter()
        .map(|s| s.middle.abs() + s.house.1 * 0.5 + AROUND)
        .fold(0.0, f32::max);
    let wide = sites
        .iter()
        .map(|s| s.house.0 * 0.5 + AROUND)
        .fold(0.0, f32::max)
        .min(half_width);
    // Lined up with the long side of the plot, the map wastes the least.
    let turn = Mat4::from_mat3(Mat3::from_mat4(view::look_to_mat4(
        Vec3::ZERO,
        -sun,
        Vec3::Z,
    )));
    let (mut low, mut high) = (Vec3::INFINITY, Vec3::NEG_INFINITY);
    for i in 0..8 {
        let side = |bit: i32, a: f32, b: f32| if i >> bit & 1 == 0 { a } else { b };
        let corner = Vec3::new(
            side(0, -wide, wide),
            side(1, -1.0, TOP),
            side(2, -long, long),
        );
        let p = turn.transform_point3(corner);
        (low, high) = (low.min(p), high.max(p));
    }
    // The eye of this view looks along -Z, so the nearest point has the largest z.
    opengl::orthographic(low.x, high.x, low.y, high.y, -high.z - 1.0, -low.z + 1.0) * turn
}

impl House {
    fn new(gl: &glow::Context, site: &Site, built: Build) -> Result<Self, String> {
        let (home, turn) = (&site.home, site.turn());
        let Build {
            pieces,
            places,
            dressed:
                Dressed {
                    mesh,
                    skin,
                    lamps,
                    rooms,
                    ..
                },
            ball: (middle, radius),
            baker,
            ..
        } = built;
        let poses = Poses::new(gl, pieces.len() + home.bodies().count())?;
        let bend = |at: Vec3| home.crook.map_or(at, |c| c.apply(at));
        let furniture = home.bodies().map(|body| {
            let drawn = bend(body.middle);
            Rest {
                at: site.outside(body.middle),
                bent: turn * (drawn - body.middle),
                drawn,
                turn: Quat::from_rotation_y(body.yaw),
            }
        });
        let mut house = Self {
            model: Model::new(gl, &mesh)?,
            skin,
            small: Small::default(),
            solid: Solid::new(&pieces),
            looked: places.clone(),
            broke: false,
            lamps: lamps
                .into_iter()
                .map(|l| l.on_plot(turn, site.middle))
                .collect(),
            shelter: Shelter::new(home, &pieces, turn, site.middle),
            rooms,
            open: false,
            tight: true,
            doors: pieces
                .iter()
                .map(|piece| trim::filling(piece) == Some(Filling::Door))
                .collect(),
            ajar: false,
            stands: 1.0,
            ball: (turn * middle + Vec3::Z * site.middle, radius),
            texels: vec![0.0; poses.len()],
            places: Vec::new(),
            cast: vec![0.0; poses.len()],
            patched: vec![false; pieces.len()],
            poses,
            pieces: pieces.len(),
            rest: pieces
                .iter()
                .zip(places)
                .map(|(own, place)| {
                    let at = Vec3::from(own.position);
                    let drawn = bend(at);
                    Rest {
                        at: place,
                        bent: turn * (drawn - at),
                        drawn,
                        turn: Quat::from_array(own.rotation),
                    }
                })
                .chain(furniture)
                .collect(),
        };
        let standing: Vec<Place> = house
            .rest
            .iter()
            .map(|rest| Place {
                position: rest.at.to_array(),
                rotation: (turn * rest.turn).to_array(),
                crack: 0.0,
                size: 1.0,
            })
            .collect();
        let (own, furniture) = standing.split_at(pieces.len());
        house.move_to(gl, own, furniture);
        if home.age > 0.0 {
            let most = TORN[usize::from(site.middle <= 0.0)];
            house.small = Small::new(pieces, baker, most);
        }
        Ok(house)
    }

    /// Shows what sticks out of the pieces whose neighbours are gone.
    fn tear(&mut self, gl: &glow::Context) {
        if self.open {
            let rest = |i: usize| self.rest[i].at;
            self.small.tear(gl, &self.places, rest);
        }
    }

    /// Returns whether a piece moved enough for a new shadow. More cracks alone do not count.
    fn move_to(&mut self, gl: &glow::Context, pieces: &[Place], furniture: &[Place]) -> bool {
        let (mut moved, mut changed) = (false, false);
        self.ajar = false;
        let places = (0..).zip(pieces).chain((self.pieces..).zip(furniture));
        for (number, place) in places {
            let patched = self.patched.get(number) == Some(&true);
            let crack = if patched { PATCHED } else { place.crack };
            let place = &Place { crack, ..*place };
            // Most pieces stand still in most frames. Their last shadow is still right too.
            match self.places.get_mut(number) {
                Some(last) if last == place => continue,
                Some(last) => *last = *place,
                None => self.places.push(*place),
            }
            let rest = &self.rest[number];
            let texels = 8 * number..8 * (number + 1);
            let cast = &self.cast[texels.clone()];
            let out = &mut self.texels[texels];
            // The vertices are in the resting place already, so take that back out.
            let rotation = Quat::from_array(place.rotation) * rest.turn.conjugate();
            let place_at = Vec3::from(place.position);
            // The bend of the house fades while a piece moves away, so that it lands where the
            // simulation has it.
            let bent = rest.bent * (1.0 - place_at.distance(rest.at)).max(0.0);
            let shift = place_at + bent - rotation * rest.drawn * place.size;
            let [x, y, z] = shift.to_array();
            // The shader reads the size from the length.
            let [i, j, k, w] = (rotation * place.size.sqrt()).to_array();
            let new = [x, y, z, crack, i, j, k, w];
            moved |= (0..8).any(|i| i != 3 && (new[i] - cast[i]).abs() > STEADY);
            changed |= new != out;
            let away = place_at.distance(rest.at);
            // A door that opens changes nothing, because people go in and out all the time.
            if let Some(looked) = self.looked.get_mut(number)
                && looked.distance(place_at) > MOVED
                && !self.doors[number]
            {
                (*looked, self.broke) = (place_at, true);
            }
            let level = (place_at.y - rest.at.y).abs() < GAP;
            if away > GAP && level && self.doors.get(number) == Some(&true) {
                // It only turns, and somebody may close it again.
                self.ajar = true;
            } else {
                self.open |= away > 0.05;
                self.tight &= away < GAP;
            }
            out.copy_from_slice(&new);
        }
        if changed {
            // The simulation has the same order: first the pieces, then the furniture.
            let built =
                |(place, rest): (&Place, &Rest)| Vec3::from(place.position).distance(rest.at) < 0.5;
            let stand = pieces.iter().zip(&self.rest).filter(|&p| built(p)).count();
            self.stands = stand as f32 / pieces.len().max(1) as f32;
            let place = |i: usize| pieces.get(i).or(furniture.get(i.wrapping_sub(self.pieces)));
            let moved = |i: usize| {
                place(i).map_or(0.0, |p| Vec3::from(p.position).distance(self.rest[i].at))
            };
            self.rooms.iter_mut().for_each(|r| r.follow(moved));
            self.lamps.iter_mut().for_each(|l| l.follow(moved));
            self.shelter.follow(moved);
            self.tear(gl);
            self.poses.write(gl, &self.texels);
        }
        if moved {
            self.cast.copy_from_slice(&self.texels);
        }
        moved
    }
}

impl Stands for House {
    fn solid(&self) -> &Solid {
        &self.solid
    }

    fn place(&self, piece: usize) -> (Vec3, Quat) {
        let (place, rest) = (&self.places[piece], &self.rest[piece]);
        let at = Vec3::from(place.position);
        let bent = rest.bent * (1.0 - at.distance(rest.at)).max(0.0);
        (at + bent, Quat::from_array(place.rotation))
    }
}

fn count<'a>(stats: &mut Stats, model: &'a Model) -> &'a Model {
    stats.draws += 1;
    stats.triangles += model.triangles();
    model
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_shadow_map_holds_both_houses() {
        let site = |middle| Site {
            house: (10.0, 8.0),
            middle,
            ..Site::default()
        };
        let view = shadow_view(
            &[site(12.0), site(-12.0)],
            Sky::default().mood().sun_dir,
            9.0,
        );
        for x in [-5.0, 5.0] {
            for y in [0.0, 9.0] {
                for z in [-16.0, 0.0, 16.0] {
                    let p = view.project_point3(Vec3::new(x, y, z));
                    assert!(p.abs().max_element() <= 1.0, "{x} {y} {z}: {p}");
                }
            }
        }
    }
}
