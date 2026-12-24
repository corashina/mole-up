//! Puts a fight into the words of the display. It knows nothing about the browser.

use wars_core::Owner;
use wars_levels::Neighbour;
use wars_sim::Sim;
use wars_tools::{
    Cargo, Item, JobKind, Parcel, Readiness, Refusal as Refused, Spot, Supply, Threat as Coming,
    Tool, Use,
};
use wars_ui::fight::{
    Aim, FightView, HouseView, MAX_ARSENAL, MAX_THREATS, Named, Prompt, Refusal, Threat, ToolState,
    ToolView,
};
use wars_ui::guide::Way;
use wars_ui::opening::{OpeningView, SceneLine};

use crate::opening::Line;
use crate::{Fight, Playing};

/// Everything on the screen in one frame of a fight.
#[derive(Clone, Copy, Debug)]
pub struct Display {
    tools: [ToolView; MAX_ARSENAL],
    /// How many of them there are.
    count: usize,
    view: FightView<'static>,
}

impl Display {
    /// `held` is what the player has in the hand, and `yaw` is where they look.
    #[must_use]
    pub fn new(fight: &Fight, held: Tool, yaw: f32) -> Self {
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
                haul: tools.hauls(you).and_then(|haul| match haul.cargo {
                    Cargo::Thing(thing) => Some(named(sim, thing)),
                    // The words for the use key say it.
                    Cargo::Machine(_) => None,
                }),
                tools: &[],
                aim,
                prompt: match fight.opens_door() {
                    Some(true) => Some((Prompt::OpenDoor, 0.0)),
                    Some(false) => Some((Prompt::CloseDoor, 0.0)),
                    None => tools.offer(you).map(|offer| (prompt(sim, offer), work)),
                },
                threats,
                down_s: sim.down(you),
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
            Readiness::Stowed => ToolState::Stowed,
        },
        in_use: match tools.holds(you) {
            Some(machine) => machine == item,
            None => held == Tool::Item(item),
        },
        price: tools.price(you, item),
        ammo: tools.ammo(you, item).map(|two| two.map(|n| n as u8)),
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
        Use::Carry(item) => Prompt::CarryOut(item),
        Use::SetUp(_, spot) => match spot {
            Spot::Ready => Prompt::SetUp,
            Spot::Crowded => Prompt::NoRoom,
            Spot::Turned => Prompt::TurnAround,
            Spot::Away => Prompt::TooFarBack,
        },
        Use::LetGo(item) if item.way() == wars_tools::Way::Shield => Prompt::PutDown,
        Use::LetGo(_) => Prompt::LetGo,
        Use::TakePlanks => Prompt::TakePlanks,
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

/// What shows before the first attack. `who` is the neighbour.
#[must_use]
pub fn before_fight<'a>(playing: &Playing, who: Option<&'a Neighbour>) -> OpeningView<'a> {
    let waiting = playing.fight.tools().stowed(Owner::You).count();
    if playing.in_scene() {
        return OpeningView::Scene(playing.line().and_then(|line| {
            Some(match line {
                Line::Street => SceneLine::Street,
                Line::Quarrel => who.map(|who| SceneLine::Quarrel {
                    who: &who.who,
                    says: &who.quarrel,
                })?,
                Line::War => SceneLine::War {
                    machines: waiting > 0,
                },
            })
        }));
    }
    match playing.fight.truce() {
        Some(left) => OpeningView::GettingReady {
            seconds: left.ceil() as u32,
            waiting,
        },
        None if playing.begins() && playing.fight.winner().is_none() => OpeningView::Begins,
        None => OpeningView::Nothing,
    }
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
            Refused::NoRoomThere => Refusal::NoRoomThere,
            Refused::FacesAway => Refusal::FacesAway,
        }),
        _ => None,
    })
}

#[cfg(test)]
mod tests {
    use wars_tools::Item;

    use super::*;

    fn threat(item: Item, left: f32) -> Coming {
        Coming {
            id: 1,
            item,
            at: wars_tools::Vec3::ZERO,
            radius: 1.0,
            left,
        }
    }

    #[test]
    fn each_kind_of_attack_shows_once_and_the_next_one_first() {
        let coming = [
            threat(Item::Plane, 5.0),
            threat(Item::TennisMachine, 1.4),
            threat(Item::TennisMachine, 0.6),
            threat(Item::Catapult, 1.0),
            threat(Item::Bees, 0.0),
        ];
        let shown = most_urgent(coming.into_iter()).map(|one| one.map(|one| (one.item, one.left)));
        let expected = [
            (Item::TennisMachine, 0.6),
            (Item::Catapult, 1.0),
            (Item::Bees, 0.0),
        ];
        assert_eq!(shown, expected.map(Some));
        assert_eq!(most_urgent(std::iter::empty()), [None; MAX_THREATS]);
    }

    #[test]
    fn a_stone_in_the_air_comes_before_animals_that_have_arrived() {
        let bees = threat(Item::Bees, 0.0);
        assert!(urgency(&threat(Item::Catapult, 1.5)) < urgency(&bees));
        assert!(urgency(&bees) < urgency(&threat(Item::Plane, 5.0)));
    }
}
