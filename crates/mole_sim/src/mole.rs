//! How the mole digs, crawls and walks.

use rapier3d::math::Vector;

use crate::{
    Event, STEP,
    collapse::Collapse,
    soil::{CELL, Claws, Soil},
};

/// Radius of the mole's body in metres.
pub const RADIUS: f32 = 0.32;
const EYE_HEIGHT: f32 = 0.12;
const DIG_SPEED: f32 = 2.3;
const CRAWL_SPEED: f32 = 3.4;
const WALK_SPEED: f32 = 4.2;
const JUMP: f32 = 5.0;
const FALL: f32 = 13.0;
/// Share of the wanted speed gained in each step, with and without something to hold on to.
const GRIP: f32 = 0.22;
const AIR_GRIP: f32 = 0.06;
/// Seconds between two scrapes of the claws.
const SCRAPE: f32 = 0.16;
/// Soil that takes this long for each cubic metre is dug at full strength.
const SOFT: f32 = 0.15;

/// What the player wants the mole to do in one step.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Intent {
    /// -1 to 1.
    pub forward: f32,
    /// -1 to 1.
    pub right: f32,
    /// Turn to the right, in radians. At 0 the mole looks along -Z.
    pub yaw: f32,
    /// Look up, in radians.
    pub pitch: f32,
    pub dig: bool,
    /// Climb in a tunnel, jump on the lawn.
    pub up: bool,
}

impl Intent {
    /// Direction the mole looks in.
    #[must_use]
    pub fn look(&self) -> Vector {
        let (sin, cos) = libm::sincosf(self.yaw);
        Vector::new(
            sin * libm::cosf(self.pitch),
            libm::sinf(self.pitch),
            -cos * libm::cosf(self.pitch),
        )
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Mole {
    pub position: Vector,
    pub velocity: Vector,
    /// In a tunnel, where the claws hold on to the walls.
    pub burrowed: bool,
    /// Standing on something.
    pub grounded: bool,
    before: Vector,
    next_scrape: f32,
    scraped: f32,
}

impl Mole {
    pub(crate) fn new(position: Vector) -> Self {
        Self {
            position,
            velocity: Vector::ZERO,
            burrowed: false,
            grounded: false,
            before: position,
            next_scrape: 0.0,
            scraped: 0.0,
        }
    }

    /// Where the player looks from.
    #[must_use]
    pub fn eye(&self) -> Vector {
        self.position + Vector::Y * EYE_HEIGHT
    }

    /// Like [`Mole::eye`], but `blend` of the way from the step before to the last one.
    #[must_use]
    pub fn eye_between(&self, blend: f32) -> Vector {
        self.before.lerp(self.position, blend) + Vector::Y * EYE_HEIGHT
    }

    pub(crate) fn dig(
        &mut self,
        intent: &Intent,
        claws: &Claws,
        soil: &mut Soil,
        house: &mut Collapse,
        events: &mut Vec<Event>,
    ) {
        self.next_scrape -= STEP;
        if !intent.dig {
            return;
        }
        let look = intent.look();
        let face = self.eye() + look * claws.radius * 0.6;
        let mut opened = Vec::new();
        let ahead = soil.dig(face, claws, STEP, |c| opened.push(c));
        // A second bite round the body keeps the tunnel wide enough to crawl through.
        let body = Claws {
            radius: claws.radius * 0.75,
            speed: claws.speed * 0.8,
            ..*claws
        };
        let around = soil.dig(self.position + look * 0.15, &body, STEP, |c| opened.push(c));
        house.soil_opened(soil, &opened, face);
        self.scraped += ahead.volume + around.volume;
        if self.next_scrape > 0.0 {
            return;
        }
        // Hard soil in the way counts even when softer soil beside it gives way.
        let blocked = ahead.refused.filter(|_| soil.sample(face) > 0.0);
        if self.scraped <= 0.0 && blocked.is_none() {
            return;
        }
        if self.scraped > 0.0 {
            let kind = &soil.kinds()[ahead.kind];
            let strength = (SOFT / kind.seconds_per_m3 * claws.speed).min(1.0);
            events.push(Event::Dug {
                at: face,
                soil: ahead.kind,
                volume: self.scraped,
                strength,
            });
        }
        if let Some(soil) = blocked {
            events.push(Event::TooHard { at: face, soil });
        }
        self.scraped = 0.0;
        self.next_scrape = SCRAPE;
    }

    pub(crate) fn walk(&mut self, intent: &Intent, soil: &Soil, house: &mut Collapse) {
        let p = self.position;
        self.before = p;
        self.burrowed = p.y < -0.12 && soil.sample(p - soil.normal(p) * 1.2) > -0.6;
        let (sin, cos) = libm::sincosf(intent.yaw);
        let ahead = if self.burrowed {
            intent.look()
        } else {
            Vector::new(sin, 0.0, -cos)
        };
        let wanted = ahead * intent.forward + Vector::new(cos, 0.0, sin) * intent.right;
        let mut wanted = wanted.clamp_length_max(1.0);
        if self.burrowed {
            if intent.up {
                wanted.y += 1.0;
            }
            let speed = if intent.dig { DIG_SPEED } else { CRAWL_SPEED };
            self.velocity += (wanted * speed - self.velocity) * GRIP;
        } else {
            let grip = if self.grounded { GRIP } else { AIR_GRIP };
            self.velocity.x += (wanted.x * WALK_SPEED - self.velocity.x) * grip;
            self.velocity.z += (wanted.z * WALK_SPEED - self.velocity.z) * grip;
            self.velocity.y -= FALL * STEP;
            if intent.up && self.grounded {
                self.velocity.y = JUMP;
            }
        }
        self.position += self.velocity * STEP;
        self.grounded = false;
        for _ in 0..4 {
            let push = house.push_out(self.position, RADIUS);
            self.position += push;
            let push = push + self.push_out_of_soil(soil);
            if push.length() < 1e-4 {
                break;
            }
            let normal = push.normalize();
            self.grounded |= normal.y > 0.45;
            self.velocity -= normal * self.velocity.dot(normal).min(0.0);
        }
        let (low, high) = soil.bounds();
        self.position = self
            .position
            .clamp(low + Vector::splat(RADIUS), high - Vector::splat(RADIUS));
    }

    fn push_out_of_soil(&mut self, soil: &Soil) -> Vector {
        // Density is only a distance close to the surface, so look at the mole's skin.
        const SKIN: f32 = 0.1;
        if -soil.sample(self.position) * CELL >= RADIUS {
            return Vector::ZERO;
        }
        let normal = soil.normal(self.position);
        let depth = soil.sample(self.position - normal * (RADIUS - SKIN)) * CELL + SKIN;
        if depth <= 0.0 {
            return Vector::ZERO;
        }
        let push = normal * depth.min(0.1);
        self.position += push;
        push
    }
}
