//! Buying upgrades between houses.

use crate::balance::GearBalance;
use crate::equipment::Equipment;
use crate::progress::Progress;
use std::fmt;

/// What the shop has to say about one piece of equipment.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Offer {
    /// The equipment.
    pub equipment: Equipment,
    /// The level owned now, 0 if none.
    pub owned_level: u8,
    /// How many levels there are.
    pub level_count: u8,
    /// Price of the next level, or `None` when fully upgraded.
    pub next_price: Option<u32>,
    /// Whether the player has the money for the next level.
    pub affordable: bool,
}

/// Why a purchase didn't happen. Nothing is spent in either case.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BuyError {
    /// There is no higher level.
    FullyUpgraded,
    /// The player is this much short.
    NotEnoughMoney {
        /// Money still missing.
        missing: u32,
    },
}

impl fmt::Display for BuyError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::FullyUpgraded => write!(f, "already fully upgraded"),
            Self::NotEnoughMoney { missing } => write!(f, "{missing} short"),
        }
    }
}

impl std::error::Error for BuyError {}

/// The shop's offer for one piece of equipment.
pub fn offer(balance: &GearBalance, progress: &Progress, equipment: Equipment) -> Offer {
    let level_count = u8::try_from(balance.level_count(equipment)).unwrap_or(u8::MAX);
    // An old save can hold a level that no longer exists.
    let owned_level = progress.loadout.level(equipment).min(level_count);
    let next_price = owned_level
        .checked_add(1)
        .and_then(|next| balance.price(equipment, next));
    Offer {
        equipment,
        owned_level,
        level_count,
        next_price,
        affordable: next_price.is_some_and(|price| price <= progress.money),
    }
}

/// Buys the next level and returns it.
pub fn buy(
    balance: &GearBalance,
    progress: &mut Progress,
    equipment: Equipment,
) -> Result<u8, BuyError> {
    let offer = offer(balance, progress, equipment);
    let price = offer.next_price.ok_or(BuyError::FullyUpgraded)?;
    let Some(left) = progress.money.checked_sub(price) else {
        return Err(BuyError::NotEnoughMoney {
            missing: price - progress.money,
        });
    };
    let level = offer.owned_level + 1;
    progress.money = left;
    progress.loadout.set_level(equipment, level);
    Ok(level)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rich(money: u32) -> Progress {
        Progress {
            money,
            ..Progress::default()
        }
    }

    #[test]
    fn buying_takes_the_price_and_raises_the_level() {
        let mut progress = rich(250);
        let bought = buy(&GearBalance::placeholder(), &mut progress, Equipment::Sonar);
        assert_eq!(
            (
                bought,
                progress.money,
                progress.loadout.level(Equipment::Sonar)
            ),
            (Ok(1), 50, 1)
        );
    }

    #[test]
    fn exact_money_is_enough() {
        let mut progress = rich(200);
        assert_eq!(
            buy(&GearBalance::placeholder(), &mut progress, Equipment::Sonar),
            Ok(1)
        );
    }

    #[test]
    fn too_little_money_changes_nothing() {
        let mut progress = rich(199);
        let before = progress.clone();
        let bought = buy(&GearBalance::placeholder(), &mut progress, Equipment::Sonar);
        assert_eq!(bought, Err(BuyError::NotEnoughMoney { missing: 1 }));
        assert_eq!(progress, before);
    }

    #[test]
    fn last_level_cannot_be_bought_again() {
        let mut progress = rich(10_000);
        progress.loadout.set_level(Equipment::Map, 2);
        assert_eq!(
            buy(&GearBalance::placeholder(), &mut progress, Equipment::Map),
            Err(BuyError::FullyUpgraded)
        );
    }

    #[test]
    fn first_claw_purchase_is_level_two() {
        let mut progress = rich(150);
        assert_eq!(
            buy(&GearBalance::placeholder(), &mut progress, Equipment::Claws),
            Ok(2)
        );
    }
}
