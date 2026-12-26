//! The painted front of a house, out of cardboard. Machines and neighbours take it for the real one
//! now and then, and it stops what hits it.

use glam::Vec3;
use wars_core::Owner;

use crate::{
    Body, Context, Gadget, Input, Item, Load, Model, Moment, Part, Readiness, Refusal, Solid,
    World, auto, garden::Wait, intent::direction, mover::is_free, turned,
};

/// Half its width, height and thickness, in metres.
const HALF: Vec3 = Vec3::new(1.5, 1.25, 0.06);
/// It stands this far in front of whoever puts it up, and at least so far from the fence and from
/// the house, in metres.
const AHEAD: f32 = 1.6;
const FROM_FENCE: f32 = 0.7;
const FROM_HOUSE: f32 = 3.0;
/// It looks over the fence, and at most this far to the side, in radians.
const ASIDE: f32 = 0.5;
/// What it takes before it falls apart.
const POINTS: u32 = 6;
/// Seconds until there is a new one.
const GONE: f32 = 90.0;

#[derive(Clone, Copy, Debug)]
struct Standing {
    at: Vec3,
    yaw: f32,
    points: u32,
}

#[derive(Debug, Default)]
pub(crate) struct CardboardHouse {
    stands: Option<Standing>,
    wait: Wait,
    /// Where something hit it since the last step, and whether it is gone since.
    hit: Option<(Vec3, bool)>,
    /// Where it is held, and the way the person looks.
    held: Option<(Vec3, f32)>,
}

/// Whether a part of the house is closer to a place than [`FROM_HOUSE`].
fn near_house(world: &dyn World, owner: Owner, at: Vec3) -> bool {
    const WAYS: u32 = 12;
    let chest = at.with_y(1.0);
    (0..WAYS).any(|n| {
        let way = direction(n as f32 * std::f32::consts::TAU / WAYS as f32, 0.0);
        let met = world.ray(chest, chest + way * FROM_HOUSE);
        met.is_some_and(|met| auto::stands(met, owner))
    })
}

impl CardboardHouse {
    fn put_up(&mut self, input: &Input, cx: &mut Context) {
        let person = input.person;
        let owner = cx.owner;
        let mut at = person.feet().with_y(0.0) + direction(person.intent.yaw, 0.0) * AHEAD;
        at.z = owner.sign() * (at.z * owner.sign()).max(FROM_FENCE);
        let yaw = turned(owner, person.intent.yaw, ASIDE);
        let front = direction(yaw, 0.0);
        let right = Vec3::new(-front.z, 0.0, front.x);
        let ends = [-1.0, 0.0, 1.0].map(|x| at + right * HALF.x * x);
        let free = ends.iter().all(|end| is_free(cx.world, owner, *end));
        if !free || near_house(cx.world, owner, at) {
            return cx.refuse(Refusal::NoRoom);
        }
        self.stands = Some(Standing {
            at,
            yaw,
            points: POINTS,
        });
        cx.happens(Item::CardboardHouse, Moment::Fires, at);
    }

    fn lose(&mut self, points: u32) {
        let Some(standing) = &mut self.stands else {
            return;
        };
        standing.points = standing.points.saturating_sub(points);
        let (at, broken) = (standing.at + Vec3::Y * HALF.y, standing.points == 0);
        self.hit = Some((at, broken));
        if broken {
            self.stands = None;
        }
    }
}

impl Gadget for CardboardHouse {
    fn step(&mut self, input: &Input, cx: &mut Context) {
        self.wait.pass();
        if let Some((at, broken)) = self.hit.take() {
            if broken {
                self.wait.begin(GONE * cx.tuning.wait);
            }
            let moment = if broken {
                Moment::Ends
            } else {
                Moment::Stopped
            };
            cx.happens(Item::CardboardHouse, moment, at);
        }
        let person = input.person;
        self.held = input.used.then(|| {
            let look = direction(person.intent.yaw, 0.0);
            (
                person.feet() + look * 0.6 + Vec3::Y * 0.7,
                person.intent.yaw,
            )
        });
        if input.pressed && self.stands.is_none() {
            if self.wait.over() {
                self.put_up(input, cx);
            } else {
                cx.refuse(Refusal::Loading);
            }
        }
    }

    fn lies(&self) -> Option<Vec3> {
        self.stands.map(|one| one.at + Vec3::Y * 0.8)
    }

    fn take_up(&mut self) {
        self.stands = None;
    }

    /// Machines shoot at the painted door.
    fn decoy(&self) -> Option<Vec3> {
        self.stands.map(|one| one.at + Vec3::Y * HALF.y)
    }

    fn solid(&self, _body: Option<&Body>) -> Option<Solid> {
        let standing = self.stands?;
        Some(Solid {
            // Whoever put it up shoots past it.
            owner: Owner::of_side(standing.at.z),
            item: Item::CardboardHouse,
            at: standing.at + Vec3::Y * HALF.y,
            half: HALF,
            yaw: standing.yaw,
        })
    }

    fn bumped(&mut self, load: Load, _body: Option<&mut Body>) {
        self.lose(match load {
            Load::Stone => 3,
            load if load.is_light() => 1,
            _ => POINTS,
        });
    }

    fn burnt(&mut self) {
        self.lose(POINTS);
    }

    fn show(&self, _body: Option<&Body>, out: &mut Vec<Part>) {
        if let Some(standing) = self.stands {
            // It leans more with every hit.
            let hurt = 1.0 - standing.points as f32 / POINTS as f32;
            let model = if standing.points * 2 > POINTS {
                Model::CardboardHouse
            } else {
                Model::CardboardTorn
            };
            out.push(Part {
                pitch: hurt * 0.18,
                ..Part::new(model, standing.at, standing.yaw)
            });
        } else if let Some((at, yaw)) = self.held.filter(|_| self.wait.over()) {
            out.push(Part::new(Model::CardboardFolded, at, yaw));
        }
    }

    fn readiness(&self) -> Readiness {
        if self.wait.over() {
            Readiness::Ready
        } else {
            Readiness::Waiting(self.wait.share())
        }
    }
}
