//! How the mole digs, crawls and walks.

use std::f32::consts::TAU;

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
const RUN_SPEED: f32 = 6.0;
const JUMP: f32 = 5.0;
const FALL: f32 = 13.0;
/// From this deep the mole leaps out of an open hole.
const LEAP_DEPTH: f32 = 0.6;
/// The top of that leap. High enough to steer over the rim of a wide hole.
const LEAP_TOP: f32 = 0.75;
/// No leap takes longer.
const LEAP_SECONDS: f32 = 1.2;
/// Below this height the edge of a hole can still be in the way.
const LIP: f32 = 0.1;
/// Looking down more than this, the mole wants to go in and not out.
const LEAP_PITCH: f32 = -0.2;
/// Share of the wanted speed gained in each step, with and without something to hold on to.
const GRIP: f32 = 0.22;
const AIR_GRIP: f32 = 0.06;
/// The paws hold on to walls this far away. Tunnels of the best claws are 1.3 m to each side.
const REACH: f32 = 1.7;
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
    /// Run straight to this point, through air that the caller has checked. Nothing stops it, so
    /// the mole can't get stuck on the way. The other wishes count again when this is gone.
    pub through: Option<Vector>,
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
    /// In the air on the way out of a hole.
    pub leaping: bool,
    /// Seconds until a leap that got nowhere is over.
    leap_left: f32,
    before: Vector,
    /// Way up along the roof that the mole touches.
    roof: Option<Vector>,
    /// Metres per second while digging, which depends on the claws.
    dig_speed: f32,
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
            leaping: false,
            leap_left: 0.0,
            before: position,
            roof: None,
            dig_speed: DIG_SPEED,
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
        // The root, because the full factor would be too fast to steer in the dark.
        self.dig_speed = DIG_SPEED * libm::sqrtf(claws.speed.max(1.0));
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
        self.leap_left -= STEP;
        self.leaping &= self.leap_left > 0.0 && (self.velocity.y > 0.0 || p.y > 0.0);
        self.burrowed =
            !self.leaping && p.y < -0.12 && around().any(|way| soil.sample(p + way * REACH) > 0.0);
        if let Some(to) = intent.through {
            self.run(to);
            return;
        }
        let (sin, cos) = libm::sincosf(intent.yaw);
        let ahead = if self.burrowed {
            intent.look()
        } else {
            Vector::new(sin, 0.0, -cos)
        };
        let wanted = ahead * intent.forward + Vector::new(cos, 0.0, sin) * intent.right;
        let mut wanted = wanted.clamp_length_max(1.0);
        if !self.leaping && self.wants_out(intent, wanted) && can_leap(p, wanted, soil, house) {
            self.leaping = true;
            self.leap_left = LEAP_SECONDS;
            self.burrowed = false;
            self.velocity.y = leap_speed(p);
        }
        if self.leaping && p.y < LIP {
            // Many holes are narrower at the top. Pull up through the middle, then go sideways.
            let way = into_the_open(p, soil).unwrap_or(wanted);
            self.velocity.x += (way.x * WALK_SPEED - self.velocity.x) * GRIP;
            self.velocity.z += (way.z * WALK_SPEED - self.velocity.z) * GRIP;
            self.velocity.y = leap_speed(p);
        } else if self.leaping {
            // Full control in the air. Without a wish to go anywhere, the nearest rim is best.
            let flat = Vector::new(wanted.x, 0.0, wanted.z);
            let way = if flat.length() > 0.1 {
                flat.normalize()
            } else {
                // Once over the lawn, keep going until the paws touch it.
                let onwards = Vector::new(self.velocity.x, 0.0, self.velocity.z);
                nearest_rim(p, soil).unwrap_or(onwards.normalize_or_zero())
            };
            self.velocity.x += (way.x * WALK_SPEED - self.velocity.x) * GRIP;
            self.velocity.z += (way.z * WALK_SPEED - self.velocity.z) * GRIP;
            self.velocity.y -= FALL * STEP;
        } else if self.burrowed {
            if intent.up {
                // Along a sloping roof, so the climb key alone follows the tunnel up.
                wanted += self.roof.unwrap_or(Vector::Y);
            } else if let Some(roof) = self.roof
                && !intent.dig
                && wanted.y > 0.3
                && roof.y > 0.35
            {
                // Looking up under an overhang, so go round it.
                wanted = roof * wanted.length();
            }
            let speed = if intent.dig {
                self.dig_speed
            } else {
                CRAWL_SPEED
            };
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
        self.roof = None;
        for _ in 0..4 {
            let push = house.push_out(self.position, RADIUS);
            self.position += push;
            let push = push + self.push_out_of_soil(soil);
            if push.length() < 1e-4 {
                break;
            }
            let normal = push.normalize();
            self.grounded |= normal.y > 0.45;
            if normal.y < -0.3 {
                let up = Vector::Y - normal * normal.y;
                self.roof = (up.length() > 0.15).then(|| up.normalize());
            }
            self.velocity -= normal * self.velocity.dot(normal).min(0.0);
        }
        self.leaping &= !self.grounded || self.velocity.y > 0.5;
        let (low, high) = soil.bounds();
        self.position = self
            .position
            .clamp(low + Vector::splat(RADIUS), high - Vector::splat(RADIUS));
    }

    fn run(&mut self, to: Vector) {
        let way = (to - self.position).normalize_or_zero();
        self.velocity += (way * RUN_SPEED - self.velocity) * GRIP;
        self.position += self.velocity * STEP;
        self.roof = None;
        self.leaping = self.velocity.y > 1.0 && self.position.y > -LEAP_DEPTH;
        self.leap_left = LEAP_SECONDS;
        self.grounded = !self.burrowed && !self.leaping;
    }

    /// Whether the player means to leave the hole: with the climb key, or by walking on.
    fn wants_out(&self, intent: &Intent, wanted: Vector) -> bool {
        // A mole that digs on the level or falls into a hole wants to stay down.
        let onwards = if intent.dig {
            intent.forward > 0.0 && intent.pitch > 0.2
        } else {
            wanted.length() > 0.1 && intent.pitch > LEAP_PITCH && self.velocity.y > -0.5
        };
        intent.up || onwards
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

/// Speed upwards that ends at [`LEAP_TOP`].
fn leap_speed(p: Vector) -> f32 {
    libm::sqrtf(2.0 * FALL * (LEAP_TOP - p.y))
}

/// Whether the mole is near the top of an open hole, with no house over the way out.
fn can_leap(p: Vector, wanted: Vector, soil: &Soil, house: &Collapse) -> bool {
    let above = Vector::new(p.x, LEAP_TOP + RADIUS, p.z);
    // Right beside a wall the way out leads away from under it.
    let out = above + Vector::new(wanted.x, 0.0, wanted.z).normalize_or_zero();
    (-LEAP_DEPTH..RADIUS * 0.6).contains(&p.y)
        && soil.clear_between(p, above)
        && !house.blocks_sight(p, out)
}

/// Directions along the ground, all the way round.
fn around() -> impl Iterator<Item = Vector> {
    const DIRECTIONS: u8 = 12;
    (0..DIRECTIONS).map(|i| {
        let (sin, cos) = libm::sincosf(f32::from(i) * TAU / f32::from(DIRECTIONS));
        Vector::new(sin, 0.0, -cos)
    })
}

/// Direction to the middle of a hole's opening. None if the body fits through right here.
fn into_the_open(p: Vector, soil: &Soil) -> Option<Vector> {
    let push: Vector = [-0.3, -0.1]
        .into_iter()
        .flat_map(|y| around().map(move |way| (Vector::new(p.x, y, p.z), way)))
        .map(|(edge, way)| way * -soil.sample(edge + way * (RADIUS + 0.1)).max(0.0))
        .fold(Vector::ZERO, |sum, push| sum + push);
    push.try_normalize()
}

/// Direction to the closest lawn around an open hole, along the ground. None on the lawn.
fn nearest_rim(p: Vector, soil: &Soil) -> Option<Vector> {
    let edge = Vector::new(p.x, -0.2, p.z);
    if soil.sample(edge) > 0.0 {
        return None;
    }
    let distance = |way: &Vector| {
        (1..20_u8).find(|far| soil.sample(edge + *way * (f32::from(*far) * 0.2)) > 0.0)
    };
    around()
        .filter_map(|way| Some((distance(&way)?, way)))
        .min_by_key(|(far, _)| *far)
        .map(|(_, way)| way)
}
