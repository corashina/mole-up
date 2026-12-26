//! Hands the state of a fight to the renderer. It knows nothing about the browser.

use std::f32::consts::PI;

use wars_art::garden::Lot;
use wars_art::home::{Body, Home};
use wars_core::{Owner, Who};
use wars_feel::Sway;
use wars_levels::{House, PartKind, Plot, Rules};
use wars_render::{
    Action, Animal, Burst, Catapult, Frame, Hands, Hold, Kind, Level, Mark, Person, Piece,
    PieceKind, PieceMaterial, PieceVertex, Place, Plane, Renderer, Site, Soil, SoilVertex, Storm,
    Thing, ThingKind,
};
use wars_rival::Doing;
use wars_sim::{Furniture, MissileKind, Pose, STEP, Sim, SoilMesh, Solid, Vector};
use wars_tools::{CloudKind, Item, Load, Model, Part, Plane as Called, Threat, Tools, Weapon};

use crate::family::{Shown, body};
use crate::things::{flies, laid, thing};
use crate::tumble::{self, Sight, Tumble};
use crate::{Fight, Helper, animals, both_hands, carried, neighbours, obstacles::solid};

/// Digging changes a few chunks at a time. The rest wait for the next frame.
const CHUNKS_PER_FRAME: usize = 4;
/// While a fight loads, the page looks at the time after this many.
const CHUNKS_PER_LOAD: usize = 32;
/// The models of rooms' supports are this high, in metres.
const SUPPORT: f32 = 2.4;
/// Your family is not drawn closer to your eyes than this, in metres.
const TOO_CLOSE: f32 = 0.6;
/// Nobody of them is taller.
const TALLEST: f32 = 2.0;
/// Seconds for which the neighbour's arm follows a rock.
const THROW: f32 = 0.6;
/// Smoke around your eye gets thin when it has so many seconds left.
const THINS: f32 = 0.8;

/// What a picture needs to know besides the fight.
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
    pub hands: Option<Hands>,
    /// Whether there is time for light in the air and a glow.
    pub rich: bool,
    /// Whether there is time for small shapes near the eye.
    pub fine: bool,
    /// How much time there is for painting clouds, from 0 to 1.
    pub clouds: f32,
    /// The player wants no flashes.
    pub calm: bool,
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
    /// Those of the furniture alone. Kept between pictures, to save memory work.
    furniture_places: Vec<Place>,
    /// What [`Sim::looks`] said when `places` were worked out.
    looks: [u32; 2],
    things: Vec<Thing>,
    /// The same for what newer tools show.
    parts: Vec<Part>,
    /// Furniture of both houses that falls by itself, where it stands at the start.
    furniture: Vec<Body>,
    /// What else is in your way in your house and garden.
    solids: Vec<Solid>,
    /// The two houses whose models the renderer has, and the one whose sky it has, by their ids.
    houses: Option<[String; 3]>,
    /// The looks of the houses, until the renderer has all of them.
    homes_due: Option<Vec<Home>>,
    /// Houses that the renderer does not have yet.
    houses_due: usize,
    /// What the neighbour looks like.
    neighbour: Kind,
    /// The camera during your own fall.
    tumble: Tumble,
    /// Number of limp bodies in the last picture.
    limp: usize,
    /// How deep your eye is in smoke, from 0 to 1.
    smoke: f32,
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
            furniture_places: Vec::new(),
            looks: [0; 2],
            things: Vec::new(),
            parts: Vec::new(),
            furniture: Vec::new(),
            solids: Vec::new(),
            houses: None,
            homes_due: None,
            houses_due: 0,
            neighbour: Kind::Homeowner,
            tumble: Tumble::default(),
            limp: 0,
            smoke: 0.0,
        })
    }

    /// Starts to show a new fight between yours and the neighbour's house, under the sky of the
    /// house with the id `sky`. [`View::plan_next`] and then [`View::load_next`] do the work.
    pub fn load(&mut self, houses: [&House; 2], sky: &str) {
        let [yours, theirs] = houses.map(|house| house.id.clone());
        let ids = [yours, theirs, sky.to_owned()];
        self.places.clear();
        self.neighbour = neighbours::body(&ids[Owner::Neighbour.index()]);
        self.tumble = Tumble::default();
        if self.houses.as_ref() == Some(&ids) && self.homes_due.is_none() && self.houses_due == 0 {
            self.renderer.restart();
            return;
        }
        self.houses = Some(ids);
        self.houses_due = houses.len();
        self.homes_due = Some(Vec::new());
    }

    /// Plans how the next house looks, or the gardens after them. Returns whether there was
    /// anything left to plan. Call it with the houses from [`View::load`].
    pub fn plan_next(&mut self, houses: [&House; 2], rules: &Rules) -> bool {
        let Some(mut homes) = self.homes_due.take() else {
            return false;
        };
        if let Some(house) = houses.get(homes.len()) {
            homes.push(wars_homes::home(house));
            self.homes_due = Some(homes);
            return true;
        }
        let plot = Plot::new(houses, rules);
        let [x, z] = plot.half;
        self.furniture.clear();
        for (owner, home) in Owner::BOTH.into_iter().zip(&homes) {
            self.furniture
                .extend(wars_homes::furniture(home, &plot, owner));
        }
        // Only you walk through a house, and the fence keeps you on your side.
        let you = Owner::You;
        let (own, home) = (houses[you.index()], &homes[you.index()]);
        self.solids = wars_homes::solids(home, own, &plot, you)
            .iter()
            .map(solid)
            .collect();
        if let (Some(home), Some([.., sky])) = (homes.last_mut(), &self.houses) {
            home.sky = wars_homes::sky(sky);
        }
        let mut homes = homes.into_iter();
        self.renderer.set_level(Level {
            half: (x, z),
            fence_height: plot.fence_height,
            sites: Owner::BOTH.map(|owner| {
                let home = homes.next().expect("each house has a look");
                let Lot { house, middle, .. } =
                    wars_homes::lot(&home, houses[owner.index()], &plot, owner);
                Site {
                    house,
                    middle,
                    home,
                }
            }),
        });
        true
    }

    /// The furniture that falls by itself, for [`wars_sim::Sim::furnish`].
    #[must_use]
    pub fn furniture(&self) -> Vec<Furniture> {
        self.furniture.iter().map(boxed).collect()
    }

    /// What else is in your way, for [`wars_sim::Sim::stand`].
    #[must_use]
    pub fn solids(&self) -> &[Solid] {
        &self.solids
    }

    /// Loads the next part of a fight: some of the soil, a part of a house or of the gardens, or
    /// the neighbour. Returns whether there was anything left to load.
    ///
    /// # Errors
    /// If the graphics card is out of memory.
    pub fn load_next(&mut self, sim: &mut Sim) -> Result<bool, String> {
        let chunks = sim.take_changed_chunks(CHUNKS_PER_LOAD);
        if !chunks.is_empty() {
            self.draw_soil(sim, &chunks)?;
            return Ok(true);
        }
        // Finishes one house before the next.
        if self.renderer.build()? {
            return Ok(true);
        }
        if self.houses_due > 0 {
            let owner = Owner::BOTH[Owner::BOTH.len() - self.houses_due];
            self.houses_due -= 1;
            self.renderer.add_house(pieces(sim, owner));
            return Ok(true);
        }
        self.renderer.expect(self.neighbour)?;
        self.renderer.expect(Kind::Player)?;
        Ok(false)
    }

    /// Gets the models of your family ready before a picture needs them.
    ///
    /// # Errors
    /// If the graphics card is out of memory.
    pub fn expect(&mut self, family: &[Helper]) -> Result<(), String> {
        let mut kinds = family.iter().map(|one| body(one.who));
        kinds.try_for_each(|kind| self.renderer.expect(kind))
    }

    fn draw_soil(&mut self, sim: &Sim, chunks: &[usize]) -> Result<(), String> {
        for &chunk in chunks {
            sim.soil().mesh_chunk(chunk, &mut self.mesh);
            self.vertices.clear();
            self.vertices
                .extend(self.mesh.corners.iter().map(|corner| SoilVertex {
                    position: corner.position.to_array(),
                    normal: corner.normal.to_array(),
                    soil: if corner.wet { Soil::Mud } else { Soil::Topsoil },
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
    pub fn frame(&mut self, fight: &mut Fight, moment: &Moment) -> Result<(), String> {
        let blend = moment.blend;
        let chunks = fight.take_changed_chunks(CHUNKS_PER_FRAME);
        self.draw_soil(fight.sim(), &chunks)?;
        for (burst, at, direction) in fight.dust_mut().take() {
            if !(moment.calm && matches!(burst, Burst::Flash(..))) {
                self.renderer.burst(burst, at, direction);
            }
        }
        for piece in fight.take_patched() {
            self.renderer.patch(piece);
        }
        let sim = fight.sim();
        let moved = self.follow_pieces(fight, moment.look[0], blend);
        self.things.clear();
        self.things.extend(things(fight, blend));
        self.parts.clear();
        fight.tools().show(&mut self.parts);
        let own = Sight {
            eye: moment.eye(sim.person().eye_between(blend)),
            look: [
                moment.look[0] + moment.sway.yaw,
                moment.look[1] + moment.sway.pitch,
            ],
        };
        let Sight { eye, look } = self.tumble.sight(sim, own, blend, moment.seconds);
        let around = smoke_at(fight.tools(), eye);
        self.smoke += (around - self.smoke) * (1.0 - (-4.0 * moment.seconds).exp());
        let them = Shown {
            who: Who::Neighbour,
            kind: self.neighbour,
            seen: fight.neighbour(blend),
            since_throw: fight.since_throw(),
        };
        // Nobody wants to look through the inside of a head.
        let close = |one: &Shown| {
            let way = one.seen.at - eye;
            one.seen.at.y + TALLEST > eye.y && way.with_y(0.0).length() < TOO_CLOSE
        };
        let family = fight.family().shown(blend).filter(|one| !close(one));
        let everybody = std::iter::once(them).chain(family);
        let runs = |who| {
            let moved = fight.neighbour(1.0).at - fight.neighbour(0.0).at;
            who == Who::Neighbour && moved.length() > STEP
        };
        let mut people: Vec<_> = everybody
            .map(|one| {
                let who = one.who;
                let mut person = person(one, fight, blend);
                if person.limp.is_none() {
                    let (parts, things) = (&mut self.parts, &mut self.things);
                    both_hands::theirs(parts, things, fight.tools(), who, runs(who), &mut person);
                }
                person
            })
            .collect();
        people.extend(self.tumble.you(sim, eye, blend));
        self.limp = people.iter().filter(|one| one.limp.is_some()).count();
        // Your own hands show your vacuum cleaner, and your trampoline until it shoots up.
        let yours = |part: &Part| Owner::of_side(part.at.z) == Owner::You;
        let up = self
            .parts
            .iter()
            .filter(|part| part.model == Model::Spring && yours(part))
            .map(|part| part.stretch)
            .fold(0.0, f32::max);
        self.parts.retain(|part| match part.model {
            Model::Vacuum => !yours(part),
            Model::Trampoline => up > 0.0 || !yours(part),
            _ => true,
        });
        let hands = both_hands::yours(&mut self.parts, fight.tools(), moment.hands, eye, look);
        let hands = hands.map(|hands| match hands.hold {
            Hold::Tool {
                kind: kind @ ThingKind::Trampoline,
                ..
            } => Hands {
                hold: Hold::Tool {
                    kind,
                    on: up.min(1.0),
                },
                ..hands
            },
            _ => hands,
        });
        for part in &mut self.parts {
            if part.model == Model::Paint {
                *part = laid(sim, *part);
            }
        }
        self.things.extend(self.parts.iter().map(thing));
        let animals = fight.tools().animals();
        let animals: Vec<Animal> = {
            let eye = sim.person().eye_between(blend);
            animals
                .iter()
                .map(|one| animals::animal(one, eye))
                .collect()
        };
        let marks: Vec<Mark> = Owner::BOTH
            .iter()
            .flat_map(|side| fight.tools().threats(*side))
            .filter(Threat::lands)
            .map(|threat| Mark {
                position: threat.at.to_array(),
                radius: threat.radius,
                left: threat.left,
            })
            .collect();
        let planes = fight.tools().planes().map(|one| plane(one, blend));
        let planes: Vec<Plane> = planes.collect();
        let catapults: Vec<Catapult> = Owner::BOTH
            .into_iter()
            .filter(|owner| fight.tools().kit(*owner).has(Item::Catapult))
            .map(|owner| carried::catapult(fight.tools().catapult(owner)))
            .collect();
        let storms: Vec<Storm> = fight.tools().storms().map(storm).collect();
        self.renderer.frame(&Frame {
            size: moment.size,
            eye: eye.to_array(),
            yaw: look[0],
            pitch: look[1],
            dt: moment.seconds,
            // Houses that are still being built need them all.
            places: if moved || !self.ready() {
                &self.places
            } else {
                &[]
            },
            people: &people,
            things: &self.things,
            animals: &animals,
            catapults: &catapults,
            planes: &planes,
            marks: &marks,
            hands: hands.filter(|_| !self.tumble.is_out()),
            rich: moment.rich,
            fine: moment.fine,
            clouds: moment.clouds,
            smoke: self.smoke,
            storms: &storms,
        })
    }

    /// Works out where all pieces and all furniture are now. Returns whether anything looks
    /// different from the last picture. `yaw` is where you look.
    fn follow_pieces(&mut self, fight: &Fight, yaw: f32, blend: f32) -> bool {
        let sim = fight.sim();
        let looks = Owner::BOTH.map(|owner| sim.looks(owner));
        let pieces = sim.pieces();
        let all_new = self.places.is_empty();
        let mut moved = all_new || looks != self.looks;
        let mut put = |places: &mut Vec<Place>, number: usize, new: Place| {
            if let Some(place) = places.get_mut(number) {
                moved |= *place != new;
                *place = new;
            } else {
                places.push(new);
            }
        };
        for (i, piece) in pieces.iter().enumerate() {
            let house = piece.owner.index();
            // Most of a house stands still for most of the time.
            let still = looks[house] == self.looks[house] && sim.piece_stands(i) && !piece.door;
            if still && !all_new {
                continue;
            }
            let new = place(
                sim.piece_pose_between(i, blend),
                sim.piece_cracks(i),
                sim.piece_size(i),
            );
            put(&mut self.places, i, new);
        }
        self.furniture_places.clear();
        self.furniture_places
            .extend((0..sim.furniture().len()).map(|object| {
                let crack = f32::from(sim.furniture_broken(object));
                let size = sim.furniture_size(object);
                place(sim.furniture_pose_between(object, blend), crack, size)
            }));
        carried::show(fight, yaw, blend, &mut self.furniture_places);
        for (object, new) in self.furniture_places.iter().enumerate() {
            put(&mut self.places, pieces.len() + object, *new);
        }
        self.looks = looks;
        moved
    }

    /// Whether everything has loaded. Until then the picture may lack shadows, garden or house.
    #[must_use]
    pub fn ready(&self) -> bool {
        self.homes_due.is_none() && self.houses_due == 0 && self.renderer.ready()
    }

    /// How many limp bodies the last picture showed.
    #[must_use]
    pub fn limp(&self) -> usize {
        self.limp
    }

    /// What the last picture cost.
    #[must_use]
    pub fn stats(&self) -> wars_render::Stats {
        self.renderer.stats()
    }
}

/// The pieces of one house for the renderer.
fn pieces(sim: &Sim, owner: Owner) -> Vec<Piece> {
    let materials: Vec<PieceMaterial> = sim.materials().map(material).collect();
    let own = sim.pieces().iter().filter(|piece| piece.owner == owner);
    own.map(|piece| {
        let Place {
            position, rotation, ..
        } = place(piece.slab.pose, 0.0, 1.0);
        let corners = piece.slab.mesh();
        Piece {
            vertices: corners
                .iter()
                .map(|corner| PieceVertex {
                    position: corner.position.to_array(),
                    normal: corner.normal.to_array(),
                    edge: corner.edge,
                })
                .collect(),
            position,
            rotation,
            material: materials[piece.material],
            kind: kind(piece.kind),
        }
    })
    .collect()
}

fn storm(storm: wars_tools::Storm) -> Storm {
    let place = |(at, much): (Vector, f32)| (at.to_array(), much);
    Storm {
        kind: storm.kind,
        at: storm.at.to_array(),
        cloud: storm.cloud,
        falls: storm.falls,
        bolt: storm.bolt.map(place),
        wind: storm.wind.map(place),
    }
}

fn person(one: Shown, fight: &Fight, blend: f32) -> Person {
    let Shown {
        who,
        kind,
        seen,
        since_throw,
    } = one;
    let action = match seen.doing {
        Doing::Standing => Action::Idle,
        Doing::Walking => Action::Walk,
        Doing::Running => Action::Run,
        Doing::Using(
            Weapon::Rocks
            | Weapon::Gnomes
            | Weapon::BowlingBall
            | Weapon::PaintBalloon
            | Weapon::FryingPan
            | Weapon::Hose,
        ) => Action::Aim,
        Doing::Using(Weapon::Slingshot) | Doing::Loading | Doing::Blocking => Action::Operate,
        Doing::Using(Weapon::Phone) => Action::Phone,
        Doing::Repairing => Action::Repair,
        Doing::Hiding => Action::Hide,
        Doing::Gloating => Action::Gloat,
        Doing::Resting => Action::Fall,
        Doing::Fetching => Action::Hide,
        // Their limp body is drawn instead.
        Doing::Down => Action::Idle,
    };
    let throws = since_throw < THROW && matches!(action, Action::Aim | Action::Idle);
    let (action, seconds) = if let Some(song) = fight.dances(who) {
        (Action::Dance, song)
    } else if throws {
        (Action::Throw, since_throw)
    } else if seen.doing == Doing::Resting {
        (action, nap(seen.seconds))
    } else {
        (action, seen.seconds)
    };
    Person {
        kind,
        action,
        seconds,
        position: seen.at.to_array(),
        // The models face the other way.
        yaw: PI - seen.yaw,
        limp: tumble::limp(fight.sim(), who, blend),
    }
}

/// Somebody who lies in the sun falls over like after a hit, but then stays there and wiggles their
/// feet. Returns the moment of [`Action::Fall`] to show.
fn nap(seconds: f32) -> f32 {
    const LIES: f32 = 0.95;
    const WIGGLE: f32 = 0.9;
    if seconds < LIES {
        seconds
    } else {
        LIES + (seconds - LIES) % WIGGLE
    }
}

/// How deep a place is in smoke, from 0 at its edge to 1.
fn smoke_at(tools: &Tools, at: Vector) -> f32 {
    let smokes = tools.clouds().iter();
    let smokes = smokes.filter(|cloud| cloud.kind == CloudKind::Smoke && cloud.left > THINS);
    let depth = smokes.map(|cloud| 1.0 - cloud.at.distance(at) / cloud.reach());
    (depth.fold(0.0, f32::max) * 2.5).min(1.0)
}

/// Everything stiff that flies or stands on the plot for the fight.
fn things(fight: &Fight, blend: f32) -> impl Iterator<Item = Thing> + '_ {
    let sim = fight.sim();
    // Its house draws flying furniture.
    let flying = sim
        .flying()
        .iter()
        .filter(|one| !matches!(one.missile.kind, MissileKind::Furniture(_)));
    let flying = flying.map(move |one| Thing {
        kind: flies(one.missile.kind),
        position: one.at_between(blend).to_array(),
        rotation: one.rotation().to_array(),
        stretch: 1.0,
    });
    let supports = sim.rooms().iter().filter_map(move |room| {
        let at = room.post?;
        // It stands in the room below, or in the room itself if there is none.
        let below = sim.room_at(at - Vector::Y);
        let stands = below.map_or(room, |below| &sim.rooms()[below]);
        Some(Thing {
            kind: ThingKind::Support,
            position: at.with_y(stands.min.y).to_array(),
            rotation: turned(0.0),
            stretch: (stands.max.y - stands.min.y) / SUPPORT,
        })
    });
    flying.chain(supports)
}

fn plane(called: &Called, blend: f32) -> Plane {
    Plane {
        position: called.position(blend).to_array(),
        yaw: called.heading.x.atan2(-called.heading.z),
        left: called.left,
        loaded: called.loaded,
        load: match called.load {
            Load::Bathtub => ThingKind::Bathtub,
            _ => ThingKind::Piano,
        },
    }
}

/// A turn to the right, as x, y, z, w.
fn turned(yaw: f32) -> [f32; 4] {
    let (sin, cos) = (-yaw / 2.0).sin_cos();
    [0.0, sin, 0.0, cos]
}

fn boxed(body: &Body) -> Furniture {
    let (middle, half) = (body.middle.to_array(), body.half.to_array());
    Furniture {
        hangs: body.hangs.map(|at| at.to_array().into()),
        name: body.name,
        ..Furniture::new(middle, body.yaw, half, body.mass)
    }
}

fn place(pose: Pose, crack: f32, size: f32) -> Place {
    Place {
        position: pose.translation.to_array(),
        rotation: pose.rotation.to_array(),
        crack,
        size,
    }
}

/// Names come from `wars_levels`. A test checks that this knows all of them.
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
        PartKind::Floor => PieceKind::Floor,
        PartKind::Wall => PieceKind::Wall,
        PartKind::Roof => PieceKind::Roof,
        PartKind::Chimney => PieceKind::Chimney,
    }
}
