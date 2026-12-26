use glam::Vec3;
use wars_core::{BurstKind, Owner};

use crate::{
    Body, Context, Fate, Gadget, Input, Item, Load, Model, Moment, Mover, Moving, Order, Part,
    Reach, Readiness, STEP, Solid, Threat, ahead, aim::launch, mover::Toss, over,
};

/// One hop: its seconds, its longest way and its height, in metres.
const HOP: f32 = 0.8;
const LONG: f32 = 1.7;
const HIGH: f32 = 1.4;
/// It turns this far to each side, in radians.
const SIDE: f32 = 0.9;
/// It hops no farther than this, in metres.
const FAR: f32 = 20.0;
/// Half of its width, height and depth.
const HALF: Vec3 = Vec3::new(0.4, 0.5, 0.4);
/// Seconds that it rattles at a wall, and between two knocks. The knocks get harder, in joules.
const RATTLES: f32 = 5.0;
const EVERY: f32 = 0.5;
const KNOCK: [f32; 2] = [2_500.0, 8_500.0];
/// It knocks at places this far beside its middle, in metres.
const ASIDE: f32 = 0.9;
/// Whoever stands this close to where it lands sits down, in metres.
const LANDS_ON: f32 = 0.9;
/// It lies on its side for this long after somebody pulled the lawn away, in seconds.
const LIES: f32 = 2.5;
/// Seconds until it is back in the garden, and until it can wash again.
const RETURNS: f32 = 2.0;
const DRIES: f32 = 95.0;

#[derive(Clone, Copy, Debug, PartialEq)]
enum State {
    Home,
    /// Hops that are left, and seconds since the last one began.
    Hopping(u32, f32),
    /// Seconds for which it has rattled at the wall.
    Rattling(f32),
    /// A rug has thrown it over the fence.
    Thrown(Toss),
    /// Seconds for which it still lies on its side.
    Lying(f32),
    /// Seconds until it can go again.
    Drying(f32),
}

/// Hops to the other house by itself and rattles at the wall until that cracks. Then all its foam
/// comes out at once. It goes home, dries, and hops off again.
#[derive(Debug)]
pub(crate) struct Washer {
    state: State,
    /// Where the last hop began, and the way of each.
    at: Vec3,
    way: Vec3,
    yaw: f32,
    /// It found a wall to go to.
    wall: bool,
    /// It works against its owner now.
    turned: bool,
    id: u32,
}

impl Default for Washer {
    fn default() -> Self {
        Self {
            state: State::Home,
            at: Vec3::ZERO,
            way: Vec3::ZERO,
            yaw: 0.0,
            wall: false,
            turned: false,
            id: 0,
        }
    }
}

impl Washer {
    fn is_out(&self) -> bool {
        !matches!(self.state, State::Home | State::Drying(_))
    }

    /// Its way leads over the fence to the other side.
    fn fights_for(&self) -> Owner {
        if self.way.z < 0.0 {
            Owner::You
        } else {
            Owner::Neighbour
        }
    }

    /// Where it is now, on its feet.
    fn place(&self) -> Vec3 {
        let since = match self.state {
            State::Hopping(_, since) => since,
            State::Thrown(toss) => return toss.at(),
            _ => return self.at,
        };
        let share = since / HOP;
        self.at + self.way * share + Vec3::Y * 4.0 * HIGH * share * (1.0 - share)
    }

    /// Whom it fights for.
    fn side(&self, owner: Owner) -> Owner {
        if self.turned { owner.other() } else { owner }
    }

    fn start(&mut self, body: &Body, cx: &mut Context) {
        let id = cx.new_id();
        self.set_out(body.at, body.yaw, id, cx);
        cx.happens(Item::Washer, Moment::Fires, body.middle());
    }

    /// Hops off from a place on the lawn.
    fn set_out(&mut self, at: Vec3, yaw: f32, id: u32, cx: &mut Context) {
        let ahead = launch(yaw, 0.0, 1.0);
        let from = at + Vec3::Y * 0.8;
        let foe = self.side(cx.owner).other();
        let wall = cx.world.ray(from, from + ahead * FAR);
        let way = [from, wall.unwrap_or(from + ahead * FAR)];
        let wall = cx.cardboard(foe, way).or(wall);
        let far = wall.map_or(FAR * 0.7, |at| from.distance(at) - HALF.z - 0.1);
        let hops = (far / LONG).ceil().max(1.0);
        *self = Self {
            state: State::Hopping(hops as u32, 0.0),
            at,
            way: ahead * far / hops,
            yaw,
            wall: wall.is_some_and(|at| Owner::of_side(at.z) == foe),
            turned: self.turned,
            id,
        };
    }

    fn land(&mut self, input: &Input, cx: &mut Context, left: u32) {
        self.at += self.way;
        cx.happens(Item::Washer, Moment::Works, self.at);
        for (who, person) in input.both(cx.owner) {
            if person.feet().distance(self.at) < LANDS_ON {
                let away = (person.feet() - self.at).normalize_or_zero();
                cx.orders.push(Order::KnockOver {
                    who: who.into(),
                    push: Vec3::new(away.x, 0.0, away.z) * 2.8 + Vec3::Y * 3.4,
                });
            }
        }
        self.state = if left > 1 {
            State::Hopping(left - 1, 0.0)
        } else if self.wall {
            cx.happens(Item::Washer, Moment::Warns, self.at);
            State::Rattling(0.0)
        } else {
            self.end(cx)
        };
    }

    fn end(&mut self, cx: &mut Context) -> State {
        self.turned = false;
        cx.happens(Item::Washer, Moment::Ends, self.at);
        State::Drying(RETURNS + DRIES * cx.tuning.wait)
    }

    /// Knocks at the wall, a little beside the last place each time.
    fn knock(&self, cx: &mut Context, since: f32) {
        let n = (since / EVERY) as u32;
        let ahead = launch(self.yaw, 0.0, 1.0);
        let right = Vec3::new(-ahead.z, 0.0, ahead.x);
        let aside = (cx.chance(self.id * 64 + n) % 100) as f32 / 50.0 - 1.0;
        let from = self.at + Vec3::Y * (0.5 + 0.8 * aside.abs()) + right * aside * ASIDE;
        let end = from + ahead * 1.5;
        let Some(at) = cx.world.ray(from, end) else {
            // Cardboard does not last long.
            let foe = self.side(cx.owner).other();
            cx.runs_into(foe, (self.id, Load::Mower), [from, end]);
            return;
        };
        let [soft, hard] = KNOCK;
        cx.orders.push(Order::Hit {
            owner: self.side(cx.owner),
            at,
            direction: ahead,
            energy: soft + (hard - soft) * since / RATTLES,
        });
    }
}

impl Gadget for Washer {
    fn step(&mut self, input: &Input, cx: &mut Context) {
        let Some(body) = cx.body.as_deref_mut() else {
            return;
        };
        let place = *body;
        match self.state {
            State::Home if place.runs() && !cx.pulled => {
                if let Some(goal) = cx.target(place.at, Reach::Low)
                    && let Some(body) = cx.body.as_deref_mut()
                {
                    let way = goal - place.at;
                    body.turn(libm::atan2f(way.x, -way.z), SIDE);
                    let place = *body;
                    self.start(&place, cx);
                }
            }
            State::Home => {}
            State::Hopping(left, since) if since + STEP >= HOP => self.land(input, cx, left),
            State::Hopping(left, since) => self.state = State::Hopping(left, since + STEP),
            State::Rattling(since) => {
                let knocks = |t: f32| (t / EVERY) as u32;
                if knocks(since) != knocks(since + STEP) {
                    self.knock(cx, since + STEP);
                }
                self.state = if since > RATTLES {
                    let ahead = launch(self.yaw, 0.0, HALF.z + 0.3);
                    cx.orders.push(Order::Burst {
                        kind: BurstKind::Foam,
                        owner: self.side(cx.owner),
                        at: self.at + ahead + Vec3::Y,
                    });
                    self.end(cx)
                } else {
                    State::Rattling(since + STEP)
                };
            }
            State::Thrown(mut toss) => {
                if toss.pass() {
                    self.turned = !self.turned;
                    let yaw = ahead(self.side(cx.owner));
                    self.set_out(toss.at(), yaw, self.id, cx);
                } else {
                    self.state = State::Thrown(toss);
                }
            }
            State::Lying(left) if over(left - STEP) => self.state = self.end(cx),
            State::Lying(left) => self.state = State::Lying(left - STEP),
            State::Drying(left) if over(left - STEP) => self.state = State::Home,
            State::Drying(left) => self.state = State::Drying(left - STEP),
        }
        let back = DRIES * cx.tuning.wait;
        let away = self.is_out() || matches!(self.state, State::Drying(left) if left > back);
        if let Some(body) = cx.body.as_deref_mut() {
            body.away = away;
        }
    }

    fn broke(&mut self) {
        self.state = State::Home;
    }

    fn readiness(&self) -> Readiness {
        match self.state {
            State::Home => Readiness::Ready,
            State::Hopping(left, since) => Readiness::OnItsWay(left as f32 * HOP - since),
            State::Rattling(since) => Readiness::OnItsWay((RATTLES - since).max(0.0)),
            State::Thrown(_) | State::Lying(_) => Readiness::Waiting(1.0),
            State::Drying(left) => Readiness::Waiting((left / DRIES).min(1.0)),
        }
    }

    fn threats(&self, out: &mut Vec<Threat>) {
        let State::Hopping(left, since) = self.state else {
            return;
        };
        out.push(Threat {
            id: self.id,
            item: Item::Washer,
            at: self.at + self.way * left as f32,
            radius: LANDS_ON,
            left: left as f32 * HOP - since,
        });
    }

    fn movers(&self, out: &mut Vec<Mover>) {
        // Its machine stands on the side of its owner, and so it knows them by its way.
        let hops = matches!(self.state, State::Hopping(..) | State::Rattling(_));
        out.extend(hops.then(|| Mover {
            id: self.id,
            what: Moving::Washer,
            owner: self.fights_for(),
            at: self.place().with_y(0.0),
            velocity: match self.state {
                State::Hopping(..) => self.way / HOP,
                _ => Vec3::ZERO,
            },
            runs: true,
        }));
    }

    fn meet(&mut self, id: u32, fate: Fate) -> bool {
        if !self.is_out() || self.id != id {
            return false;
        }
        let at = self.place().with_y(0.0);
        self.at = at;
        self.state = match fate {
            Fate::Thrown { to } => State::Thrown(Toss::new(at, to)),
            Fate::Down | Fate::Caught => State::Lying(LIES),
        };
        true
    }

    fn solid(&self, _body: Option<&Body>) -> Option<Solid> {
        self.is_out().then(|| Solid {
            item: Item::Washer,
            owner: self.fights_for(),
            at: self.place() + Vec3::Y * HALF.y,
            half: HALF,
            yaw: self.yaw,
        })
    }

    fn bumped(&mut self, load: Load, body: Option<&mut Body>) {
        if let Some(body) = body {
            body.health = body.health.saturating_sub(load.harm());
        }
    }

    fn show(&self, body: Option<&Body>, out: &mut Vec<Part>) {
        let Some(body) = body else { return };
        if !self.is_out() {
            if !body.away {
                out.push(Part {
                    roll: if body.broken() { 0.3 } else { 0.0 },
                    ..Part::new(Model::Washer, body.at, body.yaw)
                });
            }
            return;
        }
        let (shake, lean) = match self.state {
            State::Rattling(t) => (libm::sinf(t * 47.0) * 0.12, libm::sinf(t * 31.0) * 0.08),
            State::Hopping(_, since) => (0.0, libm::sinf(since / HOP * 6.3) * 0.2),
            State::Thrown(toss) => (0.0, -toss.turn()),
            State::Lying(_) => (1.4, 0.0),
            _ => (0.0, 0.0),
        };
        out.push(Part {
            roll: shake,
            pitch: lean,
            ..Part::new(Model::Washer, self.place(), self.yaw)
        });
    }
}
