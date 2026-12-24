//! Leads the player to a machine or to the planks in their garden, after they chose it in the
//! arsenal. It knows nothing about the browser.

use wars_core::Owner;
use wars_tools::{
    Control, Item, MOST_PLANKS, STEP, Spot, Supply, Tool, Tools, Use, Vec3, Way as Kind,
};
use wars_ui::GameAction;
use wars_ui::guide::{Tip, Way, Word};
use wars_ui::screens::Pick;

/// The card goes after this many seconds. Whoever wants something else by then is not bothered.
const PATIENCE: f32 = 20.0;
/// Whoever sets up a machine looks there.
const OTHER_HOUSE: Vec3 = Vec3::new(0.0, 2.0, -12.0);

const HOLD: &[Word] = &[
    Word::Say("Walk up to it and press"),
    Word::Key(GameAction::Interact),
    Word::Say("to use it."),
];
const LOAD: &[Word] = &[
    Word::Say("Walk up to it and press"),
    Word::Key(GameAction::Interact),
    Word::Say("to load it. Then it fires by itself."),
];
const SWITCH_ON: &[Word] = &[
    Word::Say("Walk up to it and press"),
    Word::Key(GameAction::Interact),
    Word::Say("to switch it on. Then it works by itself."),
];
const FETCH: &[Word] = &[
    Word::Say("It works in the front garden only. Walk up to it and press"),
    Word::Key(GameAction::Interact),
    Word::Say("to carry it there."),
];
const SET_UP: &[Word] = &[
    Word::Say("Bring it to the front garden, look at their house and press"),
    Word::Key(GameAction::Interact),
    Word::Say("to put it down."),
];
const CARRY: &[Word] = &[
    Word::Say("Walk up to it and press"),
    Word::Key(GameAction::Interact),
    Word::Say("to carry it."),
];
const REPAIR: &[Word] = &[
    Word::Say("It is broken. Walk up to it and hold"),
    Word::Key(GameAction::Interact),
    Word::Say("to repair it."),
];
const PLANKS: &[Word] = &[
    Word::Say("Walk up to the pile and press"),
    Word::Key(GameAction::Interact),
    Word::Say("to take some."),
];

/// Where the player wants to go.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Goal {
    Stands(Item),
    Planks,
}

/// Knows where the player wants to go, until they are there.
#[derive(Clone, Copy, Debug, Default)]
pub struct Lead {
    goal: Option<(Goal, f32)>,
}

impl Lead {
    /// The player chose this in the arsenal. Returns what they get in the hand at once.
    pub fn choose(&mut self, pick: Pick) -> Option<Tool> {
        let (goal, tool) = match pick {
            Pick::Tool(Tool::Item(item)) if item.held().is_none() => {
                (Some(Goal::Stands(item)), None)
            }
            Pick::Tool(tool) => (None, Some(tool)),
            Pick::Planks => (Some(Goal::Planks), None),
        };
        self.goal = goal.map(|goal| (goal, PATIENCE));
        tool
    }

    /// Lets one step pass, and forgets the goal once the player has it.
    pub fn step(&mut self, tools: &Tools) {
        let Some((goal, left)) = &mut self.goal else {
            return;
        };
        // The way with a machine in the arms is long.
        if tools.moves(Owner::You).is_none() {
            *left -= STEP;
        }
        let there = match goal {
            Goal::Stands(item) => has(tools, *item),
            Goal::Planks => tools.planks(Owner::You) >= MOST_PLANKS,
        };
        if there || *left <= 0.0 {
            self.goal = None;
        }
    }

    /// The card with the arrow, for a player whose eyes are at `eye` and who looks along `yaw`.
    /// `round` says where to go next on the way to a place.
    #[must_use]
    pub fn tip(
        &self,
        tools: &Tools,
        eye: Vec3,
        yaw: f32,
        round: impl Fn(Vec3) -> Vec3,
    ) -> Option<Tip> {
        let you = Owner::You;
        let (title, words, at) = match self.goal?.0 {
            Goal::Planks => ("Planks", PLANKS, tools.pile(you)),
            Goal::Stands(item) => {
                let at = match item {
                    Item::Catapult => tools.catapult(you).middle(),
                    _ => tools.body(you, item)?.middle(),
                };
                let broken = tools.readiness(you, item) == wars_tools::Readiness::Broken;
                let (words, at) = match item.control() {
                    _ if tools.moves(you) == Some(item) => {
                        let far = matches!(tools.offer(you), Some(Use::SetUp(_, Spot::Away)));
                        let place = tools.usual_place(you, item).filter(|_| far);
                        (SET_UP, place.map_or(OTHER_HOUSE, |at| at + Vec3::Y))
                    }
                    _ if tools.waits(you, item) => (FETCH, at),
                    _ if broken => (REPAIR, at),
                    _ if item.way() == Kind::Shield => (CARRY, at),
                    Control::Aimed => (HOLD, at),
                    Control::Automatic => (SWITCH_ON, at),
                    Control::Loaded(supply) if tools.carries(you, supply) > 0 => (LOAD, at),
                    Control::Loaded(supply) => {
                        let lying = tools.lying(you).iter().filter(|one| one.supply == supply);
                        let places = lying.map(|one| one.at);
                        let near =
                            places.min_by(|a, b| a.distance(eye).total_cmp(&b.distance(eye)));
                        (gather(supply), near.unwrap_or(at))
                    }
                };
                (item.name(), words, at)
            }
        };
        Some(Tip {
            title,
            words,
            way: Some(Way::new(eye.to_array(), round(at).to_array(), yaw)),
            brief: false,
            done: false,
        })
    }
}

/// Whether the player holds this machine or shield, or it works without them.
fn has(tools: &Tools, item: Item) -> bool {
    let you = Owner::You;
    match item.control() {
        Control::Aimed => tools.holds(you) == Some(item),
        Control::Automatic => tools.is_on(you, item),
        Control::Loaded(supply) => {
            let loads = tools.ammo(you, item).map_or(0, |[loads, _]| loads);
            loads > 0 && tools.carries(you, supply) == 0
        }
    }
}

fn gather(supply: Supply) -> &'static [Word] {
    match supply {
        Supply::Stones => &[Word::Say(
            "It is empty. Walk over the stones in your garden to pick them up.",
        )],
        Supply::Potatoes => &[Word::Say(
            "It is empty. Walk over the potatoes in your garden to pick them up.",
        )],
        Supply::Rockets => &[Word::Say(
            "It is empty. Walk over the rockets in your garden to pick them up.",
        )],
    }
}

#[cfg(test)]
mod tests {
    use wars_tools::{Kit, Yard};

    use super::*;

    struct Lawn;

    impl wars_tools::World for Lawn {
        fn ray(&self, _from: Vec3, _to: Vec3) -> Option<Vec3> {
            None
        }
    }

    fn tools() -> Tools {
        let kits = [
            Kit::new([Item::Catapult, Item::Laser, Item::Mirror]),
            Kit::new([]),
        ];
        Tools::with_kits(Owner::BOTH.map(Yard::new), kits, 1)
    }

    #[test]
    fn a_tool_for_the_hand_needs_no_way() {
        let mut lead = Lead::default();
        assert_eq!(lead.choose(Pick::Tool(Tool::PLANE)), Some(Tool::PLANE));
        assert_eq!(lead.tip(&tools(), Vec3::ZERO, 0.0, |at| at), None);
    }

    #[test]
    fn the_arrow_points_at_what_stands_in_the_garden() {
        let tools = tools();
        for item in [Item::Catapult, Item::Laser, Item::Mirror] {
            let mut lead = Lead::default();
            assert_eq!(lead.choose(Pick::Tool(Tool::Item(item))), None);
            let tip = lead
                .tip(&tools, Vec3::ZERO, 0.0, |at| at)
                .expect("it is there");
            assert_eq!(tip.title, item.name());
            assert!(tip.way.expect("an arrow").metres > 0);
        }
    }

    #[test]
    fn a_machine_that_works_by_itself_needs_nobody() {
        let mut tools = tools();
        for item in [Item::Catapult, Item::Laser] {
            tools.make_ready(Owner::You, item);
            let mut lead = Lead::default();
            lead.choose(Pick::Tool(Tool::Item(item)));
            lead.step(&tools);
            assert_eq!(lead.tip(&tools, Vec3::ZERO, 0.0, |at| at), None);
        }
    }

    #[test]
    fn it_leads_to_the_shed_and_then_to_the_front_garden() {
        let mut tools = tools();
        tools.stow([
            [Vec3::new(0.0, 0.0, 19.0); 6],
            [Vec3::new(0.0, 0.0, -19.0); 6],
        ]);
        let mut lead = Lead::default();
        lead.choose(Pick::Tool(Tool::Item(Item::Catapult)));
        let words = |tools: &Tools| lead.tip(tools, Vec3::ZERO, 0.0, |at| at).map(|t| t.words);
        assert_eq!(words(&tools), Some(FETCH));
        let mut you = wars_tools::Person {
            eye: Vec3::new(0.0, 1.6, 18.0),
            ..Default::default()
        };
        you.intent.act = true;
        tools.step(&[you, Default::default()], &[], &Lawn);
        assert_eq!(words(&tools), Some(SET_UP));
    }

    #[test]
    fn it_gives_up_after_a_while() {
        let (tools, mut lead) = (tools(), Lead::default());
        lead.choose(Pick::Tool(Tool::Item(Item::Laser)));
        for _ in 0..(PATIENCE / STEP) as usize - 10 {
            lead.step(&tools);
        }
        assert!(lead.tip(&tools, Vec3::ZERO, 0.0, |at| at).is_some());
        for _ in 0..20 {
            lead.step(&tools);
        }
        assert_eq!(lead.tip(&tools, Vec3::ZERO, 0.0, |at| at), None);
    }

    #[test]
    fn whoever_carries_enough_planks_has_arrived() {
        let (tools, mut lead) = (tools(), Lead::default());
        lead.choose(Pick::Planks);
        lead.step(&tools);
        assert_eq!(lead.tip(&tools, Vec3::ZERO, 0.0, |at| at), None);
    }
}
