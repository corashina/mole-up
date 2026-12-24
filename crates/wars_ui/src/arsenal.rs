//! The arsenal: one cell for each tool, in groups. The player opens it before a fight to choose
//! what comes along, and during a fight to take something else.

use crate::controls::GameAction;
use crate::fight::{ArsenalValues, Readiness};
use crate::screens::{Command, Pick};
use crate::text::{self, arsenal as words};
use wars_gear::shop::{Offer, OfferState};
use wars_gear::{Progress, Shop};
use wars_levels::{Goods, GoodsKind};
use wars_tools::{Item, Tool};

/// Where a tool is in the arsenal, by how the player uses it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[expect(missing_docs, reason = "the names say it all")]
pub enum Group {
    Hand,
    Machines,
    Phone,
    Animals,
    Defence,
}

impl Group {
    /// Every group, in the order on the screen.
    pub const ALL: [Self; 5] = [
        Self::Hand,
        Self::Machines,
        Self::Phone,
        Self::Animals,
        Self::Defence,
    ];
}

impl From<GoodsKind> for Group {
    fn from(kind: GoodsKind) -> Self {
        match kind {
            GoodsKind::Hand => Self::Hand,
            GoodsKind::Machine => Self::Machines,
            GoodsKind::Call => Self::Phone,
            GoodsKind::Animal => Self::Animals,
            GoodsKind::Shield => Self::Defence,
        }
    }
}

/// What the player can do with a tool now.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CellState {
    /// Before a fight: it comes along.
    Comes,
    /// It could come along.
    Stays,
    /// Something else has to stay at home first.
    NoRoom,
    /// It comes along without a place.
    Always,
    /// It is in the shop.
    ForSale {
        /// Its price.
        price: u32,
        /// Coins that the player does not have yet.
        missing: u32,
    },
    /// It is not in the shop yet. Holds what the player has to do for it.
    Locked(String),
    /// During a fight: how it is doing.
    Fight {
        /// Whether it is ready.
        readiness: Readiness,
        /// Whether the player has it in the hand.
        in_use: bool,
        /// Whether the player lacks the coins for a call.
        too_expensive: bool,
        /// What is in a machine that the player loads, and how much fits.
        ammo: Option<[u8; 2]>,
    },
    /// The planks, and how many the player carries.
    Planks(u8),
}

/// One tool in the arsenal.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Cell {
    /// The group it belongs to.
    pub group: Group,
    /// Id of the tool and of its picture.
    pub id: String,
    /// Its name.
    pub name: String,
    /// What it does.
    pub about: String,
    /// How the player uses it. It can name keys, see [`words::with_keys`].
    pub how: String,
    /// What the player can do with it now.
    pub state: CellState,
    /// The number of the key that takes it, counted from 0.
    pub key: Option<usize>,
    /// Coins for each use, or 0.
    pub price: u32,
}

impl Cell {
    fn of(goods: &Goods, state: CellState) -> Self {
        Self {
            group: goods.kind.into(),
            id: goods.id.clone(),
            name: goods.name.clone(),
            about: goods.about.clone(),
            how: goods.how.clone(),
            state,
            key: None,
            price: 0,
        }
    }

    fn rocks(state: CellState) -> Self {
        Self {
            group: Group::Hand,
            id: "rocks".to_owned(),
            name: text::ROCKS.to_owned(),
            about: words::ROCKS_ABOUT.to_owned(),
            how: words::ROCKS_HOW.to_owned(),
            state,
            key: Some(0),
            price: 0,
        }
    }

    fn planks(state: CellState) -> Self {
        Self {
            group: Group::Defence,
            id: PLANKS.to_owned(),
            name: text::fight::PLANKS.to_owned(),
            about: words::PLANKS_ABOUT.to_owned(),
            how: words::PLANKS_HOW.to_owned(),
            state,
            key: None,
            price: 0,
        }
    }

    /// What choosing it does, or `None` if the player can't choose it now.
    pub fn command(&self) -> Option<Command> {
        match self.state {
            CellState::Comes | CellState::Stays => Some(Command::Pack(self.id.clone())),
            CellState::NoRoom | CellState::Always | CellState::Locked(_) => None,
            CellState::ForSale { .. } => Some(Command::OpenShopAt(self.id.clone())),
            CellState::Fight { .. } => {
                let tool = Item::from_id(&self.id).map_or(Tool::Rocks, Tool::Item);
                Some(Command::Take(Pick::Tool(tool)))
            }
            CellState::Planks(_) => Some(Command::Take(Pick::Planks)),
        }
    }

    /// Whether it is in the hand now.
    pub fn in_use(&self) -> bool {
        matches!(self.state, CellState::Fight { in_use: true, .. })
    }
}

/// Id of the picture of the planks, which are no tool.
pub const PLANKS: &str = "planks";

/// Everything that there is, before a fight.
pub fn before_a_fight(shop: &Shop, progress: &Progress) -> Vec<Cell> {
    let packed: Vec<&str> = shop.packed(progress).map(|one| one.id.as_str()).collect();
    let full = packed.len() >= shop.places();
    // The fight hands out the number keys in this order.
    let along = shop.packed(progress).chain(shop.always(progress));
    let in_hand = along.filter(|one| Item::from_id(&one.id).is_some_and(|i| i.held().is_some()));
    let with_key: Vec<&str> = in_hand
        .take(GameAction::TOOLS.len() - 1)
        .map(|one| one.id.as_str())
        .collect();

    let state = |offer: &Offer<'_>| match offer.state {
        OfferState::Locked(lock) => CellState::Locked(text::lock(lock)),
        OfferState::ForSale { price } if offer.level == 0 => {
            CellState::ForSale { price, missing: 0 }
        }
        OfferState::TooExpensive { price, missing } if offer.level == 0 => {
            CellState::ForSale { price, missing }
        }
        _ if !shop.needs_place(offer.goods) => CellState::Always,
        _ if packed.contains(&offer.goods.id.as_str()) => CellState::Comes,
        _ if full => CellState::NoRoom,
        _ => CellState::Stays,
    };
    let goods = shop.offers(progress).map(|offer| {
        let key = with_key.iter().position(|id| *id == offer.goods.id);
        Cell {
            key: key.map(|key| key + 1),
            ..Cell::of(offer.goods, state(&offer))
        }
    });
    std::iter::once(Cell::rocks(CellState::Always))
        .chain(goods)
        .chain([Cell::planks(CellState::Always)])
        .collect()
}

/// What the player has with them in a fight.
pub fn in_a_fight(shop: &Shop, tools: &[ArsenalValues], planks: Option<u8>) -> Vec<Cell> {
    let cells = tools.iter().filter_map(|values| {
        let tool = values.tool;
        let state = CellState::Fight {
            readiness: tool.readiness,
            in_use: tool.in_use,
            too_expensive: tool.too_expensive,
            ammo: tool.ammo,
        };
        let cell = match tool.tool {
            Tool::Rocks => Cell::rocks(state),
            Tool::Item(item) => Cell::of(shop.goods(item.id())?, state),
        };
        Some(Cell {
            key: values.key,
            price: values.price,
            ..cell
        })
    });
    let planks = planks.map(|count| Cell::planks(CellState::Planks(count)));
    cells.chain(planks).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fight::{FightView, ToolState, ToolView, arsenal};
    use wars_gear::FreePlay;

    fn shop() -> Shop {
        let campaign = wars_levels::campaign().unwrap();
        Shop::new(&campaign, |id| Item::from_id(id).is_some())
    }

    fn find<'a>(cells: &'a [Cell], id: &str) -> &'a Cell {
        cells.iter().find(|cell| cell.id == id).unwrap()
    }

    fn with(tools: &[&str]) -> Progress {
        Progress {
            tools: tools.iter().map(|id| ((*id).to_owned(), 1)).collect(),
            ..Progress::default()
        }
    }

    #[test]
    fn a_new_player_sees_every_tool_and_how_to_get_it() {
        let shop = shop();
        let cells = before_a_fight(&shop, &Progress::default());
        assert_eq!(cells.len(), Item::ALL.len() + 2);
        assert_eq!(find(&cells, "catapult").state, CellState::Comes);
        assert_eq!(find(&cells, "rocks").state, CellState::Always);
        let CellState::ForSale { price, missing } = find(&cells, "plane").state else {
            panic!("the plane is in the shop");
        };
        assert_eq!(price, missing);
        let laser = find(&cells, "laser");
        assert!(matches!(laser.state, CellState::Locked(_)));
        assert_eq!(laser.command(), None);
    }

    #[test]
    fn the_sixth_tool_finds_no_room() {
        let mut progress = with(&["plane", "gnomes", "frying_pan", "hose", "dog", "mattress"]);
        let shop = shop();
        progress.at_home.insert("dog".to_owned());
        let cells = before_a_fight(&shop, &progress);
        assert_eq!(find(&cells, "dog").state, CellState::NoRoom);
        assert_eq!(find(&cells, "dog").command(), None);
        assert_eq!(find(&cells, "mattress").state, CellState::Always);
        progress.at_home.insert("hose".to_owned());
        let cells = before_a_fight(&shop, &progress);
        assert_eq!(find(&cells, "dog").state, CellState::Stays);
    }

    #[test]
    fn the_keys_are_the_ones_of_the_fight() {
        let shop = shop();
        let mut progress = with(&["plane", "gnomes", "hose"]);
        progress.at_home.insert("gnomes".to_owned());
        for (shop, progress) in [
            (shop.clone(), progress),
            (
                shop.clone().for_free_play(),
                FreePlay::default().player(&shop.for_free_play()),
            ),
        ] {
            let before = before_a_fight(&shop, &progress);
            let along = shop.packed(&progress).chain(shop.always(&progress));
            let mut tools = vec![ToolView::new(Tool::Rocks)];
            tools.extend(
                along.map(|one| ToolView::new(Tool::Item(Item::from_id(&one.id).unwrap()))),
            );
            let view = FightView {
                tools: &tools,
                ..FightView::default()
            };
            let values: Vec<_> = arsenal(&view).collect();
            for cell in in_a_fight(&shop, &values, None) {
                assert_eq!(cell.key, find(&before, &cell.id).key, "{}", cell.id);
            }
        }
    }

    #[test]
    fn free_play_brings_everything_but_four_machines() {
        let shop = shop().for_free_play();
        let cells = before_a_fight(&shop, &FreePlay::default().player(&shop));
        let missing: Vec<_> = cells
            .iter()
            .filter(|cell| !matches!(cell.state, CellState::Comes | CellState::Always))
            .collect();
        assert_eq!(missing.len(), 4);
        assert!(missing.iter().all(|cell| cell.group == Group::Machines));
    }

    #[test]
    fn a_fight_shows_only_what_came_along() {
        let shop = shop();
        let view = FightView {
            tools: &[
                ToolView::new(Tool::Rocks),
                ToolView {
                    state: ToolState::Broken,
                    ..ToolView::new(Tool::Item(Item::Catapult))
                },
            ],
            ..FightView::default()
        };
        let values: Vec<_> = arsenal(&view).collect();
        let cells = in_a_fight(&shop, &values, Some(2));
        let ids: Vec<_> = cells.iter().map(|cell| cell.id.as_str()).collect();
        assert_eq!(ids, ["rocks", "catapult", PLANKS]);
        assert_eq!(
            cells[1].command(),
            Some(Command::Take(Pick::Tool(Tool::Item(Item::Catapult))))
        );
        assert_eq!(cells[2].command(), Some(Command::Take(Pick::Planks)));
    }

    #[test]
    fn every_tool_says_what_it_does_and_how() {
        for cell in before_a_fight(&shop(), &Progress::default()) {
            assert!(!cell.about.is_empty(), "{}", cell.id);
            assert!(!cell.how.is_empty(), "{}", cell.id);
        }
    }
}
