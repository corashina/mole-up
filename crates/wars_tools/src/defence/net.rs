//! The butterfly net, against small things that fly. What it catches stays in it until its owner
//! throws it back.

use glam::Vec3;

use crate::{
    Animal, Attack, Body, Context, Cue, Effect, Fate, Gadget, Input, Item, Load, Model, Moment,
    Mover, Moving, Order, Part, Person, Readiness, Refusal, STEP, Threat, Timing,
    animals::Animals,
    garden::{Pull, Wait},
    mover::Fallen,
};

/// How far it reaches from the chest, in metres, and how far to the side, as the cosine of an
/// angle. Closer than the second number it reaches everywhere.
const REACH: f32 = 3.5;
const WIDE: f32 = 0.35;
const CLOSE: f32 = 1.0;
/// A swing is perfect for what comes into reach this soon, and still helps against what comes
/// later, in seconds.
const PERFECT: f32 = 0.5;
const NEAR: f32 = 1.0;
/// The sign for the right moment begins this long before, in seconds.
const SIGN: f32 = 1.5;
/// It holds so many things, and one more for each improvement.
const HOLDS: usize = 3;
/// Seconds until it can be swung again, and after a swing at nothing.
const RESTS: f32 = 6.0;
const MISSED: f32 = 3.0;
/// Metres per second after a tap and at full power, seconds to full power, and seconds between two
/// throws.
const SPEED: [f32; 2] = [6.0, 15.5];
const FILL: f32 = 0.9;
const PAUSE: f32 = 0.3;
/// From the eye to the bag of the net: ahead, to the right and up, in metres.
const BAG: [f32; 3] = [1.1, 0.4, -0.35];
/// How far it goes to the other side in a swing, in radians, and how long that takes to see.
const SWEEP: f32 = 1.9;
const SEEN: f32 = 0.45;

/// Something in the net.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Catch {
    Thing(Load),
    Bees,
}

#[derive(Clone, Copy, Debug)]
struct Swing {
    age: f32,
    perfect: bool,
}

/// Something that flies and could go into the net.
#[derive(Clone, Copy, Debug)]
struct Prey {
    /// The number of a [`crate::Flyer`] or of a [`Mover`].
    id: Result<u32, u32>,
    what: Catch,
    at: Vec3,
    /// Seconds until it is in reach.
    left: f32,
}

#[derive(Debug)]
pub(crate) struct ButterflyNet {
    wait: Wait,
    pull: Pull,
    /// The button that swung it must come up before it can throw.
    clicked: bool,
    swing: Option<Swing>,
    inside: Vec<Catch>,
    most: usize,
    fallen: Vec<Fallen>,
    /// Bees that were caught and let go again.
    swarm: Animals,
    cue: Option<Cue>,
    /// Where the bag is, and the way the person looks.
    held: Option<(Vec3, f32, f32)>,
}

/// Seconds until something is in reach of a person who stays where they are and looks where they
/// look, if that is soon.
fn arrives(person: &Person, until: f32, at: impl Fn(f32) -> Vec3) -> Option<f32> {
    const LOOKS: u32 = 45;
    let look = person.intent.look();
    let chest = person.eye - Vec3::Y * 0.3;
    (0..=LOOKS)
        .map(|n| SIGN * n as f32 / LOOKS as f32)
        .take_while(|seconds| *seconds <= until.max(0.0))
        .find(|seconds| {
            let way = at(*seconds) - chest;
            let far = way.length();
            far <= CLOSE || far <= REACH && way.dot(look) > far * WIDE
        })
}

impl ButterflyNet {
    pub fn new(owner: wars_core::Owner, more: u32) -> Self {
        Self {
            wait: Wait::default(),
            pull: Pull::default(),
            clicked: false,
            swing: None,
            inside: Vec::new(),
            most: HOLDS + more as usize,
            fallen: Vec::new(),
            swarm: Animals::new(Item::Bees, owner),
            cue: None,
            held: None,
        }
    }

    /// Everything that it could catch, the most urgent first.
    fn prey(person: &Person, attacks: &[Attack], movers: &[Mover]) -> Vec<Prey> {
        let flying = attacks.iter().filter(|one| one.flyer.load.is_light());
        let flying = flying.filter_map(|one| {
            Some(Prey {
                id: Ok(one.flyer.id),
                what: Catch::Thing(one.flyer.load),
                at: one.flyer.at,
                left: arrives(person, one.left, |seconds| one.at(seconds))?,
            })
        });
        let movers = movers.iter().filter(|one| one.is_light());
        let movers = movers.filter_map(|one| {
            Some(Prey {
                id: Err(one.id),
                what: match one.what {
                    Moving::Thing(load) => Catch::Thing(load),
                    _ => Catch::Bees,
                },
                at: one.at,
                left: arrives(person, SIGN, |seconds| one.at + one.velocity * seconds)?,
            })
        });
        let mut all: Vec<_> = flying.chain(movers).collect();
        all.sort_by(|a, b| a.left.total_cmp(&b.left));
        all
    }

    /// Takes everything that is in reach now into the net, or lets it fall.
    fn sweep(&mut self, swing: Swing, prey: &[Prey], cx: &mut Context) {
        let owner = cx.owner;
        for one in prey.iter().filter(|one| one.left < STEP) {
            if swing.perfect && self.inside.len() >= self.most {
                return;
            }
            let fate = if swing.perfect {
                self.inside.push(one.what);
                Fate::Caught
            } else {
                if let Catch::Thing(load) = one.what {
                    self.fallen.push(Fallen::new(load, one.at));
                }
                Fate::Down
            };
            let perfect = swing.perfect;
            match one.id {
                Ok(id) => {
                    cx.orders.push(Order::Take { id });
                    cx.effects.push(Effect::Stopped { owner, id, perfect });
                }
                Err(id) => cx.effects.push(Effect::Meet {
                    owner,
                    id,
                    fate,
                    perfect,
                }),
            }
            let moment = if perfect {
                Moment::Works
            } else {
                Moment::Stopped
            };
            cx.happens(Item::ButterflyNet, moment, one.at);
        }
    }

    fn throw(&mut self, input: &Input, filled: f32, cx: &mut Context) {
        // The first one in is at the bottom.
        let Some(what) = self.inside.pop() else {
            return;
        };
        self.wait.begin(PAUSE);
        let look = input.person.intent.look();
        let at = input.person.eye + look * 0.6;
        match what {
            Catch::Bees => self.swarm.release(at, input.foe, cx),
            Catch::Thing(load) => {
                let [slow, fast] = SPEED;
                let speed = slow + (fast - slow) * (filled / FILL).min(1.0);
                cx.orders.push(Order::Launch {
                    load,
                    owner: cx.owner,
                    at,
                    velocity: look * speed,
                });
            }
        }
        cx.happens(Item::ButterflyNet, Moment::Fires, at);
    }

    /// Where the bag is, with its turn and its slope.
    fn hold(&self, person: &Person) -> (Vec3, f32, f32) {
        let share = self.swing.map_or(0.0, |swing| (swing.age / SEEN).min(1.0));
        // Over to the left and back.
        let aside = SWEEP * libm::sinf(share * std::f32::consts::PI);
        let yaw = person.intent.yaw - aside;
        let ahead = crate::intent::direction(yaw, person.intent.pitch);
        let right = Vec3::new(libm::cosf(yaw), 0.0, libm::sinf(yaw));
        let [far, side, up] = BAG;
        let at = person.eye + ahead * far + right * side + Vec3::Y * up;
        (at, yaw, person.intent.pitch)
    }
}

impl Gadget for ButterflyNet {
    fn step(&mut self, input: &Input, cx: &mut Context) {
        self.wait.pass();
        self.fallen.retain_mut(Fallen::pass);
        let idle = Input {
            pressed: false,
            ..*input
        };
        self.swarm.step(&idle, cx);
        let person = input.person;
        self.held = input.used.then(|| self.hold(person));
        self.cue = None;
        if !input.used {
            self.swing = None;
            self.pull = Pull::default();
            return;
        }
        let ready = self.wait.over();
        let full = self.inside.len() >= self.most;
        if !ready && self.swing.is_none() && self.inside.is_empty() && !input.pressed {
            return;
        }
        let prey = Self::prey(person, cx.attacks, cx.movers);
        if let Some(mut swing) = self.swing {
            self.sweep(swing, &prey, cx);
            swing.age += STEP;
            let lasts = if swing.perfect { PERFECT } else { NEAR };
            self.swing = (swing.age < lasts + STEP).then_some(swing);
        }
        let next = prey.first().filter(|_| !full).map(|one| one.left);
        if ready {
            self.cue = next.map(|left| Cue {
                close: ((SIGN - left) / (SIGN - PERFECT)).clamp(0.0, 1.0),
                perfect: left <= PERFECT,
            });
        }
        let timing = match next {
            Some(left) if left <= PERFECT => Timing::Perfect,
            Some(left) if left <= NEAR => Timing::Near,
            _ => Timing::Miss,
        };
        self.clicked &= input.fire;
        let swings = timing != Timing::Miss || self.inside.is_empty();
        if input.pressed && ready && swings {
            self.clicked = true;
            self.swing = Some(Swing {
                age: 0.0,
                perfect: timing != Timing::Near,
            });
            let missed = timing == Timing::Miss;
            let rest = if missed { MISSED } else { RESTS };
            self.wait.begin(rest * cx.tuning.wait);
            let at = self.held.map_or(person.eye, |held| held.0);
            return cx.happens(Item::ButterflyNet, Moment::Warns, at);
        }
        if input.pressed && !ready && self.inside.is_empty() {
            cx.refuse(Refusal::Loading);
        }
        let can_throw = !self.inside.is_empty() && !self.clicked && self.swing.is_none();
        if let Some(filled) = self.pull.release(input, can_throw) {
            self.throw(input, filled, cx);
        }
    }

    fn splashed(&mut self, at: Vec3, reach: f32) {
        self.swarm.splashed(at, reach);
    }

    fn cue(&self) -> Option<Cue> {
        self.cue
    }

    fn power(&self) -> Option<f32> {
        self.pull.power(FILL)
    }

    fn holds(&self) -> usize {
        self.inside.len()
    }

    fn movers(&self, out: &mut Vec<Mover>) {
        self.swarm.movers(out);
    }

    fn meet(&mut self, id: u32, fate: Fate) -> bool {
        self.swarm.meet(id, fate)
    }

    fn threats(&self, out: &mut Vec<Threat>) {
        self.swarm.threats(out);
    }

    fn animals(&self, out: &mut Vec<Animal>) {
        self.swarm.animals(out);
    }

    fn show(&self, _body: Option<&Body>, out: &mut Vec<Part>) {
        out.extend(self.fallen.iter().map(Fallen::part));
        let Some((at, yaw, pitch)) = self.held else {
            return;
        };
        out.push(Part {
            pitch,
            ..Part::new(Model::ButterflyNet, at, yaw)
        });
        for (n, one) in self.inside.iter().enumerate() {
            let turn = n as f32 * 2.1;
            let aside = Vec3::new(libm::cosf(turn), 0.0, libm::sinf(turn)) * 0.1;
            let place = at - Vec3::Y * 0.22 + aside;
            let model = match one {
                Catch::Thing(load) => Model::Caught(*load),
                Catch::Bees => Model::CaughtBees,
            };
            out.push(Part::new(model, place, yaw + turn));
        }
    }

    fn readiness(&self) -> Readiness {
        if self.wait.over() || !self.inside.is_empty() {
            Readiness::Ready
        } else {
            Readiness::Waiting(self.wait.share())
        }
    }
}
