//! Puts a fight into the words of the display. It knows nothing about the browser.

use wars_core::Owner;
use wars_tools::{Item, JobKind, Readiness, Refusal as Refused, Threat as Coming, Tool, Use};
use wars_ui::fight::{
    Aim, FightView, HouseView, MAX_TOOLS, Prompt, Refusal, Threat, ToolState, ToolView,
};
use wars_ui::guide::Way;

use crate::Fight;

/// Everything on the screen in one frame of a fight.
#[derive(Clone, Copy, Debug)]
pub struct Display {
    tools: [ToolView; MAX_TOOLS],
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
        let first = tools
            .threats(you)
            .min_by(|a, b| urgency(a).total_cmp(&urgency(b)))
            .map(|threat| threat_view(&threat, sim.person().feet.to_array(), yaw));
        let (bar, count) = tool_bar(fight, held);
        Self {
            tools: bar,
            count,
            view: FightView {
                yours: house(you),
                theirs: house(Owner::Neighbour),
                target: fight.win_share(),
                coins: fight.coins(you),
                planks: Some(tools.planks(you) as u8),
                tools: &[],
                aim,
                prompt: match fight.opens_door() {
                    Some(true) => Some((Prompt::OpenDoor, 0.0)),
                    Some(false) => Some((Prompt::CloseDoor, 0.0)),
                    None => tools.offer(you).map(|offer| (prompt(offer), work)),
                },
                threat: first,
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

/// The tools on the tool bar, and how many there are.
fn tool_bar(fight: &Fight, held: Tool) -> ([ToolView; MAX_TOOLS], usize) {
    let (tools, you) = (fight.tools(), Owner::You);
    let rocks = ToolView {
        in_use: held == Tool::Rocks && tools.holds(you).is_none(),
        ..ToolView::new(Tool::Rocks)
    };
    let mut bar = [rocks; MAX_TOOLS];
    let mut count = 1;
    for item in tools.kit(you).items() {
        bar[count] = tool_view(fight, held, item);
        count += 1;
    }
    (bar, count)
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
        },
        in_use: match tools.holds(you) {
            Some(machine) => machine == item,
            None => held == Tool::Item(item),
        },
        price: tools.price(you, item),
    }
}

fn prompt(offer: Use) -> Prompt {
    match offer {
        Use::TakeHold(item) => Prompt::HoldMachine(item),
        Use::LetGo(item) if item.way() == wars_tools::Way::Shield => Prompt::PutDown,
        Use::LetGo(_) => Prompt::LetGo,
        Use::TakePlanks => Prompt::TakePlanks,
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

fn threat_view(threat: &Coming, you: [f32; 3], yaw: f32) -> Threat {
    let at = threat.at.to_array();
    Threat {
        attack: threat.item,
        way: Way::new(you, at, yaw),
        on_you: (at[0] - you[0]).hypot(at[2] - you[2]) < threat.radius,
        seconds: threat.left,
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
            Refused::LineBusy => Refusal::LineBusy,
            Refused::NothingToSuck => Refusal::NothingToSuck,
            Refused::NoMetal => Refusal::NoMetal,
            Refused::AnimalsOut => Refusal::AnimalsOut,
            Refused::AnimalsRest => Refusal::AnimalsRest,
            Refused::NoWood => Refusal::NoWood,
        }),
        _ => None,
    })
}

#[cfg(test)]
mod tests {
    use wars_tools::Item;

    use super::*;

    #[test]
    fn a_stone_in_the_air_comes_before_animals_that_have_arrived() {
        let threat = |item, left| Coming {
            id: 1,
            item,
            at: wars_tools::Vec3::ZERO,
            radius: 1.0,
            left,
        };
        let bees = threat(Item::Bees, 0.0);
        assert!(urgency(&threat(Item::Catapult, 1.5)) < urgency(&bees));
        assert!(urgency(&bees) < urgency(&threat(Item::Plane, 5.0)));
    }
}
