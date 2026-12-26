//! What machines shoot, and how it gets from the garden into them. It lies around in the garden,
//! people pick it up by walking over it, and carry it to the machine.

use glam::Vec3;
use wars_core::Owner;

use crate::{Load, Model, Part, STEP, World, Yard, over};

/// A person carries this many things for machines at most.
pub const MOST_CARRIED: u32 = 4;
/// People pick up what is this close to their feet, in metres.
const PICK_UP: f32 = 1.1;
/// Where things turn up, as x and z in metres from the middle of the fence: the garden in front of
/// the house.
const GARDEN: [[f32; 2]; 2] = [[-9.4, 9.4], [1.0, 6.9]];
/// They keep away from machines and from each other by this much, in metres.
const APART: f32 = 1.5;
/// Tries to find a free place before it waits a little.
const TRIES: u32 = 12;
/// Rubble higher than this is no place for anything, in metres.
const FLAT: f32 = 0.3;
/// A stone that lands is still the same one if it bounces within this time and distance, in seconds
/// and metres.
const BOUNCES: (f32, f32) = (2.5, 6.0);
/// Stones from the other side that stay in a garden, on top of those that turn up by themselves.
const GIFTS: usize = 3;

/// What a machine needs, so that it can shoot.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Supply {
    /// For the catapult. One is one shot.
    Stones,
    /// For the cannon. One heap is one round of quick shots.
    Potatoes,
    /// For the firework box. One bundle fills it.
    Rockets,
}

impl Supply {
    pub const ALL: [Self; 3] = [Self::Stones, Self::Potatoes, Self::Rockets];

    #[must_use]
    pub const fn index(self) -> usize {
        self as usize
    }

    /// How many lie in a garden at most, unless the other side throws some over.
    #[must_use]
    pub fn lies(self) -> usize {
        match self {
            Self::Stones => 4,
            Self::Potatoes => 4,
            Self::Rockets => 3,
        }
    }

    /// Seconds until the next one turns up.
    fn turns_up(self) -> f32 {
        match self {
            Self::Stones => 10.0,
            Self::Potatoes => 12.0,
            Self::Rockets => 16.0,
        }
    }
}

/// Something in a garden that fits into a machine.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Lying {
    pub supply: Supply,
    pub at: Vec3,
    /// Seconds since the other side threw it over, if they did.
    thrown: Option<f32>,
}

impl Lying {
    /// A stone that is still rolling hits people. It is not theirs yet.
    fn rests(&self) -> bool {
        self.thrown.is_none_or(|since| since > BOUNCES.0)
    }
}

/// What lies in one garden.
#[derive(Clone, Debug)]
pub(crate) struct Stock {
    owner: Owner,
    /// Whether a machine of this person needs it, by [`Supply::index`].
    wanted: [bool; 3],
    /// Seconds until the next one turns up.
    next: [f32; 3],
    /// Whether as much as possible has lain there already. A garden is full when the fight begins.
    filled: [bool; 3],
    pub lying: Vec<Lying>,
}

impl Stock {
    pub fn new(owner: Owner, wanted: [bool; 3]) -> Self {
        Self {
            owner,
            wanted,
            next: [0.0; 3],
            filled: [false; 3],
            lying: Vec::new(),
        }
    }

    pub fn wants(&self, supply: Supply) -> bool {
        self.wanted[supply.index()]
    }

    /// Lets new things turn up. `roll` gives a new number from 0 to 1 each time.
    pub fn grow(&mut self, yard: &Yard, world: &impl World, mut roll: impl FnMut() -> f32) {
        for one in &mut self.lying {
            one.thrown = one.thrown.map(|since| since + STEP);
        }
        for supply in Supply::ALL {
            let left = &mut self.next[supply.index()];
            *left = (*left - STEP).max(0.0);
            let own = |one: &&Lying| one.supply == supply && one.thrown.is_none();
            let many = self.lying.iter().filter(own).count();
            if !self.wants(supply) || many >= supply.lies() || !over(self.next[supply.index()]) {
                continue;
            }
            let Some(at) = self.free_place(yard, world, &mut roll) else {
                self.next[supply.index()] = 1.0;
                continue;
            };
            self.lying.push(Lying {
                supply,
                at,
                thrown: None,
            });
            let filled = &mut self.filled[supply.index()];
            *filled |= many + 1 == supply.lies();
            self.next[supply.index()] = if *filled { supply.turns_up() } else { 0.0 };
        }
    }

    fn free_place(
        &self,
        yard: &Yard,
        world: &impl World,
        roll: &mut impl FnMut() -> f32,
    ) -> Option<Vec3> {
        (0..TRIES).find_map(|_| {
            let [x, z] = GARDEN.map(|[low, high]| low + (high - low) * roll());
            let at = Vec3::new(x, 0.0, z * self.owner.sign());
            let lying = self.lying.iter().map(|one| one.at.with_y(0.0));
            let near = yard
                .things()
                .chain(lying)
                .any(|other| other.distance(at) < APART);
            if near {
                return None;
            }
            let ground = world.ray(at + Vec3::Y * 3.0, at - Vec3::Y).unwrap_or(at);
            (ground.y < FLAT).then_some(ground)
        })
    }

    /// Takes one thing beside the person off the lawn. Returns what it was.
    pub fn pick_up(&mut self, feet: Vec3) -> Option<Lying> {
        let near = |one: &Lying| one.at.with_y(0.0).distance(feet.with_y(0.0)) < PICK_UP;
        let place = self.lying.iter().position(|one| near(one) && one.rests())?;
        let one = self.lying.swap_remove(place);
        let left = &mut self.next[one.supply.index()];
        if over(*left) {
            *left = one.supply.turns_up();
        }
        Some(one)
    }

    /// Everything that lies still.
    pub fn at_rest(&self) -> impl Iterator<Item = &Lying> {
        self.lying.iter().filter(|one| one.rests())
    }

    /// The car of the other side takes this away.
    pub fn grab(&mut self, supply: Supply, at: Vec3) {
        let place = self.lying.iter();
        let place = place
            .enumerate()
            .filter(|(_, one)| one.supply == supply)
            .min_by(|a, b| a.1.at.distance(at).total_cmp(&b.1.at.distance(at)));
        if let Some((n, _)) = place {
            self.lying.swap_remove(n);
        }
    }

    /// The car of somebody leaves this here. It lies beside what turns up by itself.
    pub fn put(&mut self, supply: Supply, at: Vec3) {
        self.lying.push(Lying {
            supply,
            at: at.with_y(0.0),
            thrown: Some(BOUNCES.0 + STEP),
        });
    }

    /// Something of the other side came down here. Their stones stay.
    pub fn landed(&mut self, load: Load, at: Vec3) {
        let [_, [near, far]] = GARDEN;
        let lawn = at.y < 0.6
            && Owner::of_side(at.z) == self.owner
            && (near..far).contains(&at.z.abs())
            && at.x.abs() < 10.0;
        if load != Load::Stone || !self.wants(Supply::Stones) || !lawn {
            return;
        }
        let at = at.with_y(0.0);
        let bounced = self.lying.iter_mut().find(|one| {
            one.thrown.is_some_and(|since| since < BOUNCES.0) && one.at.distance(at) < BOUNCES.1
        });
        if let Some(old) = bounced {
            old.at = at;
            return;
        }
        let gifts = self.lying.iter().filter(|one| one.thrown.is_some());
        if gifts.count() < GIFTS {
            self.lying.push(Lying {
                supply: Supply::Stones,
                at,
                thrown: Some(0.0),
            });
        }
    }

    pub fn show(&self, out: &mut Vec<Part>) {
        for one in &self.lying {
            // Each lies a little differently.
            let yaw = one.at.x * 3.0;
            match one.supply {
                Supply::Stones => out.push(Part::new(Model::LyingStone, one.at, yaw)),
                Supply::Potatoes => {
                    for side in [Vec3::X, Vec3::Z, Vec3::NEG_X - Vec3::Z] {
                        let at = one.at + side * 0.13 + Vec3::Y * 0.1;
                        out.push(Part::new(Model::Potato, at, yaw + side.x));
                    }
                }
                Supply::Rockets => {
                    // They stick in the lawn.
                    for side in [Vec3::X, Vec3::NEG_X] {
                        let at = one.at + side * 0.12 + Vec3::Y * 0.35;
                        let mut part = Part::new(Model::Rocket, at, yaw);
                        part.pitch = 1.45;
                        out.push(part);
                    }
                }
            }
        }
    }
}
