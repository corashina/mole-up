//! The goods of the shop: in which order they stand there, and which of them the player looks at.

use wars_gear::shop::{Offer, OfferState};
use wars_gear::{Progress, Shop};

/// The ids of all goods: what the player has, then what is for sale, the cheapest first, then what
/// is locked. The shop asks for it only when it opens, so that nothing moves after a player has
/// bought something.
pub fn order(shop: &Shop, progress: &Progress) -> Vec<String> {
    let mut offers: Vec<_> = shop.offers(progress).collect();
    offers.sort_by_key(|offer| match offer.state {
        _ if offer.level > 0 => (0, 0),
        OfferState::Locked(_) => (2, 0),
        _ => (1, offer.goods.price),
    });
    let ids = offers.iter().map(|offer| offer.goods.id.clone());
    ids.collect()
}

/// The place in `offers` of the one to look at closely: `looks_at`, or else what the player can buy
/// new, or can improve.
pub fn chosen(offers: &[Offer<'_>], looks_at: Option<&str>) -> usize {
    let place = |found: &dyn Fn(&Offer<'_>) -> bool| offers.iter().position(found);
    let for_sale = |offer: &Offer<'_>| matches!(offer.state, OfferState::ForSale { .. });
    place(&|offer| looks_at == Some(offer.goods.id.as_str()))
        .or_else(|| place(&|offer| for_sale(offer) && offer.level == 0))
        .or_else(|| place(&for_sale))
        .unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn own_goods_come_first_and_locked_ones_last() {
        let shop = Shop::new(&wars_levels::campaign().unwrap(), |_| true);
        let progress = Progress {
            money: 200,
            tools: [("plane".to_owned(), 1)].into(),
            ..Progress::default()
        };
        let order = order(&shop, &progress);
        assert_eq!(order.len(), shop.offers(&progress).count());
        let mut offers: Vec<_> = shop.offers(&progress).collect();
        offers.sort_by_key(|offer| order.iter().position(|id| *id == offer.goods.id));
        assert_eq!(offers[0].goods.id, "plane");
        let locked = |offer: &Offer<'_>| matches!(offer.state, OfferState::Locked(_));
        assert!(offers.is_sorted_by_key(locked));

        let chosen = |looks_at| offers[super::chosen(&offers, looks_at)].goods;
        let cheapest = chosen(None);
        assert!(offers[1].goods.id == cheapest.id && cheapest.price <= 200);
        assert_eq!(chosen(Some("laser")).id, "laser");
    }
}
