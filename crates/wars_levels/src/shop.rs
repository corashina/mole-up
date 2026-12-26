//! What the shop sells, and who lives next door.

use serde::{Deserialize, Serialize};

use crate::Campaign;

/// The person in one house, as the player gets to know them before a fight.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
pub struct Neighbour {
    /// Id of their house.
    pub house: String,
    pub who: String,
    /// Id of the tool they like best. Beating them puts it into the shop.
    pub favourite: String,
    /// Ids of the tools they take into the fight, at most [`Stock::places`]. The
    /// file may name tools that the game does not have yet.
    #[serde(default)]
    pub brings: Vec<String>,
    /// A hint at their weak point.
    pub hint: String,
}

/// Everything the shop sells.
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Stock {
    /// Coins of a new player, for a few first tools of their own choice.
    pub start_coins: u32,
    /// Tools that a player takes into a fight. Rocks and the family need no place.
    pub places: usize,
    /// How many of them can be machines, because the garden has no more room.
    pub machines: usize,
    /// In the order of the shelves.
    pub goods: Vec<Goods>,
}

/// One tool or shield.
#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Goods {
    /// Stable id used in saved games, the same as in `wars_tools`. Never change one after release.
    pub id: String,
    pub name: String,
    /// What it does to the house, the neighbour or their machines.
    pub about: String,
    /// What the player does to use it. For a key it holds a
    /// name in braces, such as `{grandpa}`, because players can change the keys.
    pub how: String,
    /// What it is for. Players see this and not the kind.
    pub role: Role,
    pub kind: GoodsKind,
    /// 0 for what every player has from the start.
    pub price: u32,
    /// It is in the shop once this many neighbours are beaten. Without a number it comes only from
    /// a neighbour whose favourite it is. A favourite may also come sooner than the number says.
    #[serde(default)]
    pub after: Option<usize>,
    /// From the first improvement to the last.
    #[serde(default)]
    pub improvements: Vec<Improvement>,
}

/// What a tool is for. All tools are one family, and this is the only way in which players see them
/// sorted.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Role {
    /// Breaks the other house or the machines there.
    Attack,
    /// Stops attacks or sends them back.
    Defence,
    /// Helps the own side, or disturbs the neighbour without breaking walls.
    Support,
}

/// How a tool is used. Only the rules need it: a machine needs room in the garden, and a call costs
/// coins.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum GoodsKind {
    /// Carried in the hand.
    Hand,
    /// Stands in the garden.
    Machine,
    /// Comes when you phone, for coins in the fight.
    Call,
    Animal,
    /// Stands in the garden and protects the house.
    Shield,
    /// A relative who helps in the fight. Needs none of the places.
    Family,
}

/// A better version of a tool. It counts instead of the ones before it, not on top of them.
///
/// Nothing here makes a hit stronger. The houses are built for the hits as they are, and harder
/// neighbours have no stronger tools either.
#[derive(Clone, Copy, Debug, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Improvement {
    pub price: u32,
    /// Share of the usual wait until it can be used again, or until help comes.
    #[serde(default = "one")]
    pub wait: f32,
    /// It survives this many more hits.
    #[serde(default)]
    pub health: u32,
    /// Share of the usual price of a call.
    #[serde(default = "one")]
    pub call_price: f32,
    /// This many more shots, animals or pieces each time.
    #[serde(default)]
    pub amount: u32,
}

fn one() -> f32 {
    1.0
}

impl Improvement {
    /// A tool as it comes from the shop.
    pub const NONE: Self = Self {
        price: 0,
        wait: 1.0,
        health: 0,
        call_price: 1.0,
        amount: 0,
    };

    /// Whether it is at least as good as `other` in everything, and better in something.
    #[must_use]
    pub fn beats(&self, other: &Self) -> bool {
        let same = Self {
            price: self.price,
            ..*other
        };
        self.wait <= other.wait
            && self.health >= other.health
            && self.call_price <= other.call_price
            && self.amount >= other.amount
            && *self != same
    }
}

/// What is wrong with the shop and the neighbours, in plain words.
pub(crate) fn shop_problems(campaign: &Campaign) -> Vec<String> {
    let (goods, neighbours) = (&campaign.stock.goods, &campaign.neighbours);
    let mut found = Vec::new();
    for (i, one) in goods.iter().enumerate() {
        let mut say = |text: &str| found.push(format!("{}: {text}", one.id));
        if goods[..i].iter().any(|other| other.id == one.id) {
            say("is in the shop twice");
        }
        let long = |text: &str, most| text.chars().count() > most;
        if long(&one.about, 110) || long(&one.how, 90) {
            say("says too much about itself");
        }
        if one.about.is_empty() || one.how.is_empty() {
            say("does not explain itself");
        }
        if one.after.is_none() && !neighbours.iter().any(|n| n.favourite == one.id) {
            say("never comes into the shop");
        }
        if one.after.is_some_and(|after| after >= neighbours.len()) {
            say("comes after the last fight");
        }
        if one.price == 0 && one.after != Some(0) {
            say("is free, but not there from the start");
        }
        let mut before = &Improvement::NONE;
        for next in &one.improvements {
            if next.price == 0 || !next.beats(before) || !(0.0..=1.0).contains(&next.wait) {
                say("has an improvement that is none");
            }
            before = next;
        }
    }
    for house in &campaign.houses {
        let living = neighbours.iter().filter(|n| n.house == house.id).count();
        if living != 1 {
            found.push(format!("{}: {living} neighbours live there", house.id));
        }
    }
    for one in neighbours {
        for id in &one.brings {
            if !goods.iter().any(|tool| tool.id == *id) {
                found.push(format!("{}: nobody knows the tool {id}", one.house));
            }
        }
        if !one.brings.contains(&one.favourite) {
            found.push(format!("{}: leaves the favourite tool at home", one.house));
        }
        if one.hint.chars().count() > 60 {
            found.push(format!("{}: the hint is too long", one.house));
        }
    }
    found
}
