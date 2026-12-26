//! The trampoline, against everything that comes from above. It shoots up on long springs, meets the
//! thing above the roof and sends it back over the fence.

use glam::Vec3;
use wars_core::{GRAVITY, Owner};

use crate::{
    Attack, Body, Context, Cue, Effect, Gadget, Input, Item, Model, Moment, Order, Part, Readiness,
    Refusal, STEP, Size, Timing, auto::nearest_above, garden::Wait, over,
};

/// How far from the feet a thing may come down, measured on the lawn, in metres.
const REACH: f32 = 4.5;
/// Seconds until it can be used again: after a large thing, after anything else, and after a click
/// that stopped nothing.
const LARGE: f32 = 45.0;
const USUAL: f32 = 20.0;
const MISSED: f32 = 3.0;
/// It meets a heavy thing this long before the hit. Light ones it meets this long after the click,
/// or a gnome would come apart first. In seconds.
const MEETS: f32 = 0.1;
const QUICK: f32 = 0.08;
/// Light things that would hit this soon after the first one go back together with it.
const TOGETHER: f32 = 0.5;
/// What goes back flies at least this high, in metres. What only falls beside the house rises by
/// the second number.
const HIGH: f32 = 15.0;
const HOP: f32 = 1.2;
/// Where it falls then: this far from the fence, at least so far from the person, and not farther to
/// the side than this, in metres.
const LAWN: f32 = 4.3;
const APART: f32 = 3.8;
const ASIDE: f32 = 7.0;
/// The springs come down again in this time, in seconds, and go this high for nothing, in metres.
const BACK: f32 = 0.5;
const FOR_NOTHING: f32 = 3.0;
/// How it is held: ahead of the belly.
const AHEAD: f32 = 0.55;
const BELLY: f32 = 0.95;

/// The springs on their way up and down.
#[derive(Clone, Copy, Debug)]
struct Jump {
    /// What it was meant for, and how good the moment was.
    target: Option<(u32, Timing)>,
    /// Where the person stood.
    feet: Vec3,
    from: Vec3,
    to: Vec3,
    age: f32,
    /// Seconds until it is up.
    up: f32,
    met: bool,
}

impl Jump {
    /// How far up the springs are, from 0 to 1.
    fn share(&self) -> f32 {
        if self.age < self.up {
            self.age / self.up
        } else {
            (1.0 - (self.age - self.up) / BACK).max(0.0)
        }
    }
}

#[derive(Debug, Default)]
pub(crate) struct Trampoline {
    wait: Wait,
    jump: Option<Jump>,
    cue: Option<Cue>,
    /// Where it is held, and the way the person looks.
    held: Option<(Vec3, f32)>,
}

/// What it could send back from here, the most urgent first.
fn in_reach<'a>(attacks: &'a [Attack], feet: Vec3) -> impl Iterator<Item = &'a Attack> {
    let near = move |one: &&Attack| (one.lands - feet).with_y(0.0).length() <= REACH;
    attacks.iter().filter(|one| one.is_steep()).filter(near)
}

/// The start of a flight from one place to another that is `top` metres high in between.
fn arc(from: Vec3, to: Vec3, top: f32) -> Vec3 {
    let up = libm::sqrtf(2.0 * GRAVITY * (top - from.y));
    let down = libm::sqrtf(2.0 * GRAVITY * (top - to.y));
    let seconds = (up + down) / GRAVITY;
    (to - from).with_y(0.0) / seconds + Vec3::Y * up
}

/// A free place in the own front garden, as close as possible to where the thing comes down.
fn beside(owner: Owner, lands: Vec3, person: Vec3) -> Vec3 {
    let place = |aside: f32| {
        let x = (lands.x + aside).clamp(-ASIDE, ASIDE);
        Vec3::new(x, 0.0, LAWN * owner.sign())
    };
    [0.0, 2.0, -2.0, 4.0, -4.0, 6.0]
        .map(place)
        .into_iter()
        .find(|place| place.distance(person.with_y(0.0)) > APART)
        .unwrap_or_else(|| place(-6.0))
}

impl Trampoline {
    fn click(&mut self, input: &Input, cx: &mut Context) {
        let feet = input.person.feet();
        let next = in_reach(cx.attacks, feet).next();
        let target = next.map(|one| (one, Timing::of(one.left)));
        let target = target.filter(|(_, timing)| *timing != Timing::Miss);
        let from = self.held.map_or(feet, |held| held.0);
        let (up, to, rest) = match target {
            None => (0.15, from + Vec3::Y * FOR_NOTHING, MISSED),
            Some((one, _)) => {
                let last = (one.left - MEETS).max(STEP);
                let light = one.flyer.load.is_light();
                let up = if light { last.min(QUICK) } else { last };
                let rest = match one.flyer.load.size() {
                    Size::Large => LARGE,
                    Size::Small | Size::Medium => USUAL,
                };
                (up, one.at(up) - Vec3::Y * 0.4, rest * cx.tuning.wait)
            }
        };
        self.wait.begin(rest);
        self.jump = Some(Jump {
            target: target.map(|(one, timing)| (one.flyer.id, timing)),
            feet,
            from,
            to,
            age: 0.0,
            up,
            met: false,
        });
        cx.happens(Item::Trampoline, Moment::Fires, from);
    }

    /// Sends back what is there now.
    fn meet(jump: &Jump, person: Vec3, cx: &mut Context) {
        let Some((target, timing)) = jump.target else {
            return;
        };
        let all = in_reach(cx.attacks, jump.feet);
        // A gnome may have come apart since, and then its little ones go back.
        let (mut sent, mut last) = (Vec::new(), f32::INFINITY);
        for one in all {
            let heavy = !one.flyer.load.is_light();
            if one.flyer.id == target && heavy {
                sent = vec![*one];
                break;
            }
            if !heavy && one.left <= last {
                last = last.min(one.left + TOGETHER);
                sent.push(*one);
            }
        }
        let owner = cx.owner;
        let perfect = timing == Timing::Perfect;
        for one in &sent {
            let at = one.flyer.at;
            let velocity = if perfect {
                let same = one.lands * Vec3::new(1.0, 0.0, -1.0);
                let goal = nearest_above(cx.world, owner.other(), same).unwrap_or(same);
                arc(at, goal, (at.y.max(goal.y) + 4.0).max(HIGH))
            } else {
                arc(at, beside(owner, one.lands, person), at.y + HOP)
            };
            cx.orders.push(Order::Return {
                id: one.flyer.id,
                owner,
                velocity,
            });
            cx.effects.push(Effect::Stopped {
                owner,
                id: one.flyer.id,
                perfect,
            });
        }
        if !sent.is_empty() {
            let moment = if perfect {
                Moment::Works
            } else {
                Moment::Stopped
            };
            cx.happens(Item::Trampoline, moment, jump.to);
        }
    }
}

impl Gadget for Trampoline {
    fn step(&mut self, input: &Input, cx: &mut Context) {
        self.wait.pass();
        let person = input.person;
        let look = person.intent.look().with_y(0.0).normalize_or(Vec3::Z);
        self.held = input.used.then(|| {
            (
                person.feet() + Vec3::Y * BELLY + look * AHEAD,
                person.intent.yaw,
            )
        });
        if let Some(jump) = &mut self.jump {
            jump.age += STEP;
            if !jump.met && over(jump.up - jump.age) {
                jump.met = true;
                Self::meet(&*jump, person.feet(), cx);
            }
            if jump.age > jump.up + BACK {
                self.jump = None;
            }
        }
        let ready = self.wait.over();
        let next = in_reach(cx.attacks, person.feet()).next();
        self.cue = next
            .filter(|_| input.used && ready)
            .and_then(|one| Cue::of(one.left));
        if input.pressed && ready {
            self.click(input, cx);
        } else if input.pressed {
            cx.refuse(Refusal::Loading);
        }
    }

    fn cue(&self) -> Option<Cue> {
        self.cue
    }

    fn show(&self, _body: Option<&Body>, out: &mut Vec<Part>) {
        let yaw = self.held.map_or(0.0, |held| held.1);
        let Some(jump) = self.jump else {
            out.extend(
                self.held
                    .map(|(at, yaw)| Part::new(Model::Trampoline, at, yaw)),
            );
            return;
        };
        // Quick at the start and slow at the end.
        let share = 1.0 - (1.0 - jump.share()) * (1.0 - jump.share());
        let foot = self.held.map_or(jump.from, |held| held.0);
        let at = foot.lerp(jump.to, share);
        out.push(Part::new(Model::Trampoline, at, yaw));
        if at.distance(foot) > 0.1 {
            out.push(Part::between(Model::Spring, foot, at));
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
