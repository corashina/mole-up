//! What the display shows during a fight between the two neighbours, and working out when it has
//! to change.
//!
//! The game fills in a [`FightView`] every frame. [`FightValues`] rounds it to what a player could
//! see, so the page is only touched when something visible changed.

use wars_tools::Item;
pub use wars_tools::{Supply, Tool};

use crate::controls::GameAction;
use crate::family::FamilyView;
use crate::guide::Way;

/// Places for what the hand holds, and for what the player calls. Both have number keys.
pub const HAND_PLACES: usize = GameAction::TOOLS.len();
/// See [`HAND_PLACES`].
pub const CALL_PLACES: usize = GameAction::TOOLS.len();
/// Places for what stands in the garden: machines and shields.
pub const GARDEN_PLACES: usize = wars_tools::MACHINES + wars_tools::SHIELDS;
/// Tools that a player can have in a fight. Free play has more than there are keys.
pub const MAX_ARSENAL: usize = wars_tools::MOST_ITEMS;
/// Steps that a wait, a throw or a piece of work is shown in.
pub const STEPS: u8 = 32;
/// Coins that come in within this time add up to one number on the screen.
const EARNINGS_MS: f64 = 1600.0;
/// From this part of the damage that ends the fight, a house is in serious trouble.
const TROUBLE: f32 = 0.75;
/// Attacks that show at once. More than this nobody can run from.
pub const MAX_THREATS: usize = 3;

/// What a tool is doing.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ToolState {
    /// It can be used now.
    Ready,
    /// It loads or cools.
    Waiting {
        /// Part of the wait that is left, 0 to 1.
        left: f32,
    },
    /// Somebody was called and is on the way.
    OnItsWay {
        /// Seconds until it hits.
        seconds: f32,
    },
    /// It has to be repaired first.
    Broken,
    /// Nothing is in it that it could shoot.
    Empty,
    /// It works by itself, but nobody has switched it on.
    Off,
}

/// One tool of the player.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ToolView {
    /// Which one.
    pub tool: Tool,
    /// What it is doing.
    pub state: ToolState,
    /// Whether the player has it in the hand, or holds on to the machine.
    pub in_use: bool,
    /// Coins for each use, or 0.
    pub price: u32,
    /// What is in a machine that the player loads, and how much fits.
    pub ammo: Option<[u8; 2]>,
}

impl ToolView {
    /// A tool that lies ready and costs nothing.
    pub const fn new(tool: Tool) -> Self {
        Self {
            tool,
            state: ToolState::Ready,
            in_use: false,
            price: 0,
            ammo: None,
        }
    }
}

/// Where a tool stands on the display, by how the player uses it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Place {
    /// The hand throws or holds it.
    Hand,
    /// Somebody else comes when the player points at a place.
    Call,
    /// It stands in the garden, and the player walks up to it.
    Garden,
}

impl From<Tool> for Place {
    fn from(tool: Tool) -> Self {
        match tool {
            Tool::Rocks => Self::Hand,
            Tool::Item(item) if item.held().is_none() => Self::Garden,
            _ if tool.marks() => Self::Call,
            Tool::Item(_) => Self::Hand,
        }
    }
}

/// How one of the houses is doing.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct HouseView {
    /// Part that has fallen, 0 to 1.
    pub destroyed: f32,
    /// Rooms that crack now and fall soon.
    pub cracking: u8,
}

/// What the middle of the screen has to show.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub enum Aim {
    /// Only where the player looks.
    #[default]
    Look,
    /// The button is held: power from 0 to 1.
    Power(f32),
    /// Picking a place for a call.
    Mark {
        /// Whether the place in the middle of the screen will do.
        allowed: bool,
    },
}

/// Something from the player's own house.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Named {
    /// In lower case, such as "fridge".
    pub name: &'static str,
    /// How heavy it is.
    pub kilograms: u8,
}

/// What the use key does here.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[expect(missing_docs, reason = "the names say it all")]
pub enum Prompt {
    HoldMachine(Item),
    Load(Item),
    SwitchOn(Item),
    LetGo,
    /// A shield, in front of the player.
    PutDown,
    Repair,
    NailPlanks,
    HoldUpRoom,
    TakePlanks,
    /// Something large that the player carries in both arms from then on.
    Take(Named),
    /// Holds the machine that shoots it.
    PutInto(Item),
    /// The fire button throws it instead.
    DropOrThrow,
    OpenDoor,
    CloseDoor,
}

impl Prompt {
    /// Whether the key has to stay down until the work is done.
    pub fn is_held(self) -> bool {
        match self {
            Self::Repair | Self::NailPlanks | Self::HoldUpRoom => true,
            Self::HoldMachine(_)
            | Self::Load(_)
            | Self::SwitchOn(_)
            | Self::LetGo
            | Self::PutDown
            | Self::TakePlanks
            | Self::Take(_)
            | Self::PutInto(_)
            | Self::DropOrThrow
            | Self::OpenDoor
            | Self::CloseDoor => false,
        }
    }
}

/// An attack on its way.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Threat {
    /// The tool that it comes from.
    pub attack: Item,
    /// Where it lands, seen from the player. See [`Way::new`].
    pub way: Way,
    /// Whether it hits the player who stays here.
    pub on_you: bool,
    /// Seconds until it hits.
    pub seconds: f32,
}

/// Why nothing happened. For [`Ui::refuse`](crate::dom::Ui).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[expect(missing_docs, reason = "the names say it all")]
pub enum Refusal {
    NotEnoughCoins,
    StillLoading,
    Broken,
    CannotMarkThere,
    NoPlanks,
    /// Holds the machine that needs something.
    NothingToLoad(Item),
    /// Hold the machine that does not take what the player carries.
    TooBig(Item),
    Full(Item),
    PlaneOnItsWay,
    LineBusy,
    NothingToSuck,
    NoMetal,
    AnimalsOut,
    AnimalsRest,
    NoWood,
    /// The family finds nothing to do where the player looks.
    NothingForFamily,
}

/// Everything the display needs to know about this frame.
#[derive(Debug, Clone, Copy)]
pub struct FightView<'a> {
    /// The player's house.
    pub yours: HouseView,
    /// The neighbour's house.
    pub theirs: HouseView,
    /// Part of a house that has to fall to end the fight, 0 to 1.
    pub target: f32,
    /// The player's coins.
    pub coins: u32,
    /// Planks that the player carries. `None` hides them.
    pub planks: Option<u8>,
    /// Things for the machines that the player carries, by [`Supply::index`].
    pub carried: [u8; 3],
    /// What the player carries in both arms.
    pub haul: Option<Named>,
    /// The player's tools in a fixed order, at most [`MAX_ARSENAL`].
    pub tools: &'a [ToolView],
    /// What the middle of the screen shows.
    pub aim: Aim,
    /// What the use key does here, and the part that is done, 0 to 1.
    pub prompt: Option<(Prompt, f32)>,
    /// The attacks on the player's side, the most urgent one first.
    pub threats: [Option<Threat>; MAX_THREATS],
    /// Who has come along, and what they do.
    pub family: FamilyView,
    /// Seconds until the player is up again, or 0.
    pub down_s: f32,
}

impl Default for FightView<'_> {
    /// Two whole houses and nothing to fight with.
    fn default() -> Self {
        Self {
            yours: HouseView::default(),
            theirs: HouseView::default(),
            target: 0.7,
            coins: 0,
            planks: None,
            carried: [0; 3],
            haul: None,
            tools: &[],
            aim: Aim::Look,
            prompt: None,
            threats: [None; MAX_THREATS],
            family: FamilyView::default(),
            down_s: 0.0,
        }
    }
}

/// News about a house, besides how much of it is down.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Condition {
    /// Nothing that the player has to know.
    Quiet,
    /// The fight is nearly over.
    Trouble,
    /// This house has lost.
    Lost,
    /// Rooms are about to fall. Holds how many.
    Cracking(u8),
}

/// A [`HouseView`] rounded to what the player can see.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HouseValues {
    /// Fallen part, 0 to 100.
    pub destroyed_percent: u8,
    /// How much it can still take, from 100 to 0, where it has lost.
    pub left_percent: u8,
    /// How it is doing.
    pub condition: Condition,
}

impl HouseValues {
    fn new(house: HouseView, target: f32) -> Self {
        let destroyed_percent = percent(house.destroyed);
        // Compared as whole percents, so that the bar is empty exactly when the number is there.
        let goal = percent(target).max(1);
        let gone = (f32::from(destroyed_percent) / f32::from(goal)).min(1.0);
        Self {
            destroyed_percent,
            left_percent: 100 - percent(gone),
            condition: match house.cracking {
                _ if gone >= 1.0 => Condition::Lost,
                rooms @ 1.. => Condition::Cracking(rooms),
                0 if gone < TROUBLE => Condition::Quiet,
                0 => Condition::Trouble,
            },
        }
    }
}

/// A [`ToolState`] rounded to what the player can see.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[expect(
    missing_docs,
    reason = "same as `ToolState`, in whole steps and seconds"
)]
pub enum Readiness {
    Ready,
    /// Holds 1 to [`STEPS`].
    Waiting(u8),
    /// Holds whole seconds.
    OnItsWay(u8),
    Broken,
    Empty,
    Off,
}

/// A [`ToolView`] rounded to what the player can see.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ToolValues {
    /// Which tool.
    pub tool: Tool,
    /// What it is doing.
    pub readiness: Readiness,
    /// Whether it is in the hand.
    pub in_use: bool,
    /// The number of the key that takes it, counted from 0.
    pub key: Option<usize>,
    /// Coins for each use, or 0.
    pub price: u32,
    /// The player can't pay for it now.
    pub too_expensive: bool,
    /// What is in it, and how much fits.
    pub ammo: Option<[u8; 2]>,
}

impl ToolValues {
    fn new(tool: &ToolView, key: Option<usize>, coins: u32) -> Self {
        Self {
            tool: tool.tool,
            readiness: tool.state.into(),
            in_use: tool.in_use,
            key,
            price: tool.price,
            too_expensive: tool.price > coins,
            ammo: tool.ammo,
        }
    }
}

/// Everything that the player has with them, in the order of the number keys: what the hand holds,
/// then the calls. Machines and shields have no key, and neither has anything after the last key.
/// The game hands out the keys the same way, see `Kit::carried`.
pub fn arsenal(view: &FightView<'_>) -> impl Iterator<Item = ToolValues> {
    let (tools, coins) = (view.tools, view.coins);
    let of = move |place| {
        let tools = tools.iter();
        tools.filter(move |tool| Place::from(tool.tool) == place)
    };
    let mut keys = 0..GameAction::TOOLS.len();
    let keyed = of(Place::Hand).chain(of(Place::Call));
    keyed
        .map(move |tool| (tool, keys.next()))
        .chain(of(Place::Garden).map(|tool| (tool, None)))
        .map(move |(tool, key)| ToolValues::new(tool, key, coins))
}

/// The tools on the display. Each kind has places of its own.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[expect(missing_docs, reason = "see `Place`")]
pub struct Tools {
    pub hand: [Option<ToolValues>; HAND_PLACES],
    pub calls: [Option<ToolValues>; CALL_PLACES],
    pub garden: [Option<ToolValues>; GARDEN_PLACES],
}

impl Tools {
    fn new(view: &FightView<'_>) -> Self {
        // What has no key is only in the arsenal, unless the player has just taken it from there.
        let shown = |place, tool: &ToolValues| {
            Place::from(tool.tool) == place
                && (place == Place::Garden || tool.key.is_some() || tool.in_use)
        };
        fn fill<const N: usize>(
            tools: impl Iterator<Item = ToolValues>,
        ) -> [Option<ToolValues>; N] {
            let mut places = [None; N];
            for (place, tool) in places.iter_mut().zip(tools) {
                *place = Some(tool);
            }
            places
        }
        let of = |place| arsenal(view).filter(move |tool| shown(place, tool));
        Self {
            hand: fill(of(Place::Hand)),
            calls: fill(of(Place::Call)),
            garden: fill(of(Place::Garden)),
        }
    }

    /// What the player has in the hand, or the machine that they hold on to.
    pub fn in_use(&self) -> Option<Tool> {
        let all = self.hand.iter().chain(&self.calls).chain(&self.garden);
        let mut used = all.flatten().filter(|tool| tool.in_use);
        used.next().map(|tool| tool.tool)
    }
}

/// What the card of the phone says.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PhoneLine {
    /// Holds how many coins are missing.
    CoinsMissing(u32),
    /// Look at the other side of the fence first.
    PointAtTheirSide,
    /// Click now.
    ReadyToCall,
    /// Holds whole seconds until the piano lands.
    OnItsWay(u8),
    /// The line is busy.
    Wait,
}

/// The card of the phone, for as long as the phone is in the hand.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PhoneValues {
    /// Who is called.
    pub item: Item,
    /// Coins for the call.
    pub price: u32,
    /// What to do now.
    pub line: PhoneLine,
}

/// An [`Aim`] in whole steps.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[expect(missing_docs, reason = "same as `Aim`, in whole steps")]
pub enum AimValue {
    Look,
    /// Holds 0 to [`STEPS`].
    Power(u8),
    Mark {
        allowed: bool,
    },
}

/// A [`Threat`] in whole seconds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[expect(missing_docs, reason = "same as `Threat`, in whole seconds")]
pub struct ThreatValues {
    pub attack: Item,
    pub degrees: i16,
    pub on_you: bool,
    pub seconds: u8,
}

/// A [`FightView`] rounded to what the player can see.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[expect(missing_docs, reason = "same as `FightView`")]
pub struct FightValues {
    pub yours: HouseValues,
    pub theirs: HouseValues,
    /// Part that has to fall, 0 to 100.
    pub target_percent: u8,
    pub coins: u32,
    pub planks: Option<u8>,
    pub carried: [u8; 3],
    pub tools: Tools,
    pub phone: Option<PhoneValues>,
    pub aim: AimValue,
    /// Holds the part that is done, 0 to [`STEPS`].
    pub prompt: Option<(Prompt, u8)>,
    pub threats: [Option<ThreatValues>; MAX_THREATS],
    pub family: FamilyView,
    /// Whole seconds on the ground, or 0.
    pub down_s: u8,
    /// Why the last thing the player tried did nothing.
    pub refusal: Option<Refusal>,
}

impl FightValues {
    /// Rounds a view.
    pub fn new(view: &FightView<'_>, refusal: Option<Refusal>) -> Self {
        let down_s = whole_seconds(view.down_s);
        let call = |tool: &ToolView| match tool.tool {
            Tool::Item(item) if tool.in_use && tool.tool.is_phone() => Some(PhoneValues {
                item,
                price: tool.price,
                line: phone_line(
                    tool.state.into(),
                    tool.price.saturating_sub(view.coins),
                    view.aim,
                ),
            }),
            _ => None,
        };
        // On the ground there is nothing to aim or to use.
        let phone = view.tools.iter().find_map(call).filter(|_| down_s == 0);
        Self {
            yours: HouseValues::new(view.yours, view.target),
            theirs: HouseValues::new(view.theirs, view.target),
            target_percent: percent(view.target),
            coins: view.coins,
            planks: view.planks,
            carried: view.carried,
            tools: Tools::new(view),
            phone,
            aim: match view.aim {
                _ if down_s > 0 => AimValue::Look,
                Aim::Look => AimValue::Look,
                Aim::Power(power) => AimValue::Power(steps(power)),
                Aim::Mark { allowed } => AimValue::Mark { allowed },
            },
            prompt: view
                .prompt
                .filter(|_| down_s == 0)
                .map(|(prompt, done)| (prompt, steps(done))),
            threats: view.threats.map(|threat| {
                threat.map(|threat| ThreatValues {
                    attack: threat.attack,
                    degrees: threat.way.degrees,
                    on_you: threat.on_you,
                    seconds: whole_seconds(threat.seconds),
                })
            }),
            // On the ground the player asks for nothing.
            family: FamilyView {
                order: view.family.order.filter(|_| down_s == 0),
                ..view.family
            },
            down_s,
            // The card of the phone says it already, and how many are missing.
            refusal: refusal
                .filter(|why| !(*why == Refusal::NotEnoughCoins && phone_counts_coins(phone))),
        }
    }
}

fn phone_counts_coins(phone: Option<PhoneValues>) -> bool {
    phone.is_some_and(|phone| matches!(phone.line, PhoneLine::CoinsMissing(_)))
}

fn phone_line(readiness: Readiness, missing: u32, aim: Aim) -> PhoneLine {
    match readiness {
        Readiness::OnItsWay(seconds) => PhoneLine::OnItsWay(seconds),
        Readiness::Waiting(_) | Readiness::Broken | Readiness::Empty | Readiness::Off => {
            PhoneLine::Wait
        }
        Readiness::Ready if missing > 0 => PhoneLine::CoinsMissing(missing),
        Readiness::Ready if aim == (Aim::Mark { allowed: true }) => PhoneLine::ReadyToCall,
        Readiness::Ready => PhoneLine::PointAtTheirSide,
    }
}

impl From<ToolState> for Readiness {
    fn from(state: ToolState) -> Self {
        match state {
            ToolState::Ready => Self::Ready,
            // Rounded up, so it only looks ready when it is.
            ToolState::Waiting { left } => {
                match (left.clamp(0.0, 1.0) * f32::from(STEPS)).ceil() as u8 {
                    0 => Self::Ready,
                    left => Self::Waiting(left),
                }
            }
            ToolState::OnItsWay { seconds } => Self::OnItsWay(whole_seconds(seconds)),
            ToolState::Broken => Self::Broken,
            ToolState::Empty => Self::Empty,
            ToolState::Off => Self::Off,
        }
    }
}

/// Adds up coins that come in shortly after each other, for one "+25" instead of ten small ones.
#[derive(Debug, Clone, Copy, Default)]
pub struct Earnings {
    coins: Option<u32>,
    change: i64,
    until_ms: f64,
}

impl Earnings {
    /// Takes the coins of this frame and gives the change to show, or 0.
    pub fn update(&mut self, coins: u32, now_ms: f64) -> i64 {
        let change = i64::from(coins) - i64::from(self.coins.replace(coins).unwrap_or(coins));
        if now_ms >= self.until_ms {
            self.change = 0;
        }
        if change != 0 {
            // Paying is news of its own. It must not hide in what just came in.
            let same_kind = change.signum() == self.change.signum();
            self.change = change + if same_kind { self.change } else { 0 };
            self.until_ms = now_ms + EARNINGS_MS;
        }
        self.change
    }
}

/// Whole percent, rounded down so a win never shows too early. The tiny extra makes 0.7 read as
/// 70, which a float would otherwise miss.
pub fn percent(part: f32) -> u8 {
    (part.clamp(0.0, 1.0) * 100.0 + 1e-3) as u8
}

/// Rounded up, so that 0 means now.
fn whole_seconds(seconds: f32) -> u8 {
    seconds.max(0.0).ceil() as u8
}

fn steps(part: f32) -> u8 {
    (part.clamp(0.0, 1.0) * f32::from(STEPS)).round() as u8
}

#[cfg(test)]
mod tests {
    use super::*;

    const PLANE: ToolView = ToolView {
        tool: Tool::PLANE,
        state: ToolState::Ready,
        in_use: true,
        price: 60,
        ammo: None,
    };

    fn values(view: FightView<'_>) -> FightValues {
        FightValues::new(&view, None)
    }

    fn house(destroyed: f32, cracking: u8) -> HouseValues {
        let view = HouseView {
            destroyed,
            cracking,
        };
        HouseValues::new(view, 0.7)
    }

    fn phone(state: ToolState, coins: u32, aim: Aim) -> PhoneLine {
        let view = FightView {
            tools: &[ToolView { state, ..PLANE }],
            coins,
            aim,
            ..FightView::default()
        };
        values(view).phone.unwrap().line
    }

    #[test]
    fn change_too_small_to_see_is_no_change() {
        let view = |more: f32| FightView {
            yours: HouseView {
                destroyed: 0.303 + more,
                cracking: 0,
            },
            aim: Aim::Power(0.5 + more),
            down_s: 1.5 + more,
            ..FightView::default()
        };
        assert_eq!(values(view(0.0)), values(view(0.001)));
    }

    #[test]
    fn bar_is_empty_exactly_when_the_house_has_lost() {
        assert_eq!(house(0.0, 0).left_percent, 100);
        let nearly = house(0.699, 0);
        assert_eq!((nearly.destroyed_percent, nearly.left_percent), (69, 2));
        assert_eq!(nearly.condition, Condition::Trouble);
        let lost = house(0.7, 0);
        assert_eq!((lost.destroyed_percent, lost.left_percent), (70, 0));
        assert_eq!(lost.condition, Condition::Lost);
    }

    #[test]
    fn cracking_room_is_the_news_until_the_house_has_lost() {
        assert_eq!(house(0.0, 0).condition, Condition::Quiet);
        assert_eq!(house(0.0, 2).condition, Condition::Cracking(2));
        assert_eq!(house(0.4, 0).condition, Condition::Quiet);
        assert_eq!(house(0.8, 1).condition, Condition::Lost);
    }

    #[test]
    fn nonsense_numbers_show_as_nothing() {
        assert_eq!(house(f32::NAN, 0).destroyed_percent, 0);
        let no_target = FightView {
            target: 0.0,
            ..FightView::default()
        };
        assert_eq!(values(no_target).yours.left_percent, 100);
    }

    #[test]
    fn tool_only_looks_ready_when_it_is() {
        let readiness = |left| Readiness::from(ToolState::Waiting { left });
        assert_eq!(readiness(0.001), Readiness::Waiting(1));
        assert_eq!(readiness(0.0), Readiness::Ready);
        assert_eq!(readiness(1.0), Readiness::Waiting(STEPS));
    }

    fn shown(places: &[Option<ToolValues>]) -> Vec<(Tool, Option<usize>)> {
        let tools = places.iter().flatten();
        tools.map(|tool| (tool.tool, tool.key)).collect()
    }

    #[test]
    fn hand_calls_and_garden_have_places_of_their_own() {
        let items = [Item::Catapult, Item::Plane, Item::Gnomes, Item::Dog];
        let items = items.map(|item| ToolView::new(Tool::Item(item)));
        let tools = [&[ToolView::new(Tool::Rocks)], &items[..]].concat();
        let view = FightView {
            tools: &tools,
            ..FightView::default()
        };
        let Tools {
            hand,
            calls,
            garden,
        } = values(view).tools;
        let item = |item, key| (Tool::Item(item), key);
        let gnomes = item(Item::Gnomes, Some(1));
        assert_eq!(shown(&hand), [(Tool::Rocks, Some(0)), gnomes]);
        let calls_now = [item(Item::Plane, Some(2)), item(Item::Dog, Some(3))];
        assert_eq!(shown(&calls), calls_now);
        assert_eq!(shown(&garden), [item(Item::Catapult, None)]);
    }

    #[test]
    fn what_has_no_key_shows_only_in_the_hand() {
        let mut tools = vec![ToolView::new(Tool::Rocks)];
        tools.extend(
            Item::ALL
                .iter()
                .map(|&item| ToolView::new(Tool::Item(item))),
        );
        let bees = tools.len() - 1;
        assert_eq!(tools[bees].tool, Tool::Item(Item::Bees));
        let calls = |tools: &[ToolView]| {
            let view = FightView {
                tools,
                ..FightView::default()
            };
            assert_eq!(arsenal(&view).count(), MAX_ARSENAL);
            shown(&values(view).tools.calls)
        };
        let before = calls(&tools);
        assert!(before.iter().all(|(_, key)| key.is_some()));
        tools[bees].in_use = true;
        let after = calls(&tools);
        assert_eq!(after.len(), before.len() + 1);
        assert_eq!(after.last(), Some(&(Tool::Item(Item::Bees), None)));
    }

    #[test]
    fn phone_says_what_to_do_next() {
        let there = Aim::Mark { allowed: true };
        let not_there = Aim::Mark { allowed: false };
        let ready = ToolState::Ready;
        assert_eq!(phone(ready, 45, there), PhoneLine::CoinsMissing(15));
        assert_eq!(phone(ready, 60, not_there), PhoneLine::PointAtTheirSide);
        assert_eq!(phone(ready, 60, there), PhoneLine::ReadyToCall);
        let called = ToolState::OnItsWay { seconds: 6.2 };
        assert_eq!(phone(called, 0, not_there), PhoneLine::OnItsWay(7));
    }

    #[test]
    fn missing_coins_are_told_once() {
        let refused = |in_use| {
            let view = FightView {
                tools: &[ToolView { in_use, ..PLANE }],
                ..FightView::default()
            };
            FightValues::new(&view, Some(Refusal::NotEnoughCoins)).refusal
        };
        assert_eq!(refused(true), None);
        assert_eq!(refused(false), Some(Refusal::NotEnoughCoins));
    }

    #[test]
    fn phone_stays_away_until_it_is_in_the_hand() {
        let put_away = FightView {
            tools: &[ToolView {
                in_use: false,
                ..PLANE
            }],
            ..FightView::default()
        };
        assert_eq!(values(put_away).phone, None);
    }

    #[test]
    fn on_the_ground_there_is_nothing_to_aim_or_use() {
        let view = FightView {
            tools: &[PLANE],
            aim: Aim::Power(0.5),
            prompt: Some((Prompt::NailPlanks, 0.5)),
            down_s: 0.1,
            ..FightView::default()
        };
        let values = values(view);
        assert_eq!(values.down_s, 1);
        assert_eq!(
            (values.aim, values.prompt, values.phone),
            (AimValue::Look, None, None)
        );
    }

    #[test]
    fn coins_in_quick_succession_add_up() {
        let mut earnings = Earnings::default();
        assert_eq!(earnings.update(50, 0.0), 0);
        assert_eq!(earnings.update(55, 100.0), 5);
        assert_eq!(earnings.update(62, 900.0), 12);
        assert_eq!(earnings.update(62, 2400.0), 12);
        assert_eq!(earnings.update(62, 2600.0), 0);
        assert_eq!(earnings.update(63, 2700.0), 1);
    }

    #[test]
    fn paying_does_not_hide_in_the_earnings() {
        let mut earnings = Earnings::default();
        earnings.update(50, 0.0);
        earnings.update(65, 100.0);
        assert_eq!(earnings.update(5, 200.0), -60);
        assert_eq!(earnings.update(8, 300.0), 3);
    }
}
