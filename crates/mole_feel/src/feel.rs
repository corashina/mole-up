//! Reads what happened in each step and decides how it feels.

use mole_sim::{Event, Intent, STEP, Sim, Vector};

use crate::camera::{Camera, Sway};
use crate::paws::Paws;
use crate::slow::Slow;

/// A part of the house this large is worth slow motion.
const BIG_FALL: f32 = 0.2;
/// Seconds after which such a fall is mostly over.
const WORTH_SEEING: f32 = 2.5;
/// Landings with this many joules shake the view as much as a landing can.
const HEAVY: f32 = 9000.0;
/// Shaking halves at this distance, in metres.
const NEAR: f32 = 7.0;
/// Seconds between two trickles of soil from the roof of a tunnel.
const TRICKLE: f32 = 0.35;

/// Something to show in the world, because it helps to feel what happened.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Cue {
    /// The mole breaks out of the ground.
    BurstOut(Vector),
    /// Soil trickles from the roof of the tunnel, because the house above gives way.
    Trickle(Vector),
}

#[derive(Debug, Default)]
pub struct Feel {
    camera: Camera,
    paws: Paws,
    slow: Slow,
    before: Option<Before>,
    /// Where a large part began to fall, and for how many seconds it is still worth seeing.
    falling: Option<(Vector, f32)>,
    /// Seconds until the roof can trickle again.
    quiet: f32,
}

/// The mole one step ago.
#[derive(Clone, Copy, Debug)]
struct Before {
    position: Vector,
    fall: f32,
    leaping: bool,
}

impl Feel {
    /// Follows one step of the simulation, which has just run with this `intent`.
    pub fn step(&mut self, sim: &Sim, intent: &Intent) -> Option<Cue> {
        self.quiet -= STEP;
        self.follow_mole(sim, intent);
        let mole = sim.mole();
        let mut cracked = false;
        for event in sim.events() {
            let felt = |at: Vector| 1.0 / (1.0 + at.distance(mole.position) / NEAR);
            match *event {
                Event::Dug { strength, .. } => {
                    if self.paws.scrape() {
                        // The mole throws its weight behind each paw, more so in hard soil.
                        self.camera.lunge(0.035);
                        self.camera.nod(-0.007 - 0.006 * (1.0 - strength));
                    }
                }
                Event::TooHard { .. } => {
                    // The claws bounce off.
                    self.camera.lunge(-0.05);
                    self.camera.shake(0.35);
                }
                Event::Cracked { at, .. } => {
                    cracked = true;
                    self.camera.shake(0.3 * felt(at));
                }
                Event::Impact { at, energy, .. } => {
                    let weight = (energy / HEAVY).sqrt().min(1.0);
                    self.camera.shake(0.9 * weight * felt(at));
                }
                Event::Fell { at, share } => {
                    self.camera.shake((0.4 + share).min(0.8) * felt(at));
                    if share >= BIG_FALL {
                        self.falling = Some((at, WORTH_SEEING));
                    }
                }
                Event::Exploded { at, .. } => self.camera.shake(felt(at)),
                Event::CavedIn { .. } | Event::UtilityBroke { .. } | Event::UtilityEnded { .. } => {
                }
            }
        }
        self.watch(sim, intent);
        let leaps = mole.leaping && !self.before.is_some_and(|b| b.leaping);
        self.before = Some(Before {
            position: mole.position,
            fall: -mole.velocity.y,
            leaping: mole.leaping,
        });
        if leaps {
            self.camera.nod(0.03);
            return Some(Cue::BurstOut(Vector::new(
                mole.position.x,
                0.05,
                mole.position.z,
            )));
        }
        if cracked && mole.burrowed && self.quiet <= 0.0 {
            self.quiet = TRICKLE;
            return roof(sim, intent).map(Cue::Trickle);
        }
        None
    }

    fn follow_mole(&mut self, sim: &Sim, intent: &Intent) {
        let mole = sim.mole();
        let before = self.before.unwrap_or(Before {
            position: mole.position,
            fall: 0.0,
            leaping: false,
        });
        let metres = mole.position.distance(before.position);
        self.paws.step(intent.dig, metres, STEP);
        let steady = mole.grounded || mole.burrowed;
        let height = match (steady, mole.burrowed) {
            (false, _) => 0.0,
            (_, true) => 0.008,
            (_, false) => 0.018,
        };
        let pace = (metres / STEP / 4.0).min(1.0);
        self.camera
            .walk(if steady { metres } else { 0.0 }, height * pace);
        // Knees bend in a landing.
        let stopped = before.fall + mole.velocity.y;
        if stopped > 1.5 {
            self.camera.lift(-0.02 * stopped.min(6.0));
        }
    }

    /// Slows the world as soon as the player sees a large fall, also when they turn to it late.
    fn watch(&mut self, sim: &Sim, intent: &Intent) {
        let Some((at, left)) = self.falling else {
            return;
        };
        let mole = sim.mole();
        let ahead = intent.look().dot((at - mole.eye()).normalize_or_zero());
        if mole.position.y > 0.0 && ahead > 0.6 && sim.moving_bodies() > 0 {
            self.slow.begin();
            self.falling = None;
        } else {
            self.falling = (left > STEP).then_some((at, left - STEP));
        }
    }

    /// A blow, for example of a guard.
    pub fn hit(&mut self) {
        self.camera.shake(0.8);
        self.camera.lunge(-0.12);
    }

    /// Moves the view on by `dt` seconds of the player's time.
    pub fn frame(&mut self, dt: f32) {
        self.camera.update(dt);
        self.slow.update(dt);
    }

    /// `calm` keeps the view perfectly still.
    #[must_use]
    pub fn sway(&self, calm: bool) -> Sway {
        if calm {
            Sway::default()
        } else {
            self.camera.sway()
        }
    }

    #[must_use]
    pub fn paws(&self) -> Paws {
        self.paws
    }

    /// Speed of the world, where 1 is normal. Multiply the time of a frame by it.
    #[must_use]
    pub fn pace(&self) -> f32 {
        self.slow.pace()
    }
}

/// The roof of the tunnel, a little ahead of the mole where the player sees it.
fn roof(sim: &Sim, intent: &Intent) -> Option<Vector> {
    let (sin, cos) = intent.yaw.sin_cos();
    let from = sim.mole().eye() + Vector::new(sin, 0.0, -cos);
    (0..12_u8)
        .map(|i| from + Vector::Y * (f32::from(i) * 0.2))
        .take_while(|p| p.y < 0.0)
        .find(|p| sim.soil().sample(*p) > 0.0)
        .map(|p| p - Vector::Y * 0.2)
}
