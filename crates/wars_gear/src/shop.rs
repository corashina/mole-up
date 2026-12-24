//! Buying and improving tools between fights, and choosing which ones to take along.

use crate::progress::Progress;
use std::fmt;
use wars_levels::{Campaign, Goods, GoodsKind, Improvement, Neighbour};

/// The shop with everything on its shelves.
#[derive(Debug, Clone, Default)]
pub struct Shop {
    places: usize,
    /// How many of the places can go to machines.
    machines: usize,
    goods: Vec<Goods>,
    neighbours: Vec<Neighbour>,
    /// Only machines need a place. See [`Shop::for_free_play`].
    only_machines: bool,
}

/// What the shop has to say about one of its goods.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Offer<'a> {
    /// The tool or shield.
    pub goods: &'a Goods,
    /// 0 for one that the player doesn't have, 1 for a new one, and 1 more for each improvement.
    pub level: u8,
    /// What the player can do about it.
    pub state: OfferState<'a>,
}

/// What the player can do about one of the goods.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum OfferState<'a> {
    /// It is not for sale yet.
    Locked(Lock<'a>),
    /// The player has the coins.
    ForSale {
        /// Price of the tool, or of its next improvement.
        price: u32,
    },
    /// The player has too few coins.
    TooExpensive {
        /// Price of the tool, or of its next improvement.
        price: u32,
        /// Coins that are missing.
        missing: u32,
    },
    /// There is nothing left to improve.
    Finished,
}

/// What the player has to do before something is for sale.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Lock<'a> {
    /// Beat the one whose favourite tool it is.
    Beat(&'a Neighbour),
    /// Beat this many more neighbours.
    BeatMore(usize),
}

/// Why something was not bought. Nothing is spent then.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BuyError {
    /// The shop doesn't have it, or not yet.
    NotForSale,
    /// There is nothing left to improve.
    Finished,
    /// The player has too few coins.
    TooExpensive {
        /// Coins that are missing.
        missing: u32,
    },
}

impl fmt::Display for BuyError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotForSale => write!(f, "not for sale"),
            Self::Finished => write!(f, "nothing left to improve"),
            Self::TooExpensive { missing } => write!(f, "{missing} coins short"),
        }
    }
}

impl std::error::Error for BuyError {}

/// Why a tool can't come along.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PackError {
    /// The player doesn't have it, or it needs no place.
    NotATool,
    /// Another tool has to stay at home first.
    NoRoom,
}

impl fmt::Display for PackError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotATool => write!(f, "not a tool to take along"),
            Self::NoRoom => write!(f, "no room"),
        }
    }
}

impl std::error::Error for PackError {}

impl Shop {
    /// The shop of the campaign. `known` says whether the game has a tool with this id, so that
    /// nobody pays for one that is still being built.
    #[must_use]
    pub fn new(campaign: &Campaign, known: impl Fn(&str) -> bool) -> Self {
        let goods = campaign.stock.goods.iter();
        Self {
            places: campaign.stock.places,
            machines: campaign.stock.machines,
            goods: goods.filter(|one| known(&one.id)).cloned().collect(),
            neighbours: campaign.neighbours.clone(),
            only_machines: false,
        }
    }

    /// The same shop for free play. Only machines need a place there, because the garden has no
    /// more room. Everything else always comes along.
    #[must_use]
    pub fn for_free_play(self) -> Self {
        Self {
            only_machines: true,
            ..self
        }
    }

    /// How many things that need a place a player takes along.
    #[must_use]
    pub fn places(&self) -> usize {
        if self.only_machines {
            self.machines
        } else {
            self.places
        }
    }

    /// Whether one more of the goods could come along.
    #[must_use]
    pub fn has_room(&self, progress: &Progress, goods: &Goods) -> bool {
        let packed = || self.packed(progress);
        let machine = |one: &Goods| one.kind == GoodsKind::Machine;
        packed().count() < self.places()
            && !(machine(goods) && packed().filter(|one| machine(one)).count() >= self.machines)
    }

    /// One of the goods.
    #[must_use]
    pub fn goods(&self, id: &str) -> Option<&Goods> {
        self.goods.iter().find(|one| one.id == id)
    }

    /// Everything on the shelves, also what is not for sale yet.
    pub fn offers<'a>(&'a self, progress: &'a Progress) -> impl Iterator<Item = Offer<'a>> {
        self.goods.iter().map(|goods| self.offer(goods, progress))
    }

    fn offer<'a>(&'a self, goods: &'a Goods, progress: &Progress) -> Offer<'a> {
        let level = level(goods, progress);
        let next = match level {
            0 => Some(goods.price),
            _ => goods
                .improvements
                .get(usize::from(level) - 1)
                .map(|better| better.price),
        };
        let lock = self.lock(goods, progress).filter(|_| level == 0);
        let state = match (lock, next) {
            (Some(lock), _) => OfferState::Locked(lock),
            (None, None) => OfferState::Finished,
            (None, Some(price)) => match price.saturating_sub(progress.money) {
                0 => OfferState::ForSale { price },
                missing => OfferState::TooExpensive { price, missing },
            },
        };
        Offer {
            goods,
            level,
            state,
        }
    }

    fn lock(&self, goods: &Goods, progress: &Progress) -> Option<Lock<'_>> {
        let beaten = |house: &str| progress.house(house).is_some_and(|past| past.completed);
        let mut lovers = self.neighbours.iter().filter(|n| n.favourite == goods.id);
        let wins = self.neighbours.iter().filter(|n| beaten(&n.house)).count();
        let more = goods.after.map(|after| after.saturating_sub(wins));
        if more == Some(0) || lovers.clone().any(|one| beaten(&one.house)) {
            return None;
        }
        // The neighbours come in a fixed order, so the first one is the closest.
        let before = |n: &Neighbour| self.neighbours.iter().position(|one| one == n);
        match (lovers.next(), more) {
            (Some(lover), Some(more)) if before(lover) >= Some(wins + more) => {
                Some(Lock::BeatMore(more))
            }
            (Some(lover), _) => Some(Lock::Beat(lover)),
            (None, more) => Some(Lock::BeatMore(more.unwrap_or(usize::MAX))),
        }
    }

    /// Buys a tool, or its next improvement, and returns its new level. A new tool comes along to
    /// the next fight if there is room.
    ///
    /// # Errors
    /// If it is not for sale or too expensive. Nothing changes then.
    pub fn buy(&self, progress: &mut Progress, id: &str) -> Result<u8, BuyError> {
        let goods = self.goods(id).ok_or(BuyError::NotForSale)?;
        let offer = self.offer(goods, progress);
        let price = match offer.state {
            OfferState::ForSale { price } => price,
            OfferState::Locked(_) => return Err(BuyError::NotForSale),
            OfferState::Finished => return Err(BuyError::Finished),
            OfferState::TooExpensive { missing, .. } => {
                return Err(BuyError::TooExpensive { missing });
            }
        };
        let level = offer.level + 1;
        progress.money -= price;
        // Or it would push out a tool that comes after it on the shelves.
        if level == 1 && self.needs_place(goods) && !self.has_room(progress, goods) {
            progress.at_home.insert(id.to_owned());
        }
        progress.tools.insert(id.to_owned(), level);
        Ok(level)
    }

    /// The tools that come along to the next fight, in the order of the shelves.
    pub fn packed<'a>(&'a self, progress: &'a Progress) -> impl Iterator<Item = &'a Goods> {
        let (mut room, mut garden) = (self.places(), self.machines);
        self.tools(progress).filter(move |goods| {
            let machine = goods.kind == GoodsKind::Machine;
            let fits = room > 0 && (garden > 0 || !machine);
            let comes = fits && !progress.at_home.contains(&goods.id);
            room -= usize::from(comes);
            garden -= usize::from(comes && machine);
            comes
        })
    }

    /// Whether one of the goods takes one of the places. Everything else always comes along.
    #[must_use]
    pub fn needs_place(&self, goods: &Goods) -> bool {
        match goods.kind {
            GoodsKind::Shield | GoodsKind::Family => false,
            GoodsKind::Machine => true,
            GoodsKind::Hand | GoodsKind::Call | GoodsKind::Animal => !self.only_machines,
        }
    }

    /// What the player has and what needs no place, such as shields.
    pub fn always<'a>(&'a self, progress: &'a Progress) -> impl Iterator<Item = &'a Goods> {
        self.goods
            .iter()
            .filter(|one| !self.needs_place(one) && level(one, progress) > 0)
    }

    /// The tools that the player has and that need a place, in the order of the shelves.
    pub fn tools<'a>(&'a self, progress: &'a Progress) -> impl Iterator<Item = &'a Goods> {
        self.goods
            .iter()
            .filter(|one| self.needs_place(one) && level(one, progress) > 0)
    }

    /// Takes a tool along, or leaves it at home if it was packed.
    ///
    /// # Errors
    /// If all places are taken, or if there is no such tool.
    pub fn pack(&self, progress: &mut Progress, id: &str) -> Result<(), PackError> {
        let packed: Vec<&str> = self.packed(progress).map(|one| one.id.as_str()).collect();
        if packed.contains(&id) {
            progress.at_home.insert(id.to_owned());
            return Ok(());
        }
        let Some(goods) = self.tools(progress).find(|one| one.id == id) else {
            return Err(PackError::NotATool);
        };
        if !self.has_room(progress, goods) {
            return Err(PackError::NoRoom);
        }
        progress.at_home.remove(id);
        Ok(())
    }

    /// The id and the highest level of everything on the shelves.
    pub fn best(&self) -> impl Iterator<Item = (String, u8)> {
        self.goods.iter().map(|one| (one.id.clone(), highest(one)))
    }

    /// How much better than a new one the player's tool is.
    #[must_use]
    pub fn improvement(&self, progress: &Progress, id: &str) -> Improvement {
        self.goods(id)
            .and_then(|goods| {
                let last = usize::from(level(goods, progress)).checked_sub(2)?;
                goods.improvements.get(last).copied()
            })
            .unwrap_or(Improvement::NONE)
    }

    /// What came into the shop between two states of the progress.
    pub fn news<'a>(
        &'a self,
        before: &'a Progress,
        after: &'a Progress,
    ) -> impl Iterator<Item = &'a Goods> {
        self.goods.iter().filter(|goods| {
            level(goods, after) == 0
                && self.lock(goods, before).is_some()
                && self.lock(goods, after).is_none()
        })
    }
}

/// The level that the player has, 0 for nothing.
fn level(goods: &Goods, progress: &Progress) -> u8 {
    // An old save can hold a level that no longer exists.
    let bought = progress.tools.get(&goods.id).copied().unwrap_or(0);
    bought.max(u8::from(goods.price == 0)).min(highest(goods))
}

/// The level with every improvement.
fn highest(goods: &Goods) -> u8 {
    1 + goods.improvements.len() as u8
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::progress::HouseRecord;

    fn campaign() -> Campaign {
        wars_levels::campaign().expect("the data loads")
    }

    fn shop() -> Shop {
        let goods = |id: &str, kind, price, after| Goods {
            id: id.to_owned(),
            name: id.to_owned(),
            about: String::new(),
            how: String::new(),
            kind,
            price,
            after,
            improvements: vec![
                Improvement {
                    price: price + 10,
                    wait: 0.8,
                    ..Improvement::NONE
                },
                Improvement {
                    price: price + 20,
                    wait: 0.6,
                    ..Improvement::NONE
                },
            ],
        };
        let lives = |house: &str, favourite: &str| Neighbour {
            house: house.to_owned(),
            who: house.to_owned(),
            favourite: favourite.to_owned(),
            hint: String::new(),
            brings: Vec::new(),
        };
        Shop {
            places: 2,
            machines: 2,
            goods: vec![
                goods("catapult", GoodsKind::Machine, 0, Some(0)),
                goods("plane", GoodsKind::Call, 100, Some(0)),
                goods("laser", GoodsKind::Machine, 200, None),
                goods("dog", GoodsKind::Animal, 50, Some(2)),
                goods("mirror", GoodsKind::Shield, 50, Some(0)),
            ],
            neighbours: vec![
                lives("shed", "rocks"),
                lives("cabin", "laser"),
                lives("cottage", "dog"),
            ],
            only_machines: false,
        }
    }

    fn player(money: u32, beaten: &[&str]) -> Progress {
        let won = HouseRecord {
            completed: true,
            best_collapse_percent: 70,
        };
        Progress {
            money,
            houses: beaten
                .iter()
                .map(|id| ((*id).to_owned(), won.clone()))
                .collect(),
            ..Progress::default()
        }
    }

    fn state<'a>(shop: &'a Shop, progress: &'a Progress, id: &str) -> OfferState<'a> {
        let mut offers = shop.offers(progress);
        offers.find(|offer| offer.goods.id == id).unwrap().state
    }

    fn packed(shop: &Shop, progress: &Progress) -> Vec<String> {
        shop.packed(progress).map(|one| one.id.clone()).collect()
    }

    #[test]
    fn a_new_player_has_what_costs_nothing() {
        let (shop, progress) = (shop(), Progress::default());
        assert_eq!(packed(&shop, &progress), ["catapult"]);
        assert_eq!(
            state(&shop, &progress, "catapult"),
            OfferState::TooExpensive {
                price: 10,
                missing: 10
            }
        );
    }

    #[test]
    fn buying_takes_the_coins_and_then_sells_the_improvements() {
        let (shop, mut progress) = (shop(), player(330, &[]));
        for (level, left, wait) in [(1, 230, 1.0), (2, 120, 0.8), (3, 0, 0.6)] {
            assert_eq!(shop.buy(&mut progress, "plane"), Ok(level));
            assert_eq!(progress.money, left);
            assert_eq!(shop.improvement(&progress, "plane").wait, wait);
        }
        progress.money = 1000;
        assert_eq!(shop.buy(&mut progress, "plane"), Err(BuyError::Finished));
        assert_eq!(progress.money, 1000);
    }

    #[test]
    fn too_few_coins_change_nothing() {
        let (shop, mut progress) = (shop(), player(99, &[]));
        let before = progress.clone();
        assert_eq!(
            shop.buy(&mut progress, "plane"),
            Err(BuyError::TooExpensive { missing: 1 })
        );
        assert_eq!(progress, before);
    }

    #[test]
    fn beating_a_neighbour_puts_the_favourite_tool_into_the_shop() {
        let (shop, before) = (shop(), player(500, &["shed"]));
        let OfferState::Locked(Lock::Beat(who)) = state(&shop, &before, "laser") else {
            panic!("the laser must be locked");
        };
        assert_eq!(who.house, "cabin");
        let mut unlucky = before.clone();
        assert_eq!(shop.buy(&mut unlucky, "laser"), Err(BuyError::NotForSale));

        let mut after = player(500, &["shed", "cabin"]);
        let news: Vec<_> = shop.news(&before, &after).map(|one| &one.id).collect();
        assert_eq!(news, ["laser", "dog"]);
        assert_eq!(shop.buy(&mut after, "laser"), Ok(1));
    }

    #[test]
    fn the_lock_names_what_comes_first() {
        let shop = shop();
        let state = |beaten: &[&str]| match state(&shop, &player(0, beaten), "dog") {
            OfferState::Locked(Lock::BeatMore(more)) => more,
            other => panic!("{other:?}"),
        };
        assert_eq!((state(&[]), state(&["shed"])), (2, 1));
    }

    #[test]
    fn new_tools_come_along_while_there_is_room() {
        let (shop, mut progress) = (shop(), player(1000, &["shed", "cabin"]));
        for id in ["plane", "laser", "mirror"] {
            shop.buy(&mut progress, id).unwrap();
        }
        assert_eq!(packed(&shop, &progress), ["catapult", "plane"]);
        assert!(progress.at_home.contains("laser"));
        let shields: Vec<_> = shop.always(&progress).map(|one| &one.id).collect();
        assert_eq!(shields, ["mirror"], "a shield needs no place");
        assert_eq!(shop.pack(&mut progress, "mirror"), Err(PackError::NotATool));
    }

    #[test]
    fn a_full_garden_takes_no_more_machines() {
        let shop = Shop {
            machines: 1,
            ..shop()
        };
        let mut progress = player(1000, &["shed", "cabin", "cottage"]);
        shop.buy(&mut progress, "laser").unwrap();
        assert_eq!(packed(&shop, &progress), ["catapult"]);
        assert_eq!(shop.pack(&mut progress, "laser"), Err(PackError::NoRoom));
        shop.buy(&mut progress, "plane").unwrap();
        assert_eq!(packed(&shop, &progress), ["catapult", "plane"]);
        shop.pack(&mut progress, "catapult").unwrap();
        shop.pack(&mut progress, "laser").unwrap();
        assert_eq!(packed(&shop, &progress), ["plane", "laser"]);
    }

    #[test]
    fn in_free_play_only_machines_need_a_place() {
        let (shop, mut progress) = (shop().for_free_play(), player(1000, &["shed", "cabin"]));
        for id in ["plane", "laser", "dog", "mirror"] {
            shop.buy(&mut progress, id).unwrap();
        }
        assert_eq!(packed(&shop, &progress), ["catapult", "laser"]);
        let always: Vec<_> = shop.always(&progress).map(|one| &one.id).collect();
        assert_eq!(always, ["plane", "dog", "mirror"]);
        assert_eq!(shop.pack(&mut progress, "dog"), Err(PackError::NotATool));
    }

    #[test]
    fn a_new_tool_pushes_nobody_out() {
        let (shop, mut progress) = (shop(), player(1000, &["shed", "cabin"]));
        for id in ["dog", "plane"] {
            shop.buy(&mut progress, id).unwrap();
        }
        assert_eq!(packed(&shop, &progress), ["catapult", "dog"]);
    }

    #[test]
    fn a_tool_has_to_go_before_another_one_comes() {
        let (shop, mut progress) = (shop(), player(1000, &["shed", "cabin"]));
        for id in ["plane", "laser", "dog"] {
            shop.buy(&mut progress, id).unwrap();
        }
        assert_eq!(shop.pack(&mut progress, "laser"), Err(PackError::NoRoom));
        shop.pack(&mut progress, "catapult").unwrap();
        shop.pack(&mut progress, "dog").unwrap();
        assert_eq!(packed(&shop, &progress), ["plane", "dog"]);
        shop.pack(&mut progress, "plane").unwrap();
        assert_eq!(packed(&shop, &progress), ["dog"], "nobody pushes in");
    }

    #[test]
    fn tools_that_the_game_does_not_have_are_not_for_sale() {
        let campaign = campaign();
        let shop = Shop::new(&campaign, |id| id == "catapult");
        let progress = player(10_000, &[]);
        assert_eq!(shop.offers(&progress).count(), 1);
        let mut buyer = progress.clone();
        assert_eq!(shop.buy(&mut buyer, "plane"), Err(BuyError::NotForSale));
    }

    #[test]
    fn whoever_has_beaten_everybody_can_buy_everything() {
        let campaign = campaign();
        let shop = Shop::new(&campaign, |_| true);
        let houses: Vec<&str> = campaign.houses.iter().map(|h| h.id.as_str()).collect();
        let rich = player(u32::MAX, &houses);
        for offer in shop.offers(&rich) {
            let locked = matches!(offer.state, OfferState::Locked(_));
            assert!(!locked, "{}", offer.goods.id);
        }
    }
}
