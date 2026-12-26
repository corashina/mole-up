//! What stays for a while where a weapon went off: gas, pollen, acid, foam and embers.
//!
//! Gas and pollen keep people away, also whoever sent them. The others work on the house.

use glam::Vec3;
use wars_core::{BurstKind, Who};

use crate::{Effect, Order, Person, STEP, over};

/// Seconds between two moments in which a cloud works.
const EVERY: f32 = 0.2;
/// The hands stay busy for this long after the last breath of gas, in seconds.
const COUGHS: f32 = 0.5;
/// Whoever breathes pollen for this long sneezes and sits down, in seconds.
const SNEEZES: f32 = 1.2;
/// A new cloud this close to one of the same kind only makes that one last longer, as a share of
/// its reach.
const JOINS: f32 = 0.4;
/// Most clouds of one fight at the same time. The oldest one goes first.
const MOST: usize = 24;

/// A kind of [`Cloud`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CloudKind {
    /// Rotten potatoes. Whoever stands in it coughs, and has no hand free for a repair or a throw.
    Stink,
    /// From the flower pot. Whoever breathes it for a moment has to sneeze and sits down.
    Pollen,
    /// Pickle juice from the hose. It eats walls and makes them soft.
    Acid,
    /// From the washing machine. Walls get soft, and people slip.
    Foam,
    /// What a laser leaves behind. It eats walls slowly.
    Embers,
    /// From a burnt sausage. Nobody can aim at whoever stands in it.
    Smoke,
}

/// How a kind of cloud works.
struct Nature {
    /// Metres from the middle to the edge.
    reach: f32,
    seconds: f32,
    /// How much of the work of a laser it does in each second, in the middle.
    eats: f32,
}

impl CloudKind {
    fn nature(self) -> Nature {
        let [reach, seconds, eats] = match self {
            Self::Stink => [2.3, 9.0, 0.0],
            Self::Pollen => [2.8, 7.0, 0.0],
            Self::Acid => [1.2, 6.0, 0.45],
            Self::Foam => [2.8, 8.0, 0.0],
            Self::Embers => [0.9, 10.0, 0.22],
            Self::Smoke => [2.4, 10.0, 0.0],
        };
        Nature {
            reach,
            seconds,
            eats,
        }
    }

    /// What a [`BurstKind`] leaves behind.
    fn after(burst: BurstKind) -> Option<Self> {
        match burst {
            BurstKind::Stink => Some(Self::Stink),
            BurstKind::Pollen => Some(Self::Pollen),
            BurstKind::Foam => Some(Self::Foam),
            _ => None,
        }
    }
}

/// Something that hangs in the air or sticks to a wall.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cloud {
    pub kind: CloudKind,
    pub at: Vec3,
    /// Seconds until it is gone.
    pub left: f32,
}

impl Cloud {
    /// Metres from the middle to the edge.
    #[must_use]
    pub fn reach(&self) -> f32 {
        self.kind.nature().reach
    }

    /// Whether this person breathes it or stands in it. It counts for the whole body.
    #[must_use]
    pub fn holds(&self, person: &Person) -> bool {
        let feet = person.feet();
        let nearest = feet.with_y(self.at.y.clamp(feet.y, person.eye.y));
        nearest.distance(self.at) < self.reach()
    }
}

/// All clouds of a fight.
#[derive(Debug, Default)]
pub(crate) struct Clouds {
    all: Vec<Cloud>,
    /// Seconds until they work again.
    next: f32,
    /// Seconds for which each person has breathed pollen, by [`Who::index`].
    pollen: [f32; Who::ALL.len()],
}

impl Clouds {
    pub fn all(&self) -> &[Cloud] {
        &self.all
    }

    pub fn went_off(&mut self, burst: BurstKind, at: Vec3) {
        if let Some(kind) = CloudKind::after(burst) {
            self.add(kind, at);
        }
    }

    pub fn add(&mut self, kind: CloudKind, at: Vec3) {
        let Nature { reach, seconds, .. } = kind.nature();
        let mut same = self.all.iter_mut().filter(|cloud| cloud.kind == kind);
        if let Some(cloud) = same.find(|cloud| cloud.at.distance(at) < reach * JOINS) {
            cloud.left = seconds;
            return;
        }
        if self.all.len() == MOST {
            self.all.remove(0);
        }
        self.all.push(Cloud {
            kind,
            at,
            left: seconds,
        });
    }

    /// Whether nobody can see this person.
    pub fn hides(&self, person: &Person) -> bool {
        let mut smoke = self.all.iter().filter(|one| one.kind == CloudKind::Smoke);
        smoke.any(|cloud| cloud.holds(person))
    }

    /// Lets one step pass.
    pub fn step(
        &mut self,
        people: &[(Who, &Person)],
        orders: &mut Vec<Order>,
        effects: &mut Vec<Effect>,
    ) {
        self.all.retain_mut(|cloud| {
            cloud.left -= STEP;
            !over(cloud.left)
        });
        self.next -= STEP;
        if !over(self.next) {
            return;
        }
        self.next = EVERY;
        for cloud in &self.all {
            let Nature { reach, eats, .. } = cloud.kind.nature();
            if eats > 0.0 {
                orders.push(Order::Eat {
                    at: cloud.at,
                    radius: reach,
                    seconds: eats * EVERY,
                });
            }
            if cloud.kind == CloudKind::Foam {
                orders.push(Order::Soak {
                    at: cloud.at,
                    radius: reach,
                    seconds: 2.0 * EVERY,
                });
            }
        }
        for &(who, person) in people {
            let within = |kind| {
                let mut same = self.all.iter().filter(|cloud| cloud.kind == kind);
                same.any(|cloud| cloud.holds(person))
            };
            let owner = who.side();
            // Only the hands of the two neighbours can be busy.
            if who == owner.into() && within(CloudKind::Stink) {
                effects.push(Effect::Tie {
                    owner,
                    seconds: COUGHS,
                });
            }
            let breathed = &mut self.pollen[who.index()];
            *breathed = if within(CloudKind::Pollen) {
                *breathed + EVERY
            } else {
                0.0
            };
            let sneezes = *breathed > SNEEZES;
            if sneezes {
                *breathed = 0.0;
            }
            let slips = person.feet().y < 0.5 && within(CloudKind::Foam);
            if sneezes || slips {
                // Backwards and up, as somebody slips or sneezes.
                let yaw = person.intent.yaw;
                let back = Vec3::new(-yaw.sin(), 0.0, yaw.cos());
                orders.push(Order::KnockOver {
                    who,
                    push: back * 1.8 + Vec3::Y * 2.2,
                });
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use wars_core::Owner;

    use super::*;

    fn standing(at: Vec3) -> Person {
        Person {
            eye: at + Vec3::Y * Person::EYES,
            ..Person::default()
        }
    }

    /// Lets a cloud work on somebody beside it for some seconds. Returns all orders, and how long
    /// each person had no hand free.
    fn run(kind: CloudKind, away: f32, seconds: f32) -> (Vec<Order>, usize) {
        let mut clouds = Clouds::default();
        clouds.add(kind, Vec3::new(0.0, 1.0, -7.0));
        let you = standing(Vec3::new(0.0, 0.0, 6.0));
        let foe = standing(Vec3::new(away, 0.0, -7.0));
        let people = [(Who::You, &you), (Who::Neighbour, &foe)];
        let (mut orders, mut effects) = (Vec::new(), Vec::new());
        for _ in 0..(seconds / STEP) as usize {
            clouds.step(&people, &mut orders, &mut effects);
        }
        assert_eq!(clouds.all().is_empty(), seconds > 10.0);
        let foe = |one: &&Effect| {
            matches!(
                one,
                Effect::Tie {
                    owner: Owner::Neighbour,
                    ..
                }
            )
        };
        let tied = effects.iter().filter(foe).count();
        assert_eq!(tied, effects.len(), "nobody else breathes it");
        (orders, tied)
    }

    #[test]
    fn gas_keeps_the_hands_busy_until_it_is_gone() {
        assert!(run(CloudKind::Stink, 1.0, 12.0).1 > 30);
        assert_eq!(run(CloudKind::Stink, 4.0, 12.0).1, 0);
    }

    #[test]
    fn pollen_makes_people_sneeze_only_after_a_moment() {
        let sneeze = |order: &Order| {
            matches!(
                order,
                Order::KnockOver {
                    who: Who::Neighbour,
                    ..
                }
            )
        };
        assert!(run(CloudKind::Pollen, 1.0, 1.0).0.is_empty());
        assert!(run(CloudKind::Pollen, 1.0, 3.0).0.iter().any(sneeze));
        assert!(run(CloudKind::Pollen, 4.0, 3.0).0.is_empty());
    }

    #[test]
    fn a_jet_makes_one_cloud_and_not_many() {
        let mut clouds = Clouds::default();
        for i in 0..100 {
            clouds.add(CloudKind::Acid, Vec3::X * (i % 5) as f32 * 0.05);
        }
        assert_eq!(clouds.all().len(), 1);
        for i in 0..100 {
            clouds.add(CloudKind::Embers, Vec3::X * i as f32);
        }
        assert_eq!(clouds.all().len(), MOST);
    }
}
