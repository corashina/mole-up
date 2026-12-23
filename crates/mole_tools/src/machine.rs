//! What all machines in a garden share: somebody takes hold, turns them, and lets go. Hits break
//! them and hands repair them. What a machine does, and how it loads, is up to its own file.

use std::f32::consts::{PI, TAU};

use glam::Vec3;
use mole_core::Owner;

use crate::{
    Event, HOLD_REACH, Item, Job, JobKind, Load, Person, STEP, Use, catapult::LET_GO_REACH, garden,
    intent::direction, over,
};

/// Whoever holds a machine stands this far behind it and to its right, in metres.
const BEHIND: f32 = 2.1;
const ASIDE: f32 = 0.9;

/// The numbers of one kind of machine.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Build {
    /// Rocks take 1 and the stone of the catapult takes 3.
    pub health: u32,
    /// Where things leave it, in metres above the lawn.
    pub muzzle: f32,
    /// It turns this far to each side from looking straight over the fence, in radians.
    pub turn: f32,
    /// Lowest and highest aim, in radians.
    pub pitch: [f32; 2],
}

/// The build of a machine, or `None` for things that people carry. A new machine needs a line here.
fn build(item: Item) -> Option<Build> {
    match item {
        Item::Slingshot => Some(garden::slingshot::BUILD),
        Item::Fireworks => Some(garden::fireworks::BUILD),
        Item::Mower => Some(garden::mower::BUILD),
        _ => None,
    }
}

/// One machine on the lawn.
#[derive(Clone, Copy, Debug)]
pub struct Machine {
    pub item: Item,
    pub owner: Owner,
    /// Where it stands on the lawn.
    pub at: Vec3,
    pub yaw: f32,
    pub pitch: f32,
    /// 0 when it is broken.
    pub health: u32,
    /// Its owner holds on to it.
    pub held: bool,
    build: Build,
}

impl Machine {
    /// Where its shots leave.
    #[must_use]
    pub fn muzzle(&self) -> Vec3 {
        self.at + Vec3::Y * self.build.muzzle
    }

    /// The middle, where hits and hands reach it.
    #[must_use]
    pub fn middle(&self) -> Vec3 {
        self.at + Vec3::Y * 0.8
    }

    /// Direction it points in.
    #[must_use]
    pub fn look(&self) -> Vec3 {
        direction(self.yaw, self.pitch)
    }

    #[must_use]
    pub fn is_broken(&self) -> bool {
        self.health == 0
    }

    /// The place on the lawn for whoever holds it.
    #[must_use]
    pub fn stand(&self) -> Vec3 {
        let ahead = direction(self.yaw, 0.0);
        self.at - ahead * BEHIND + Vec3::new(-ahead.z, 0.0, ahead.x) * ASIDE
    }

    /// Points it where a person looks, as far as it goes.
    pub(crate) fn aim(&mut self, person: &Person) {
        let ahead = ahead(self.owner);
        let aside = libm::remainderf(person.intent.yaw - ahead, TAU);
        self.yaw = ahead + aside.clamp(-self.build.turn, self.build.turn);
        let [low, high] = self.build.pitch;
        self.pitch = person.intent.pitch.clamp(low, high);
    }

    fn harm(&mut self, amount: u32, events: &mut Vec<Event>) {
        if self.is_broken() || amount == 0 {
            return;
        }
        let (owner, at) = (self.owner, self.middle());
        self.health = self.health.saturating_sub(amount);
        if self.is_broken() {
            events.push(Event::MachineBroke { owner, at });
            self.let_go(events);
        } else {
            events.push(Event::MachineHit { owner, at });
        }
    }

    fn let_go(&mut self, events: &mut Vec<Event>) {
        if std::mem::take(&mut self.held) {
            let owner = self.owner;
            events.push(Event::LetGo { owner });
        }
    }
}

/// Straight over the fence.
fn ahead(owner: Owner) -> f32 {
    if owner.sign() > 0.0 { 0.0 } else { PI }
}

/// All machines of both sides.
#[derive(Clone, Debug, Default)]
pub struct Machines(Vec<Machine>);

/// The number of a [`Job`] for the first machine here. The catapult has 0.
const FIRST_JOB: usize = 1;

impl Machines {
    /// Puts the machines among `items` on `places`, in this order.
    pub(crate) fn add(&mut self, owner: Owner, items: &[Item], places: &[Vec3]) {
        let machines = items
            .iter()
            .filter_map(|item| Some((*item, build(*item)?)))
            .zip(places)
            .map(|((item, build), at)| Machine {
                item,
                owner,
                at: *at,
                yaw: ahead(owner),
                pitch: 0.0_f32.clamp(build.pitch[0], build.pitch[1]),
                health: build.health,
                held: false,
                build,
            });
        self.0.extend(machines);
    }

    pub fn iter(&self) -> impl Iterator<Item = &Machine> {
        self.0.iter()
    }

    #[must_use]
    pub fn get(&self, owner: Owner, item: Item) -> Option<&Machine> {
        self.0.iter().find(|m| m.owner == owner && m.item == item)
    }

    pub(crate) fn get_mut(&mut self, owner: Owner, item: Item) -> Option<&mut Machine> {
        let mut all = self.0.iter_mut();
        all.find(|m| m.owner == owner && m.item == item)
    }

    /// The machine that a person holds on to.
    #[must_use]
    pub fn held(&self, owner: Owner) -> Option<&Machine> {
        self.0.iter().find(|m| m.owner == owner && m.held)
    }

    /// Something landed.
    pub(crate) fn hit(&mut self, load: Load, at: Vec3, events: &mut Vec<Event>) {
        for machine in &mut self.0 {
            if machine.middle().distance(at) <= load.reach() {
                machine.harm(load.harm(), events);
            }
        }
    }

    /// Something goes along a line, for example a laser. It harms everything closer than `reach`.
    #[allow(dead_code, reason = "the laser uses it")]
    pub(crate) fn hit_line(
        &mut self,
        [from, to]: [Vec3; 2],
        reach: f32,
        harm: u32,
        events: &mut Vec<Event>,
    ) {
        let way = to - from;
        for machine in &mut self.0 {
            let share = (machine.middle() - from).dot(way) / way.length_squared().max(1e-6);
            let nearest = from + way * share.clamp(0.0, 1.0);
            if nearest.distance(machine.middle()) < reach {
                machine.harm(harm, events);
            }
        }
    }

    /// The repairs that broken machines need.
    pub(crate) fn jobs(&self) -> impl Iterator<Item = Job> + '_ {
        let all = self.0.iter().enumerate();
        all.filter(|(_, m)| m.is_broken()).map(|(i, m)| Job {
            id: (FIRST_JOB + i) as u32,
            owner: m.owner,
            kind: JobKind::Machine,
            at: m.middle(),
            out: Vec3::Y,
        })
    }

    /// Finishes a repair. Returns false when the job is not about one of these machines.
    pub(crate) fn repair(&mut self, job: &Job) -> bool {
        let i = (job.id as usize).checked_sub(FIRST_JOB);
        let machine = i.and_then(|i| self.0.get_mut(i));
        if let Some(machine) = machine {
            machine.health = machine.build.health;
            return true;
        }
        false
    }

    /// The nearest machine that a person can take hold of, and how far away it is.
    pub(crate) fn offer(&self, owner: Owner, person: &Person) -> Option<(f32, Use)> {
        let own = self.0.iter().filter(|m| m.owner == owner && !m.is_broken());
        own.map(|m| (person.eye.distance(m.middle()), Use::Hold(m.item)))
            .filter(|(far, _)| *far <= HOLD_REACH)
            .min_by(|a, b| a.0.total_cmp(&b.0))
    }

    pub(crate) fn take_hold(&mut self, owner: Owner, item: Item, events: &mut Vec<Event>) {
        if let Some(machine) = self.get_mut(owner, item) {
            machine.held = true;
            events.push(Event::TookHold { owner });
        }
    }

    pub(crate) fn let_go(&mut self, owner: Owner, events: &mut Vec<Event>) {
        for machine in self.0.iter_mut().filter(|m| m.owner == owner) {
            machine.let_go(events);
        }
    }

    /// Whether a person holds a machine that they have walked away from.
    pub(crate) fn out_of_reach(&self, owner: Owner, person: &Person) -> bool {
        let held = self.held(owner);
        held.is_some_and(|m| person.eye.distance(m.middle()) > LET_GO_REACH)
    }
}

/// How far a machine with single shots is. Each such machine has one beside its [`Machine`].
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Shot {
    #[default]
    Ready,
    /// The shot is on its way out, and the other side is warned.
    WindingUp { left: f32 },
    /// `share` runs from 1 to 0.
    Loading { left: f32, share: f32 },
}

impl Shot {
    /// Lets time pass. `load` is the whole time to load. Returns whether the shot leaves now.
    pub(crate) fn wait_on(&mut self, load: f32) -> bool {
        match self {
            Self::Ready => false,
            Self::WindingUp { left } => {
                *left -= STEP;
                let shoots = over(*left);
                if shoots {
                    *self = Self::load(load);
                }
                shoots
            }
            Self::Loading { left, share } => {
                *left -= STEP;
                *share = (*left / load).clamp(0.0, 1.0);
                if over(*left) {
                    *self = Self::Ready;
                }
                false
            }
        }
    }

    pub(crate) fn load(seconds: f32) -> Self {
        Self::Loading {
            left: seconds,
            share: 1.0,
        }
    }
}
