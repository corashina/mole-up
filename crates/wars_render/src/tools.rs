//! The machines, their loads and the player's hands: which models they need, and where these go.

use glam::{Mat4, Quat, Vec3};
use wars_art::animals::{self, AnimalAction, AnimalKind};
use wars_art::characters::Held;
use wars_art::mesh::Mesh;
use wars_art::shader::MAX_JOINTS;
use wars_art::things::{self, ThingKind};
use wars_art::tools::hands::{self, Hand, Hold};
use wars_art::tools::{catapult, drops, phone, plane, repair};
use wars_art::{ao, coarse};

use crate::cast::Cast;
use crate::gl::Model;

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
    Hands,
    Phone,
    Plank,
    Hammer,
}

impl Shape {
    const TOOLS: [Self; 6] = [
        Self::Catapult,
        Self::Plane,
        Self::Hands,
        Self::Phone,
        Self::Plank,
        Self::Hammer,
    ];

    fn all() -> impl Iterator<Item = Self> {
        let things = ThingKind::ALL.iter().copied().map(Self::Thing);
        let animals = AnimalKind::ALL.into_iter().map(Self::Animal);
        Self::TOOLS.into_iter().chain(things).chain(animals)
    }

    fn mesh(self) -> Mesh {
        let mut mesh = match self {
            Self::Thing(kind) => return things::mesh(kind),
            Self::Animal(kind) => return animals::mesh(kind),
            Self::Hands => return hands::build(),
            Self::Catapult => catapult::build(),
            Self::Plane => plane::build(),
            Self::Phone => phone::build(),
            Self::Plank => repair::plank(),
            Self::Hammer => repair::hammer(),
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
            rough: Model::new(gl, &copy(2.0))?,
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
                let size = Vec3::new(1.0, t.stretch, 1.0);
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
        let mut out = vec![near(Shape::Hands, hands::pose(&pair, eye))];
        let palm = |kind: Option<ThingKind>| {
            kind.map(|kind| (Shape::Thing(kind), hands::held_thing(kind, &pair, eye)))
        };
        let held = match now.hold {
            Hold::Rock { .. } | Hold::Thing { .. } => palm(self.threw),
            Hold::Thrown { since } if since < LET_GO => palm(self.threw),
            Hold::Tool { kind, .. } => {
                Some((Shape::Thing(kind), hands::held_tool(kind, &pair, eye)))
            }
            Hold::Phone => Some((Shape::Phone, hands::held(&pair, 0, eye) * phone::IN_HAND)),
            Hold::Plank => Some((Shape::Plank, hands::held_plank(&pair, eye))),
            Hold::Hammer { .. } => Some((Shape::Hammer, hands::held(&pair, 1, eye))),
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

#[cfg(test)]
mod tests {
    use super::*;

    const CATAPULT: Catapult = Catapult {
        position: [3.0, 0.0, 6.0],
        yaw: 0.0,
        power: 0.0,
        since: 100.0,
        loaded: true,
        broken: false,
    };

    fn stones(shed: &mut Shed, c: Catapult) -> usize {
        let drawn = shed.outside(&[], &[c], &[], 0.01);
        let stone = Shape::Thing(ThingKind::Stone);
        drawn.iter().filter(|d| d.shape == stone).count()
    }

    #[test]
    fn the_stone_lies_in_a_loaded_catapult_only() {
        let mut shed = Shed::default();
        for (since, loaded, broken, want) in [
            (100.0, true, false, 1),
            (-0.5, true, false, 1),
            (0.1, true, false, 0),
            (4.0, true, false, 0),
            (100.0, false, false, 0),
            (100.0, true, true, 0),
        ] {
            let c = Catapult {
                since,
                loaded,
                broken,
                ..CATAPULT
            };
            assert_eq!(stones(&mut shed, c), want, "{since} s, broken: {broken}");
        }
    }

    #[test]
    fn a_plane_loses_its_load_at_the_place_it_was_told() {
        let mut shed = Shed::default();
        let plane = |left| Plane {
            position: [1.0, 25.0, -9.0],
            yaw: 0.7,
            left,
            loaded: left > 0.0,
            load: ThingKind::Piano,
        };
        let before = shed.outside(&[], &[], &[plane(0.01)], 0.0);
        let load = before.last().unwrap();
        assert_eq!(load.shape, Shape::Thing(ThingKind::Piano));
        let at = load.joints[0].w_axis.truncate();
        assert!(at.distance(Vec3::new(1.0, 25.0, -9.0)) < 1e-4, "{at}");
        assert_eq!(shed.outside(&[], &[], &[plane(-0.01)], 0.0).len(), 1);
    }

    #[test]
    fn a_far_plane_fades_and_stays_where_one_sees_it() {
        let eye = Vec3::new(3.0, 1.6, 5.0);
        let at = |z| {
            let plane = Plane {
                position: [1.0, 25.0, z],
                yaw: 0.0,
                left: -5.0,
                loaded: false,
                load: ThingKind::Piano,
            };
            let mut shed = Shed::default();
            shed.outside(&[], &[], &[plane], 0.0).remove(0)
        };
        for (z, clear) in [(-50.0, 1.0..=1.0), (-175.0, 0.3..=0.7), (-260.0, 0.0..=0.0)] {
            let (before, mut after) = (at(z), at(z));
            let seen = after.bring_near(eye);
            assert!(clear.contains(&seen), "{seen} at {z}");
            assert!(after.ball.0.distance(eye) < EDGE + 0.01);
            let size = |d: &Drawn| d.ball.1 / d.ball.0.distance(eye);
            assert!((size(&before) - size(&after)).abs() < 1e-4);
            for corner in [Vec3::ZERO, Vec3::new(3.7, 1.5, -1.0)] {
                let way = |d: &Drawn| (d.joints[0].transform_point3(corner) - eye).normalize();
                assert!(way(&before).distance(way(&after)) < 1e-4);
            }
        }
    }

    #[test]
    fn a_new_hold_starts_where_the_hands_were() {
        let mut shed = Shed::default();
        let hands = |hold| Hands {
            hold,
            ..Hands::default()
        };
        let place = |d: &[Drawn]| d[0].joints[1].w_axis.truncate();
        let empty = place(&shed.hands(&hands(Hold::Empty), Mat4::IDENTITY));
        let start = place(&shed.hands(&hands(Hold::Plank), Mat4::IDENTITY));
        assert!(empty.distance(start) < 1e-4);
        shed.pass(1.0);
        let end = shed.hands(&hands(Hold::Plank), Mat4::IDENTITY);
        assert!(empty.distance(place(&end)) > 0.02);
        assert_eq!(end[1].shape, Shape::Plank);
    }

    #[test]
    fn a_dog_holds_its_plank_in_front_of_its_nose() {
        let dog = Animal {
            kind: AnimalKind::Dog,
            action: AnimalAction::Run,
            seconds: 0.2,
            position: [2.0, 0.0, -3.0],
            yaw: std::f32::consts::FRAC_PI_2,
            carries: Some(Loot::Plank),
        };
        let drawn = Shed::default().animals(&[dog], 0.01);
        assert_eq!(drawn[0].shape, Shape::Plank);
        // It runs to the right, along +X.
        let at = drawn[0].joints[0].w_axis.truncate() - Vec3::from(dog.position);
        assert!(at.x > 0.5 && at.y > 0.4 && at.z.abs() < 0.2, "{at}");
    }

    #[test]
    fn only_near_landings_get_a_shadow() {
        let mark = |x: f32, left| Mark {
            position: [x, 0.0, 0.0],
            radius: 1.5,
            left,
        };
        let all = [mark(9.0, 1.0), mark(2.0, 0.0), mark(1.0, 8.0)];
        let m = marks(&all, Vec3::ZERO);
        assert_eq!(m.x_axis.to_array(), [2.0, 0.0, 1.5, 1.0]);
        assert_eq!(m.y_axis.x, 9.0);
        assert_eq!(m.z_axis.w, 0.0);
    }
}
