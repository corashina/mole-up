//! Animals that a person lets go from the hand. They cross the fence by themselves, do their one
//! job on the other side and run home. Something that lands beside them scares them, and nobody
//! gets hurt.
//!
//! | File | Animal |
//! |---|---|
//! | `moles` | Dig the ground away below one corner of the house |
//! | `dog` | Steals the planks or a part of a machine |
//! | `goats` | Eat wooden walls |
//! | `bees` | Follow a person, who has no free hands inside the swarm |

mod bees;
mod dog;
mod goats;
mod moles;

use glam::Vec3;
use mole_core::Owner;

use crate::{Event, Load, Order, Person, Refusal, STEP, Threat, ThreatKind, over, tools::World};

/// How high they jump over the fence, and how far before and behind it they are in the air, in
/// metres. The fence is 1.2 m high.
const JUMP: f32 = 1.5;
const LEAP: f32 = 1.6;
/// They run home this much faster than they came.
const FRIGHT: f32 = 1.6;
/// They stand still for a moment when something scares them, in seconds.
const STARTLED: f32 = 0.5;
/// They appear this far in front of the person who lets them go, in metres.
const AHEAD: f32 = 1.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum AnimalKind {
    Moles,
    Dog,
    Goats,
    Bees,
}

impl AnimalKind {
    pub const ALL: [Self; 4] = [Self::Moles, Self::Dog, Self::Goats, Self::Bees];

    /// Seconds from coming home until they can go out again.
    #[must_use]
    pub fn rest(self) -> f32 {
        match self {
            Self::Moles => 30.0,
            Self::Dog | Self::Goats => 25.0,
            Self::Bees => 20.0,
        }
    }

    /// On the way out, in metres per second. The moles take the same time to every corner.
    fn speed(self) -> f32 {
        match self {
            Self::Moles => 1.0,
            Self::Dog => dog::SPEED,
            Self::Goats => goats::SPEED,
            Self::Bees => bees::SPEED,
        }
    }

    fn index(self) -> usize {
        self as usize
    }
}

/// What an animal is busy with.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AnimalDoing {
    /// On the way to the other house.
    Coming,
    /// Digs, pulls, eats or buzzes around somebody.
    Working,
    /// The job is done.
    GoingHome,
    /// Stands still with fright for a moment.
    Startled,
    /// Runs home without finishing.
    Fleeing,
}

/// Something that the dog can take.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Loot {
    /// The whole pile. Whoever has planks in the hands keeps them.
    Planks,
    /// A part of the machine with this place in the garden. It has to be repaired.
    Part(usize),
}

/// What an animal did, for sound, dust and the display.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Moment {
    LetGo,
    /// The moles pushed up a molehill.
    Hill,
    /// The moles dig below the corner, a few times a second.
    Digs,
    /// Jumps over the fence. The dog barks here.
    Crosses,
    /// Reaches the place where it works.
    Arrives,
    Takes(Loot),
    /// The dog has dropped what it took, and it is back in its place.
    Drops(Loot),
    /// A goat has bitten a piece out of the wall.
    Bites,
    /// The bees have reached somebody. Comes again if they lose them in between.
    Swarms,
    Scared,
    Home,
}

/// One kind of animal that is out: up to three moles, one dog, two goats or a swarm of bees.
#[derive(Clone, Debug)]
pub struct Animals {
    /// Who sent them.
    pub owner: Owner,
    pub kind: AnimalKind,
    /// Where they are. Between two goats, and in the middle of a swarm. The moles are at the
    /// newest hill.
    pub at: Vec3,
    /// Turn to the right, in radians. At 0 they look along -Z.
    pub yaw: f32,
    pub doing: AnimalDoing,
    /// Seconds since they began to do it.
    pub seconds: f32,
    /// Molehills, the newest last.
    pub hills: Vec<Vec3>,
    /// What the dog has in its mouth.
    pub carries: Option<Loot>,
    pub(crate) id: u32,
    /// Where they set out, and where they work.
    from: Vec3,
    goal: Vec3,
    loot: Option<Loot>,
    /// Bites or digs so far.
    count: u32,
    /// The bees are around somebody.
    around: bool,
    gone: bool,
}

/// What the animals of a step can see and change.
pub(crate) struct Turn<'a, W> {
    pub people: &'a [Person; 2],
    pub world: &'a W,
    pub orders: &'a mut Vec<Order>,
    pub events: &'a mut Vec<Event>,
}

impl<W> Turn<'_, W> {
    fn report(&mut self, animals: &Animals, what: Moment) {
        self.events.push(Event::Animal {
            owner: animals.owner,
            kind: animals.kind,
            what,
            at: animals.at,
        });
    }
}

/// All animals of both sides.
#[derive(Default)]
pub(crate) struct Pack {
    out: [Option<Animals>; 2],
    /// Seconds until each kind can go out again.
    rest: [[f32; 4]; 2],
}

impl Pack {
    /// Lets animals go towards `mark` on the other side. `loot` is what stands there for the dog.
    pub fn send<W: World>(
        &mut self,
        owner: Owner,
        kind: AnimalKind,
        id: u32,
        mark: Vec3,
        loot: &[(Loot, Vec3)],
        turn: &mut Turn<W>,
    ) -> Result<(), Refusal> {
        if self.out[owner.index()].is_some() {
            return Err(Refusal::AnimalsOut);
        }
        if self.wait(owner, kind) > 0.0 {
            return Err(Refusal::AnimalsRest);
        }
        let side = owner.other();
        let mut taken = None;
        let goal = match kind {
            AnimalKind::Moles => turn.world.corner(side, mark),
            AnimalKind::Goats => goats::place(turn.world, side, mark),
            AnimalKind::Dog => dog::nearest(loot, mark).map(|(what, at)| {
                taken = Some(what);
                at
            }),
            AnimalKind::Bees => Some(mark.with_y(bees::HEIGHT)),
        };
        let goal = goal.ok_or(match kind {
            AnimalKind::Goats => Refusal::NoWood,
            _ => Refusal::NothingToMark,
        })?;
        let person = &turn.people[owner.index()];
        let ahead = person.intent.look().with_y(0.0).normalize_or(Vec3::NEG_Z);
        let mut from = (person.eye + ahead * AHEAD).with_y(0.0);
        // They set out on their own side, also when somebody stands at the fence.
        from.z = from.z.abs().max(0.5) * owner.sign();
        if kind == AnimalKind::Moles {
            from.z = 0.0;
        }
        let animals = Animals {
            owner,
            kind,
            at: from,
            yaw: heading(goal - from),
            doing: AnimalDoing::Coming,
            seconds: 0.0,
            hills: Vec::new(),
            carries: None,
            id,
            from,
            goal,
            loot: taken,
            count: 0,
            around: false,
            gone: false,
        };
        turn.report(&animals, Moment::LetGo);
        self.out[owner.index()] = Some(animals);
        Ok(())
    }

    /// Lets one step pass. Calls `take` when the dog takes something from a side, and `give` when it
    /// is back.
    pub fn step<W: World>(
        &mut self,
        turn: &mut Turn<W>,
        mut change: impl FnMut(Owner, Loot, Moment),
    ) {
        for wait in self.rest.iter_mut().flatten() {
            *wait = (*wait - STEP).max(0.0);
        }
        for slot in &mut self.out {
            let Some(animals) = slot else { continue };
            let carried = animals.carries;
            animals.step(turn);
            let side = animals.owner.other();
            match (carried, animals.carries) {
                (None, Some(loot)) => change(side, loot, Moment::Takes(loot)),
                (Some(loot), None) if !animals.gone => change(side, loot, Moment::Drops(loot)),
                _ => {}
            }
            if animals.gone {
                turn.report(animals, Moment::Home);
                self.rest[animals.owner.index()][animals.kind.index()] = animals.kind.rest();
                *slot = None;
            }
        }
    }

    /// Something landed. Bees don't mind.
    pub fn hit(&mut self, load: Load, at: Vec3, events: &mut Vec<Event>) {
        self.scare_some(at, load.reach(), events, |kind| kind != AnimalKind::Bees);
    }

    /// Sends every animal home that is within `radius` metres, seen from above.
    pub fn scare(&mut self, at: Vec3, radius: f32, events: &mut Vec<Event>) {
        self.scare_some(at, radius, events, |_| true);
    }

    pub fn run_clear(&mut self, at: Vec3, radius: f32) {
        for animals in self.out.iter_mut().flatten() {
            let near = (animals.at - at).with_y(0.0).length() <= radius;
            let below = matches!(animals.kind, AnimalKind::Moles | AnimalKind::Goats);
            if near && below && animals.doing == AnimalDoing::Working {
                animals.set(AnimalDoing::GoingHome);
            }
        }
    }

    fn scare_some(
        &mut self,
        at: Vec3,
        radius: f32,
        events: &mut Vec<Event>,
        minds: impl Fn(AnimalKind) -> bool,
    ) {
        for animals in self.out.iter_mut().flatten() {
            let near = (animals.at - at).with_y(0.0).length() <= radius;
            if near && minds(animals.kind) && animals.can_be_scared() {
                animals.set(AnimalDoing::Startled);
                events.push(Event::Animal {
                    owner: animals.owner,
                    kind: animals.kind,
                    what: Moment::Scared,
                    at: animals.at,
                });
            }
        }
    }

    pub fn of(&self, owner: Owner) -> Option<&Animals> {
        self.out[owner.index()].as_ref()
    }

    /// Seconds until this kind has rested.
    pub fn wait(&self, owner: Owner, kind: AnimalKind) -> f32 {
        let left = self.rest[owner.index()][kind.index()];
        if over(left) { 0.0 } else { left }
    }

    /// Whether bees are so close around a person that they can't use their hands.
    pub fn busy(&self, person: Owner, eye: Vec3) -> bool {
        self.of(person.other())
            .is_some_and(|animals| animals.stings(eye))
    }

    /// The animals that come for this side, for warnings.
    pub fn threats(&self, side: Owner) -> impl Iterator<Item = Threat> {
        let out = self.of(side.other()).into_iter();
        out.filter(|animals| animals.can_be_scared())
            .map(Animals::threat)
    }
}

impl Animals {
    /// Whether they still do harm, or are about to.
    #[must_use]
    pub fn at_work(&self) -> bool {
        matches!(self.doing, AnimalDoing::Coming | AnimalDoing::Working)
    }

    fn can_be_scared(&self) -> bool {
        self.at_work() || self.carries.is_some() && self.doing == AnimalDoing::GoingHome
    }

    fn set(&mut self, doing: AnimalDoing) {
        self.doing = doing;
        self.seconds = 0.0;
    }

    /// The animals themselves, not what they do to people.
    fn threat(&self) -> Threat {
        let left = match (self.kind, self.doing) {
            (AnimalKind::Moles, AnimalDoing::Coming) => moles::TRAVEL - self.seconds,
            (AnimalKind::Bees, AnimalDoing::Working) => bees::STAY - self.seconds,
            (_, AnimalDoing::Coming) => (self.goal - self.at).length() / self.kind.speed(),
            _ => 0.0,
        };
        Threat {
            id: self.id,
            kind: ThreatKind::Animal(self.kind),
            at: match self.kind {
                AnimalKind::Moles => self.goal,
                _ => self.at,
            },
            radius: match self.kind {
                AnimalKind::Bees => bees::RADIUS,
                _ => 0.0,
            },
            left: left.max(0.0),
        }
    }

    fn step<W: World>(&mut self, turn: &mut Turn<W>) {
        self.seconds += STEP;
        match self.doing {
            AnimalDoing::Coming if self.kind == AnimalKind::Moles => moles::come(self, turn),
            AnimalDoing::Coming => {
                if self.walk(self.goal, self.kind.speed(), turn) {
                    self.set(AnimalDoing::Working);
                    turn.report(self, Moment::Arrives);
                }
            }
            AnimalDoing::Working => match self.kind {
                AnimalKind::Moles => moles::work(self, turn),
                AnimalKind::Dog => dog::work(self, turn),
                AnimalKind::Goats => goats::work(self, turn),
                AnimalKind::Bees => bees::work(self, turn),
            },
            AnimalDoing::Startled => {
                if let Some(loot) = self.carries.take() {
                    turn.report(self, Moment::Drops(loot));
                }
                if self.seconds >= STARTLED {
                    self.set(AnimalDoing::Fleeing);
                }
            }
            // The moles just go down.
            AnimalDoing::GoingHome | AnimalDoing::Fleeing if self.kind == AnimalKind::Moles => {
                self.gone = self.seconds >= moles::LEAVE;
            }
            AnimalDoing::GoingHome | AnimalDoing::Fleeing => {
                let speed = match (self.doing, self.carries) {
                    (AnimalDoing::Fleeing, _) => self.kind.speed() * FRIGHT,
                    (_, Some(_)) => dog::LADEN,
                    _ => self.kind.speed(),
                };
                self.gone = self.walk(self.from, speed, turn);
            }
        }
    }

    /// Moves towards `goal` for one step, over the fence if it is in between. Returns true once
    /// there.
    fn walk<W>(&mut self, goal: Vec3, speed: f32, turn: &mut Turn<W>) -> bool {
        // They cross the fence in front of the place on the far side, so that they get to a wall
        // at the side of the house without going through the house.
        let here = Owner::of_side(self.at.z);
        let far = if self.owner == here { goal } else { self.at };
        let via = Vec3::new(far.x, 0.0, here.other().sign() * 0.01);
        let crosses = Owner::of_side(goal.z) != here;
        let next = if crosses { via } else { goal };
        let way = (next - self.at).with_y(0.0);
        let step = speed * STEP;
        if way.length() > 0.05 {
            self.yaw = heading(way);
        }
        self.at += way.clamp_length_max(step);
        if self.kind == AnimalKind::Bees {
            let up = (bees::HEIGHT + 0.6 * near_fence(self.at.z) - self.at.y).clamp(-step, step);
            self.at.y += up;
        } else {
            self.at.y = JUMP * near_fence(self.at.z);
        }
        if Owner::of_side(self.at.z) != here {
            turn.report(self, Moment::Crosses);
        }
        !crosses && way.length() <= step
    }

    fn stings(&self, eye: Vec3) -> bool {
        self.kind == AnimalKind::Bees
            && self.doing == AnimalDoing::Working
            && (self.at - eye).length() <= bees::RADIUS
    }
}

/// From 0 far from the fence to 1 above it.
fn near_fence(z: f32) -> f32 {
    (1.0 - (z / LEAP) * (z / LEAP)).max(0.0)
}

fn heading(way: Vec3) -> f32 {
    libm::atan2f(way.x, -way.z)
}
