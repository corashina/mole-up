//! Reads what happened in each step and decides how it feels.

use wars_sim::{Event, Intent, Owner, STEP, Sim, Vector};

use crate::camera::{Camera, Sway};
use crate::slow::Slow;

/// A part of a house this large is worth slow motion. A room is about a tenth.
const BIG_FALL: f32 = 0.09;
/// Seconds after which such a fall is mostly over.
const WORTH_SEEING: f32 = 2.5;
/// Landings with this many joules shake the view as much as a landing can.
const HEAVY: f32 = 9000.0;
/// Shaking halves at this distance, in metres.
const NEAR: f32 = 7.0;
/// How high the view bobs at a full walk, in metres.
const BOB: f32 = 0.018;
/// Speed of a full walk, in metres per second.
const WALK: f32 = 4.0;

#[derive(Debug, Default)]
pub struct Feel {
    camera: Camera,
    slow: Slow,
    /// Where you were one step ago, and how fast you fell.
    before: Option<(Vector, f32)>,
    /// Where a large part began to fall, and for how many seconds it is still worth seeing.
    falling: Option<(Vector, f32)>,
}

impl Feel {
    /// Follows one step of the simulation, which has just run with this `intent`.
    pub fn step(&mut self, sim: &Sim, intent: &Intent) {
        self.follow_you(sim);
        let you = sim.person().feet;
        for event in sim.events() {
            let felt = |at: Vector| 1.0 / (1.0 + at.distance(you) / NEAR);
            let weight = |energy: f32| (energy / HEAVY).sqrt().min(1.0);
            match *event {
                Event::Threw { owner, .. } => {
                    if owner == Owner::You {
                        self.camera.nod(-0.012);
                    }
                }
                Event::Hit { at, energy, .. } | Event::Impact { at, energy, .. } => {
                    self.camera.shake(0.9 * weight(energy) * felt(at));
                }
                Event::KnockedOver { owner, .. } => {
                    if owner == Owner::You {
                        self.camera.shake(0.8);
                        self.camera.lunge(-0.12);
                    }
                }
                Event::BlownBack { .. } | Event::Crumbled { .. } => {}
                Event::Cracking { at, .. } => self.camera.shake(0.5 * felt(at)),
                Event::RoomFell { .. } | Event::Stopped { .. } | Event::Door { .. } => {}
                Event::Cracked { at, .. } => self.camera.shake(0.3 * felt(at)),
                Event::Fell { at, share, .. } => {
                    self.camera.shake((0.4 + share).min(0.8) * felt(at));
                    if share >= BIG_FALL {
                        self.falling = Some((at, WORTH_SEEING));
                    }
                }
                Event::Exploded { at, .. } => self.camera.shake(felt(at)),
                Event::Burst { kind, at, .. } => {
                    self.camera
                        .shake(0.8 * kind.blast().power.min(1.0) * felt(at));
                }
            }
        }
        self.watch(sim, intent);
    }

    fn follow_you(&mut self, sim: &Sim) {
        let you = sim.person();
        let (feet, fall) = self.before.unwrap_or((you.feet, 0.0));
        let metres = if you.grounded {
            you.feet.distance(feet)
        } else {
            0.0
        };
        let pace = (metres / STEP / WALK).min(1.0);
        self.camera.walk(metres, BOB * pace);
        // Knees bend in a landing.
        let stopped = fall + you.velocity.y;
        if stopped > 1.5 {
            self.camera.lift(-0.02 * stopped.min(6.0));
        }
        self.before = Some((you.feet, -you.velocity.y));
    }

    /// Slows the world as soon as the player sees a large fall, also when they turn to it late.
    fn watch(&mut self, sim: &Sim, intent: &Intent) {
        let Some((at, left)) = self.falling else {
            return;
        };
        let way = (at - sim.person().eye()).normalize_or_zero();
        if intent.look().dot(way) > 0.6 && sim.moving_bodies() > 0 {
            self.slow.begin();
            self.falling = None;
        } else {
            self.falling = (left > STEP).then_some((at, left - STEP));
        }
    }

    /// Forgets where you were, because you did not walk to where you are now.
    pub fn moved(&mut self) {
        self.before = None;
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

    /// Speed of the world, where 1 is normal. Multiply the time of a frame by it.
    #[must_use]
    pub fn pace(&self) -> f32 {
        self.slow.pace()
    }
}
