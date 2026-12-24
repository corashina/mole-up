//! Before a fight the machines wait in a shed behind the house. Their owner carries each one to the
//! front garden and points it at the other house. Until then it does nothing, and nothing harms it.

use glam::Vec3;
use wars_core::Owner;

use crate::{
    Body, Event, Item, PLACES, Person, Refusal, Tools, Use, Way, World, aim::launch,
    arms::put_down, tools::Yard,
};

/// Whoever carries a machine has it this far in front of them, in metres, and this far from a wall
/// that is closer.
pub const AHEAD: f32 = 1.5;
const FROM_WALL: f32 = 0.7;
/// Share of the usual speed at which people walk with a machine.
pub const LADEN: f32 = 0.75;
/// The front garden: machines work between these distances from the fence, in metres.
const FRONT: [f32; 2] = [1.2, 7.4];
/// Farthest turn from straight over the fence that still aims at the other house, in radians.
const ASIDE: f32 = 1.0;
/// From the middle of a machine to the next one, and to the pile of planks or a shield.
const APART: f32 = 2.0;
const BESIDE: f32 = 1.3;

/// What comes of putting a machine down where its owner stands now.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Spot {
    /// It stands there for the fight and aims at the other house.
    Ready,
    /// Something else is too close.
    Crowded,
    /// It is in the front garden, but does not point at the other house.
    Turned,
    /// It is too far back, so it waits there until somebody carries it on.
    Away,
}

/// The machines of one side that nobody has set up yet.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Waiting([Option<Item>; PLACES + 1]);

impl Waiting {
    pub(crate) fn has(&self, item: Item) -> bool {
        self.0.contains(&Some(item))
    }

    fn items(&self) -> impl Iterator<Item = Item> {
        self.0.into_iter().flatten()
    }

    fn remove(&mut self, item: Item) {
        for place in &mut self.0 {
            place.take_if(|one| *one == item);
        }
    }
}

/// Nobody carries a machine through the fence.
fn behind_fence(owner: Owner, at: Vec3) -> Vec3 {
    at.with_z(owner.sign() * (at.z * owner.sign()).max(FRONT[0]))
}

/// Where a machine is while this person carries it.
fn in_arms(owner: Owner, person: &Person) -> Vec3 {
    behind_fence(owner, person.feet() + launch(person.intent.yaw, 0.0, AHEAD))
}

impl Tools {
    /// Puts the machines of both sides into their sheds. `stalls` are the places there, by
    /// [`Owner::index`], and the first one is for a catapult. Call it before the first step.
    pub fn stow(&mut self, stalls: [[Vec3; PLACES + 1]; 2]) {
        for owner in Owner::BOTH {
            let machines = self.kit(owner).items().filter(|i| i.way() == Way::Machine);
            // The catapult is the first item of a kit, if there is one.
            let machines: Vec<Item> = machines.collect();
            let mut free = stalls[owner.index()].into_iter();
            if !machines.contains(&Item::Catapult) {
                free.next();
            }
            let mut places = self.waiting[owner.index()].0.iter_mut();
            for ((item, stall), place) in machines.into_iter().zip(free).zip(&mut places) {
                *place = Some(item);
                let there = match item {
                    Item::Catapult => Some(&mut self.catapults[owner.index()].at),
                    _ => self
                        .slots
                        .iter_mut()
                        .find(|slot| slot.owner == owner && slot.item == item)
                        .and_then(|slot| slot.body.as_mut())
                        .map(|body| &mut body.at),
                };
                if let Some(at) = there {
                    *at = stall;
                }
            }
        }
    }

    /// Whether this machine must still be carried to the front garden.
    #[must_use]
    pub fn waits(&self, owner: Owner, item: Item) -> bool {
        self.waiting[owner.index()].has(item)
    }

    /// The machines that must still be carried to the front garden.
    pub fn waiting(&self, owner: Owner) -> impl Iterator<Item = Item> {
        self.waiting[owner.index()].items()
    }

    /// The machine that this person carries now.
    #[must_use]
    pub fn moves(&self, owner: Owner) -> Option<Item> {
        self.hands[owner.index()].moves
    }

    /// Where a machine stands now, on the lawn.
    #[must_use]
    pub fn place(&self, owner: Owner, item: Item) -> Option<Vec3> {
        match item {
            Item::Catapult if !self.kit(owner).has(item) => None,
            Item::Catapult => Some(self.catapult(owner).at),
            _ => self.body(owner, item).map(|body| body.at),
        }
    }

    /// The usual place of a machine in the front garden.
    #[must_use]
    pub fn usual_place(&self, owner: Owner, item: Item) -> Option<Vec3> {
        let yard: &Yard = &self.yards[owner.index()];
        if item == Item::Catapult {
            return Some(yard.catapult);
        }
        let machines = self.slots.iter().filter(|slot| {
            slot.owner == owner && slot.item.way() == Way::Machine && slot.body.is_some()
        });
        let number = machines.into_iter().position(|slot| slot.item == item)?;
        yard.machines.get(number).copied()
    }

    /// Whether a machine at this place aims at the other house, with room around it.
    fn spot(&self, owner: Owner, item: Item, at: Vec3, yaw: f32) -> Spot {
        let far = at.z * owner.sign();
        if !(FRONT[0]..=FRONT[1]).contains(&far) {
            return Spot::Away;
        }
        let near = |other: Vec3, metres: f32| (other - at).with_y(0.0).length() < metres;
        let machines = self.kit(owner).items().filter(|other| {
            *other != item && other.way() == Way::Machine && !self.waits(owner, *other)
        });
        let mut machines = machines.filter_map(|other| self.place(owner, other));
        let shields = self.bodies().filter(|body| body.owner == owner);
        let mut shields = shields.filter(|body| body.item.way() == Way::Shield);
        if machines.any(|other| near(other, APART))
            || shields.any(|body| near(body.at, BESIDE))
            || near(self.pile(owner), BESIDE)
        {
            return Spot::Crowded;
        }
        if (crate::turned(owner, yaw, ASIDE) - crate::turned(owner, yaw, f32::MAX)).abs() > 1e-3 {
            return Spot::Turned;
        }
        Spot::Ready
    }

    /// What the use key does for somebody who carries a machine, or stands at one that waits.
    pub(crate) fn offer_to_carry(&self, owner: Owner, person: &Person) -> Option<Use> {
        let item = self.moves(owner)?;
        let at = in_arms(owner, person);
        Some(Use::SetUp(
            item,
            self.spot(owner, item, at, person.intent.yaw),
        ))
    }

    /// Where hands reach the machines that wait.
    pub(crate) fn liftable(&self, owner: Owner) -> impl Iterator<Item = (Item, Vec3)> {
        let there = move |item| Some((item, self.place(owner, item)? + Vec3::Y * 0.8));
        self.waiting(owner).filter_map(there)
    }

    pub(crate) fn lift(&mut self, owner: Owner, item: Item) {
        let hands = &mut self.hands[owner.index()];
        hands.moves = Some(item);
        hands.filled = None;
        self.events.push(Event::TookHold { owner, item });
    }

    /// The machine goes along in front of whoever carries it.
    pub(crate) fn carry_on(&mut self, owner: Owner, person: &Person, world: &impl World) {
        let Some(item) = self.moves(owner) else {
            return;
        };
        let yaw = person.intent.yaw;
        if person.down || self.tied(owner) {
            // It stays where it was, and somebody can pick it up again.
            let at = self.place(owner, item).unwrap_or_default();
            let floor = world.ray(at + Vec3::Y, at - Vec3::Y * 4.0);
            self.drop_machine(owner, item, floor.unwrap_or(at.with_y(0.0)), yaw);
            return;
        }
        self.put(owner, item, in_arms(owner, person), yaw);
    }

    /// Puts the machine down in front of this person, unless it would be of no use there.
    pub(crate) fn set_up(&mut self, owner: Owner, item: Item, person: &Person, world: &impl World) {
        let at = put_down(person, owner.sign(), world, AHEAD, FROM_WALL);
        let at = behind_fence(owner, at);
        match self.spot(owner, item, at, person.intent.yaw) {
            Spot::Crowded => self.refuse(owner, Refusal::NoRoomThere),
            Spot::Turned => self.refuse(owner, Refusal::FacesAway),
            Spot::Ready | Spot::Away => self.drop_machine(owner, item, at, person.intent.yaw),
        }
    }

    fn drop_machine(&mut self, owner: Owner, item: Item, at: Vec3, yaw: f32) {
        self.put(owner, item, at, yaw);
        self.hands[owner.index()].moves = None;
        self.events.push(Event::LetGo { owner, item });
        if self.spot(owner, item, at, yaw) == Spot::Ready {
            self.waiting[owner.index()].remove(item);
            // Machines turn by themselves from here on.
            self.put(owner, item, at, crate::turned(owner, yaw, ASIDE));
            self.events.push(Event::SetUp { owner, item, at });
        }
    }

    fn put(&mut self, owner: Owner, item: Item, at: Vec3, yaw: f32) {
        if item == Item::Catapult {
            let machine = &mut self.catapults[owner.index()];
            (machine.at, machine.yaw) = (at, yaw);
        } else if let Some(Body { at: a, yaw: y, .. }) = self
            .slots
            .iter_mut()
            .find(|slot| slot.owner == owner && slot.item == item)
            .and_then(|slot| slot.body.as_mut())
        {
            (*a, *y) = (at, yaw);
        }
    }
}

#[cfg(test)]
mod tests {
    use std::f32::consts::PI;

    use super::*;
    use crate::{Intent, Kit, Load, Readiness, STEP, Tool};

    struct Lawn;

    impl World for Lawn {
        fn ray(&self, _from: Vec3, _to: Vec3) -> Option<Vec3> {
            None
        }
    }

    const YOU: Owner = Owner::You;

    fn stalls(owner: Owner) -> [Vec3; PLACES + 1] {
        std::array::from_fn(|i| Vec3::new(i as f32 * 1.2 - 6.0, 0.0, 19.5) * owner.sign())
    }

    /// Both have a catapult and a laser in the shed. You stand in front of your catapult.
    fn fight() -> (Tools, [Person; 2]) {
        let kits = [Kit::new([Item::Catapult, Item::Laser, Item::Mattress]); 2];
        let mut tools = Tools::with_kits(Owner::BOTH.map(Yard::new), kits, 1);
        tools.stow(Owner::BOTH.map(stalls));
        let people = Owner::BOTH.map(|owner| at(stalls(owner)[0] - Vec3::Z * owner.sign(), owner));
        (tools, people)
    }

    /// Somebody on the lawn who looks over the fence.
    fn at(feet: Vec3, owner: Owner) -> Person {
        Person {
            eye: feet + Vec3::Y * Person::EYES,
            intent: Intent {
                yaw: crate::ahead(owner),
                ..Intent::default()
            },
            ..Person::default()
        }
    }

    fn act(tools: &mut Tools, people: &mut [Person; 2], who: Owner) -> Vec<Event> {
        let mut events = Vec::new();
        for act in [true, false] {
            people[who.index()].intent.act = act;
            tools.step(people, &[], &Lawn);
            events.extend_from_slice(tools.events());
        }
        events
    }

    #[test]
    fn a_machine_does_nothing_before_it_stands_in_the_front_garden() {
        let (mut tools, mut people) = fight();
        assert_eq!(tools.readiness(YOU, Item::Catapult), Readiness::Stowed);
        assert_eq!(tools.offer(YOU), None, "nobody has looked yet");
        act(&mut tools, &mut people, YOU);
        assert_eq!(tools.moves(YOU), Some(Item::Catapult));

        // Back in the garden it stays unused, and can be taken again.
        act(&mut tools, &mut people, YOU);
        assert_eq!(tools.moves(YOU), None);
        assert!(tools.waits(YOU, Item::Catapult));
        act(&mut tools, &mut people, YOU);

        people[0] = at(Vec3::new(-4.0, 0.0, 6.0), YOU);
        tools.step(&people, &[], &Lawn);
        let ready = Some(Use::SetUp(Item::Catapult, Spot::Ready));
        assert_eq!(tools.offer(YOU), ready);
        let events = act(&mut tools, &mut people, YOU);
        let set_up = |e: &Event| {
            matches!(
                e,
                Event::SetUp {
                    item: Item::Catapult,
                    ..
                }
            )
        };
        assert!(events.iter().any(set_up), "{events:?}");
        assert_eq!(tools.readiness(YOU, Item::Catapult), Readiness::Empty);
        assert_eq!(tools.catapult(YOU).at, Vec3::new(-4.0, 0.0, 6.0 - AHEAD));
        assert_eq!(tools.offer(YOU), Some(Use::Load(Item::Catapult)));
        assert!(tools.waits(YOU, Item::Laser), "one at a time");
    }

    #[test]
    fn it_needs_room_and_must_point_at_the_other_house() {
        let (mut tools, mut people) = fight();
        act(&mut tools, &mut people, YOU);
        people[0] = at(Vec3::new(0.0, 0.0, 6.0), YOU);
        people[0].intent.yaw = PI / 2.0;
        let events = act(&mut tools, &mut people, YOU);
        let why = Refusal::FacesAway;
        assert!(events.contains(&Event::Refused { owner: YOU, why }));
        people[0].intent.yaw = 0.5;
        act(&mut tools, &mut people, YOU);
        assert_eq!(tools.catapult(YOU).yaw, 0.5);

        people[0] = at(tools.place(YOU, Item::Laser).unwrap() - Vec3::Z, YOU);
        act(&mut tools, &mut people, YOU);
        assert_eq!(tools.moves(YOU), Some(Item::Laser));
        people[0] = at(tools.catapult(YOU).at + Vec3::Z * (AHEAD + 0.5), YOU);
        let events = act(&mut tools, &mut people, YOU);
        let why = Refusal::NoRoomThere;
        assert!(events.contains(&Event::Refused { owner: YOU, why }));
        assert_eq!(tools.moves(YOU), Some(Item::Laser));
    }

    #[test]
    fn full_arms_throw_nothing_and_a_fall_empties_them() {
        let (mut tools, mut people) = fight();
        act(&mut tools, &mut people, YOU);
        for fire in [true, false] {
            people[0].intent.fire = fire;
            people[0].intent.tool = Tool::Rocks;
            tools.step(&people, &[], &Lawn);
            assert!(tools.orders().is_empty());
        }
        assert_eq!(tools.moves(YOU), Some(Item::Catapult));
        people[0].down = true;
        tools.step(&people, &[], &Lawn);
        assert_eq!(tools.moves(YOU), None);
        assert!(tools.waits(YOU, Item::Catapult));
    }

    #[test]
    fn nothing_harms_or_steals_what_waits_in_the_shed() {
        let (mut tools, people) = fight();
        let catapult = tools.catapult(YOU).middle();
        for _ in 0..10 {
            tools.hit(Load::Stone, catapult);
        }
        tools.step(&people, &[], &Lawn);
        assert_eq!(tools.readiness(YOU, Item::Catapult), Readiness::Stowed);
        assert_eq!(tools.jobs(YOU).count(), 0);
        let machines = tools.loot().iter().filter_map(|loot| loot.item);
        assert!(machines.eq([Item::Mattress, Item::Mattress]));
    }

    #[test]
    fn both_sides_set_everything_up_at_the_usual_places() {
        let (mut tools, mut people) = fight();
        for owner in Owner::BOTH {
            let waiting: Vec<Item> = tools.waiting(owner).collect();
            assert_eq!(waiting, [Item::Catapult, Item::Laser]);
            for item in waiting {
                let back = Vec3::Z * owner.sign();
                people[owner.index()] = at(tools.place(owner, item).unwrap() - back, owner);
                act(&mut tools, &mut people, owner);
                let goal = tools.usual_place(owner, item).unwrap();
                people[owner.index()] = at(goal + back * AHEAD, owner);
                act(&mut tools, &mut people, owner);
                let place = tools.place(owner, item).unwrap();
                assert!(place.distance(goal) < 1e-3, "{item:?} at {place}");
            }
            assert_eq!(tools.waiting(owner).count(), 0);
        }
        for _ in 0..(1.0 / STEP) as usize {
            tools.step(&people, &[], &Lawn);
        }
        assert_eq!(tools.readiness(YOU, Item::Laser), Readiness::Off);
    }
}
