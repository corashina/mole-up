//! Puts a fight into the words of the display. It knows nothing about the browser.

use mole_core::Owner;
use mole_tools::{
    CALL_PRICE, CatapultState, JobKind, Refusal as Refused, Threat as Coming, ThreatKind,
    Tool as Held, Use,
};
use mole_ui::fight::{
    Aim, Attack, FightView, HouseView, Prompt, Refusal, Threat, Tool, ToolState, ToolView,
};
use mole_ui::guide::Way;

use crate::{Fight, animals};

/// The tools that a person carries, in the order of the number keys.
pub const CARRIED: [Held; 2] = [Held::Rocks, Held::Phone];

/// Everything on the screen in one frame of a fight.
#[derive(Clone, Copy, Debug)]
pub struct Display {
    tools: [ToolView; 3],
    view: FightView<'static>,
}

impl Display {
    /// `held` is what the player has in the hand, and `yaw` is where they look.
    #[must_use]
    pub fn new(fight: &Fight, held: Held, yaw: f32) -> Self {
        let (tools, sim) = (fight.tools(), fight.sim());
        let you = Owner::You;
        let house = |owner| HouseView {
            destroyed: fight.damage(owner),
            cracking: fight.cracking(owner) as u8,
        };
        let work = tools.work(you).unwrap_or(0.0);
        let aim = match tools.power(you) {
            Some(power) => Aim::Power(power),
            None if held == Held::Phone && !tools.on_catapult(you) => Aim::Mark {
                allowed: tools.can_mark(you),
            },
            None => Aim::Look,
        };
        let first = tools
            .threats(you)
            .min_by(|a, b| a.left.total_cmp(&b.left))
            .map(|threat| threat_view(&threat, sim.person().feet.to_array(), yaw));
        Self {
            tools: tool_bar(fight, held),
            view: FightView {
                yours: house(you),
                theirs: house(Owner::Neighbour),
                target: fight.win_share(),
                coins: fight.coins(you),
                planks: Some(tools.planks(you) as u8),
                tools: &[],
                plane_price: CALL_PRICE,
                aim,
                prompt: tools.offer(you).map(|offer| (prompt(offer), work)),
                threat: first,
                down_s: sim.down(you),
            },
        }
    }

    #[must_use]
    pub fn view(&self) -> FightView<'_> {
        FightView {
            tools: &self.tools,
            ..self.view
        }
    }
}

fn tool_bar(fight: &Fight, held: Held) -> [ToolView; 3] {
    let (tools, you) = (fight.tools(), Owner::You);
    let machine = tools.on_catapult(you);
    let catapult = tools.catapult(you);
    let plane = tools.plane(you).map(mole_tools::Plane::lands_in);
    [
        ToolView {
            tool: Tool::Rocks,
            state: ToolState::Ready,
            in_use: held == Held::Rocks && !machine,
        },
        ToolView {
            tool: Tool::Phone,
            state: match plane {
                Some(seconds) if seconds > 0.0 => ToolState::OnItsWay { seconds },
                _ => ToolState::Ready,
            },
            in_use: held == Held::Phone && !machine,
        },
        ToolView {
            tool: Tool::Catapult,
            state: match catapult.state {
                CatapultState::Ready => ToolState::Ready,
                CatapultState::WindingUp { .. } | CatapultState::Loading { .. } => {
                    ToolState::Waiting {
                        left: catapult.wait(),
                    }
                }
                CatapultState::Broken => ToolState::Broken,
            },
            in_use: machine,
        },
    ]
}

fn prompt(offer: Use) -> Prompt {
    match offer {
        Use::TakeHold => Prompt::HoldCatapult,
        Use::LetGo => Prompt::LetGoOfCatapult,
        Use::TakePlanks => Prompt::TakePlanks,
        Use::Repair(job) => match job.kind {
            JobKind::Hole => Prompt::NailPlanks,
            JobKind::Cracking => Prompt::HoldUpRoom,
            JobKind::Machine => Prompt::RepairCatapult,
        },
    }
}

fn threat_view(threat: &Coming, you: [f32; 3], yaw: f32) -> Threat {
    let at = threat.at.to_array();
    Threat {
        attack: match threat.kind {
            ThreatKind::Catapult => Attack::Catapult,
            ThreatKind::Plane => Attack::Plane,
            ThreatKind::Animal(kind) => Attack::Animals(animals::shown(kind)),
        },
        way: Way::new(you, at, yaw),
        on_you: (at[0] - you[0]).hypot(at[2] - you[2]) < threat.radius,
        seconds: threat.left,
    }
}

/// Why the player's last press did nothing, if that is news.
#[must_use]
pub fn refusal(events: &[mole_tools::Event]) -> Option<Refusal> {
    events.iter().find_map(|event| match *event {
        mole_tools::Event::Refused {
            owner: Owner::You,
            why,
        } => Some(match why {
            Refused::Loading => Refusal::StillLoading,
            Refused::TooFewCoins => Refusal::NotEnoughCoins,
            Refused::NothingToMark => Refusal::CannotMarkThere,
            Refused::PlaneOnItsWay => Refusal::PlaneOnItsWay,
            Refused::NoPlanks => Refusal::NoPlanks,
            Refused::AnimalsOut => Refusal::AnimalsOut,
            Refused::AnimalsRest => Refusal::AnimalsRest,
            Refused::NoWood => Refusal::NoWood,
        }),
        _ => None,
    })
}
