//! The arsenal: one cell for each tool that the player has, in the same three places as on the
//! display of the fight. The player opens it before a fight to choose what comes along, and during a
//! fight to take something else. What the player does not have yet is only in the shop.

use crate::controls::GameAction;
use crate::fight::{Place, Readiness, ToolValues};
use crate::screens::{Command, Pick};
use crate::text::{self, arsenal as words};
use wars_gear::{Progress, Shop};
use wars_levels::{Goods, GoodsKind};
use wars_tools::{Item, Tool};

/// A kind of tool. Each one has its own colour, and its own shelf in the shop.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[expect(missing_docs, reason = "the names say it all")]
pub enum Group {
    Hand,
    Machines,
    Phone,
    Animals,
    Defence,
    Family,
}

impl Group {
    /// Every group, in the order on the screen.
    pub const ALL: [Self; 6] = [
        Self::Hand,
        Self::Machines,
        Self::Phone,
        Self::Animals,
        Self::Defence,
        Self::Family,
    ];

    /// Its name in the stylesheet.
    pub fn id(self) -> &'static str {
        match self {
            Self::Hand => "hand",
            Self::Machines => "machines",
            Self::Phone => "phone",
            Self::Animals => "animals",
            Self::Defence => "defence",
            Self::Family => "family",
        }
    }

    /// Where its tools stand during a fight.
    pub fn place(self) -> Place {
        match self {
            Self::Hand => Place::Hand,
            Self::Phone | Self::Animals => Place::Call,
            Self::Machines | Self::Defence | Self::Family => Place::Garden,
        }
    }
}

impl From<GoodsKind> for Group {
    fn from(kind: GoodsKind) -> Self {
        match kind {
            GoodsKind::Hand => Self::Hand,
            GoodsKind::Machine => Self::Machines,
            GoodsKind::Call => Self::Phone,
            GoodsKind::Animal => Self::Animals,
            GoodsKind::Shield => Self::Defence,
            GoodsKind::Family => Self::Family,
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
            CellState::NoRoom | CellState::Always => None,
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

/// Everything that the player has, before a fight.
pub fn before_a_fight(shop: &Shop, progress: &Progress) -> Vec<Cell> {
    let packed: Vec<&str> = shop.packed(progress).map(|one| one.id.as_str()).collect();
    // The fight hands out the number keys in this order. Rocks have the first one.
    let along = || shop.packed(progress).chain(shop.always(progress));
    let of = |place| along().filter(move |one| Group::from(one.kind).place() == place);
    let with_key: Vec<&str> = of(Place::Hand)
        .chain(of(Place::Call))
        .take(GameAction::TOOLS.len() - 1)
        .map(|one| one.id.as_str())
        .collect();

    let state = |goods: &Goods| {
        if !shop.needs_place(goods) {
            CellState::Always
        } else if packed.contains(&goods.id.as_str()) {
            CellState::Comes
        } else if shop.has_room(progress, goods) {
            CellState::Stays
        } else {
            CellState::NoRoom
        }
    };
    let owned = shop.offers(progress).filter(|offer| offer.level > 0);
    let goods = owned.map(|offer| {
        let key = with_key.iter().position(|id| *id == offer.goods.id);
        Cell {
            key: key.map(|key| key + 1),
            ..Cell::of(offer.goods, state(offer.goods))
        }
    });
    std::iter::once(Cell::rocks(CellState::Always))
        .chain(goods)
        .chain([Cell::planks(CellState::Always)])
        .collect()
}

/// What the player has with them in a fight.
pub fn in_a_fight(shop: &Shop, tools: &[ToolValues], planks: Option<u8>) -> Vec<Cell> {
    let cells = tools.iter().filter_map(|tool| {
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
            key: tool.key,
            price: tool.price,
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
    fn a_player_sees_only_what_they_have() {
        let cells = before_a_fight(&shop(), &with(&["plane"]));
        let ids: Vec<_> = cells.iter().map(|cell| cell.id.as_str()).collect();
        assert_eq!(ids, ["rocks", "catapult", "plane", PLANKS]);
        assert_eq!(find(&cells, "catapult").state, CellState::Comes);
        assert_eq!(find(&cells, "rocks").state, CellState::Always);
    }

    #[test]
    fn the_eleventh_tool_finds_no_room() {
        let ten = [
            "plane",
            "gnomes",
            "frying_pan",
            "bowling_ball",
            "leaf_blower",
            "hose",
            "vacuum",
            "pizza",
            "bees",
        ];
        let mut progress = with(&ten);
        progress
            .tools
            .extend([("dog".to_owned(), 1), ("mattress".to_owned(), 1)]);
        progress.at_home.insert("dog".to_owned());
        let shop = shop();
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
        let shop = shop();
        let everything = Progress {
            tools: shop.best().collect(),
            ..Progress::default()
        };
        let cells = before_a_fight(&shop, &everything);
        assert_eq!(cells.len(), Item::ALL.len() + 2);
        for cell in cells {
            assert!(!cell.about.is_empty(), "{}", cell.id);
            assert!(!cell.how.is_empty(), "{}", cell.id);
        }
    }
}
