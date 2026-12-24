//! The shelves of the shop: one group of goods at a time, and one of them to look at closely.

use crate::arsenal::Group;
use wars_gear::shop::{Offer, OfferState};
use wars_gear::{Progress, Shop};

/// What the shop shows.
#[derive(Debug, Clone, PartialEq)]
pub struct Shelves<'a> {
    /// Every group that has goods, and how many of them the player could buy now.
    pub groups: Vec<(Group, usize)>,
    /// The open group.
    pub open: Group,
    /// The goods in it. What is not for sale yet comes last.
    pub goods: Vec<Offer<'a>>,
    /// The place in `goods` of the one to look at closely.
    pub chosen: usize,
}

impl<'a> Shelves<'a> {
    /// Opens the shop at the goods with the id `looks_for`, or else at `group`, or else where the
    /// player can buy something new. `None` if the shop is empty.
    pub fn new(
        shop: &'a Shop,
        progress: &'a Progress,
        group: Option<Group>,
        looks_for: Option<&str>,
    ) -> Option<Self> {
        let offers: Vec<_> = shop.offers(progress).collect();
        let group_of = |offer: &Offer<'_>| Group::from(offer.goods.kind);
        let for_sale = |offer: &&Offer<'_>| matches!(offer.state, OfferState::ForSale { .. });
        let is_new = |offer: &&Offer<'_>| for_sale(offer) && offer.level == 0;
        let wanted = offers
            .iter()
            .find(|offer| looks_for == Some(offer.goods.id.as_str()));
        let first_new = || offers.iter().find(is_new).or(offers.first());
        let open = wanted.map(group_of).or(group);
        let open = open.or_else(|| first_new().map(group_of))?;

        let of = |group| offers.iter().filter(move |offer| group_of(offer) == group);
        let groups = Group::ALL
            .into_iter()
            .filter(|&group| of(group).count() > 0);
        let groups = groups
            .map(|group| (group, of(group).filter(for_sale).count()))
            .collect();
        let mut goods: Vec<_> = of(open).copied().collect();
        goods.sort_by_key(|offer| matches!(offer.state, OfferState::Locked(_)));
        let place =
            |found: &dyn Fn(&&Offer<'_>) -> bool| goods.iter().position(|offer| found(&offer));
        let chosen = place(&|offer| wanted.is_some_and(|one| one.goods.id == offer.goods.id))
            .or_else(|| place(&is_new))
            .or_else(|| place(&for_sale))
            .unwrap_or(0);
        Some(Self {
            groups,
            open,
            goods,
            chosen,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn shop() -> Shop {
        Shop::new(&wars_levels::campaign().unwrap(), |_| true)
    }

    fn rich(money: u32) -> Progress {
        Progress {
            money,
            ..Progress::default()
        }
    }

    fn chosen<'a>(shelves: &Shelves<'a>) -> &'a str {
        &shelves.goods[shelves.chosen].goods.id
    }

    #[test]
    fn the_shop_opens_where_there_is_something_new_to_buy() {
        let (shop, progress) = (shop(), rich(200));
        let shelves = Shelves::new(&shop, &progress, None, None).unwrap();
        assert_eq!(
            (shelves.open, chosen(&shelves)),
            (Group::Machines, "catapult")
        );
        assert_eq!(shelves.groups.len(), Group::ALL.len());
    }

    #[test]
    fn a_tool_that_the_player_looks_for_opens_its_shelf() {
        let (shop, progress) = (shop(), rich(0));
        let shelves = Shelves::new(&shop, &progress, Some(Group::Phone), Some("laser")).unwrap();
        assert_eq!((shelves.open, chosen(&shelves)), (Group::Machines, "laser"));
    }

    #[test]
    fn what_is_locked_comes_last() {
        let (shop, progress) = (shop(), rich(0));
        for group in Group::ALL {
            let shelves = Shelves::new(&shop, &progress, Some(group), None).unwrap();
            let locked = |offer: &Offer<'_>| matches!(offer.state, OfferState::Locked(_));
            assert!(shelves.goods.is_sorted_by_key(locked), "{group:?}");
        }
    }

    #[test]
    fn an_empty_shop_has_no_shelves() {
        let (shop, progress) = (Shop::default(), rich(9));
        assert_eq!(Shelves::new(&shop, &progress, None, None), None);
    }
}
