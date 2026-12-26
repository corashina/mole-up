use wars_core::{Parcel, StormKind};

use crate::{Supply, Tool};

/// How many items a person takes into a fight. Rocks are always there and need no place.
pub const PLACES: usize = 10;
/// How many of them can be machines, because the garden has no more room.
pub const MACHINES: usize = 5;
/// The garden has this many spots for shields.
pub const SHIELDS: usize = 2;
/// Rocks and the places.
pub const USUAL_ITEMS: usize = 1 + PLACES;
/// Rocks and every item there is. Only free play comes close.
pub const MOST_ITEMS: usize = 1 + Item::ALL.len();

/// How an item is used.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Way {
    /// It stands in the garden. A person walks up to it and holds on to it.
    Machine,
    /// A person takes it in the hand.
    Hand,
    /// The same, but it is the phone: a person points it at a place and pays for the call.
    Phone,
    /// It stands in the garden and protects.
    Shield,
}

/// Who aims a machine. The dearer it is, the less its owner has to do.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Control {
    /// Its owner holds on to it, aims and shoots.
    Aimed,
    /// Its owner puts in what it shoots. Then it shoots at random places by itself.
    Loaded(Supply),
    /// Its owner switches it on once. It needs nothing else.
    Automatic,
}

/// Something that a person takes into a fight. To add one, add a value to the end of this list and
/// to [`Item::ALL`], and answer the questions below.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Item {
    Catapult,
    /// A plane that drops something heavy.
    Plane,
    /// It swings a wrecking ball.
    Crane,
    /// It turns the ground under a house to mud.
    WaterTruck,
    /// Whoever does not open pays.
    Pizza,
    /// They break into many small hits.
    Gnomes,
    /// It rolls through doors and into the walls behind them.
    BowlingBall,
    /// It comes back.
    FryingPan,
    /// It shoots flower pots, or what its owner picks up in the garden.
    Slingshot,
    /// Six rockets. They also reach a plane.
    Fireworks,
    /// It drives by itself and rams what it meets.
    Lawnmower,
    /// Its water makes walls soft for a time.
    Hose,
    /// It sends light things back.
    LeafBlower,
    /// Shoots potatoes, fast and straight.
    Cannon,
    /// Cuts a house along a line.
    Laser,
    /// Stops what flies.
    Mattress,
    /// Sends a laser back.
    Mirror,
    /// It keeps the other person on the ground.
    TennisMachine,
    /// It shoots furniture.
    Vacuum,
    /// It hops to the other house and shakes it.
    Washer,
    /// It pulls machines and furniture over the fence.
    Magnet,
    /// Four kinds of animals to let go. See `animals.rs`.
    Moles,
    Dog,
    Goats,
    Bees,
    /// Bad weather over the other house. See `calls/storm.rs`. This one is the tornado.
    Storm,
    Thundercloud,
    Hail,
    Cyclone,
    /// Sends back what comes from above.
    Trampoline,
    /// Shows machines and family where to attack.
    PaintBalloon,
    /// Catches small things that fly, to throw them back.
    ButterflyNet,
    /// Pulls the ground away from below what runs over it.
    Rug,
    /// Looks like the front of a house, so machines shoot at it.
    CardboardHouse,
    /// Its sausages make a side quick.
    Barbecue,
    /// It fetches what lies on the other lawn.
    RemoteCar,
    /// Its music makes the other person dance.
    PartySpeaker,
    /// A machine that does nothing, for tests.
    #[cfg(test)]
    Crank,
}

impl Item {
    pub const ALL: &'static [Self] = &[
        Self::Catapult,
        Self::Plane,
        Self::Crane,
        Self::WaterTruck,
        Self::Pizza,
        Self::Gnomes,
        Self::BowlingBall,
        Self::FryingPan,
        Self::Slingshot,
        Self::Fireworks,
        Self::Lawnmower,
        Self::Hose,
        Self::LeafBlower,
        Self::Cannon,
        Self::Laser,
        Self::Mattress,
        Self::Mirror,
        Self::TennisMachine,
        Self::Vacuum,
        Self::Washer,
        Self::Magnet,
        Self::Moles,
        Self::Dog,
        Self::Goats,
        Self::Bees,
        Self::Storm,
        Self::Thundercloud,
        Self::Hail,
        Self::Cyclone,
        Self::Trampoline,
        Self::PaintBalloon,
        Self::ButterflyNet,
        Self::Rug,
        Self::CardboardHouse,
        Self::Barbecue,
        Self::RemoteCar,
        Self::PartySpeaker,
        #[cfg(test)]
        Self::Crank,
    ];

    #[must_use]
    pub fn way(self) -> Way {
        match self {
            Self::Catapult | Self::TennisMachine | Self::Washer | Self::Magnet => Way::Machine,
            Self::Vacuum => Way::Hand,
            Self::Plane
            | Self::Crane
            | Self::WaterTruck
            | Self::Pizza
            | Self::Storm
            | Self::Thundercloud
            | Self::Hail
            | Self::Cyclone => Way::Phone,
            Self::Slingshot | Self::Fireworks | Self::Lawnmower | Self::Cannon | Self::Laser => {
                Way::Machine
            }
            Self::Gnomes | Self::BowlingBall | Self::FryingPan | Self::Hose | Self::LeafBlower => {
                Way::Hand
            }
            Self::Mattress | Self::Mirror => Way::Shield,
            Self::Moles | Self::Dog | Self::Goats | Self::Bees => Way::Hand,
            Self::Trampoline | Self::PaintBalloon => Way::Hand,
            Self::ButterflyNet | Self::Rug | Self::CardboardHouse => Way::Hand,
            Self::Barbecue | Self::RemoteCar | Self::PartySpeaker => Way::Hand,
            #[cfg(test)]
            Self::Crank => Way::Machine,
        }
    }

    /// Who aims a machine or shield.
    #[must_use]
    pub fn control(self) -> Control {
        match self {
            Self::Catapult => Control::Loaded(Supply::Stones),
            Self::Cannon => Control::Loaded(Supply::Potatoes),
            Self::Fireworks => Control::Loaded(Supply::Rockets),
            Self::TennisMachine | Self::Lawnmower | Self::Washer | Self::Laser | Self::Magnet => {
                Control::Automatic
            }
            _ => Control::Aimed,
        }
    }

    /// What it takes to shoot, if anything.
    #[must_use]
    pub fn supply(self) -> Option<Supply> {
        match self.control() {
            Control::Loaded(supply) => Some(supply),
            Control::Aimed | Control::Automatic => None,
        }
    }

    /// How many [`Supply`]s fit into it.
    #[must_use]
    pub fn most_loads(self) -> u32 {
        match self {
            Self::Catapult => 4,
            Self::Cannon => 5,
            Self::Fireworks => 3,
            _ => 0,
        }
    }

    /// Whether something from a house fits into this machine.
    #[must_use]
    pub fn takes(self, thing: Parcel) -> bool {
        /// The rubber of the slingshot tears with more, in kilograms.
        const RUBBER: u8 = 110;
        /// The most that goes through the barrel of the cannon, in kilograms and centimetres.
        const BARREL: (u8, u8) = (30, 30);
        match self {
            Self::Catapult => true,
            Self::Slingshot => thing.kilograms <= RUBBER,
            Self::Cannon => thing.kilograms <= BARREL.0 && thing.radius <= BARREL.1,
            _ => false,
        }
    }

    /// How many things from a house fit into it, together with its [`Supply`].
    #[must_use]
    pub fn most_things(self) -> u32 {
        match self {
            Self::Catapult | Self::Cannon => self.most_loads(),
            Self::Slingshot => 1,
            _ => 0,
        }
    }

    /// The name in saved games and data files. It must never change.
    #[must_use]
    pub fn id(self) -> &'static str {
        match self {
            Self::Catapult => "catapult",
            Self::Plane => "plane",
            Self::Crane => "crane",
            Self::WaterTruck => "water_truck",
            Self::Pizza => "pizza",
            Self::Gnomes => "gnomes",
            Self::BowlingBall => "bowling_ball",
            Self::FryingPan => "frying_pan",
            Self::Slingshot => "slingshot",
            Self::Fireworks => "fireworks",
            Self::Lawnmower => "lawnmower",
            Self::Hose => "hose",
            Self::LeafBlower => "leaf_blower",
            Self::Cannon => "cannon",
            Self::Laser => "laser",
            Self::Mattress => "mattress",
            Self::Mirror => "mirror",
            Self::TennisMachine => "tennis_machine",
            Self::Vacuum => "vacuum",
            Self::Washer => "washing_machine",
            Self::Magnet => "magnet",
            Self::Moles => "moles",
            Self::Dog => "dog",
            Self::Goats => "goats",
            Self::Bees => "bees",
            Self::Storm => "storm",
            Self::Thundercloud => "thundercloud",
            Self::Hail => "hail",
            Self::Cyclone => "cyclone",
            Self::Trampoline => "trampoline",
            Self::PaintBalloon => "paint_balloon",
            Self::ButterflyNet => "butterfly_net",
            Self::Rug => "rug",
            Self::CardboardHouse => "cardboard_house",
            Self::Barbecue => "barbecue",
            Self::RemoteCar => "remote_car",
            Self::PartySpeaker => "party_speaker",
            #[cfg(test)]
            Self::Crank => "crank",
        }
    }

    #[must_use]
    pub fn from_id(id: &str) -> Option<Self> {
        Self::ALL.iter().copied().find(|item| item.id() == id)
    }

    /// What hits a machine takes before it breaks. See [`crate::Load::harm`].
    #[must_use]
    pub fn health(self) -> u32 {
        match self {
            Self::Catapult => crate::Catapult::HEALTH,
            Self::Slingshot | Self::Lawnmower | Self::Cannon | Self::Laser | Self::Washer => 4,
            Self::Fireworks | Self::TennisMachine | Self::Magnet => 3,
            Self::Plane
            | Self::Crane
            | Self::WaterTruck
            | Self::Pizza
            | Self::Gnomes
            | Self::BowlingBall
            | Self::FryingPan
            | Self::Hose
            | Self::LeafBlower
            | Self::Vacuum => 0,
            Self::Mattress => 5,
            Self::Mirror => 1,
            Self::Moles | Self::Dog | Self::Goats | Self::Bees => 0,
            Self::Storm | Self::Thundercloud | Self::Hail | Self::Cyclone => 0,
            Self::Trampoline | Self::PaintBalloon => 0,
            Self::ButterflyNet | Self::Rug | Self::CardboardHouse => 0,
            Self::Barbecue | Self::RemoteCar | Self::PartySpeaker => 0,
            #[cfg(test)]
            Self::Crank => 2,
        }
    }

    /// Coins for each use, before improvements. Only calls cost something.
    #[must_use]
    pub fn price(self) -> u32 {
        match self {
            Self::Plane => crate::CALL_PRICE,
            Self::Crane => 160,
            Self::WaterTruck => 240,
            Self::Pizza => 40,
            Self::Storm => 220,
            Self::Thundercloud => 120,
            Self::Hail => 150,
            Self::Cyclone => 300,
            _ => 0,
        }
    }

    /// The name on the screen.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Self::Catapult => "Catapult",
            Self::Plane => "Piano by plane",
            Self::Crane => "Wrecking ball",
            Self::WaterTruck => "Water truck",
            Self::Pizza => "Pizza delivery",
            Self::Gnomes => "Garden gnomes",
            Self::BowlingBall => "Bowling ball",
            Self::FryingPan => "Boomerang frying pan",
            Self::Slingshot => "Giant slingshot",
            Self::Fireworks => "Fireworks",
            Self::Lawnmower => "Runaway lawnmower",
            Self::Hose => "Garden hose",
            Self::LeafBlower => "Leaf blower",
            Self::Cannon => "Potato cannon",
            Self::Laser => "Laser",
            Self::Mattress => "Mattress",
            Self::Mirror => "Mirror",
            Self::TennisMachine => "Tennis ball machine",
            Self::Vacuum => "Vacuum cleaner",
            Self::Washer => "Jumping washing machine",
            Self::Magnet => "Giant magnet",
            Self::Moles => "Moles",
            Self::Dog => "Dog",
            Self::Goats => "Goats",
            Self::Bees => "Bees",
            Self::Storm => "Tornado",
            Self::Thundercloud => "Thundercloud",
            Self::Hail => "Hail cloud",
            Self::Cyclone => "Cyclone",
            Self::Trampoline => "Trampoline",
            Self::PaintBalloon => "Paint balloon",
            Self::ButterflyNet => "Butterfly net",
            Self::Rug => "Rug",
            Self::CardboardHouse => "Cardboard house",
            Self::Barbecue => "Barbecue",
            Self::RemoteCar => "Remote-controlled car",
            Self::PartySpeaker => "Party speaker",
            #[cfg(test)]
            Self::Crank => "Crank",
        }
    }

    /// The weather that it brings, if it is a call to the weather service.
    #[must_use]
    pub fn storm(self) -> Option<StormKind> {
        match self {
            Self::Storm => Some(StormKind::Tornado),
            Self::Thundercloud => Some(StormKind::Thunder),
            Self::Hail => Some(StormKind::Hail),
            Self::Cyclone => Some(StormKind::Cyclone),
            _ => None,
        }
    }

    /// Whether a magnet can pull it. The catapult is made of wood.
    #[must_use]
    pub fn is_metal(self) -> bool {
        let wooden = matches!(self, Self::Catapult | Self::Slingshot | Self::Fireworks);
        self.way() == Way::Machine && !wooden
    }

    /// Whether a call needs a place on the other side. The pizza courier knows the way.
    #[must_use]
    pub fn needs_mark(self) -> bool {
        self != Self::Pizza
    }

    /// Whether a person points it at a place on the other side to use it.
    #[must_use]
    pub fn marks(self) -> bool {
        self.way() == Way::Phone
            || matches!(self, Self::Moles | Self::Dog | Self::Goats | Self::Bees)
    }

    /// What a person holds in the hand to use it. Nothing for what stands in the garden.
    #[must_use]
    pub fn held(self) -> Option<Tool> {
        matches!(self.way(), Way::Hand | Way::Phone).then_some(Tool::Item(self))
    }
}

/// What the shop has improved. A tool reads what fits it. Nothing here makes a hit stronger.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tuning {
    /// Share of the usual time to load or to cool down.
    pub wait: f32,
    /// Extra hits that a machine takes.
    pub health: u32,
    /// Share of the usual price of a call.
    pub price: f32,
    /// Extra shots or pieces in one load.
    pub amount: u32,
}

impl Default for Tuning {
    fn default() -> Self {
        Self {
            wait: 1.0,
            health: 0,
            price: 1.0,
            amount: 0,
        }
    }
}

impl Tuning {
    /// Coins for one use of an item with these improvements.
    #[must_use]
    pub fn price(&self, item: Item) -> u32 {
        (item.price() as f32 * self.price).round() as u32
    }
}

/// What one person has taken into the fight, in the order of the places.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Kit {
    /// Usually at most [`PLACES`] of them are taken.
    places: [Option<(Item, Tuning)>; Item::ALL.len()],
}

impl Default for Kit {
    /// The catapult and the plane.
    fn default() -> Self {
        Self::new([Item::Catapult, Item::Plane])
    }
}

impl Kit {
    /// Items as they are without improvements.
    #[must_use]
    pub fn new(items: impl IntoIterator<Item = Item>) -> Self {
        Self::tuned(items.into_iter().map(|item| (item, Tuning::default())))
    }

    /// Takes different items for as long as there are places.
    #[must_use]
    pub fn tuned(items: impl IntoIterator<Item = (Item, Tuning)>) -> Self {
        Self::filled(items, |_| true)
    }

    /// The same for free play, where only the garden can be full.
    #[must_use]
    pub fn everything(items: impl IntoIterator<Item = (Item, Tuning)>) -> Self {
        Self::filled(items, |item| item.way() == Way::Machine)
    }

    fn filled(
        items: impl IntoIterator<Item = (Item, Tuning)>,
        needs_place: impl Fn(Item) -> bool,
    ) -> Self {
        let mut kit = Self {
            places: [None; Item::ALL.len()],
        };
        let (mut room, mut garden) = (PLACES, MACHINES);
        for (item, tuning) in items {
            if kit.has(item) {
                continue;
            }
            let machine = item.way() == Way::Machine;
            let place = needs_place(item);
            if (place && room == 0) || (machine && garden == 0) {
                continue;
            }
            room -= usize::from(place);
            garden -= usize::from(machine);
            if let Some(place) = kit.places.iter_mut().find(|place| place.is_none()) {
                *place = Some((item, tuning));
            }
        }
        kit
    }

    fn all(&self) -> impl Iterator<Item = (Item, Tuning)> {
        self.places.into_iter().flatten()
    }

    /// Everything but rocks, in the order of the row on the screen and of the number keys.
    pub fn items(&self) -> impl Iterator<Item = Item> {
        self.all().map(|(item, _)| item)
    }

    #[must_use]
    pub fn has(&self, item: Item) -> bool {
        self.items().any(|one| one == item)
    }

    /// The improvements of an item. The usual numbers if it is not in the kit.
    #[must_use]
    pub fn tuning(&self, item: Item) -> Tuning {
        let found = self.all().find(|(one, _)| *one == item);
        found.map_or(Tuning::default(), |(_, tuning)| tuning)
    }

    /// Whether a person with this kit can take a tool in the hand.
    #[must_use]
    pub fn can_hold(&self, tool: Tool) -> bool {
        match tool {
            Tool::Rocks => true,
            Tool::Item(item) => self.has(item) && item.held().is_some(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ten_things_fit_into_a_usual_fight_and_five_of_them_are_machines() {
        let mut all = Item::ALL.to_vec();
        all.sort_by_key(|item| item.way() != Way::Machine);
        let kit = Kit::new(all);
        let machines = kit.items().filter(|item| item.way() == Way::Machine);
        assert_eq!(machines.count(), MACHINES);
        assert_eq!(kit.items().count(), PLACES);
        assert_eq!(kit.items().count() + 1, USUAL_ITEMS);
    }

    #[test]
    fn saves_find_every_item_again() {
        for item in Item::ALL {
            assert_eq!(Item::from_id(item.id()), Some(*item));
        }
        assert_eq!(Item::from_id("claws"), None);
    }
}
