//! What the two sides send at each other, for whoever wants to stop it. Every defence that needs a
//! good moment reads [`Attack`]s and [`Timing`], so a new thing that flies fits all of them.

use glam::Vec3;
use wars_core::{GRAVITY, Owner};

use crate::{Event, Load, STEP, Size, World, aim::landing_of, over};

/// A click this long before the hit is perfect, in seconds.
const PERFECT: [f32; 2] = [0.1, 0.5];
/// A click this long before the hit still helps.
const NEAR: f32 = 1.0;
/// The sign for the right moment begins this long before the hit.
const SIGN: f32 = 1.5;
/// Steps between two looks at where something lands. A wall may have fallen since.
const LOOK: u32 = 15;
/// All blocks of one side together pay no more than this in a fight, in coins.
const MOST_COINS: u32 = 150;

/// Something in the air, as the simulation has it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Flyer {
    /// Stays the same for as long as it flies, also when somebody sends it back.
    pub id: u32,
    pub load: Load,
    /// Who sent it last.
    pub owner: Owner,
    pub at: Vec3,
    pub velocity: Vec3,
}

/// Something in the air that is about to hit the other side.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Attack {
    pub flyer: Flyer,
    /// Where it hits.
    pub lands: Vec3,
    /// Seconds until then.
    pub left: f32,
}

impl Attack {
    pub(crate) fn new(flyer: Flyer, world: &impl World) -> Self {
        // Large things touch a roof with their rim.
        let radius = if flyer.load.is_light() { 0.0 } else { 0.26 };
        let landing = landing_of(world, flyer.at, flyer.velocity, radius);
        Self {
            flyer,
            lands: landing.at,
            left: landing.seconds,
        }
    }

    /// Whether it comes from above: steeper than 45 degrees when it hits.
    #[must_use]
    pub fn is_steep(&self) -> bool {
        let Vec3 { x, y, z } = self.flyer.velocity;
        GRAVITY * self.left - y > libm::hypotf(x, z)
    }

    /// Where it is after so many seconds, if nothing is in its way.
    #[must_use]
    pub fn at(&self, seconds: f32) -> Vec3 {
        let Flyer { at, velocity, .. } = self.flyer;
        at + velocity * seconds - Vec3::Y * GRAVITY * seconds * seconds / 2.0
    }
}

/// How good the moment of a click is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Timing {
    /// The attack is stopped, and the tool does its best trick.
    Perfect,
    /// It lands in the garden instead of in the house.
    Near,
    Miss,
}

impl Timing {
    /// For a click so many seconds before the hit.
    #[must_use]
    pub fn of(left: f32) -> Self {
        let [last, first] = PERFECT;
        if !(0.0..=NEAR).contains(&left) {
            Self::Miss
        } else if (last..=first).contains(&left) {
            Self::Perfect
        } else {
            Self::Near
        }
    }
}

/// The sign for the right moment, for the display and the ear.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cue {
    /// Rises from 0 to 1. It is 1 from when a perfect click is possible.
    pub close: f32,
    /// A click is perfect now.
    pub perfect: bool,
}

impl Cue {
    /// `None` while the hit is still far away.
    #[must_use]
    pub fn of(left: f32) -> Option<Self> {
        (left <= SIGN).then(|| Self {
            close: ((SIGN - left) / (SIGN - PERFECT[1])).clamp(0.0, 1.0),
            perfect: Timing::of(left) == Timing::Perfect,
        })
    }
}

#[derive(Clone, Copy, Debug)]
struct Known {
    attack: Attack,
    /// Steps until the next look.
    look: u32,
    /// It has hit something, so nobody can stop it any more.
    landed: bool,
    /// Whether it has paid each side, by [`Owner::index`].
    paid: [bool; 2],
}

/// Everything that flies between the gardens now, and what stopping it has paid.
#[derive(Debug, Default)]
pub(crate) struct Attacks {
    known: Vec<Known>,
    /// What finds its own way and has paid already, by its number and the side that stopped it.
    met: Vec<(u32, Owner)>,
    /// What each side has got for its blocks so far.
    pub coins: [u32; 2],
}

impl Attacks {
    /// Lets one step pass.
    pub fn follow(&mut self, flying: &[Flyer], world: &impl World) {
        self.known
            .retain(|one| flying.iter().any(|f| f.id == one.attack.flyer.id));
        for flyer in flying {
            let known = self.known.iter_mut();
            let Some(one) = known.into_iter().find(|k| k.attack.flyer.id == flyer.id) else {
                self.known.push(Known {
                    attack: Attack::new(*flyer, world),
                    look: LOOK,
                    landed: false,
                    paid: [false; 2],
                });
                continue;
            };
            let turned = one.attack.flyer.owner != flyer.owner;
            one.landed &= !turned;
            one.attack.flyer = *flyer;
            one.attack.left -= STEP;
            one.look -= 1;
            if turned || (one.look == 0 && !one.landed) {
                one.attack = Attack::new(*flyer, world);
            }
            if one.look == 0 || turned {
                one.look = LOOK;
            }
            one.landed |= over(one.attack.left);
        }
    }

    /// What is about to hit this side, the most urgent first.
    pub fn against(&self, side: Owner) -> Vec<Attack> {
        let comes = |one: &&Known| {
            let Attack { flyer, lands, .. } = one.attack;
            !one.landed && flyer.owner != side && Owner::of_side(lands.z) == side
        };
        let mut all: Vec<_> = self.known.iter().filter(comes).map(|k| k.attack).collect();
        all.sort_by(|a, b| a.left.total_cmp(&b.left));
        all
    }

    pub fn load(&self, id: u32) -> Option<Load> {
        let one = self.known.iter().find(|k| k.attack.flyer.id == id)?;
        Some(one.attack.flyer.load)
    }

    /// Somebody on this side stopped something that flew. Each thing pays a side once.
    pub fn stopped(&mut self, by: Owner, id: u32, perfect: bool) -> Option<Event> {
        let one = self.known.iter_mut().find(|k| k.attack.flyer.id == id)?;
        let before = std::mem::replace(&mut one.paid[by.index()], true);
        let Flyer { load, at, .. } = one.attack.flyer;
        (!before).then(|| self.pay(by, load.size(), perfect, at))
    }

    /// The same for a [`crate::Mover`] with this number and size.
    pub fn met(
        &mut self,
        by: Owner,
        (id, size): (u32, Size),
        perfect: bool,
        at: Vec3,
    ) -> Option<Event> {
        if self.met.contains(&(id, by)) {
            return None;
        }
        self.met.push((id, by));
        Some(self.pay(by, size, perfect, at))
    }

    /// Everything in the air, and what rolls after that.
    pub fn flyers(&self) -> impl Iterator<Item = &Flyer> {
        self.known.iter().map(|one| &one.attack.flyer)
    }

    /// Pays for a block, for as long as the side has not had [`MOST_COINS`].
    pub fn pay(&mut self, by: Owner, size: Size, perfect: bool, at: Vec3) -> Event {
        let [near, best] = match size {
            Size::Small => [1, 2],
            Size::Medium => [5, 10],
            Size::Large => [12, 25],
        };
        let had = &mut self.coins[by.index()];
        let coins = (if perfect { best } else { near }).min(MOST_COINS - *had);
        *had += coins;
        Event::Blocked {
            owner: by,
            at,
            coins,
            perfect,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Lawn;

    impl World for Lawn {
        fn ray(&self, from: Vec3, to: Vec3) -> Option<Vec3> {
            (to.y <= 0.0 && from.y > 0.0).then(|| from.lerp(to, from.y / (from.y - to.y)))
        }
    }

    fn piano(at: Vec3) -> Flyer {
        Flyer {
            id: 7,
            load: Load::Piano,
            owner: Owner::Neighbour,
            at,
            velocity: Vec3::ZERO,
        }
    }

    #[test]
    fn a_click_is_perfect_only_just_before_the_hit() {
        let click = |left| (Timing::of(left), Cue::of(left).map(|cue| cue.perfect));
        assert_eq!(click(1.2), (Timing::Miss, Some(false)));
        assert_eq!(click(0.8), (Timing::Near, Some(false)));
        assert_eq!(click(0.3), (Timing::Perfect, Some(true)));
        assert_eq!(click(0.05), (Timing::Near, Some(false)));
        assert_eq!(Cue::of(0.5).map(|cue| cue.close), Some(1.0));
    }

    #[test]
    fn each_attack_pays_a_side_once_and_blocks_never_make_anybody_rich() {
        let mut attacks = Attacks::default();
        let you = Owner::You;
        attacks.follow(&[piano(Vec3::new(1.0, 9.0, 5.0))], &Lawn);
        let coming = attacks.against(you);
        assert!(coming[0].is_steep() && coming[0].left > 1.0);
        assert!(attacks.stopped(you, 7, true).is_some());
        assert!(attacks.stopped(you, 7, true).is_none());
        for _ in 0..20 {
            attacks.pay(you, Size::Large, true, Vec3::ZERO);
        }
        assert_eq!(attacks.coins, [MOST_COINS, 0]);
    }
}
