//! Everything that the player has, one [`Cell`] for each thing. Before a fight the player chooses
//! what comes along, and during a fight they read what each thing does. What the player does not have
//! yet is only in the shop.

use crate::controls::GameAction;
use crate::family::{FamilyView, Task};
use crate::fight::ToolValues;
use crate::screens::{Command, Pick};
use crate::text::{self, arsenal as words};
use wars_gear::{Progress, Shop};
use wars_levels::{Goods, GoodsKind, Role};
use wars_tools::{Item, Tool};

/// What the player can do with a thing now.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CellState {
    /// Before a fight: it comes along.
    Comes,
    /// It could come along.
    Stays,
    /// Every place is taken, so something else has to stay at home first.
    NoPlace,
    /// The same, because the garden has no room for one more machine.
    NoGarden,
    /// It comes along without a place.
    Always,
    /// During a fight: how it is doing.
    Fight(ToolValues),
    /// The planks, and how many the player carries.
    Planks(u8),
    /// One of the family, and what they do now.
    Helps(Task),
}

/// One thing of the player.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Cell {
    /// Id of the thing and of its picture.
    pub id: String,
    /// Its name.
    pub name: String,
    /// What it is for. Rocks and planks are always there and have no sign.
    pub role: Option<Role>,
    /// How it is used. `None` for rocks and planks.
    pub kind: Option<GoodsKind>,
    /// What it does.
    pub about: String,
    /// How the player uses it. It can name keys, see [`words::with_keys`].
    pub how: String,
    /// What the player can do with it now.
    pub state: CellState,
    /// The key that chooses it in a fight.
    pub key: Option<GameAction>,
}

impl Cell {
    fn of(goods: &Goods, state: CellState) -> Self {
        Self {
            id: goods.id.clone(),
            name: goods.name.clone(),
            role: Some(goods.role),
            kind: Some(goods.kind),
            about: goods.about.clone(),
            how: goods.how.clone(),
            state,
            key: None,
        }
    }

    fn rocks(state: CellState) -> Self {
        Self {
            id: "rocks".to_owned(),
            name: text::ROCKS.to_owned(),
            role: None,
            kind: None,
            about: words::ROCKS_ABOUT.to_owned(),
            how: words::ROCKS_HOW.to_owned(),
            state,
            key: Some(GameAction::Rocks),
        }
    }

    fn planks(state: CellState) -> Self {
        Self {
            id: PLANKS.to_owned(),
            name: text::fight::PLANKS.to_owned(),
            role: None,
            kind: None,
            about: words::PLANKS_ABOUT.to_owned(),
            how: words::PLANKS_HOW.to_owned(),
            state,
            key: None,
        }
    }

    /// What choosing it does, or `None` if the player can't choose it now.
    pub fn command(&self) -> Option<Command> {
        match &self.state {
            CellState::Comes | CellState::Stays => Some(Command::Pack(self.id.clone())),
            CellState::NoPlace | CellState::NoGarden | CellState::Always | CellState::Helps(_) => {
                None
            }
            CellState::Fight(values) => Some(Command::Take(Pick::Tool(values.tool))),
            CellState::Planks(_) => Some(Command::Take(Pick::Planks)),
        }
    }

    /// Whether it is in the hand now.
    pub fn in_use(&self) -> bool {
        matches!(&self.state, CellState::Fight(values) if values.in_use)
    }
}

/// Id of the picture of the planks, which are no tool.
pub const PLANKS: &str = "planks";

/// The things of the player, by where they stand on the screen.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Arsenal {
    /// The row, in the order of the keys. Before a fight without the rocks, which nobody packs.
    pub row: Vec<Cell>,
    /// Only in free play: what comes along without a key.
    pub others: Vec<Cell>,
    /// Before a fight: what stays at home.
    pub home: Vec<Cell>,
    /// Everybody of the family who comes along.
    pub family: Vec<Cell>,
    /// During a fight.
    pub planks: Option<Cell>,
}

impl Arsenal {
    /// Before a fight.
    pub fn before_a_fight(shop: &Shop, progress: &Progress) -> Self {
        let packed: Vec<&Goods> = shop.packed(progress).collect();
        let state = |goods: &Goods| {
            if !shop.needs_place(goods) {
                CellState::Always
            } else if packed.iter().any(|one| one.id == goods.id) {
                CellState::Comes
            } else if shop.has_room(progress, goods) {
                CellState::Stays
            } else if packed.len() < shop.places()
                || packed.iter().all(|one| one.kind == GoodsKind::Machine)
            {
                CellState::NoGarden
            } else {
                CellState::NoPlace
            }
        };
        let mut arsenal = Self::default();
        // The fight hands out the keys in this order too.
        let mut keys = GameAction::TOOLS.into_iter();
        for offer in shop.offers(progress).filter(|offer| offer.level > 0) {
            let mut cell = Cell::of(offer.goods, state(offer.goods));
            let list = if offer.goods.kind == GoodsKind::Family {
                &mut arsenal.family
            } else if !matches!(cell.state, CellState::Comes | CellState::Always) {
                &mut arsenal.home
            } else {
                cell.key = keys.next();
                match cell.key {
                    Some(_) => &mut arsenal.row,
                    None => &mut arsenal.others,
                }
            };
            list.push(cell);
        }
        arsenal
    }

    /// During a fight.
    pub fn in_a_fight(
        shop: &Shop,
        tools: &[ToolValues],
        planks: Option<u8>,
        family: FamilyView,
    ) -> Self {
        let cell = |tool: &ToolValues| {
            let state = CellState::Fight(*tool);
            let cell = match tool.tool {
                Tool::Rocks => Cell::rocks(state),
                Tool::Item(item) => Cell::of(shop.goods(item.id())?, state),
            };
            Some(Cell {
                key: tool.key,
                ..cell
            })
        };
        let cells = tools.iter().filter_map(cell);
        let (row, others) = cells.partition(|cell| cell.key.is_some());
        let members = family.members.into_iter().flatten();
        let family = members.filter_map(|one| {
            let goods = shop.goods(one.who.id())?;
            Some(Cell {
                key: Some(GameAction::ask(one.who)),
                ..Cell::of(goods, CellState::Helps(one.task))
            })
        });
        Self {
            row,
            others,
            home: Vec::new(),
            family: family.collect(),
            planks: planks.map(|count| Cell::planks(CellState::Planks(count))),
        }
    }

    /// Everything before a fight that the player can look at closely, in the order on the screen.
    pub fn before(&self) -> impl Iterator<Item = &Cell> {
        self.others
            .iter()
            .chain(&self.home)
            .chain(&self.row)
            .chain(&self.family)
    }
}

/// What a tool is for. Rocks have no sign.
pub fn role(shop: &Shop, tool: Tool) -> Option<Role> {
    match tool {
        Tool::Rocks => None,
        Tool::Item(item) => Some(shop.goods(Item::id(item))?.role),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fight::{FightView, ToolState, ToolView, arsenal};

    fn shop() -> Shop {
        let campaign = wars_levels::campaign().unwrap();
        Shop::new(&campaign, |id| Item::from_id(id).is_some())
    }

    fn everything(shop: &Shop) -> Progress {
        Progress {
            tools: shop.best().collect(),
            ..Progress::default()
        }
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
        let arsenal = Arsenal::in_a_fight(&shop, &values, Some(2), view.family);
        let ids: Vec<_> = arsenal.row.iter().map(|cell| cell.id.as_str()).collect();
        assert_eq!(ids, ["rocks", "catapult"]);
        assert_eq!(
            arsenal.row[1].command(),
            Some(Command::Take(Pick::Tool(Tool::Item(Item::Catapult))))
        );
        let planks = arsenal.planks.unwrap();
        assert_eq!(planks.command(), Some(Command::Take(Pick::Planks)));
    }

    #[test]
    fn every_tool_is_there_once_and_says_what_it_does_and_how() {
        for shop in [shop(), shop().for_free_play()] {
            let arsenal = Arsenal::before_a_fight(&shop, &everything(&shop));
            assert_eq!(arsenal.row.len(), GameAction::TOOLS.len());
            assert_eq!(arsenal.before().count(), Item::ALL.len());
            for cell in arsenal.before() {
                assert!(!cell.about.is_empty(), "{}", cell.id);
                assert!(!cell.how.is_empty(), "{}", cell.id);
            }
        }
    }

    #[test]
    fn says_why_a_tool_has_to_stay() {
        let shop = shop();
        let state = |shop: &Shop, id: &str| {
            let arsenal = Arsenal::before_a_fight(shop, &everything(shop));
            let mut home = arsenal.home.into_iter();
            home.find(|cell| cell.id == id).unwrap().state
        };
        assert_eq!(state(&shop, "goats"), CellState::NoPlace);
        assert_eq!(
            state(&shop.for_free_play(), "magnet"),
            CellState::NoGarden,
            "free play counts only machines"
        );
    }
}
