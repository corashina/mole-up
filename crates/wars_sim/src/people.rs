//! Everybody in a fight: who stands where, who was knocked over, and their limp bodies.

use rapier3d::math::Vector;
use wars_core::{GRAVITY, Who};

use crate::{
    Event, STEP, Soil,
    collapse::Collapse,
    doll::{Around, Blow, Build, Doll, Obstacle, Shove, Yard},
    person::{self, Person},
    solid::Solids,
};

/// Seconds on the ground after a hit, and seconds after that in which nothing knocks you over.
const DOWN: f32 = 3.0;
const SAFE: f32 = 3.0;
/// The last seconds of [`DOWN`], in which they get up.
const RISES: f32 = 1.15;
/// Who was thrown again lies on until they rest, at most this many seconds longer.
const LONGER: f32 = 1.5;
/// Nobody runs faster than this, in metres per second. A larger step is a jump to another place.
const RUNS: f32 = 7.0;
/// Share of a hit that somebody who lies already still feels.
const AGAIN: f32 = 0.7;
/// Light rubble gets at most this speed from a body, in metres per second.
const SHOVED: f32 = 2.5;

/// How long somebody still lies on the ground, and is safe after that.
#[derive(Clone, Copy, Debug, Default)]
struct Knock {
    down: f32,
    safe: f32,
    /// How much longer they may still lie because they fly or slide.
    longer: f32,
}

/// One person.
#[derive(Clone, Debug, Default)]
struct Human {
    build: Build,
    /// None if nobody is there.
    feet: Option<Vector>,
    yaw: f32,
    velocity: Vector,
    knock: Knock,
    doll: Option<Doll>,
    /// Hits that wait for the end of the step.
    blow: Option<Blow>,
    /// Where they stand up, once that is known.
    spot: Option<Vector>,
    falls: u32,
}

/// What things can hit of somebody.
#[derive(Clone, Debug)]
pub(crate) enum Shape {
    /// They stand on these feet.
    Stands(Vector),
    /// They lie, and these balls are their body.
    Lies(Vec<(Vector, f32)>),
}

impl Shape {
    /// Whether a ball touches them, and where.
    pub fn touched(&self, ball: Vector, radius: f32) -> Option<Vector> {
        match self {
            Self::Stands(feet) => {
                let inside = person::RADIUS..=person::HEIGHT - person::RADIUS;
                let height = (ball.y - feet.y).clamp(*inside.start(), *inside.end());
                let middle = *feet + Vector::Y * height;
                (middle.distance(ball) < person::RADIUS + radius).then_some(middle)
            }
            Self::Lies(balls) => balls
                .iter()
                .find(|(at, own)| at.distance(ball) < own + radius)
                .map(|(at, _)| *at),
        }
    }
}

/// Somebody that things can hit.
pub(crate) struct Target {
    pub who: Who,
    pub shape: Shape,
}

#[derive(Clone, Debug, Default)]
pub(crate) struct People([Human; Who::ALL.len()]);

/// The things around a body, kept between steps to save memory work.
#[derive(Default)]
pub(crate) struct Scratch {
    obstacles: Vec<Obstacle>,
    shoves: Vec<Shove>,
}

impl People {
    fn of(&self, who: Who) -> &Human {
        &self.0[who.index()]
    }

    fn of_mut(&mut self, who: Who) -> &mut Human {
        &mut self.0[who.index()]
    }

    pub fn set_build(&mut self, who: Who, build: Build) {
        self.of_mut(who).build = build;
    }

    /// Says where somebody stands. It waits while their body lies about.
    pub fn stand_at(&mut self, who: Who, feet: Option<Vector>, yaw: f32) {
        let human = self.of_mut(who);
        human.yaw = yaw;
        if human.doll.is_some() && feet.is_some() {
            return;
        }
        if feet.is_none() {
            (human.doll, human.spot) = (None, None);
        }
        let way = match (human.feet, feet) {
            (Some(before), Some(now)) => (now - before) / STEP,
            _ => Vector::ZERO,
        };
        human.velocity = if way.length() < RUNS {
            way.with_y(0.0)
        } else {
            Vector::ZERO
        };
        human.feet = feet;
    }

    pub fn feet(&self, who: Who) -> Option<Vector> {
        self.of(who).feet
    }

    pub fn down(&self, who: Who) -> f32 {
        self.of(who).knock.down
    }

    pub fn safe(&self, who: Who) -> f32 {
        self.of(who).knock.safe
    }

    pub fn doll(&self, who: Who) -> Option<&Doll> {
        self.of(who).doll.as_ref()
    }

    /// Where somebody who is down will stand, and which way they then look, once that is known.
    pub fn landed(&self, who: Who) -> Option<(Vector, Option<f32>)> {
        let human = self.of(who);
        let doll = human.doll.as_ref()?;
        Some((human.feet?, doll.yaw()))
    }

    /// Everybody that a missile can touch now.
    pub fn targets(&self) -> Vec<Target> {
        Who::ALL
            .into_iter()
            .filter_map(|who| {
                let human = self.of(who);
                let shape = match &human.doll {
                    Some(doll) => Shape::Lies(doll.touches().collect()),
                    None => Shape::Stands(human.feet?),
                };
                Some(Target { who, shape })
            })
            .collect()
    }

    /// Where the middle of somebody is, standing or lying.
    pub fn middle(&self, who: Who) -> Option<Vector> {
        let human = self.of(who);
        match &human.doll {
            Some(doll) => Some(doll.middle()),
            None => Some(human.feet? + Vector::Y),
        }
    }

    /// Hits somebody. Of several hits in one step the strongest counts.
    pub fn hit(&mut self, who: Who, blow: Blow) {
        let waits = &mut self.of_mut(who).blow;
        if waits.is_none_or(|old| old.push.length() < blow.push.length()) {
            *waits = Some(blow);
        }
    }

    /// Time goes on for everybody. Returns who stands again since this step.
    pub fn tick(&mut self) {
        for human in &mut self.0 {
            let knock = &mut human.knock;
            let flies = |doll: &Doll| !doll.rises() && !doll.rests();
            if knock.longer > 0.0
                && (knock.down - STEP) <= RISES
                && human.doll.as_ref().is_some_and(flies)
            {
                knock.longer -= STEP;
                continue;
            }
            // Safety only starts to run out once they are up again.
            if knock.down > 0.0 {
                knock.down = (knock.down - STEP).max(0.0);
                if knock.down == 0.0 {
                    (human.doll, human.spot) = (None, None);
                }
            } else {
                knock.safe = (knock.safe - STEP).max(0.0);
            }
        }
    }

    /// Does what the hits of this step do.
    pub fn fall(&mut self, soil: &Soil, events: &mut Vec<Event>) {
        for who in Who::ALL {
            let human = self.of_mut(who);
            let Some(mut blow) = human.blow.take() else {
                continue;
            };
            let Some(feet) = human.feet else {
                continue;
            };
            let yard = Yard::new(who.side(), soil);
            if let Some(doll) = &mut human.doll {
                blow.push *= AGAIN;
                doll.hit(&blow, &yard);
                continue;
            }
            if human.knock.down > 0.0 || human.knock.safe > 0.0 {
                continue;
            }
            human.knock = Knock {
                down: DOWN,
                safe: SAFE,
                longer: LONGER,
            };
            human.falls += 1;
            let seed = (human.falls * 7 + who.index() as u32) as f32;
            let mut doll = Doll::new(&human.build, feet, human.yaw, human.velocity, seed);
            doll.hit(&blow, &yard);
            human.doll = Some(doll);
            events.push(Event::KnockedOver { who, at: feet });
        }
    }

    /// Moves all limp bodies on by one step.
    pub fn tumble(
        &mut self,
        soil: &Soil,
        house: &mut Collapse,
        solids: &Solids,
        scratch: &mut Scratch,
    ) {
        for who in Who::ALL {
            let human = self.of_mut(who);
            let Some(doll) = &mut human.doll else {
                continue;
            };
            if human.knock.down <= RISES && !doll.rises() {
                let (low, _) = doll.bounds();
                let at = doll
                    .middle()
                    .with_y(low.y.max(soil.floor_below(doll.middle())));
                let mut spot = Person::new(at, who.side());
                spot.go(at, soil, house, solids);
                let mut spot = spot.feet;
                // Only you climb over rubble. The others always walk on the lawn.
                let yaw = if who == Who::You {
                    Some(human.yaw)
                } else {
                    spot.y = 0.0;
                    None
                };
                human.spot = Some(spot);
                doll.get_up(spot, yaw, RISES);
            }
            scratch.obstacles.clear();
            scratch.shoves.clear();
            if !doll.rises() {
                let bounds = doll.bounds();
                house.obstacles(bounds, &mut scratch.obstacles);
                solids.obstacles(bounds, soil, house, &mut scratch.obstacles);
            }
            let around = Around {
                soil,
                yard: Yard::new(who.side(), soil),
                obstacles: &scratch.obstacles,
            };
            doll.step(&around, &mut scratch.shoves);
            for shove in &scratch.shoves {
                house.shove(shove, SHOVED);
            }
            human.feet = Some(human.spot.unwrap_or_else(|| {
                let at = doll.middle();
                let (low, _) = doll.bounds();
                at.with_y(low.y.max(0.0))
            }));
        }
    }
}

/// How something that flies into somebody throws them. Light things topple them, and heavy ones send
/// them flying.
pub(crate) fn thrown_by(mass: f32, velocity: Vector, at: Vector, middle: Vector) -> Blow {
    let energy = mass * velocity.length_squared() / 2.0;
    let speed = (1.5 + 0.075 * energy.sqrt()).min(8.0);
    let along = velocity.with_y(0.0);
    // Out of the way of what comes from right above.
    let aside = (middle - at).with_y(0.0).normalize_or(Vector::X);
    let steep = velocity.y.abs() / velocity.length().max(0.1);
    let way = along.normalize_or(aside).lerp(aside, steep * steep);
    let push = way.normalize_or(aside) * speed + Vector::Y * (0.8 + 0.45 * speed);
    Blow { push, at }
}

/// How a blast at `from` throws somebody whose middle is at `middle`. `near` is 1 right beside it
/// and 0 at the edge of its reach, and `power` is 1 for a piano that comes from the sky.
pub(crate) fn thrown_from(from: Vector, middle: Vector, near: f32, power: f32) -> Blow {
    let near = near.clamp(0.0, 1.0);
    let out = (middle - from).with_y(0.0).normalize_or(Vector::X);
    let up = libm::sqrtf(2.0 * GRAVITY * (0.45 + 1.7 * near) * power);
    let push = out * (2.6 + 2.9 * near) * libm::sqrtf(power) + Vector::Y * up;
    // The blast comes from below and turns the legs up first.
    let at = middle + (from - middle).clamp_length_max(0.6);
    Blow { push, at }
}
