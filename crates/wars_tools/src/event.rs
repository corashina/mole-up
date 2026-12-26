use glam::Vec3;
use wars_core::{BurstKind, Owner, Who};

use crate::{Item, Load, Supply};

/// A request to the simulation or to the purse. The caller carries it out.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Order {
    Launch {
        load: Load,
        owner: Owner,
        at: Vec3,
        velocity: Vec3,
    },
    /// Close the hole of a [`crate::Job`] with planks.
    Patch { owner: Owner, job: u32 },
    /// Put a support under the cracking room of a [`crate::Job`].
    Prop { owner: Owner, job: u32 },
    /// Something that finds its own way runs into a house or the lawn.
    Strike {
        load: Load,
        owner: Owner,
        at: Vec3,
        velocity: Vec3,
    },
    /// Make the walls around a place soft for some seconds.
    Soak { at: Vec3, radius: f32, seconds: f32 },
    /// Send back light things of the other side that fly in the wind of this person.
    Blow {
        owner: Owner,
        from: Vec3,
        look: Vec3,
        reach: f32,
    },
    /// Take coins for a phone call.
    Pay { owner: Owner, coins: u32 },
    /// Turn the ground within `radius` metres to mud.
    Mud { at: Vec3, radius: f32 },
    /// Hit whatever stands at this place. `energy` is in joules.
    Hit {
        owner: Owner,
        at: Vec3,
        direction: Vec3,
        energy: f32,
    },
    /// Throw a person over. `push` is the speed that they get, in metres per second.
    KnockOver { who: Who, push: Vec3 },
    /// Send something that flies back or somewhere else, by the number of its [`crate::Flyer`]. It
    /// belongs to this person from then on.
    Return {
        id: u32,
        owner: Owner,
        velocity: Vec3,
    },
    /// Take something that flies out of the air, by the number of its [`crate::Flyer`].
    Take { id: u32 },
    /// Coins from this person to the other one.
    Give { from: Owner, coins: u32 },
    /// A straight part of a laser's beam, which burns where it ends. It comes in every step.
    Burn { owner: Owner, from: Vec3, to: Vec3 },
    /// Hold a piece of furniture with its middle at this place, instead of where it was. `yaw` is the
    /// turn to the right of whoever holds it.
    Carry { object: u16, at: Vec3, yaw: f32 },
    /// Let go of what was carried.
    Drop { object: u16 },
    /// Dig the ground away below the footings of the house on this side that are between `from` and
    /// `to` metres from the corner.
    Undermine {
        side: Owner,
        corner: Vec3,
        from: f32,
        to: f32,
    },
    /// Take one piece of a wooden wall away.
    Bite { at: Vec3, direction: Vec3 },
    /// Let something go off. What flies does that by itself.
    Burst {
        kind: BurstKind,
        owner: Owner,
        at: Vec3,
    },
    /// Eat the walls around a place a little. `seconds` is how long a laser would need for it.
    Eat { at: Vec3, radius: f32, seconds: f32 },
    /// Take loose things along that are in this column of wind. `speed` is in metres per second. It
    /// comes in every step.
    Whirl {
        at: Vec3,
        radius: f32,
        height: f32,
        speed: f32,
    },
}

/// Something that happened in the last step, for sound, dust, hints and the interface.
/// `owner` is the person who did it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Event {
    Threw {
        who: Who,
        at: Vec3,
    },
    TookHold {
        owner: Owner,
        item: Item,
    },
    LetGo {
        owner: Owner,
        item: Item,
    },
    /// A person has picked up something for a machine.
    PickedUp {
        owner: Owner,
        supply: Supply,
        at: Vec3,
    },
    /// A person has put it into the machine.
    Filled {
        owner: Owner,
        item: Item,
        at: Vec3,
    },
    /// A person has taken something large in both arms, or put it down again.
    Lifted {
        owner: Owner,
        at: Vec3,
    },
    PutDown {
        owner: Owner,
        at: Vec3,
    },
    SwitchedOn {
        owner: Owner,
        item: Item,
        at: Vec3,
    },
    /// The catapult creaks. The stone leaves in [`crate::Catapult::WIND_UP`] seconds.
    WindUp {
        owner: Owner,
        at: Vec3,
    },
    CatapultShot {
        owner: Owner,
        at: Vec3,
    },
    CatapultLoaded {
        owner: Owner,
        at: Vec3,
    },
    MachineHit {
        owner: Owner,
        at: Vec3,
    },
    MachineBroke {
        owner: Owner,
        at: Vec3,
    },
    MachineFixed {
        owner: Owner,
        at: Vec3,
    },
    PlaneCalled {
        owner: Owner,
        at: Vec3,
    },
    /// The attacked side can hear the plane and see the shadow from now on.
    PlaneHeard {
        owner: Owner,
        at: Vec3,
        left: f32,
    },
    PlaneDropped {
        owner: Owner,
        load: Load,
        at: Vec3,
    },
    TookPlanks {
        owner: Owner,
    },
    /// A hammer blow, a few times a second during a repair.
    Hammered {
        owner: Owner,
        at: Vec3,
    },
    Nailed {
        owner: Owner,
        at: Vec3,
    },
    Propped {
        owner: Owner,
        at: Vec3,
    },
    Refused {
        owner: Owner,
        why: Refusal,
    },
    /// This side has stopped an attack, and got coins for it.
    Blocked {
        owner: Owner,
        at: Vec3,
        coins: u32,
        perfect: bool,
    },
    /// The car of this person brought something that they have no use for, so they sold it.
    Sold {
        owner: Owner,
        at: Vec3,
        coins: u32,
    },
    /// A person has paint in the eyes for so many seconds.
    Painted {
        who: Who,
        at: Vec3,
        seconds: f32,
    },
    /// The paint of this person is on the house of the other side.
    Splashed {
        owner: Owner,
        at: Vec3,
    },
    /// Something that a newer tool did, for sound and dust.
    Used {
        owner: Owner,
        item: Item,
        moment: Moment,
        at: Vec3,
    },
}

/// The moments of a tool that others see or hear.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Moment {
    /// It gets ready: creaks, hums or barks.
    Warns,
    /// It starts, or a single shot leaves.
    Fires,
    /// It has reached its place and does its work there. This can come many times.
    Works,
    /// It meets something that stops it.
    Stopped,
    /// It is over, or ready again.
    Ends,
    /// Somebody phoned for it. The place is the caller.
    Called,
    /// Its owner has waited too long.
    Spoils,
}

/// Why nothing happened when a person pressed a button.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refusal {
    Loading,
    TooFewCoins,
    /// The phone is not pointed at anything on the other side of the fence.
    NothingToMark,
    PlaneOnItsWay,
    NoPlanks,
    /// Whoever this person phones for is still out.
    LineBusy,
    /// There is no furniture where this person points the vacuum cleaner.
    NothingToSuck,
    /// The magnet finds no metal there.
    NoMetal,
    /// These animals are still out.
    AnimalsOut,
    /// They came home a short time ago.
    AnimalsRest,
    /// Goats eat nothing but wood, and there is none.
    NoWood,
    /// The machine is empty, and so are the arms of this person.
    NothingToLoad(Item),
    /// What this person carries is too large or too heavy for the machine.
    TooBig(Item),
    /// Nothing more fits into the machine.
    Full(Item),
    /// Something is in the way where this person wants to put a thing on the lawn.
    NoRoom,
    /// The sausage is not done yet.
    Raw,
    /// The other person is too far away for the music, or behind a wall.
    NotHeard,
}

/// Something large that is about to land.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Threat {
    /// Stays the same until it has landed.
    pub id: u32,
    /// The tool that it comes from.
    pub item: Item,
    pub at: Vec3,
    /// A person who is farther away than this is safe. 0 is a warning without danger to people.
    pub radius: f32,
    /// Seconds until it lands.
    pub left: f32,
}

impl Threat {
    /// Whether something hits the ground there. Bees only come, and without a radius it is news.
    #[must_use]
    pub fn lands(&self) -> bool {
        self.radius > 0.0 && self.item != Item::Bees
    }
}
