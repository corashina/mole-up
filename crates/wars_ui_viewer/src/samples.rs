//! Fixed moments of a fight, to look at one state of the display for as long as you like.
//! Open the page with `#` and one of these names, such as `#phone`. `#won`, `#perfect`, `#street`,
//! `#lost` and `#building` show the screens around a fight.

use wars_core::Relative;
use wars_tools::{Cue, Item};
use wars_ui::controls::GameAction;
use wars_ui::family::{FamilyView, Member, Order, Task};
use wars_ui::fight::{
    Aim, FightView, HouseView, Named, Prompt, Refusal, Threat, Tool, ToolState, ToolView,
};
use wars_ui::guide::{Height, Tip, Way, Word};
use wars_ui::screens::{Ending, Pick};

const FRIDGE: Named = Named {
    name: "fridge",
    kilograms: 90,
};
const ROCKS: ToolView = tool(Tool::Rocks, ToolState::Ready);
const PHONE: ToolView = tool(Tool::PLANE, ToolState::Ready);
const SLINGSHOT: ToolView = tool(Tool::Item(Item::Slingshot), ToolState::Ready);
const CATAPULT: ToolView = ToolView {
    ammo: Some([3, 4]),
    ..tool(Tool::Item(Item::Catapult), ToolState::Ready)
};

const fn tool(tool: Tool, state: ToolState) -> ToolView {
    ToolView {
        state,
        price: if matches!(tool, Tool::PLANE) { 60 } else { 0 },
        ..ToolView::new(tool)
    }
}

const fn held(tool: ToolView) -> ToolView {
    ToolView {
        in_use: true,
        ..tool
    }
}

const fn house(destroyed: f32, cracking: u8) -> HouseView {
    HouseView {
        destroyed,
        cracking,
    }
}

const BLOCKER: &[ToolView] = &[
    ROCKS,
    held(tool(Tool::Item(Item::Trampoline), ToolState::Ready)),
    PHONE,
    CATAPULT,
];
const FULL: &[ToolView] = &[
    held(ROCKS),
    ToolView {
        price: 90,
        ..tool(Tool::Item(Item::Crane), ToolState::Ready)
    },
    ToolView {
        price: 160,
        ..tool(Tool::Item(Item::WaterTruck), ToolState::Ready)
    },
    tool(Tool::PLANE, ToolState::OnItsWay { seconds: 4.2 }),
    tool(Tool::Item(Item::Bees), ToolState::Waiting { left: 0.6 }),
    tool(Tool::Item(Item::Gnomes), ToolState::Ready),
    tool(Tool::Item(Item::Hose), ToolState::Waiting { left: 0.4 }),
    CATAPULT,
    ToolView {
        ammo: Some([0, 6]),
        ..tool(Tool::Item(Item::Cannon), ToolState::Empty)
    },
    tool(Tool::Item(Item::Laser), ToolState::Off),
    tool(Tool::Item(Item::Washer), ToolState::Broken),
];

const fn family(grandpa: Task, son: Task, order: Option<Order>) -> FamilyView {
    let grandpa = Member {
        who: Relative::Grandpa,
        task: grandpa,
    };
    let son = Member {
        who: Relative::Son,
        task: son,
    };
    FamilyView {
        members: [Some(grandpa), Some(son)],
        order,
    }
}

/// Everything, as in free play.
const EVERYTHING: [ToolView; Item::ALL.len() + 1] = {
    let mut all = [held(ROCKS); Item::ALL.len() + 1];
    let mut at = 0;
    while at < Item::ALL.len() {
        all[at + 1] = tool(Tool::Item(Item::ALL[at]), ToolState::Ready);
        at += 1;
    }
    all
};

/// How the fight ended, their share and then your share that fell, for the names of a result.
pub fn result(name: &str) -> Option<(Ending, f32, f32)> {
    match name {
        "won" | "street" => Some((Ending::Won, 0.74, 0.38)),
        "perfect" => Some((Ending::Won, 0.71, 0.0)),
        "lost" => Some((Ending::Lost, 0.46, 0.7)),
        _ => None,
    }
}

/// One moment.
pub struct Sample {
    pub view: FightView<'static>,
    pub refusal: Option<Refusal>,
    pub tip: Option<Tip>,
    /// Coins for a block, and whether the player has paint in the eyes.
    pub praise: Option<u32>,
    pub painted: bool,
}

impl Sample {
    pub fn named(name: &str) -> Option<Self> {
        let start = FightView {
            coins: 40,
            planks: Some(3),
            carried: [2, 0, 0],
            tools: const { &[held(ROCKS), PHONE, CATAPULT] },
            ..FightView::default()
        };
        let middle = FightView {
            yours: house(0.21, 0),
            theirs: house(0.34, 0),
            coins: 132,
            ..start
        };
        let calling = FightView {
            tools: const { &[ROCKS, held(PHONE), CATAPULT] },
            ..middle
        };
        let way = |degrees, metres| Way {
            degrees,
            metres,
            height: Height::Level,
        };
        let piano = Threat {
            attack: Item::Plane,
            way: way(0, 0),
            on_you: true,
            seconds: 3.4,
        };
        let stone = Threat {
            attack: Item::Catapult,
            way: way(-105, 6),
            on_you: false,
            seconds: 1.6,
        };
        let bees = Threat {
            attack: Item::Bees,
            seconds: 0.0,
            ..stone
        };
        let mut refusal = None;
        let mut tip = None;
        let mut praise = None;
        let mut painted = false;
        let blocks = |close, perfect| FightView {
            tools: BLOCKER,
            cue: Some(Cue { close, perfect }),
            threats: [Some(piano), None, None],
            ..middle
        };
        let view = match name {
            "start" => {
                tip = Some(Tip {
                    title: "Throw a rock",
                    words: &[
                        Word::Say("Hold"),
                        Word::Key(GameAction::Use),
                        Word::Say("for more power, then let go."),
                    ],
                    way: None,
                    brief: false,
                    done: false,
                });
                start
            }
            "power" => FightView {
                aim: Aim::Power(0.6),
                ..middle
            },
            "full-power" => FightView {
                tools: const { &[ROCKS, PHONE, held(SLINGSHOT)] },
                aim: Aim::Power(1.0),
                prompt: Some((Prompt::LetGo, 0.0)),
                ..middle
            },
            "empty" => {
                refusal = Some(Refusal::NothingToLoad(Item::Catapult));
                FightView {
                    tools: const {
                        &[
                            held(ROCKS),
                            ToolView {
                                ammo: Some([0, 4]),
                                ..tool(Tool::Item(Item::Catapult), ToolState::Empty)
                            },
                            tool(Tool::Item(Item::Laser), ToolState::Off),
                        ]
                    },
                    carried: [0; 3],
                    prompt: Some((Prompt::Load(Item::Catapult), 0.0)),
                    ..middle
                }
            }
            "phone" => FightView {
                aim: Aim::Mark { allowed: true },
                ..calling
            },
            "phone-elsewhere" => FightView {
                aim: Aim::Mark { allowed: false },
                ..calling
            },
            "phone-poor" => {
                refusal = Some(Refusal::NotEnoughCoins);
                FightView {
                    coins: 45,
                    aim: Aim::Mark { allowed: true },
                    ..calling
                }
            }
            "plane-coming" => FightView {
                tools: const {
                    &[
                        ROCKS,
                        held(tool(Tool::PLANE, ToolState::OnItsWay { seconds: 6.5 })),
                        tool(Tool::Item(Item::Catapult), ToolState::Waiting { left: 0.6 }),
                    ]
                },
                coins: 72,
                ..middle
            },
            "attack" => FightView {
                threats: [Some(stone), None, None],
                ..middle
            },
            // The ring closes, the right moment is there, and what a block pays.
            "ring" => blocks(0.55, false),
            "now" => blocks(1.0, true),
            "praise" => {
                praise = Some(25);
                FightView {
                    tools: BLOCKER,
                    ..middle
                }
            }
            "painted" => {
                painted = true;
                middle
            }
            // An arrow leads to a machine that the player chose.
            "lead" => {
                tip = Some(Tip {
                    title: "Catapult",
                    words: &[
                        Word::Say("Walk up to it and press"),
                        Word::Key(GameAction::Interact),
                        Word::Say("to load it. Then it fires by itself."),
                    ],
                    way: Some(way(40, 9)),
                    brief: false,
                    done: false,
                });
                FightView {
                    leads_to: Some(Pick::Tool(Tool::Item(Item::Catapult))),
                    ..middle
                }
            }
            "repair" => FightView {
                yours: house(0.44, 1),
                planks: Some(1),
                tools: const {
                    &[
                        held(ROCKS),
                        PHONE,
                        tool(Tool::Item(Item::Catapult), ToolState::Broken),
                    ]
                },
                prompt: Some((Prompt::HoldUpRoom, 0.55)),
                ..middle
            },
            "down" => FightView {
                down_s: 1.8,
                ..middle
            },
            "end" => FightView {
                yours: house(0.58, 0),
                theirs: house(0.71, 0),
                coins: 1284,
                ..middle
            },
            // A player who has bought a lot.
            "full" => FightView {
                tools: FULL,
                carried: [3, 6, 2],
                family: family(
                    Task::Does(Order::Machines),
                    Task::Waits,
                    Some(Order::Attack(Tool::Rocks)),
                ),
                ..middle
            },
            "free" => FightView {
                tools: &EVERYTHING,
                ..middle
            },
            "family" => FightView {
                family: family(Task::Done(Order::Repair), Task::Down, None),
                ..middle
            },
            // Everything that can show at once.
            "crowded" => {
                refusal = Some(Refusal::NoPlanks);
                tip = Self::named("start")?.tip;
                FightView {
                    yours: house(0.55, 2),
                    theirs: house(0.66, 11),
                    coins: 1284,
                    planks: Some(0),
                    aim: Aim::Mark { allowed: true },
                    prompt: Some((Prompt::DropOrThrow, 0.0)),
                    haul: Some(FRIDGE),
                    family: family(
                        Task::Does(Order::Attack(Tool::PLANE)),
                        Task::Waits,
                        Some(Order::Attack(Tool::PLANE)),
                    ),
                    threats: [Some(piano), Some(stone), Some(bees)],
                    ..calling
                }
            }
            _ => return None,
        };
        Some(Self {
            view,
            refusal,
            tip,
            praise,
            painted,
        })
    }
}
