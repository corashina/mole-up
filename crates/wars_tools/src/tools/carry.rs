//! Carrying: how people take large things in both arms, put them down, throw them and put them into
//! machines.

use glam::Vec3;
use wars_core::{Owner, Parcel, Who};

use super::{Tools, World};
use crate::{
    Cargo, CatapultState, Event, Haul, Item, Load, Order, Person, Pile, Refusal, Use,
    haul::{above_floor, beside},
};

/// How far away something can be that a person takes, from the eye to its side, in metres.
const TAKE_REACH: f32 = 2.4;
/// The same for a machine that they put it into. What they carry keeps them farther away than empty
/// arms do.
const PUT_REACH: f32 = 3.2;

impl Tools {
    /// What this person carries in both arms, and where it is after this step.
    #[must_use]
    pub fn hauls(&self, who: impl Into<Who>) -> Option<&Haul> {
        self.hands[who.into().index()].hauls.as_ref()
    }

    /// Share of the usual speed at which this person walks. Heavy things make them slow.
    #[must_use]
    pub fn pace(&self, who: impl Into<Who>) -> f32 {
        self.hauls(who).map_or(1.0, |haul| haul.cargo.pace())
    }

    /// The things from a house that lie ready in a machine of this person.
    #[must_use]
    pub fn waiting(&self, owner: Owner, item: Item) -> Pile {
        match item {
            Item::Catapult => self.catapult(owner).things,
            _ => self
                .body(owner, item)
                .map_or_else(Pile::default, |body| body.things),
        }
    }

    /// Whether this person has a whole machine with room for a thing.
    #[must_use]
    pub fn takes(&self, owner: Owner, item: Item, thing: Parcel) -> bool {
        item.takes(thing) && self.has_room(owner, item)
    }

    fn has_room(&self, owner: Owner, item: Item) -> bool {
        self.stored(owner, item) < item.most_things()
    }

    /// Everything in a machine: what its owner gathered for it, and things.
    pub(super) fn stored(&self, owner: Owner, item: Item) -> u32 {
        match item {
            Item::Catapult => self.catapult(owner).stored(),
            _ => self.body(owner, item).map_or(0, crate::Body::stored),
        }
    }

    /// The machines of a person that they can reach with full arms, the closest one first.
    fn machines_near(&self, owner: Owner, person: &Person) -> Vec<Item> {
        let far = |at: Vec3| person.eye.distance(at);
        let mut near: Vec<_> = self
            .holdable(owner)
            .filter(|(item, at)| item.most_things() > 0 && far(*at) <= PUT_REACH)
            .collect();
        near.sort_by(|a, b| far(a.1).total_cmp(&far(b.1)));
        near.into_iter().map(|(item, _)| item).collect()
    }

    /// What the use key does for somebody with full arms.
    pub(super) fn offer_with(&self, owner: Owner, person: &Person, haul: &Haul) -> Use {
        let thing = match haul.cargo {
            Cargo::Thing(thing) => thing,
            Cargo::Machine(item) => return self.offer_to_set_up(owner, item, person),
        };
        let machines = self.machines_near(owner, person).into_iter();
        let mut takers = machines.filter(|item| self.takes(owner, *item, thing));
        takers.next().map_or(Use::PutDown, Use::Put)
    }

    /// The thing on their own side that a person looks at, and how far away it is.
    pub(super) fn offer_thing(
        &self,
        owner: Owner,
        person: &Person,
        world: &impl World,
    ) -> Option<(f32, Use)> {
        if !person.intent.lifts {
            return None;
        }
        let (thing, at) = world.ahead(person.eye, person.intent.look(), TAKE_REACH)?;
        (Owner::of_side(at.z) == owner).then(|| (person.eye.distance(at), Use::Take(thing)))
    }

    /// Takes something in both arms.
    pub(super) fn take(&mut self, who: Who, person: &Person, cargo: Cargo, world: &impl World) {
        let owner = who.side();
        let haul = Haul::new(cargo, person, world);
        let hands = &mut self.hands[who.index()];
        hands.hauls = Some(haul);
        hands.filled = None;
        self.events.push(Event::Lifted { owner, at: haul.at });
    }

    /// Puts down what a person carries, where it is now. Returns false if it cannot stand there, and
    /// then they still have it.
    pub(super) fn put_down(&mut self, who: Who, person: &Person, world: &impl World) -> bool {
        let owner = who.side();
        let Some(haul) = self.hands[who.index()].hauls else {
            return false;
        };
        let thing = match haul.cargo {
            Cargo::Thing(thing) => thing,
            Cargo::Machine(item) => return self.set_up(owner, item, person, world),
        };
        // They stand at a machine and want to know why it did not go in.
        if let Some(item) = self.machines_near(owner, person).first().copied() {
            self.refuse(
                who,
                if item.takes(thing) {
                    Refusal::Full(item)
                } else {
                    Refusal::TooBig(item)
                },
            );
        }
        self.drop_haul(who);
        true
    }

    /// Lets go of what a person carries, wherever that is.
    pub(crate) fn drop_haul(&mut self, who: impl Into<Who>) {
        let who = who.into();
        let owner = who.side();
        let Some(haul) = self.hands[who.index()].hauls.take() else {
            return;
        };
        match haul.cargo {
            Cargo::Thing(thing) => self.orders.push(Order::Drop {
                object: thing.object,
            }),
            Cargo::Machine(item) => self.lose_machine(owner, item, &haul),
        }
        self.events.push(Event::PutDown { owner, at: haul.at });
    }

    /// Puts what a person carries into a machine.
    pub(super) fn put_in(&mut self, who: Who, item: Item) {
        let owner = who.side();
        let Some(haul) = self.hands[who.index()].hauls else {
            return;
        };
        let Cargo::Thing(thing) = haul.cargo else {
            return;
        };
        let (pile, at) = if item == Item::Catapult {
            let machine = &mut self.catapults[owner.index()];
            let at = machine.middle();
            (&mut machine.things, at)
        } else {
            let mut slots = self.slots.iter_mut();
            let slot = slots.find(|slot| slot.owner == owner && slot.item == item);
            let Some(body) = slot.and_then(|slot| slot.body.as_mut()) else {
                return;
            };
            let at = body.middle();
            (&mut body.things, at)
        };
        if pile.add(thing) {
            self.hands[who.index()].hauls = None;
            self.events.push(Event::Filled { owner, item, at });
        }
    }

    /// Throws what a person carries, not far.
    pub(super) fn throw_haul(&mut self, who: Who, person: &Person) {
        let owner = who.side();
        let hands = &mut self.hands[who.index()];
        let Some(Haul { cargo, at, .. }) = hands.hauls else {
            return;
        };
        // Nobody throws a machine.
        let Cargo::Thing(thing) = cargo else {
            return;
        };
        hands.hauls = None;
        // The same press must not throw a rock as well.
        hands.spent = true;
        // Arms push up as well as ahead.
        let way = (person.intent.look() + Vec3::Y * 0.35).normalize_or(Vec3::Y);
        let at = above_floor(cargo, at, person.feet());
        self.orders.push(Order::Launch {
            load: Load::Furniture(thing),
            owner,
            at,
            velocity: way * cargo.thrown(),
        });
        self.events.push(Event::Threw { who, at });
    }

    /// Drops everything that lay in a machine, because it broke.
    pub(super) fn spill(&mut self, things: Pile) {
        self.lost.extend(things.iter().map(|thing| thing.object));
    }

    /// Lets go of what lay in machines that broke since the last step.
    pub(super) fn drop_lost(&mut self) {
        let lost = self.lost.drain(..);
        self.orders
            .extend(lost.map(|object| Order::Drop { object }));
    }

    /// Moves what people carry along with them, and holds what waits in machines in its place.
    pub(super) fn carry_on(&mut self, crew: &[(Who, &Person)], world: &impl World) {
        for &(who, person) in crew {
            let hands = &mut self.hands[who.index()];
            hands.spent &= person.intent.fire;
            if let Some(haul) = &mut hands.hauls {
                *haul = Haul::new(haul.cargo, person, world);
                let Haul { cargo, at, yaw, .. } = *haul;
                match cargo {
                    Cargo::Thing(thing) => self.orders.push(Order::Carry {
                        object: thing.object,
                        at,
                        yaw,
                    }),
                    Cargo::Machine(item) => self.move_machine(who.side(), item, person),
                }
            }
        }
        let mut hold = |thing: Parcel, at: Vec3, yaw: f32| {
            self.orders.push(Order::Carry {
                object: thing.object,
                at,
                yaw,
            });
        };
        for machine in &self.catapults {
            if machine.state == CatapultState::Broken {
                continue;
            }
            for (number, thing) in machine.things.iter().enumerate() {
                let mut at = beside(machine.at, machine.yaw, number, thing);
                if number == 0 {
                    at = at.lerp(machine.pot(thing), machine.filled());
                }
                hold(thing, at, machine.yaw);
            }
        }
        for body in self.slots.iter().filter_map(|slot| slot.body.as_ref()) {
            // The first one is in the machine, and that knows best where.
            for (number, thing) in body.things.iter().enumerate().skip(1) {
                hold(thing, beside(body.at, body.yaw, number, thing), body.yaw);
            }
        }
    }
}
