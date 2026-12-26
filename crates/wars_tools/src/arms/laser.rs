use std::f32::consts::FRAC_PI_2;

use glam::Vec3;
use wars_core::Owner;

use super::{TURN, first_met, others, turn};
use crate::{
    Body, CloudKind, Context, Effect, Gadget, Input, Item, Model, Moment, Order, Part, Reach,
    Readiness, STEP, Solid, Threat, Tuning, World, aim::launch, over,
};

/// The lens is this high above the lawn and this far ahead of the middle, in metres.
const LENS: f32 = 1.2;
const AHEAD: f32 = 0.55;
/// How far the light reaches, in metres.
const REACH: f32 = 60.0;
/// How fast it moves along a wall while it burns, in radians per second, so that a cut takes time.
const SWEEP: f32 = 0.12;
/// The beam does as much harm as one rock each time this many seconds have passed.
const SINGE: f32 = 0.5;
/// It singes machines whose middle is closer to it than this, in metres.
const SINGED: f32 = 0.7;

/// How fast the bright spot at its end turns, in radians per second.
const GLARE_TURN: f32 = 9.0;

#[derive(Clone, Copy, Debug, PartialEq)]
enum State {
    Ready,
    /// A thin line shows where it will burn. Nothing stops it now, except breaking the laser.
    Warming {
        left: f32,
    },
    Burning {
        left: f32,
    },
    Cooling {
        left: f32,
    },
}

/// Cuts houses along a line, by itself. It begins at a random place and moves on towards the middle
/// of the house. The cut glows for a while and goes on eating the wall.
#[derive(Clone, Debug)]
pub struct Laser {
    owner: Owner,
    state: State,
    /// Seconds to cool down.
    cool: f32,
    /// How far it points up, in radians.
    pitch: f32,
    /// Where the next cut begins, and on which side of there it goes on.
    target: Vec3,
    side: f32,
    /// Corners of the light from the lens to its end, or nothing. A mirror adds a corner.
    beam: Vec<Vec3>,
    /// Whether something of the other side was in the way of the last beam.
    met: bool,
    /// Seconds until the beam does harm to machines and shields again.
    singe: f32,
    /// The number of the threat.
    shot: u32,
    /// It broke while it hummed or burned, and nobody knows yet that the light is out.
    cut_off: bool,
}

impl Laser {
    /// Seconds with a thin line, which is the warning for the other side.
    pub const WARM: f32 = 2.0;
    /// Seconds for which it cuts.
    pub const BURN: f32 = 4.0;
    /// Seconds until it can be used again.
    pub const COOL: f32 = 100.0;

    pub(crate) fn new(owner: Owner, tuning: Tuning) -> Self {
        Self {
            owner,
            state: State::Ready,
            cool: Self::COOL * tuning.wait,
            pitch: 0.0,
            target: Vec3::ZERO,
            side: 1.0,
            beam: Vec::new(),
            met: false,
            singe: 0.0,
            shot: 0,
            cut_off: false,
        }
    }

    fn burning(&self) -> bool {
        matches!(self.state, State::Burning { .. })
    }

    /// Lets time pass.
    fn wait(&mut self, at: Vec3, cx: &mut Context) {
        let (State::Warming { left } | State::Burning { left } | State::Cooling { left }) =
            &mut self.state
        else {
            return;
        };
        *left -= STEP;
        if !over(*left) {
            return;
        }
        self.state = match self.state {
            State::Warming { .. } => {
                self.singe = SINGE;
                self.met = false;
                cx.happens(Item::Laser, Moment::Fires, at);
                State::Burning { left: Self::BURN }
            }
            State::Burning { .. } => {
                cx.happens(Item::Laser, Moment::Ends, at);
                State::Cooling { left: self.cool }
            }
            _ => State::Ready,
        };
    }

    /// Sends the light on its way.
    fn shine(&mut self, body: &Body, others: &[Solid], cx: &mut Context) {
        self.beam.clear();
        if !matches!(self.state, State::Warming { .. } | State::Burning { .. }) {
            return;
        }
        let ahead = launch(body.yaw, self.pitch, 1.0);
        let lens = body.at + Vec3::Y * LENS + ahead * AHEAD;
        let met = trace(lens, ahead, others, cx.world, &mut self.beam);
        if !self.burning() {
            return;
        }
        if let Some((solid, at)) = met
            && !self.met
        {
            cx.happens(solid.item, Moment::Stopped, at);
            if solid.item == Item::Mirror {
                cx.effects.push(Effect::SentLightBack {
                    owner: solid.owner,
                    at,
                });
            }
        }
        self.met = met.is_some();
        let owner = self.owner;
        let parts = self.beam.windows(2).map(|pair| (pair[0], pair[1]));
        cx.orders.extend(
            parts
                .clone()
                .map(|(from, to)| Order::Burn { owner, from, to }),
        );
        self.singe -= STEP;
        if !over(self.singe) {
            return;
        }
        self.singe = SINGE;
        if let Some(end) = self.beam.last() {
            cx.effects.push(Effect::Leave {
                kind: CloudKind::Embers,
                at: *end,
            });
        }
        cx.effects.extend(parts.map(|(from, to)| Effect::Singe {
            from,
            to,
            reach: SINGED,
        }));
        // Light only leaves a mirror as it is.
        if let Some((solid, _)) = met.filter(|(solid, _)| solid.item != Item::Mirror) {
            cx.effects.push(Effect::Wear {
                owner: solid.owner,
                item: solid.item,
            });
        }
    }
}

impl Gadget for Laser {
    fn step(&mut self, _input: &Input, cx: &mut Context) {
        let Some(body) = cx.body.as_deref_mut() else {
            return;
        };
        if std::mem::take(&mut self.cut_off) {
            let at = body.middle();
            return cx.happens(Item::Laser, Moment::Ends, at);
        }
        if body.broken() {
            return;
        }
        if cx.pulled {
            // The light goes out, and it begins anew at home.
            self.cut_off = !self.beam.is_empty();
            self.beam.clear();
            self.state = State::Cooling { left: self.cool };
            return;
        }
        let others = others(self.owner, cx.solids);
        match self.state {
            State::Warming { .. } => {
                let way = self.target - (body.at + Vec3::Y * LENS);
                let yaw = libm::atan2f(way.x, -way.z);
                let pitch = libm::atan2f(way.y, libm::hypotf(way.x, way.z));
                turn(body, &mut self.pitch, [yaw, pitch], TURN);
            }
            // It stays where a shield stops it.
            State::Burning { .. } if !self.met => {
                let yaw = body.yaw + self.side;
                let pitch = self.pitch;
                turn(body, &mut self.pitch, [yaw, pitch], SWEEP * STEP);
            }
            State::Ready | State::Burning { .. } | State::Cooling { .. } => {}
        }
        let body = *body;
        self.wait(body.middle(), cx);
        if body.on && self.state == State::Ready {
            let lens = body.at + Vec3::Y * LENS;
            let Some(target) = cx.target(lens, Reach::Straight) else {
                return;
            };
            self.target = target;
            // To the right is where x grows for whoever looks along -Z.
            self.side = -(target.x * self.owner.sign()).signum();
            self.state = State::Warming { left: Self::WARM };
            self.shot = cx.new_id();
            cx.happens(Item::Laser, Moment::Warns, body.middle());
        }
        self.shine(&body, &others, cx);
    }

    fn broke(&mut self) {
        self.cut_off = !self.beam.is_empty();
        self.beam.clear();
        self.state = State::Cooling { left: self.cool };
    }

    fn readiness(&self) -> Readiness {
        match self.state {
            State::Ready => Readiness::Ready,
            State::Warming { .. } | State::Burning { .. } => Readiness::Waiting(1.0),
            State::Cooling { left } => Readiness::Waiting(left / self.cool),
        }
    }

    fn threats(&self, out: &mut Vec<Threat>) {
        if let (State::Warming { left }, Some(at)) = (self.state, self.beam.last()) {
            out.push(Threat {
                id: self.shot,
                item: Item::Laser,
                at: *at,
                radius: SINGED,
                left,
            });
        }
    }

    fn show(&self, body: Option<&Body>, out: &mut Vec<Part>) {
        let Some(body) = body else { return };
        let pitch = if body.broken() { -0.5 } else { self.pitch };
        out.push(Part::new(Model::Laser, body.at, body.yaw));
        out.push(Part {
            pitch,
            ..Part::new(Model::LaserHead, body.at + Vec3::Y * LENS, body.yaw)
        });
        let model = if self.burning() {
            Model::Beam
        } else {
            Model::BeamLine
        };
        for pair in self.beam.windows(2) {
            let way = pair[1] - pair[0];
            let rise = libm::atan2f(way.y, libm::hypotf(way.x, way.z));
            out.push(Part {
                // The model stands upright and is one metre long.
                pitch: rise - FRAC_PI_2,
                stretch: way.length(),
                ..Part::new(model, pair[0], libm::atan2f(way.x, -way.z))
            });
        }
        if let (State::Burning { left }, Some(end)) = (self.state, self.beam.last()) {
            out.push(Part {
                roll: left * GLARE_TURN,
                ..Part::new(Model::Glare, *end, body.yaw)
            });
        }
    }
}

/// The way of the light: to the first house, box or lawn, and back from a mirror. Returns what of
/// the `others` it meets.
fn trace(
    from: Vec3,
    ahead: Vec3,
    others: &[Solid],
    world: &dyn World,
    beam: &mut Vec<Vec3>,
) -> Option<(Solid, Vec3)> {
    let end = |from: Vec3, ahead: Vec3| {
        let far = from + ahead * REACH;
        world.ray(from, far).unwrap_or(far)
    };
    let to = end(from, ahead);
    let met = first_met(others, from, to);
    beam.extend([from, met.map_or(to, |(_, at)| at)]);
    if let Some((mirror, at)) = met.filter(|(solid, _)| solid.item == Item::Mirror) {
        let out = launch(mirror.yaw, 0.0, 1.0);
        beam.push(end(at, ahead - out * 2.0 * ahead.dot(out)));
    }
    met
}
