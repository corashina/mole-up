//! Two houses with a real collapse, and everything else that a fight shows.

use crate::level;
use crate::limp;
use crate::rows;
use crate::scenes::{self, ARMS, FAMILY, Scene};
use crate::sky::Sky;
use glam::{Quat, Vec3};
use wars_art::palette;
use wars_core::{GRAVITY, Owner};
use wars_levels::{House, Plot};
use wars_render::{
    Action, Animal, AnimalAction, AnimalKind, Burst, Carried, Catapult, Frame, Hands, Hold,
    JUMP_SECONDS, Kind, Level, Loot, Mark, Person, Piece, PieceMaterial, Place, Plane, Renderer,
    Site, Soil, Stats, Thing, ThingKind,
};
use wars_sim::{
    Doll, Event, Furniture, Intent, Missile, MissileKind, STEP, Sim, SoilMesh, Vector, Whirl,
};

/// Soil chunks to draw again in one frame.
const CHUNKS: usize = 8;
/// Your catapult and the neighbour's.
const CATAPULTS: [Vec3; 2] = [Vec3::new(-3.0, 0.0, 5.0), Vec3::new(3.0, 0.0, -5.2)];
/// Upwards, in radians, and in metres per second.
const SHOT: (f32, f32) = (0.96, 14.0);
/// Metres above the lawn.
const PLANE: f32 = 25.0;
/// Where the neighbour stands.
const NEIGHBOUR: Vector = Vector::new(0.8, 0.0, -3.6);

pub struct Fight {
    /// With light in the air and a glow.
    pub rich: bool,
    pub fine: bool,
    /// How many tiles of the sky to paint in a frame. The game paints one.
    pub clouds: f32,
    pub sky: Sky,
    renderer: Renderer,
    sim: Sim,
    materials: Vec<PieceMaterial>,
    mesh: SoilMesh,
    clock: f32,
    /// Time that no simulation step has used yet.
    left: f32,
    /// Seconds since your catapult shot, from -1 while it winds up.
    since: f32,
    broken: bool,
    planes: Vec<Plane>,
    calls: u32,
    /// What the neighbour does, and since when.
    action: (Action, f32),
    /// Which neighbour it is, or who of your family.
    who: Kind,
    /// The same for the animals, if somebody told them.
    beasts: Option<(AnimalAction, f32)>,
    /// Seconds since a tornado has torn something out, and since the last large hailstone.
    torn: f32,
    hailed: f32,
    /// What your hands show, and since when.
    hold: Option<(&'static str, f32)>,
}

impl Fight {
    /// `numbers` choose your house and the neighbour's.
    ///
    /// # Errors
    /// If the graphics driver refuses something.
    pub fn new(gl: glow::Context, numbers: [usize; 2]) -> Result<Self, String> {
        let campaign = wars_levels::campaign().map_err(|e| e.to_string())?;
        let houses = numbers.map(|n| &campaign.houses[n.min(campaign.houses.len() - 1)]);
        let plot = Plot::new(houses, &campaign.rules);
        let site = |owner: Owner, house: &House| {
            let [west, north, east, south] = house.outline();
            Site {
                house: (east - west, south - north),
                middle: owner.sign() * plot.middle[owner.index()],
                home: wars_homes::home(house),
            }
        };
        let mut renderer = Renderer::new(gl)?;
        let sites = [
            site(Owner::You, houses[0]),
            site(Owner::Neighbour, houses[1]),
        ];
        let mut sim = Sim::new(houses, &campaign.rules);
        let furniture: Vec<Furniture> = Owner::BOTH
            .iter()
            .zip(&sites)
            .flat_map(|(owner, site)| wars_homes::furniture(&site.home, &plot, *owner))
            .map(|b| Furniture {
                hangs: b.hangs.map(|at| at.to_array().into()),
                ..Furniture::new(b.middle.to_array(), b.yaw, b.half.to_array(), b.mass)
            })
            .collect();
        sim.furnish(&furniture);
        renderer.set_level(Level {
            half: plot.half.into(),
            fence_height: plot.fence_height,
            sites,
        });
        let slabs = level::slabs(&sim);
        let mut yours: Vec<Piece> = slabs
            .into_iter()
            .map(|s| Piece {
                vertices: s.vertices,
                position: s.place.position,
                rotation: s.place.rotation,
                material: s.material,
                kind: s.kind,
            })
            .collect();
        let count = sim
            .pieces()
            .iter()
            .take_while(|p| p.owner == Owner::You)
            .count();
        let theirs = yours.split_off(count);
        renderer.set_pieces([yours, theirs])?;
        let mut fight = Self {
            rich: true,
            fine: true,
            clouds: 1.0,
            sky: Sky::default(),
            materials: sim.materials().map(level::material).collect(),
            renderer,
            sim,
            mesh: SoilMesh::default(),
            clock: 0.0,
            left: 0.0,
            since: 100.0,
            broken: false,
            planes: Vec::new(),
            calls: 0,
            action: (Action::Idle, 0.0),
            who: Kind::Homeowner,
            beasts: None,
            torn: 0.0,
            hailed: 0.0,
            hold: None,
        };
        fight.draw_soil(usize::MAX)?;
        Ok(fight)
    }

    /// What a button does.
    pub fn act(&mut self, name: &str) {
        match name {
            "shoot" if self.since > 8.0 && !self.broken => self.since = -1.0,
            "plane" if self.planes.is_empty() => {
                self.calls += 1;
                let load = if self.calls % 2 == 1 {
                    ThingKind::Piano
                } else {
                    ThingKind::Bathtub
                };
                let aside = [-2.0, 2.5, 0.0][self.calls as usize % 3];
                self.planes.push(Plane {
                    position: [aside, PLANE, -11.0],
                    yaw: 0.0,
                    left: 4.0,
                    loaded: true,
                    load,
                });
            }
            "blast" => {
                self.calls += 1;
                // From another side each time.
                let (sin, cos) = (self.calls as f32 * 2.4).sin_cos();
                self.sim
                    .shock(NEIGHBOUR + Vector::new(sin, 0.0, cos), 3.0, 1.0);
            }
            "break" => self.broken = !self.broken,
            "repair" => {
                for hole in self.sim.holes().iter().take(6) {
                    self.sim.patch(hole.id);
                }
                for piece in 0..self.sim.pieces().len() {
                    if self.sim.piece_patched(piece) {
                        self.renderer.patch(piece);
                    }
                }
            }
            "corner" => self.undermine(Owner::Neighbour, true),
            "both" => Owner::BOTH.iter().for_each(|&o| self.undermine(o, false)),
            _ => {
                if let Some(action) = action(name) {
                    self.action = (action, self.clock);
                }
                self.beasts = beast_action(name).map(|a| (a, self.clock));
                let known = scenes::HOLDS.iter().find(|one| **one == name);
                self.hold = known.map(|one| (*one, self.clock));
            }
        }
    }

    /// Somebody else comes out. The neighbours count from 0 in the order of the houses, and your
    /// family comes after them.
    pub fn invite(&mut self, number: usize) {
        // You come after them.
        self.who = *everybody().get(number).unwrap_or(&Kind::Player);
        self.sim.set_build(Owner::Neighbour, limp::build(self.who));
    }

    /// Digs away the ground below a house, or only below the outer walls of its right front room.
    fn undermine(&mut self, owner: Owner, corner: bool) {
        let ground = self.sim.rooms().iter().filter(|r| {
            r.owner == owner && r.min.y < 0.5 && !r.id.ends_with(".stack") && r.max.y < 4.0
        });
        let Some((min, max)) = ground
            .map(|r| (r.min, r.max))
            .max_by(|(_, a), (_, b)| (a.x + a.z).total_cmp(&(b.x + b.z)))
        else {
            return;
        };
        let feet = self.sim.footings(owner).filter(|f| {
            // The inner walls stay, with a bit of the outer ones next to them.
            let own = f.x > min.x + 0.5 && f.z > min.z + 0.5;
            !corner || own && (f.x > max.x - 0.6 || f.z > max.z - 0.6)
        });
        for foot in feet.collect::<Vec<Vector>>() {
            self.sim.dig_at(foot - Vector::Y * 0.7, 1.0);
        }
    }

    pub fn neighbour(&self) -> [f32; 3] {
        let doll = self.sim.doll(Owner::Neighbour);
        doll.map_or(NEIGHBOUR + Vector::Y, Doll::middle).to_array()
    }

    pub fn stats(&self) -> Stats {
        self.renderer.stats()
    }

    fn draw_soil(&mut self, limit: usize) -> Result<(), String> {
        for chunk in self.sim.take_changed_chunks(limit) {
            self.sim.soil().mesh_chunk(chunk, &mut self.mesh);
            let vertices = level::soil_vertices(&self.mesh);
            self.renderer
                .set_soil(chunk, &vertices, &self.mesh.indices)?;
        }
        Ok(())
    }

    fn step(&mut self) {
        let before = self.since;
        self.since += STEP;
        if before < 0.0 && self.since >= 0.0 {
            self.launch(
                MissileKind::Stone,
                CATAPULTS[0] + Vec3::Y * 1.6,
                stone_speed(),
            );
        }
        for i in 0..self.planes.len() {
            let before = self.planes[i].left;
            self.planes[i].left -= STEP;
            if before > 0.0 && self.planes[i].left <= 0.0 {
                let kind = if self.planes[i].load == ThingKind::Piano {
                    MissileKind::Piano
                } else {
                    MissileKind::Bathtub
                };
                self.launch(kind, self.planes[i].position.into(), Vec3::ZERO);
            }
        }
        self.planes.retain(|p| p.left > -4.0);
        self.sim
            .stand_at(Owner::Neighbour, Some(NEIGHBOUR), std::f32::consts::PI);
        self.sky.step();
        self.rage();
        self.hail();
        self.sim.step(&Intent::default());
        for event in self.sim.events() {
            let (what, at) = match *event {
                Event::Hit { at, material, .. } => {
                    let what = material
                        .map_or(Burst::Dig(Soil::Topsoil), |m| splinters(self.materials[m]));
                    (what, at)
                }
                Event::Cracked { at, material, .. } => (splinters(self.materials[material]), at),
                Event::Impact { at, energy, .. } if energy > 60.0 => {
                    (Burst::Crash((energy / 4000.0).sqrt().clamp(0.15, 1.0)), at)
                }
                Event::Crumbled { at, count, .. } => {
                    (Burst::Crash((0.1 + 0.03 * count as f32).min(0.4)), at)
                }
                _ => continue,
            };
            self.renderer.burst(what, at.to_array(), [0.0, 1.0, 0.0]);
        }
    }

    /// A tornado takes loose pieces along, and tears out a new one now and then.
    fn rage(&mut self) {
        let clock = &mut self.torn;
        *clock += STEP;
        let tears = *clock > 0.5;
        if tears {
            *clock = 0.0;
        }
        for foot in self.sky.tornadoes() {
            let at = Vector::from_array(foot);
            self.sim.whirl(Whirl {
                at,
                radius: 2.6,
                height: 7.5,
                speed: 9.0,
            });
            if tears {
                let up = Vector::Y * (1.2 + (self.clock * 1.7).fract() * 4.5);
                self.sim.hit(at + up, Vector::new(0.6, 0.5, 0.6), 1700.0);
            }
        }
    }

    /// Large hailstones fall between the small ones.
    fn hail(&mut self) {
        self.hailed += STEP;
        if self.hailed < 0.2 {
            return;
        }
        self.hailed = 0.0;
        let below: Vec<_> = self.sky.hails().collect();
        for middle in below {
            let [turn, far] = [7.31, 3.17].map(|k| (self.clock * k).fract());
            let (z, x) = (turn * std::f32::consts::TAU).sin_cos();
            let aside = Vec3::new(x, 0.0, z) * 4.2 * far.sqrt();
            let from = Vec3::from(middle) + aside + Vec3::Y * 14.0;
            self.launch(MissileKind::Hailstone, from, Vec3::NEG_Y * 20.0);
        }
    }

    fn launch(&mut self, kind: MissileKind, at: Vec3, velocity: Vec3) {
        self.sim.launch(Missile {
            kind,
            owner: Owner::You,
            at: Vector::from_array(at.to_array()),
            velocity: Vector::from_array(velocity.to_array()),
        });
    }

    /// Everything stiff: what flies, and in one scene also what lies ready on the lawn.
    fn things(&self, scene: &Scene, blend: f32) -> Vec<Thing> {
        let thing = |kind, at: Vec3, yaw: f32| Thing {
            kind,
            position: at.to_array(),
            rotation: Quat::from_rotation_y(yaw).to_array(),
            stretch: 1.0,
        };
        let mut things: Vec<Thing> = self
            .sim
            .flying()
            .iter()
            .map(|f| Thing {
                kind: match f.missile.kind {
                    MissileKind::Rock | MissileKind::TennisBall => ThingKind::Rock,
                    MissileKind::Stone | MissileKind::Furniture(_) => ThingKind::Stone,
                    MissileKind::Hailstone => ThingKind::Hailstone,
                    MissileKind::Piano => ThingKind::Piano,
                    MissileKind::Bathtub => ThingKind::Bathtub,
                    MissileKind::Potato => ThingKind::Potato,
                    // This page throws nothing else.
                    _ => ThingKind::Rock,
                },
                position: f.at_between(blend).to_array(),
                rotation: f.rotation().to_array(),
                stretch: 1.0,
            })
            .collect();
        things.extend([
            thing(ThingKind::Planks, Vec3::new(4.3, 0.0, 7.0), 0.1),
            thing(ThingKind::Planks, Vec3::new(-4.3, 0.0, -7.0), 0.2),
        ]);
        if scene.name == "tools" {
            things.extend([
                thing(ThingKind::Piano, Vec3::new(-0.6, 0.62, 5.6), 2.8),
                thing(ThingKind::Bathtub, Vec3::new(1.5, 0.36, 4.6), 0.4),
                thing(ThingKind::Support, Vec3::new(-0.4, 0.0, 3.6), 0.3),
                thing(ThingKind::Rock, Vec3::new(-1.4, 0.09, 6.4), 0.0),
                thing(ThingKind::Rock, Vec3::new(-1.1, 0.09, 6.6), 2.0),
            ]);
        }
        if scene.name == "arms" {
            things.extend(rows::arms(self.clock));
        }
        if scene.name == "yard" {
            things.extend(rows::yard(self.clock));
        }
        if scene.name == "home" {
            things.extend(rows::home(self.clock));
        }
        if scene.name == "toys" {
            things.extend(rows::toys(self.clock));
        }
        if scene.name == "guard" {
            things.extend(rows::guard(self.clock));
        }
        if scene.name == "support" {
            things.extend(rows::support(self.clock));
        }
        if let Action::Carry { what, .. } = self.action.0 {
            let feet = Vec3::from(NEIGHBOUR.to_array());
            let since = self.clock - self.action.1;
            things.extend(rows::carried(self.who, what, feet, since));
        }
        if scene.name == "calls" {
            things.extend(rows::calls(self.clock));
        }
        if scene.name == "animals" {
            for (x, z) in HILLS {
                things.push(thing(
                    ThingKind::Molehill,
                    ARMS + Vec3::new(x, 0.0, z),
                    x * 3.0,
                ));
            }
        }
        things
    }

    /// What is about to land, and where.
    fn marks(&self) -> Vec<Mark> {
        let speed = stone_speed();
        let flight = 2.0 * speed.y / GRAVITY;
        let spot = CATAPULTS[0] + speed.with_y(0.0) * flight;
        let stone = Mark {
            position: spot.to_array(),
            radius: 1.8,
            left: flight - self.since,
        };
        let loads = self.planes.iter().map(|p| Mark {
            position: [p.position[0], 0.0, p.position[2]],
            radius: 3.0,
            left: p.left + (2.0 * PLANE / GRAVITY).sqrt(),
        });
        std::iter::once(stone)
            .chain(loads)
            .filter(|m| m.left > 0.0)
            .collect()
    }

    /// `eye` looks as [`Frame`] says.
    pub fn frame(
        &mut self,
        dt: f32,
        size: (u32, u32),
        scene: &Scene,
        eye: Vec3,
        (yaw, pitch): (f32, f32),
    ) -> Result<(), String> {
        self.clock += dt;
        self.left = (self.left + dt).min(0.1);
        while self.left >= STEP {
            self.left -= STEP;
            self.step();
        }
        self.draw_soil(CHUNKS)?;
        let blend = self.left / STEP;
        let pieces = (0..self.sim.pieces().len()).map(|i| {
            let pose = self.sim.piece_pose_between(i, blend);
            level::place(pose, self.sim.piece_cracks(i), self.sim.piece_size(i))
        });
        let furniture = (0..self.sim.furniture().len())
            .map(|i| level::place(self.sim.furniture_pose_between(i, blend), 0.0, 1.0));
        let places: Vec<Place> = pieces.chain(furniture).collect();
        let person = |kind, x: f32, z: f32| Person {
            kind,
            action: self.action.0,
            seconds: self.clock - self.action.1,
            position: [x, 0.0, z],
            yaw: 0.0,
            limp: None,
        };
        // All stand in a bow, so that the outer ones are not too far away for a fine model.
        let people: Vec<Person> = if scene.name == "lineup" {
            let place = |i: usize| (i as f32 - 5.5) * 0.92;
            everybody()
                .into_iter()
                .enumerate()
                .map(|(i, kind)| person(kind, 3.0 + place(i), 1.0 + 0.05 * place(i).powi(2)))
                .collect()
        } else if scene.name == "family" {
            // From behind, as you see them in a fight, with the two neighbours who are most like them.
            [Kind::Son, Kind::TvFan, Kind::Grandpa, Kind::Pensioner]
                .into_iter()
                .enumerate()
                .map(|(i, kind)| Person {
                    yaw: std::f32::consts::PI,
                    ..person(kind, FAMILY.x + (i as f32 - 1.5) * 1.05, FAMILY.z)
                })
                .collect()
        } else {
            let doll = self.sim.doll(Owner::Neighbour);
            vec![Person {
                limp: doll.map(|doll| limp::limp(doll, blend)),
                ..person(self.who, NEIGHBOUR.x, NEIGHBOUR.z)
            }]
        };
        let own = Catapult {
            position: CATAPULTS[0].to_array(),
            yaw: 0.0,
            power: 0.5,
            since: self.since,
            loaded: true,
            broken: self.broken,
        };
        let theirs = Catapult {
            position: CATAPULTS[1].to_array(),
            yaw: std::f32::consts::PI,
            since: 100.0,
            broken: false,
            ..own
        };
        // The planes come in from behind you.
        let planes: Vec<Plane> = self
            .planes
            .iter()
            .map(|p| Plane {
                position: (Vec3::from(p.position) + Vec3::Z * 18.0 * p.left).to_array(),
                loaded: p.left > 0.0,
                ..*p
            })
            .collect();
        let herd = animals(
            self.clock,
            self.beasts.map(|(a, since)| (a, self.clock - since)),
        );
        let hold = match scene.name {
            "hands" => match self.hold {
                Some((name, since)) => scenes::hold(name, self.clock - since),
                None => {
                    let turn = (self.clock / 4.0) as usize % scenes::HOLDS.len();
                    scenes::hold(scenes::HOLDS[turn], self.clock % 4.0)
                }
            },
            "garden" => Hold::Rock { pull: 0.0 },
            _ => Hold::Empty,
        };
        self.renderer.frame(&Frame {
            size,
            eye: eye.to_array(),
            yaw,
            pitch,
            dt,
            places: &places,
            people: &people,
            things: &self.things(scene, blend),
            catapults: &[own, theirs],
            planes: &planes,
            animals: if scene.name == "animals" { &herd } else { &[] },
            marks: &self.marks(),
            rich: self.rich,
            fine: self.fine,
            clouds: self.clouds,
            hands: scene.inside.then_some(Hands {
                hold,
                ..Hands::default()
            }),
            storms: &self.sky.storms(),
            ..Frame::default()
        })
    }
}

/// All who fight: the ten neighbours, and then your family.
fn everybody() -> Vec<Kind> {
    [&Kind::NEIGHBOURS[..], &Kind::FAMILY].concat()
}

/// Molehills, seen from [`ARMS`]. The mole looks out of the first.
const HILLS: [(f32, f32); 4] = [(-0.9, -0.4), (0.1, 1.3), (0.9, 2.4), (1.6, 3.4)];
/// What the animals do by themselves, each for some seconds.
const DAY: [(AnimalAction, f32); 7] = [
    (AnimalAction::Idle, 3.0),
    (AnimalAction::Walk, 2.5),
    (AnimalAction::Run, 2.5),
    (AnimalAction::Jump, JUMP_SECONDS),
    (AnimalAction::Eat, 5.0),
    (AnimalAction::Dig, 2.5),
    (AnimalAction::Startled, 1.2),
];

/// Every animal on one spot. A button chooses what they do, or they go through all of it.
fn animals(clock: f32, asked: Option<(AnimalAction, f32)>) -> [Animal; 5] {
    let (action, seconds) = asked.unwrap_or_else(|| {
        let mut left = clock % DAY.iter().map(|d| d.1).sum::<f32>();
        for (action, long) in DAY {
            if left < long {
                return (action, left);
            }
            left -= long;
        }
        DAY[0]
    });
    let animal = |kind, x: f32, y: f32, z: f32, yaw, carries| Animal {
        kind,
        action,
        seconds,
        position: (ARMS + Vec3::new(x, y, z)).to_array(),
        yaw,
        carries,
    };
    let up = if action == AnimalAction::Jump {
        let k = (seconds / JUMP_SECONDS).min(1.0);
        3.6 * k * (1.0 - k)
    } else {
        0.0
    };
    [
        animal(AnimalKind::Mole, HILLS[0].0, 0.0, HILLS[0].1, 0.2, None),
        animal(AnimalKind::Dog, 0.7, up, -0.2, 0.7, None),
        animal(AnimalKind::Dog, 2.3, up, 0.6, 0.9, Some(Loot::Plank)),
        animal(AnimalKind::Goat, -2.3, up, 0.0, 0.5, None),
        animal(AnimalKind::Bees, -0.6, 1.7, 0.8, 0.0, None),
    ]
}

fn stone_speed() -> Vec3 {
    let (up, speed) = SHOT;
    Vec3::new(0.0, up.sin(), -up.cos()) * speed
}

fn beast_action(name: &str) -> Option<AnimalAction> {
    Some(match name {
        "stand" => AnimalAction::Idle,
        "trot" => AnimalAction::Walk,
        "gallop" => AnimalAction::Run,
        "jump" => AnimalAction::Jump,
        "eat" => AnimalAction::Eat,
        "dig" => AnimalAction::Dig,
        "peek" => AnimalAction::Peek,
        "startle" => AnimalAction::Startled,
        _ => return None,
    })
}

fn action(name: &str) -> Option<Action> {
    let carry = |what| Action::Carry { what, runs: false };
    Some(match name {
        "idle" => Action::Idle,
        "walk" => Action::Walk,
        "run" => Action::Run,
        "alert" => Action::Alert,
        "aim" => Action::Aim,
        "throw" => Action::Throw,
        "phone" => Action::Phone,
        "hammer" => Action::Repair,
        "operate" => Action::Operate,
        "hold net" => carry(Carried::Net),
        "hold rug" => carry(Carried::Rug),
        "hold cord" => carry(Carried::Cord),
        "hold cardboard" => carry(Carried::Cardboard),
        "run with the net" => Action::Carry {
            what: Carried::Net,
            runs: true,
        },
        "hide" => Action::Hide,
        "hold grill" => carry(Carried::Grill),
        "hold remote" => carry(Carried::Remote),
        "hold speaker" => carry(Carried::Speaker),
        "gloat" => Action::Gloat,
        "dance" => Action::Dance,
        "fall" => Action::Fall,
        "point" => Action::Point,
        _ => return None,
    })
}

fn splinters(material: PieceMaterial) -> Burst {
    Burst::Splinters(match material {
        PieceMaterial::Brick => palette::BRICK,
        PieceMaterial::RoofTile => palette::ROOF_BRICK,
        PieceMaterial::Wood => palette::WOOD_LIGHT,
        PieceMaterial::Glass => palette::WINDOW_GLASS,
        _ => palette::CONCRETE,
    })
}
