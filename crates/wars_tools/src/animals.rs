//! Animals that a person lets go from the hand. They cross the fence by themselves, do their one
//! job on the other side and run home. Something that lands beside them scares them, and nobody
//! gets hurt.
//!
//! | File | Animal |
//! |---|---|
//! | `moles` | Dig the ground away below one corner of the house |
//! | `dog` | Steals the planks or a part of a machine |
//! | `goats` | Eat wooden walls, or the planks at a brick house |
//! | `bees` | Follow a person, who has no free hands inside the swarm |
//!
//! What they report as [`Moment`]: `Fires` when they are let go, `Warns` at the fence and for every
//! molehill, `Works` for each dig, theft and bite and when bees reach somebody, `Stopped` when they
//! are scared, and `Ends` at home.

mod bees;
mod dog;
mod goats;
mod moles;

use glam::Vec3;
use wars_core::Owner;

use crate::{
    Body, Context, Fate, Gadget, Input, Item, Load, Loot, Model, Moment, Mover, Moving, Part,
    Person, Readiness, Refusal, STEP, Threat, mover::Toss, over,
};

/// How high they jump over the fence, and how far before and behind it they are in the air, in
/// metres. The fence is 1.2 m high.
const JUMP: f32 = 1.5;
const LEAP: f32 = 1.6;
/// They run home this much faster than they came.
const FRIGHT: f32 = 1.6;
/// They stand still for a moment when something scares them, in seconds.
const STARTLED: f32 = 0.6;
/// They turn this fast in the air after a rug threw them, in radians per second.
const TUMBLES: f32 = 9.0;
/// They appear this far in front of the person who lets them go, in metres.
const AHEAD: f32 = 1.0;
/// Animals within this many metres leave when a room creaks, seen from above.
const RUN_CLEAR: f32 = 4.0;

/// One animal to draw. A swarm of bees counts as one.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Animal {
    pub kind: AnimalKind,
    pub action: AnimalAction,
    /// Since it began to do that.
    pub seconds: f32,
    /// Between the feet, or the middle of the swarm.
    pub at: Vec3,
    /// Turn to the right, in radians. At 0 it looks along -Z.
    pub yaw: f32,
    /// What it has in its mouth.
    pub carries: Option<Loot>,
}

impl Animal {
    /// How much of a jump over the fence is behind it, from 0 to 1.
    #[must_use]
    pub fn jumped(&self) -> f32 {
        let forwards = -libm::cosf(self.yaw).signum();
        ((self.at.z * forwards / LEAP + 1.0) / 2.0).clamp(0.0, 1.0)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum AnimalKind {
    Mole,
    Dog,
    Goat,
    Bees,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AnimalAction {
    /// A mole that walks is below the lawn.
    Walk,
    Run,
    /// In the air above the fence.
    Jump,
    Eat,
    /// Digs, or pulls at something.
    Dig,
    /// Looks out of a molehill.
    Peek,
    /// Stands still with fright.
    Startled,
}

/// What animals are busy with.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Doing {
    /// On the way to the other house.
    Coming,
    /// Digs, pulls, eats or buzzes around somebody.
    Working,
    /// The job is done.
    GoingHome,
    Startled,
    /// Runs home without finishing.
    Fleeing,
}

/// Animals that are out: three moles, one dog, two goats or a swarm of bees.
#[derive(Clone, Debug)]
struct Pack {
    item: Item,
    owner: Owner,
    id: u32,
    /// Between two goats, and in the middle of a swarm. The moles are at the newest hill.
    at: Vec3,
    yaw: f32,
    doing: Doing,
    seconds: f32,
    /// Molehills, the newest last.
    hills: Vec<Vec3>,
    carries: Option<Loot>,
    /// Where they set out, and where they work.
    from: Vec3,
    goal: Vec3,
    loot: Option<Loot>,
    /// Bites or digs so far.
    count: u32,
    /// The bees are around somebody.
    around: bool,
    gone: bool,
    /// How it moved in the last step, in metres per second.
    velocity: Vec3,
    /// A rug has thrown them over the fence.
    toss: Option<Toss>,
}

/// The tool of one person: one kind of animal, out or at home.
#[derive(Debug)]
pub(crate) struct Animals {
    item: Item,
    owner: Owner,
    out: Option<Pack>,
    /// Seconds until they have rested, and all of the last rest.
    rest: f32,
    whole_rest: f32,
    /// Something landed beside them since the last step.
    scared: bool,
}

impl Animals {
    pub fn new(item: Item, owner: Owner) -> Self {
        Self {
            item,
            owner,
            out: None,
            rest: 0.0,
            whole_rest: 1.0,
            scared: false,
        }
    }

    /// Lets them go towards the place that the person looks at.
    fn send(&mut self, input: &Input, cx: &mut Context) -> Result<(), Refusal> {
        if self.out.is_some() {
            return Err(Refusal::AnimalsOut);
        }
        if !over(self.rest) {
            return Err(Refusal::AnimalsRest);
        }
        let person = input.person;
        let mark = cx.mark(person).ok_or(Refusal::NothingToMark)?;
        let side = self.owner.other();
        let mut loot = None;
        let goal = match self.item {
            Item::Moles => cx.world.corner(side, mark).ok_or(Refusal::NothingToMark)?,
            Item::Goats => match goats::place(cx.world, side, mark) {
                Some(place) => place,
                None => {
                    let pile = goats::pile(input.loot, side).ok_or(Refusal::NoWood)?;
                    loot = Some(pile);
                    goats::place_at(&pile)
                }
            },
            Item::Dog => {
                let near = dog::nearest(input.loot, side, mark).ok_or(Refusal::NothingToMark)?;
                loot = Some(near);
                near.at.with_y(0.0)
            }
            _ => mark.with_y(bees::HEIGHT),
        };
        let ahead = person.intent.look().with_y(0.0).normalize_or(Vec3::NEG_Z);
        let mut from = person.feet().with_y(0.0) + ahead * AHEAD;
        // They set out on their own side, also when somebody stands at the fence.
        from.z = from.z.abs().max(0.5) * self.owner.sign();
        if self.item == Item::Moles {
            from.z = 0.01 * side.sign();
        }
        cx.happens(self.item, Moment::Fires, from);
        self.scared = false;
        self.out = Some(Pack {
            item: self.item,
            owner: self.owner,
            id: cx.new_id(),
            at: from,
            yaw: heading(goal - from),
            doing: Doing::Coming,
            seconds: 0.0,
            hills: Vec::new(),
            carries: None,
            from,
            goal,
            loot,
            count: 0,
            around: false,
            gone: false,
            velocity: Vec3::ZERO,
            toss: None,
        });
        Ok(())
    }

    /// Lets bees go that somebody has caught. They fly to where the other person is.
    pub fn release(&mut self, from: Vec3, foe: &Person, cx: &mut Context) {
        let goal = foe.eye.with_y(bees::HEIGHT);
        self.out = Some(Pack {
            item: Item::Bees,
            owner: self.owner,
            id: cx.new_id(),
            at: from,
            yaw: heading(goal - from),
            doing: Doing::Coming,
            seconds: 0.0,
            hills: Vec::new(),
            carries: None,
            from: from.with_y(bees::HEIGHT),
            goal,
            loot: None,
            count: 0,
            around: false,
            gone: false,
            velocity: Vec3::ZERO,
            toss: None,
        });
    }

    /// Seconds from coming home until they can go out again.
    fn tired(&self) -> f32 {
        match self.item {
            // A visit can cost a house a fifth, so there is time to save and patch what is left.
            Item::Moles => 150.0,
            Item::Bees => 20.0,
            _ => 25.0,
        }
    }

    fn scare(&mut self, at: Vec3, radius: f32) {
        let near = |pack: &Pack| (pack.at - at).with_y(0.0).length() <= radius;
        self.scared |= self.out.as_ref().is_some_and(near);
    }
}

impl Gadget for Animals {
    fn step(&mut self, input: &Input, cx: &mut Context) {
        self.rest = (self.rest - STEP).max(0.0);
        if input.pressed
            && let Err(why) = self.send(input, cx)
        {
            cx.refuse(why);
        }
        let Some(pack) = &mut self.out else { return };
        if let Some(toss) = &mut pack.toss {
            pack.at = toss.at();
            pack.yaw += TUMBLES * STEP;
            if toss.pass() {
                pack.toss = None;
                pack.at.y = 0.0;
                pack.set(Doing::Fleeing);
            }
            dog::drop(pack, cx);
            return;
        }
        let before = pack.at;
        if std::mem::take(&mut self.scared) && pack.can_be_scared() {
            pack.set(Doing::Startled);
            cx.happens(pack.item, Moment::Stopped, pack.at);
        }
        if !pack.gone {
            pack.step(input, cx);
        }
        pack.velocity = (pack.at - before) / STEP;
        if pack.gone {
            cx.happens(pack.item, Moment::Ends, pack.at);
            self.out = None;
            self.whole_rest = self.tired() * cx.tuning.wait;
            self.rest = self.whole_rest;
        }
    }

    /// Bees don't mind what lands beside them.
    fn landed(&mut self, load: Load, at: Vec3) {
        if self.item != Item::Bees {
            self.scare(at, load.reach());
        }
    }

    fn splashed(&mut self, at: Vec3, reach: f32) {
        self.scare(at, reach);
    }

    /// The goats and the moles leave before a room falls on them.
    fn creaks(&mut self, at: Vec3) {
        let below = matches!(self.item, Item::Moles | Item::Goats);
        if let Some(pack) = self.out.as_mut().filter(|_| below) {
            let near = (pack.at - at).with_y(0.0).length() <= RUN_CLEAR;
            if near && pack.doing == Doing::Working {
                pack.set(Doing::GoingHome);
            }
        }
    }

    /// Moles are below the lawn, where nobody gets at them.
    fn movers(&self, out: &mut Vec<Mover>) {
        let there = self.out.as_ref().filter(|pack| {
            pack.item != Item::Moles && !pack.gone && pack.toss.is_none() && pack.can_be_scared()
        });
        out.extend(there.map(|pack| {
            let bees = pack.item == Item::Bees;
            Mover {
                id: pack.id,
                what: if bees { Moving::Bees } else { Moving::Animal },
                owner: pack.owner,
                at: pack.at,
                velocity: pack.velocity,
                runs: !bees && pack.at.y < 0.5,
            }
        }));
    }

    fn meet(&mut self, id: u32, fate: Fate) -> bool {
        let Some(pack) = self.out.as_mut().filter(|pack| pack.id == id) else {
            return false;
        };
        match fate {
            Fate::Thrown { to } => {
                pack.set(Doing::Startled);
                pack.toss = Some(Toss::new(pack.at, to));
            }
            Fate::Down if pack.item == Item::Bees => pack.set(Doing::Fleeing),
            Fate::Down => pack.set(Doing::Startled),
            Fate::Caught => pack.gone = true,
        }
        true
    }

    fn readiness(&self) -> Readiness {
        match &self.out {
            Some(pack) if pack.doing == Doing::Coming => Readiness::OnItsWay(pack.arrives_in()),
            Some(_) => Readiness::Waiting(1.0),
            None if over(self.rest) => Readiness::Ready,
            None => Readiness::Waiting(self.rest / self.whole_rest),
        }
    }

    /// Where a rock scares them, and the bees with their size.
    fn threats(&self, out: &mut Vec<Threat>) {
        let there = |pack: &&Pack| pack.can_be_scared() && Owner::of_side(pack.at.z) != pack.owner;
        out.extend(self.out.iter().filter(there).map(|pack| Threat {
            id: pack.id,
            item: pack.item,
            at: pack.at,
            radius: if pack.item == Item::Bees {
                bees::RADIUS
            } else {
                0.0
            },
            left: pack.arrives_in(),
        }));
    }

    fn show(&self, _body: Option<&Body>, out: &mut Vec<Part>) {
        let hills = self.out.iter().flat_map(|pack| &pack.hills);
        out.extend(hills.map(|at| Part::new(Model::Molehill, *at, at.x * 7.0)));
    }

    fn animals(&self, out: &mut Vec<Animal>) {
        if let Some(pack) = &self.out {
            pack.show(out);
        }
    }
}

impl Pack {
    /// Whether they still do harm, or are about to.
    fn at_work(&self) -> bool {
        matches!(self.doing, Doing::Coming | Doing::Working)
    }

    fn can_be_scared(&self) -> bool {
        self.at_work() || self.carries.is_some() && self.doing == Doing::GoingHome
    }

    fn set(&mut self, doing: Doing) {
        self.doing = doing;
        self.seconds = 0.0;
    }

    /// On the way out, in metres per second. The moles take the same time to every corner.
    fn speed(&self) -> f32 {
        match self.item {
            Item::Dog => dog::SPEED,
            Item::Goats => goats::SPEED,
            _ => bees::SPEED,
        }
    }

    /// Seconds until the work begins, and 0 after that.
    fn arrives_in(&self) -> f32 {
        let left = match self.doing {
            Doing::Coming if self.item == Item::Moles => moles::TRAVEL - self.seconds,
            Doing::Coming => (self.goal - self.at).length() / self.speed(),
            _ => 0.0,
        };
        left.max(0.0)
    }

    fn step(&mut self, input: &Input, cx: &mut Context) {
        self.seconds += STEP;
        match self.doing {
            Doing::Coming if self.item == Item::Moles => moles::come(self, cx),
            Doing::Coming => {
                if self.walk(self.goal, self.speed(), cx) {
                    self.set(Doing::Working);
                }
            }
            Doing::Working => match self.item {
                Item::Moles => moles::work(self, cx),
                Item::Dog => dog::work(self, input.loot, cx),
                Item::Goats => goats::work(self, input.loot, cx),
                _ => bees::work(self, input.foe, cx),
            },
            Doing::Startled => {
                dog::drop(self, cx);
                if self.seconds >= STARTLED {
                    self.set(Doing::Fleeing);
                }
            }
            // The moles just go down.
            Doing::GoingHome | Doing::Fleeing if self.item == Item::Moles => {
                self.gone = self.seconds >= moles::LEAVE;
            }
            Doing::GoingHome | Doing::Fleeing => {
                let speed = match (self.doing, self.carries) {
                    (Doing::Fleeing, _) => self.speed() * FRIGHT,
                    (_, Some(_)) => dog::LADEN,
                    _ => self.speed(),
                };
                self.gone = self.walk(self.from, speed, cx);
            }
        }
    }

    /// Moves towards `goal` for one step, over the fence if it is in between. Returns true once
    /// there.
    fn walk(&mut self, goal: Vec3, speed: f32, cx: &mut Context) -> bool {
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
        if self.item == Item::Bees {
            let up = (bees::HEIGHT + 0.6 * near_fence(self.at.z) - self.at.y).clamp(-step, step);
            self.at.y += up;
        } else {
            self.at.y = JUMP * near_fence(self.at.z);
        }
        if Owner::of_side(self.at.z) != here && self.at_work() {
            cx.happens(self.item, Moment::Warns, self.at);
        }
        !crosses && way.length() <= step
    }

    fn show(&self, out: &mut Vec<Animal>) {
        let (kind, aside) = match self.item {
            Item::Moles => (AnimalKind::Mole, &[0.0][..]),
            Item::Dog => (AnimalKind::Dog, &[0.0][..]),
            Item::Goats => (AnimalKind::Goat, &[-0.6, 0.6][..]),
            _ => (AnimalKind::Bees, &[0.0][..]),
        };
        let action = match (kind, self.doing) {
            (_, Doing::Startled) => AnimalAction::Startled,
            (AnimalKind::Mole, Doing::Working) => AnimalAction::Dig,
            (AnimalKind::Mole, Doing::GoingHome | Doing::Fleeing) => AnimalAction::Walk,
            (AnimalKind::Mole, _) => AnimalAction::Peek,
            (AnimalKind::Bees, _) => AnimalAction::Walk,
            _ if self.at.y > 0.05 => AnimalAction::Jump,
            (AnimalKind::Goat, Doing::Working) => AnimalAction::Eat,
            (_, Doing::Working) => AnimalAction::Dig,
            (AnimalKind::Goat, Doing::Coming | Doing::GoingHome) => AnimalAction::Walk,
            _ => AnimalAction::Run,
        };
        let seconds = match action {
            AnimalAction::Peek => moles::since_hill(self),
            _ => self.seconds,
        };
        let (sin, cos) = libm::sincosf(self.yaw);
        out.extend(aside.iter().map(|metres| Animal {
            kind,
            action,
            seconds,
            at: self.at + Vec3::new(cos, 0.0, sin) * *metres,
            yaw: self.yaw,
            carries: self.carries,
        }));
    }
}

/// From 0 far from the fence to 1 above it.
fn near_fence(z: f32) -> f32 {
    (1.0 - (z / LEAP) * (z / LEAP)).max(0.0)
}

fn heading(way: Vec3) -> f32 {
    libm::atan2f(way.x, -way.z)
}
