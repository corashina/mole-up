//! Puts a fight into the words of the display. It knows nothing about the browser.

use wars_core::Owner;
use wars_rival::Command;
use wars_sim::{Sim, Who};
use wars_tools::{
    Cargo, Item, JobKind, Parcel, Readiness, Refusal as Refused, Supply, Threat as Coming, Tool,
    Tools, Use,
};
use wars_ui::family::{FamilyView, MOST, Member, Order, Task};
use wars_ui::fight::{
    Aim, FightView, HouseView, MAX_ARSENAL, MAX_THREATS, Mood, Named, Prompt, Refusal, Threat,
    ToolState, ToolView,
};
use wars_ui::guide::Way;

use crate::{Fight, Intent};

/// Everything on the screen in one frame of a fight.
#[derive(Clone, Copy, Debug)]
pub struct Display {
    tools: [ToolView; MAX_ARSENAL],
    /// How many of them there are.
    count: usize,
    view: FightView<'static>,
}

impl Display {
    /// `intent` says what the player has in the hand and where they look.
    #[must_use]
    pub fn new(fight: &Fight, intent: &Intent) -> Self {
        let (held, yaw) = (intent.tool, intent.yaw);
        let (tools, sim) = (fight.tools(), fight.sim());
        let you = Owner::You;
        let house = |owner| HouseView {
            destroyed: fight.damage(owner),
            cracking: fight.cracking(owner) as u8,
        };
        let work = tools.work(you).unwrap_or(0.0);
        let aim = match tools.power(you) {
            Some(power) => Aim::Power(power),
            None if held.marks() && tools.holds(you).is_none() => Aim::Mark {
                allowed: tools.can_mark(you),
            },
            None => Aim::Look,
        };
        let feet = sim.person().feet.to_array();
        let threats = most_urgent(tools.threats(you))
            .map(|threat| threat.map(|threat| threat_view(&threat, feet, yaw)));
        let (tools_now, count) = arsenal(fight, held);
        Self {
            tools: tools_now,
            count,
            view: FightView {
                yours: house(you),
                theirs: house(Owner::Neighbour),
                target: fight.win_share(),
                coins: fight.coins(you),
                planks: Some(tools.planks(you) as u8),
                carried: Supply::ALL.map(|supply| tools.carries(you, supply) as u8),
                haul: tools.hauls(you).map(|haul| {
                    let Cargo::Thing(thing) = haul.cargo;
                    named(sim, thing)
                }),
                tools: &[],
                aim,
                prompt: match fight.opens_door() {
                    Some(true) => Some((Prompt::OpenDoor, 0.0)),
                    Some(false) => Some((Prompt::CloseDoor, 0.0)),
                    None => tools.offer(you).map(|offer| (prompt(sim, offer), work)),
                },
                threats,
                family: family(fight, intent),
                down_s: sim.down(you),
                cue: tools.cue(you),
                leads_to: None,
                mood: mood(tools),
            },
        }
    }

    #[must_use]
    pub fn view(&self) -> FightView<'_> {
        FightView {
            tools: &self.tools[..self.count],
            ..self.view
        }
    }
}

/// What support tools do to the player now.
fn mood(tools: &Tools) -> Option<Mood> {
    let you = Owner::You;
    if tools.dances(you) {
        return Some(Mood::Dances);
    }
    if tools.hidden(you) {
        return Some(Mood::Hidden);
    }
    let quick = tools.fed(you);
    (quick > 0.0).then_some(Mood::Quick(quick))
}

/// Everything that the player has with them, and how many things that are.
fn arsenal(fight: &Fight, held: Tool) -> ([ToolView; MAX_ARSENAL], usize) {
    let (tools, you) = (fight.tools(), Owner::You);
    let rocks = ToolView {
        in_use: held == Tool::Rocks && tools.holds(you).is_none(),
        ..ToolView::new(Tool::Rocks)
    };
    let mut all = [rocks; MAX_ARSENAL];
    let mut count = 1;
    for item in tools.kit(you).items() {
        all[count] = tool_view(fight, held, item);
        count += 1;
    }
    (all, count)
}

fn tool_view(fight: &Fight, held: Tool, item: Item) -> ToolView {
    let (tools, you) = (fight.tools(), Owner::You);
    ToolView {
        tool: Tool::Item(item),
        state: match tools.readiness(you, item) {
            Readiness::Ready => ToolState::Ready,
            Readiness::Waiting(left) => ToolState::Waiting { left },
            Readiness::OnItsWay(seconds) => ToolState::OnItsWay { seconds },
            Readiness::Broken => ToolState::Broken,
            Readiness::Empty => ToolState::Empty,
            Readiness::Off => ToolState::Off,
        },
        in_use: match tools.holds(you) {
            Some(machine) => machine == item,
            None => held == Tool::Item(item),
        },
        price: tools.price(you, item),
        ammo: tools.ammo(you, item).map(|two| two.map(|n| n as u8)),
    }
}

/// Everybody of the family who has come along.
fn family(fight: &Fight, intent: &Intent) -> FamilyView {
    let mut members = [None; MOST];
    for (place, one) in members.iter_mut().zip(fight.family().states()) {
        *place = Some(Member {
            who: one.who,
            task: match one.command {
                _ if one.down => Task::Down,
                None => Task::Waits,
                Some(command) if one.idle => Task::Done(order(command)),
                Some(command) => Task::Does(order(command)),
            },
        });
    }
    let asks = members[0].and_then(|_| fight.order(intent));
    FamilyView {
        members,
        order: asks.map(order),
    }
}

fn order(command: Command) -> Order {
    match command {
        Command::Attack { tool, .. } => Order::Attack(tool),
        Command::Pester => Order::Pester,
        Command::Machines => Order::Machines,
        Command::Repair => Order::Repair,
    }
}

/// What people call a thing from a house, and its weight in kilograms.
fn named(sim: &Sim, thing: Parcel) -> Named {
    let known = sim.furniture().nth(thing.object.into());
    Named {
        name: known.map_or("thing", |one| one.name),
        kilograms: thing.kilograms,
    }
}

fn prompt(sim: &Sim, offer: Use) -> Prompt {
    match offer {
        Use::TakeHold(item) => Prompt::HoldMachine(item),
        Use::Load(item) => Prompt::Load(item),
        Use::SwitchOn(item) => Prompt::SwitchOn(item),
        Use::LetGo(item) if item.way() == wars_tools::Way::Shield => Prompt::PutDown,
        Use::LetGo(_) => Prompt::LetGo,
        Use::TakePlanks => Prompt::TakePlanks,
        Use::TakeUp(item) => Prompt::TakeUp(item),
        Use::Cook(does) => Prompt::Cook(does),
        Use::Take(thing) => Prompt::Take(named(sim, thing)),
        Use::Put(item) => Prompt::PutInto(item),
        Use::PutDown => Prompt::DropOrThrow,
        Use::Repair(job) => match job.kind {
            JobKind::Hole => Prompt::NailPlanks,
            JobKind::Cracking => Prompt::HoldUpRoom,
            JobKind::Machine => Prompt::Repair,
        },
    }
}

/// Animals that have arrived stay for a while, in seconds. A stone that lands sooner than this is
/// more urgent.
const STAY: f32 = 4.0;

/// The lowest one is on the screen.
fn urgency(threat: &Coming) -> f32 {
    if threat.left > 0.0 { threat.left } else { STAY }
}

/// The attacks to show, the most urgent one first. Many of one kind, such as tennis balls, count as
/// one.
fn most_urgent(coming: impl Iterator<Item = Coming>) -> [Option<Coming>; MAX_THREATS] {
    let mut coming: Vec<Coming> = coming.collect();
    coming.sort_by(|a, b| urgency(a).total_cmp(&urgency(b)));
    let mut shown: [Option<Coming>; MAX_THREATS] = [None; MAX_THREATS];
    for threat in coming {
        if shown
            .iter()
            .flatten()
            .any(|known| known.item == threat.item)
        {
            continue;
        }
        match shown.iter_mut().find(|place| place.is_none()) {
            Some(place) => *place = Some(threat),
            None => break,
        }
    }
    shown
}

fn threat_view(threat: &Coming, you: [f32; 3], yaw: f32) -> Threat {
    let at = threat.at.to_array();
    Threat {
        attack: threat.item,
        way: Way::new(you, at, yaw),
        on_you: (at[0] - you[0]).hypot(at[2] - you[2]) < threat.radius,
        seconds: threat.left,
    }
}

/// Coins for a block at the right moment.
#[must_use]
pub fn praise(events: &[wars_tools::Event]) -> Option<u32> {
    events.iter().find_map(|event| match *event {
        wars_tools::Event::Blocked {
            owner: Owner::You,
            coins,
            perfect: true,
            ..
        } => Some(coins),
        _ => None,
    })
}

/// How long the player has paint in the eyes, if somebody has just hit them with it.
#[must_use]
pub fn paint(events: &[wars_tools::Event]) -> Option<f32> {
    events.iter().find_map(|event| match *event {
        wars_tools::Event::Painted {
            who: Who::You,
            seconds,
            ..
        } => Some(seconds),
        _ => None,
    })
}

/// Why the player's last press did nothing, if that is news.
#[must_use]
pub fn refusal(events: &[wars_tools::Event]) -> Option<Refusal> {
    events.iter().find_map(|event| match *event {
        wars_tools::Event::Refused {
            owner: Owner::You,
            why,
        } => Some(match why {
            Refused::Loading => Refusal::StillLoading,
            Refused::TooFewCoins => Refusal::NotEnoughCoins,
            Refused::NothingToMark => Refusal::CannotMarkThere,
            Refused::PlaneOnItsWay => Refusal::PlaneOnItsWay,
            Refused::NoPlanks => Refusal::NoPlanks,
            Refused::NothingToLoad(item) => Refusal::NothingToLoad(item),
            Refused::TooBig(item) => Refusal::TooBig(item),
            Refused::Full(item) => Refusal::Full(item),
            Refused::LineBusy => Refusal::LineBusy,
            Refused::NothingToSuck => Refusal::NothingToSuck,
            Refused::NoMetal => Refusal::NoMetal,
            Refused::AnimalsOut => Refusal::AnimalsOut,
            Refused::AnimalsRest => Refusal::AnimalsRest,
            Refused::NoWood => Refusal::NoWood,
            Refused::NoRoom => Refusal::NoRoom,
            Refused::Raw => Refusal::Raw,
            Refused::NotHeard => Refusal::NotHeard,
        }),
        _ => None,
    })
}
