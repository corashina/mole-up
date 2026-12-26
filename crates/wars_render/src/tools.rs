//! The machines, their loads and the player's hands: which models they need, and where these go.

use glam::{Mat4, Quat, Vec3};
use wars_art::animals::{self, AnimalAction, AnimalKind};
use wars_art::characters::Held;
use wars_art::mesh::Mesh;
use wars_art::shader::MAX_JOINTS;
use wars_art::things::{self, ThingKind};
use wars_art::tools::hands::{self, Hand, Hold};
use wars_art::tools::{catapult, drops, phone, plane, repair, storm};
use wars_art::{ao, coarse};
use wars_core::StormKind;

use crate::cast::Cast;
use crate::gl::{Model, Program, floats};

/// Seconds from one stone to the next, as in the rules.
const RELOAD: f32 = 8.0;
/// Seconds in which a machine falls apart or stands up again.
const BREAK: f32 = 0.6;
/// Seconds from one way to hold something to the next.
const SWAP: f32 = 0.22;
/// A thrown rock leaves the hand this long after the throw began, in seconds.
const LET_GO: f32 = 0.05;
/// Seconds before a landing at which its shadow appears.
const FORESEEN: f32 = 5.0;
/// From this many times the radius of its ball on, a thing shows its copy with fewer corners.
const DISTANT: f32 = 5.0;
/// This many times farther away, it shows the copy with the fewest corners.
const ROUGH: f32 = 2.5;
/// Size of the smallest parts in the first copy, as a share of the longest side.
const CELL: f32 = 0.022;
/// The same for animals, in metres.
const DISTANT_ANIMAL: f32 = 13.0;
/// While loading, a frame makes models until they have this many triangles.
const AT_ONCE: usize = 1_500;
/// Shadows that the shader draws at once.
const MARKS: usize = 4;
/// Nothing is drawn farther from the eye than this, in metres. The camera ends a little behind it.
const EDGE: f32 = 100.0;
/// A plane begins to fade into the haze at the first distance and is gone at the second, in metres.
const HAZE: [f32; 2] = [120.0, 240.0];

/// How far the arm of a catapult is back. It gives a little more before it shoots.
fn pulled(c: &Catapult, ready: f32) -> f32 {
    ready * (0.72 + 0.28 * c.power)
}

/// The middle of something that lies in the pot of a catapult with its arm down, and that is twice
/// `half` high.
#[must_use]
pub fn in_pot(c: &Catapult, half: f32) -> Vec3 {
    let place = front(c.position.into(), c.yaw);
    catapult::stone(pulled(c, 1.0), place) + Vec3::Y * (half - catapult::STONE_RESTS)
}

/// A place in your own net, as it is after `on` of a swing: seen from the middle of its hoop, and then
/// in the world. `look` is where you look, as in [`crate::Frame`].
#[must_use]
pub fn in_net(on: f32, eye: [f32; 3], look: [f32; 2], at: [f32; 3]) -> [f32; 3] {
    let turn = Quat::from_euler(glam::EulerRot::YXZ, -look[0], look[1], 0.0);
    let eye = Mat4::from_rotation_translation(turn, eye.into());
    let place = hands::net_place(on, eye);
    place.transform_point3(at.into()).to_array()
}

/// Something stiff that flies or stands in a garden.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Thing {
    pub kind: ThingKind,
    pub position: [f32; 3],
    /// x, y, z, w.
    pub rotation: [f32; 4],
    /// Makes it higher. 1 for all but a support, which has to reach the ceiling.
    pub stretch: f32,
}

/// The machine in a garden. At yaw 0 it shoots along -Z, and a positive yaw turns it right.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Catapult {
    /// Where it stands on the lawn.
    pub position: [f32; 3],
    pub yaw: f32,
    /// How far the arm is pulled, from 0 to 1.
    pub power: f32,
    /// Seconds since the last stone left. Below 0 while it creaks before a shot, and large if it
    /// has not shot yet.
    pub since: f32,
    /// There is a stone for the next shot.
    pub loaded: bool,
    pub broken: bool,
}

/// The plane that somebody phoned for. It turns like the [`Catapult`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Plane {
    /// The middle of the load, which hangs below the plane.
    pub position: [f32; 3],
    pub yaw: f32,
    /// Seconds until the drop, below 0 after it.
    pub left: f32,
    /// The load still hangs below it.
    pub loaded: bool,
    pub load: ThingKind,
}

/// An animal that somebody sent over the fence. It turns like the [`Catapult`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Animal {
    pub kind: AnimalKind,
    pub action: AnimalAction,
    /// Since the action began.
    pub seconds: f32,
    /// Its feet, the middle of a swarm, or the middle of a molehill on the lawn.
    pub position: [f32; 3],
    pub yaw: f32,
    /// A dog or a goat has this in its mouth.
    pub carries: Option<Loot>,
}

/// What a dog brings back.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Loot {
    Plank,
    /// A wheel on a broken board.
    Part,
}

/// The player's own hands.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Hands {
    pub hold: Hold,
    /// Double steps walked so far.
    pub stride: f32,
    /// How fast the player walks, from 0 to 1.
    pub walk: f32,
}

/// Where something large is about to land. The spot gets a shadow that grows darker.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Mark {
    pub position: [f32; 3],
    pub radius: f32,
    /// Seconds until it lands.
    pub left: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shape {
    Thing(ThingKind),
    Animal(AnimalKind),
    Catapult,
    Plane,
    /// The left one is 0.
    Hand(usize),
    Phone,
    Plank,
    Hammer,
    Storm(StormKind),
}

impl Shape {
    const TOOLS: [Self; 7] = [
        Self::Catapult,
        Self::Plane,
        Self::Hand(0),
        Self::Hand(1),
        Self::Phone,
        Self::Plank,
        Self::Hammer,
    ];

    fn all() -> impl Iterator<Item = Self> {
        let things = ThingKind::ALL.iter().copied().map(Self::Thing);
        let animals = AnimalKind::ALL.into_iter().map(Self::Animal);
        let storms = StormKind::ALL.into_iter().map(Self::Storm);
        let tools = Self::TOOLS.into_iter();
        tools.chain(things).chain(animals).chain(storms)
    }

    /// Whether it has no moving parts, so that one call can draw many of them.
    fn is_rigid(self) -> bool {
        match self {
            Self::Thing(_) | Self::Phone | Self::Plank | Self::Hammer => true,
            Self::Animal(_) | Self::Catapult | Self::Plane | Self::Hand(_) | Self::Storm(_) => {
                false
            }
        }
    }

    fn mesh(self) -> Mesh {
        let mut mesh = match self {
            Self::Thing(kind) => return things::mesh(kind),
            Self::Animal(kind) => return animals::mesh(kind),
            Self::Hand(side) => return hands::build(side),
            Self::Catapult => catapult::build(),
            Self::Plane => plane::build(),
            Self::Phone => phone::build(),
            Self::Plank => repair::plank(),
            Self::Hammer => repair::hammer(),
            // Its parts overlap in the model, and shade would leave blots.
            Self::Storm(kind) => return storm::build(kind),
        };
        ao::bake(&mut mesh, 0.1, 0.8, 0.7);
        mesh
    }
}

/// One model in this frame.
pub struct Drawn {
    pub shape: Shape,
    pub joints: [Mat4; MAX_JOINTS],
    /// Middle and radius of a ball around it.
    pub ball: (Vec3, f32),
}

impl Drawn {
    pub fn is_paint(&self) -> bool {
        self.shape == Shape::Thing(ThingKind::Paint)
    }

    pub fn shift(&mut self, by: Vec3) {
        let by = Mat4::from_translation(by);
        self.joints = self.joints.map(|joint| by * joint);
        self.ball.0 = by.transform_point3(self.ball.0);
    }

    /// How clearly one sees it, from 1 to 0 where it is lost in the haze. The camera sees only
    /// [`EDGE`] metres far, so something beyond that comes closer and gets smaller by the same
    /// share, which looks the same.
    pub fn bring_near(&mut self, eye: Vec3) -> f32 {
        let away = eye.distance(self.ball.0);
        if away > EDGE {
            let share = EDGE / away;
            let pull = Mat4::from_translation(eye)
                * Mat4::from_scale(Vec3::splat(share))
                * Mat4::from_translation(-eye);
            self.joints = self.joints.map(|joint| pull * joint);
            self.ball = (pull.transform_point3(self.ball.0), self.ball.1 * share);
        }
        let [clear, lost] = HAZE;
        ((lost - away) / (lost - clear)).clamp(0.0, 1.0)
    }
}

/// Draws `all`, and copies of the same rigid model in one call. The program must be bound.
/// Returns the number of calls and of triangles.
pub fn draw_tools<'a>(
    gl: &glow::Context,
    program: &Program,
    all: impl IntoIterator<Item = (&'a Model, &'a Drawn)>,
) -> (u32, u32) {
    let mut rigid: Vec<(&Model, Vec<Mat4>)> = Vec::new();
    let mut cost = (0, 0);
    let mut add = |triangles: u32| cost = (cost.0 + 1, cost.1 + triangles);
    for (model, drawn) in all {
        if !drawn.shape.is_rigid() {
            program.set(gl, "u_joints", floats(&drawn.joints));
            model.draw(gl);
            add(model.triangles());
            continue;
        }
        let place = drawn.joints[0];
        let same = |(other, places): &&mut (&Model, Vec<Mat4>)| {
            std::ptr::eq(*other, model) && places.len() < MAX_JOINTS
        };
        match rigid.iter_mut().find(same) {
            Some((_, places)) => places.push(place),
            None => rigid.push((model, vec![place])),
        }
    }
    for (model, places) in rigid {
        program.set(gl, "u_joints", floats(&places));
        model.draw_copies(gl, places.len());
        add(model.triangles() * places.len() as u32);
    }
    cost
}

struct Stock {
    shape: Shape,
    model: Model,
    /// A copy with fewer corners for the distance.
    coarse: Model,
    /// A copy with even fewer. It throws the shadow, and one sees it from across the fence.
    rough: Model,
}

/// All models, and what they need to remember between two frames.
#[derive(Default)]
pub struct Shed {
    stock: Vec<Stock>,
    /// Seconds. Moves propellers and breath.
    clock: f32,
    /// How far each catapult has fallen apart, from 0 to 1.
    broken: Vec<f32>,
    hold: Hold,
    /// What lay on the palm last. It is still there when a throw begins.
    threw: Option<ThingKind>,
    /// The hands when the hold last changed, and the seconds since then.
    before: Option<([Hand; 2], f32)>,
    last: Option<[Hand; 2]>,
    animals: Cast<AnimalKind, AnimalAction>,
}

impl Shed {
    /// Makes a few more models, or a single large one. True once all are there.
    pub fn make(&mut self, gl: &glow::Context) -> Result<bool, String> {
        let mut made = 0;
        for shape in Shape::all() {
            if self.find(shape).is_none() {
                made += self.add(gl, shape)?;
            }
            if made > AT_ONCE {
                return Ok(false);
            }
        }
        Ok(true)
    }

    /// Returns how many triangles it has.
    fn add(&mut self, gl: &glow::Context, shape: Shape) -> Result<usize, String> {
        let mesh = shape.mesh();
        debug_assert!(
            !shape.is_rigid() || mesh.vertices.iter().all(|v| v.info[1] == 0),
            "{shape:?} has joints"
        );
        // Some of them are as thin as a wire, so their copy would be gone.
        let thin = matches!(shape, Shape::Thing(kind) if !kind.throws_shadow());
        let long = mesh.bounds().map_or(0.0, |(lo, hi)| lo.distance(hi));
        let copy = |times: f32| {
            let cell = (long * CELL).clamp(0.02, 0.2) * times;
            coarse::coarse(&mesh, if thin { 1e-3 } else { cell })
        };
        self.stock.push(Stock {
            shape,
            model: Model::new(gl, &mesh)?,
            coarse: Model::new(gl, &copy(1.0))?,
            rough: Model::new(
                gl,
                &match shape {
                    Shape::Storm(kind) => storm::shade(kind),
                    _ => copy(2.0),
                },
            )?,
        });
        Ok(mesh.triangle_count())
    }

    fn find(&self, shape: Shape) -> Option<&Stock> {
        self.stock.iter().find(|s| s.shape == shape)
    }

    /// The model for a look from `eye`.
    pub fn model(&self, drawn: &Drawn, eye: Vec3) -> Option<&Model> {
        let (middle, radius) = drawn.ball;
        let from = match drawn.shape {
            Shape::Animal(_) => DISTANT_ANIMAL,
            _ => radius * DISTANT,
        };
        let away = eye.distance(middle) / from;
        self.find(drawn.shape).map(|s| match away {
            ..1.0 => &s.model,
            1.0..ROUGH => &s.coarse,
            _ => &s.rough,
        })
    }

    pub fn shadow(&self, shape: Shape) -> Option<&Model> {
        if matches!(shape, Shape::Thing(kind) if !kind.throws_shadow()) {
            return None;
        }
        self.find(shape).map(|s| &s.rough)
    }

    /// Call once a frame, before the others.
    pub fn pass(&mut self, dt: f32) {
        self.clock += dt;
        if let Some((_, since)) = &mut self.before {
            *since += dt;
        }
    }

    /// Everything that stands or flies on the plot.
    pub fn outside(
        &mut self,
        things: &[Thing],
        catapults: &[Catapult],
        planes: &[Plane],
        dt: f32,
    ) -> Vec<Drawn> {
        let stiff = |kind: ThingKind, place: Mat4| {
            let (middle, radius) = kind.ball();
            // A crane's arm or a beam is much longer than its model.
            let stretch = place.y_axis.truncate().length().max(1.0);
            Drawn {
                shape: Shape::Thing(kind),
                joints: [place; MAX_JOINTS],
                ball: (place.transform_point3(middle), radius * stretch),
            }
        };
        let mut out: Vec<Drawn> = things
            .iter()
            .map(|t| {
                let turn = Quat::from_array(t.rotation);
                let size = t.kind.stretched(t.stretch);
                let at = t.position.into();
                let mut drawn = stiff(
                    t.kind,
                    Mat4::from_scale_rotation_translation(size, turn, at),
                );
                drawn.ball.1 *= t.stretch.max(1.0);
                drawn
            })
            .collect();
        self.broken.resize(catapults.len(), 0.0);
        for (c, broken) in catapults.iter().zip(&mut self.broken) {
            let step = if c.broken { dt } else { -dt } / BREAK;
            *broken = (*broken + step).clamp(0.0, 1.0);
            let after = c.since.max(0.0);
            // It jumps back when it shoots, and shivers before that.
            let back = 1.2 * after * (-6.0 * after).exp();
            let creak = if c.since < 0.0 { 1.0 + c.since } else { 0.0 };
            let shiver = 0.012 * creak.clamp(0.0, 1.0) * (self.clock * 70.0).sin();
            let place = front(c.position.into(), c.yaw)
                * Mat4::from_translation(Vec3::Z * back)
                * Mat4::from_rotation_z(shiver);
            let ready = catapult::wound(c.since, RELOAD);
            let wound = pulled(c, ready);
            out.push(Drawn {
                shape: Shape::Catapult,
                joints: catapult::pose(wound, -back, *broken, place),
                ball: (place.transform_point3(Vec3::Y * 0.9), 2.2),
            });
            if ready > 0.97 && c.loaded && !c.broken {
                let at = catapult::stone(wound, place);
                out.push(stiff(ThingKind::Stone, Mat4::from_translation(at)));
            }
        }
        for p in planes {
            let high = if p.load == ThingKind::Piano {
                drops::PIANO.y
            } else {
                drops::BATHTUB.y
            };
            let hang = plane::hook(Mat4::IDENTITY) - Vec3::Y * high * 0.5;
            let sway = 0.10 * (p.left * 1.6).sin();
            // Without its load it jumps up.
            let light = if p.loaded { 0.0 } else { -p.left };
            let light = light.clamp(0.0, 1.0);
            let rise = Vec3::Y * 1.5 * light * light * (3.0 - 2.0 * light);
            let level = front(p.position.into(), p.yaw);
            let place = level * Mat4::from_translation(rise - hang);
            out.push(Drawn {
                shape: Shape::Plane,
                joints: plane::pose(self.clock, sway, place),
                ball: (place.transform_point3(Vec3::ZERO), 4.6),
            });
            if p.loaded {
                out.push(stiff(p.load, level * Mat4::from_rotation_z(sway)));
            }
        }
        out
    }

    /// The animals and what they carry.
    pub fn animals(&mut self, all: &[Animal], dt: f32) -> Vec<Drawn> {
        self.animals.follow(all, dt);
        let mut out = Vec::new();
        for (i, a) in all.iter().enumerate() {
            let body = animals::Animal::new(a.kind);
            // The models face the other way.
            let place =
                front(a.position.into(), a.yaw) * Mat4::from_rotation_y(std::f32::consts::PI);
            let joints = self.animals.pose(i, a, &body, place);
            if let (Some(loot), Some(mouth)) = (a.carries, body.in_mouth(&joints)) {
                let shape = match loot {
                    Loot::Plank => Shape::Plank,
                    Loot::Part => Shape::Thing(ThingKind::MachinePart),
                };
                out.push(Drawn {
                    shape,
                    joints: [mouth; MAX_JOINTS],
                    ball: (mouth.w_axis.truncate(), 0.8),
                });
            }
            out.push(Drawn {
                shape: Shape::Animal(a.kind),
                joints,
                ball: (a.position.into(), animals::RADIUS),
            });
        }
        out
    }

    /// The hands with what they hold. `eye` is the place of the camera, looking along -Z.
    pub fn hands(&mut self, now: &Hands, eye: Mat4) -> Vec<Drawn> {
        use std::mem::discriminant;
        let kind = |hold| match hold {
            Hold::Tool { kind, .. } => Some(kind),
            hold => hold.throws(),
        };
        let throws = matches!(now.hold, Hold::Thrown { .. }) && self.hold.throws().is_some();
        let same = discriminant(&self.hold) == discriminant(&now.hold)
            && kind(self.hold) == kind(now.hold);
        if let Some(kind) = now.hold.throws() {
            self.threw = Some(kind);
        }
        if !same && !throws {
            self.before = self.last.map(|hands| (hands, 0.0));
        }
        self.hold = now.hold;
        let mut pair =
            [0, 1].map(|side| Hand::of(now.hold, side, self.clock, now.stride, now.walk));
        match self.before {
            Some((from, since)) if since < SWAP => {
                pair = std::array::from_fn(|i| from[i].mix(&pair[i], since / SWAP));
            }
            _ => self.before = None,
        }
        self.last = Some(pair);

        let near = |shape, joints| Drawn {
            shape,
            joints,
            ball: (eye.w_axis.truncate(), 1.0),
        };
        let mut out: Vec<Drawn> = [0, 1]
            .map(|side| near(Shape::Hand(side), hands::pose(&pair, side, eye)))
            .into();
        let palm = |kind: Option<ThingKind>| {
            kind.map(|kind| (Shape::Thing(kind), hands::held_thing(kind, &pair, eye)))
        };
        let held = match now.hold {
            Hold::Rock { .. } | Hold::Thing { .. } => palm(self.threw),
            Hold::Thrown { since } if since < LET_GO => palm(self.threw),
            // It is on its way up.
            Hold::Tool {
                kind: ThingKind::Trampoline,
                on,
            } if on > 0.0 => None,
            Hold::Tool { kind, on } => {
                Some((Shape::Thing(kind), hands::held_tool(kind, on, &pair, eye)))
            }
            Hold::Phone => Some((Shape::Phone, hands::held(&pair, 0, eye) * phone::IN_HAND)),
            Hold::Plank => Some((Shape::Plank, hands::held_plank(&pair, eye))),
            Hold::Hammer { .. } => Some((Shape::Hammer, hands::held(&pair, 1, eye))),
            Hold::Cord { to } => {
                let cord = Shape::Thing(ThingKind::Cord);
                let all = hands::held_cord(&pair, eye, to.into());
                out.extend(all.map(|at| near(cord, [at; MAX_JOINTS])));
                None
            }
            _ => None,
        };
        out.extend(held.map(|(shape, at)| near(shape, [at; MAX_JOINTS])));
        out
    }
}

/// What a neighbour holds. `hand` is where the grip is, with the handle along Y.
pub fn held(held: Held, hand: Mat4) -> Drawn {
    // Their fists are huge and would hide things that fit into yours.
    let (shape, size, up) = match held {
        Held::Rock => (Shape::Thing(ThingKind::Rock), 1.35, 0.12),
        Held::Phone => (Shape::Phone, 1.8, 0.03),
        Held::Hammer => (Shape::Hammer, 1.8, 0.0),
    };
    let place = Mat4::from_translation(Vec3::Y * up) * Mat4::from_scale(Vec3::splat(size));
    Drawn {
        shape,
        joints: [hand * place; MAX_JOINTS],
        ball: (hand.w_axis.truncate(), 0.4),
    }
}

/// Stands at `at` and looks along -Z at yaw 0. A positive yaw turns right.
fn front(at: Vec3, yaw: f32) -> Mat4 {
    Mat4::from_rotation_translation(Quat::from_rotation_y(-yaw), at)
}

/// The nearest marks for the shader, one in each column: x, z, radius and strength.
pub fn marks(all: &[Mark], eye: Vec3) -> Mat4 {
    let mut near: Vec<&Mark> = all.iter().filter(|m| m.left < FORESEEN).collect();
    near.sort_by(|a, b| {
        let far = |m: &Mark| eye.distance_squared(m.position.into());
        far(a).total_cmp(&far(b))
    });
    let mut out = [[0.0; 4]; MARKS];
    for (column, m) in out.iter_mut().zip(near) {
        let close = 1.0 - (m.left / FORESEEN).clamp(0.0, 1.0);
        *column = [m.position[0], m.position[2], m.radius, 0.25 + 0.75 * close];
    }
    Mat4::from_cols_array_2d(&out)
}
