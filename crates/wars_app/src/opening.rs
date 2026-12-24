//! The scene before a fight: two quiet houses, a quarrel, and a rock through your window. It is
//! played with the real houses, and it knows nothing about the browser.

use std::f32::consts::{PI, TAU};

use wars_core::{GRAVITY, Owner};
use wars_rival::{Doing, Event as Did, View as Seen};
use wars_sim::{Missile, MissileKind, STEP, Sim, Vector};
use wars_tools::Weapon;

/// When each part begins, in seconds: the street, the quarrel, the rock, and the way to your own
/// eyes.
const QUARREL: f32 = 2.8;
const THROW: f32 = 6.0;
const HOME: f32 = 8.4;
const END: f32 = 10.2;
/// The neighbour lifts the arm this long before the throw.
const AIMS: f32 = 1.3;
/// Seconds that the rock flies.
const FLIES: f32 = 1.1;
/// From the neighbour's feet to their hand.
const HAND: Vector = Vector::new(0.0, 1.9, 0.5);

/// Where the camera is and where it looks, as yaw and pitch.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shot {
    pub eye: Vector,
    pub look: [f32; 2],
}

impl Shot {
    /// From one place to another.
    fn at(eye: Vector, target: Vector) -> Self {
        let way = target - eye;
        let level = way.x.hypot(way.z);
        Self {
            eye,
            look: [way.x.atan2(-way.z), way.y.atan2(level)],
        }
    }
}

/// What is said, for the captions.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Line {
    Street,
    /// The neighbour complains.
    Quarrel,
    /// It is your turn.
    War,
}

/// What the fight has to do in a step of the scene.
#[derive(Clone, Copy, Debug)]
pub struct Cue {
    pub neighbour: Seen,
    pub throws: Option<Missile>,
}

#[derive(Clone, Copy, Debug)]
pub struct Opening {
    seconds: f32,
    /// The neighbour's feet, and the window that the rock goes for.
    feet: Vector,
    window: Vector,
    /// How the player sees the fight begin.
    last: Shot,
    thrown: bool,
}

impl Opening {
    /// `feet` is where the neighbour stands. The player sees `last` when the scene is over.
    #[must_use]
    pub fn new(sim: &Sim, feet: Vector, last: Shot) -> Self {
        Self {
            seconds: 0.0,
            feet,
            window: window(sim),
            last,
            thrown: false,
        }
    }

    /// Moves on by one step. `None` once the scene is over.
    pub fn step(&mut self) -> Option<Cue> {
        if self.seconds >= END {
            return None;
        }
        self.seconds += STEP;
        let throws = (self.seconds >= THROW && !self.thrown).then(|| self.rock());
        self.thrown |= throws.is_some();
        let doing = if (THROW - AIMS..THROW + 0.2).contains(&self.seconds) {
            Doing::Using(Weapon::Rocks)
        } else if self.seconds > THROW + FLIES {
            Doing::Gloating
        } else {
            Doing::Standing
        };
        let since = match doing {
            Doing::Using(_) => THROW - AIMS,
            Doing::Gloating => THROW + FLIES,
            _ => 0.0,
        };
        Some(Cue {
            neighbour: Seen {
                at: self.feet,
                yaw: PI,
                doing,
                seconds: self.seconds - since,
            },
            throws,
        })
    }

    /// Goes to the end at once. Whoever skips the scene gets the same broken window.
    pub fn skip(&mut self) -> Option<Missile> {
        self.seconds = END;
        (!std::mem::replace(&mut self.thrown, true)).then(|| self.rock())
    }

    /// What the neighbour lets the player hear in this step.
    #[must_use]
    pub fn heard(&self) -> Option<Did> {
        let laughs = THROW + FLIES + 0.4;
        (laughs..laughs + STEP)
            .contains(&self.seconds)
            .then_some(Did::Gloats)
    }

    /// Seconds after which the neighbour speaks up.
    pub const SPEAKS: f32 = QUARREL + 0.3;

    fn rock(&self) -> Missile {
        let at = self.feet + HAND;
        Missile {
            kind: MissileKind::Rock,
            owner: Owner::Neighbour,
            at,
            velocity: (self.window - at) / FLIES + Vector::Y * (GRAVITY * FLIES / 2.0),
        }
    }

    #[must_use]
    pub fn line(&self) -> Option<Line> {
        match self.seconds {
            0.3..QUARREL => Some(Line::Street),
            QUARREL..THROW => Some(Line::Quarrel),
            HOME.. => Some(Line::War),
            _ => None,
        }
    }

    /// The picture now. With `calm` the camera stands still within a part and never flies.
    #[must_use]
    pub fn shot(&self, calm: bool) -> Shot {
        let now = self.seconds;
        let part = |from: f32, to: f32| {
            let share = ((now - from) / (to - from)).clamp(0.0, 1.0);
            if calm { 0.5 } else { share }
        };
        if now < QUARREL {
            let share = part(0.0, QUARREL);
            let eye = Vector::new(16.5, 8.5, 2.5).lerp(Vector::new(13.0, 6.5, 1.0), share);
            return Shot::at(eye, Vector::new(0.0, 1.5, 0.0));
        }
        let face = self.feet + Vector::Y * 1.45;
        if now < THROW {
            let share = part(QUARREL, THROW);
            let far = Vector::new(1.5, 0.35, 3.4).lerp(Vector::new(0.9, 0.15, 2.3), share);
            return Shot::at(face + far, face);
        }
        // Beside the fence, so that the rock comes past.
        let side = Vector::new(self.window.x + 3.0, 2.3, 0.6);
        let flown = now - THROW;
        if now < HOME {
            let rock = self.rock();
            let on_way = flown.min(FLIES);
            let fallen = Vector::Y * (GRAVITY * on_way * on_way / 2.0);
            return Shot::at(side, rock.at + rock.velocity * on_way - fallen);
        }
        if calm {
            return self.last;
        }
        let share = part(HOME, END);
        let share = share * share * (3.0 - 2.0 * share);
        // Around the side of your house, high enough for the bushes.
        let over = Vector::new(13.0, 10.0, 9.0);
        let eye = side
            .lerp(over, share)
            .lerp(over.lerp(self.last.eye, share), share);
        let from = Shot::at(side, self.window).look;
        let turn = (self.last.look[0] - from[0]).rem_euclid(TAU);
        // The long way round, over the garden behind the house, would make people dizzy.
        let turn = if turn > PI { turn - TAU } else { turn };
        let dip = (share * PI).sin() * 0.45;
        Shot {
            eye,
            look: [
                from[0] + turn * share,
                from[1] + (self.last.look[1] - from[1]) * share - dip,
            ],
        }
    }
}

/// A window upstairs in the front of your house.
fn window(sim: &Sim) -> Vector {
    let glass = sim.materials().position(|name| name == "glass");
    let pieces = sim.pieces().iter();
    let panes = pieces.filter(|piece| {
        piece.owner == Owner::You && Some(piece.material) == glass && piece.centre().y > 3.0
    });
    let front = |at: Vector| at.z * 10.0 + (at.x - 1.0).abs();
    panes
        .map(|pane| pane.centre())
        .min_by(|a, b| front(*a).total_cmp(&front(*b)))
        .unwrap_or(Vector::new(0.0, 4.0, 8.0))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn opening() -> (Sim, Opening) {
        let campaign = wars_levels::campaign().expect("the levels load");
        let sim = Sim::new(campaign.pair(0), &campaign.rules);
        let last = Shot {
            eye: Vector::new(3.6, 1.6, 19.5),
            look: [-1.0, 0.0],
        };
        let opening = Opening::new(&sim, Vector::new(-2.5, 0.0, -4.0), last);
        (sim, opening)
    }

    #[test]
    fn the_rock_goes_through_the_window_and_nothing_else_happens() {
        let (mut sim, mut opening) = opening();
        let mut throws = 0;
        while let Some(cue) = opening.step() {
            if let Some(rock) = cue.throws {
                sim.launch(rock);
                throws += 1;
            }
            sim.step(&wars_sim::Intent::default());
        }
        assert_eq!(throws, 1);
        let damage = sim.damage_share(Owner::You);
        assert!(damage > 0.0 && damage < 0.03, "{damage}");
        assert_eq!(sim.damage_share(Owner::Neighbour), 0.0);
    }

    #[test]
    fn whoever_skips_gets_the_same_rock_once() {
        let (_, mut opening) = opening();
        let rock = opening.rock();
        assert_eq!(opening.skip(), Some(rock));
        assert_eq!(opening.skip(), None);
        assert!(opening.step().is_none());

        let (_, mut late) = self::opening();
        while !late.thrown {
            late.step();
        }
        assert_eq!(late.skip(), None);
    }

    #[test]
    fn the_scene_ends_in_the_players_eyes_and_cuts_only_between_parts() {
        let (_, mut opening) = opening();
        let mut cuts = Vec::new();
        let mut before = opening.shot(false);
        while opening.step().is_some() {
            let shot = opening.shot(false);
            if shot.eye.distance(before.eye) > 0.8 {
                cuts.push(opening.seconds);
            }
            before = shot;
        }
        assert_eq!(cuts.len(), 2, "{cuts:?}");
        assert!(before.eye.distance(opening.last.eye) < 0.01, "{before:?}");
        assert!((before.look[0] - opening.last.look[0]).abs() < 0.01);
    }
}
