//! Plays the first fight like someone who has never seen the game and believes every card. The
//! houses, the tools and the neighbour are the real ones.

use std::f32::consts::{PI, TAU};

use wars_guide::{Guide, Lesson, Lessons};
use wars_levels::Plot;
use wars_rival::{Character, Foe, Rival, Scene, Yard as Ground};
use wars_sim::{Event as Seen, Missile, MissileKind, Owner, STEP, Sim, Vector};
use wars_tools::{
    CALL_PRICE, Event, Intent, Job, JobKind, Load, Order, Person, Tool, Tools, Weapon, World, Yard,
    aim::aim,
};
use wars_ui::guide::Tip;

/// Seconds before a new card is read.
const REACTION: f32 = 1.0;
/// Radians that a hand on a mouse turns the view in a second.
const HAND: f32 = 4.0;
/// Seconds after which the newcomer can pay for a plane.
const RICH_AFTER: f32 = 30.0;
/// The neighbour attacks after this many seconds, as in the game.
const PEACE: f32 = 34.0;

struct Houses<'a>(&'a Sim);

impl World for Houses<'_> {
    fn ray(&self, from: Vector, to: Vector) -> Option<Vector> {
        let way = to - from;
        let reach = way.length();
        (reach > 0.0)
            .then(|| self.0.look_at(from, way / reach, reach))?
            .map(|seen| seen.at)
    }
}

const KINDS: [(Load, MissileKind); 12] = [
    (Load::Rock, MissileKind::Rock),
    (Load::Stone, MissileKind::Stone),
    (Load::Piano, MissileKind::Piano),
    (Load::Bathtub, MissileKind::Bathtub),
    (Load::Potato, MissileKind::Potato),
    (Load::Gnome, MissileKind::Gnome),
    (Load::Shard, MissileKind::Shard),
    (Load::BowlingBall, MissileKind::BowlingBall),
    (Load::FlowerPot, MissileKind::FlowerPot),
    (Load::FryingPan, MissileKind::FryingPan),
    (Load::Rocket, MissileKind::Rocket),
    (Load::Mower, MissileKind::Mower),
];

/// What the player's hands do in one step.
#[derive(Clone, Copy, Debug, Default)]
struct Keys {
    forward: f32,
    right: f32,
    /// Back to the garden.
    home: bool,
    tools: Intent,
}

struct Fight {
    sim: Sim,
    tools: Tools,
    rival: Rival,
    guide: Guide,
    jobs: Vec<Job>,
    coins: u32,
    steps: u32,
    cards: Vec<Lesson>,
    done: Vec<Event>,
    hits: u32,
}

impl Fight {
    fn new(seed: u32) -> Self {
        let campaign = wars_levels::campaign().expect("the levels load");
        let cottage = campaign.houses.iter().find(|h| h.id == "brick_cottage");
        let houses = [cottage.expect("it is there"); 2];
        let mut sim = Sim::new(houses, &campaign.rules);
        let plot = Plot::new(houses, &campaign.rules);
        let yards = Owner::BOTH.map(Yard::new);
        let mut tools = Tools::new(yards, seed);
        tools.stow(Owner::BOTH.map(|owner| {
            plot.stalls(owner, houses[owner.index()])
                .map(Vector::from_array)
        }));
        let [back_x, back_z] = plot.back(Owner::You);
        sim.stand_at(Vector::new(back_x, 0.0, back_z));
        let theirs = sim.pieces().iter().filter(|p| p.owner == Owner::Neighbour);
        let centres: Vec<Vector> = theirs.map(|p| p.centre()).collect();
        let low = centres
            .iter()
            .copied()
            .reduce(Vector::min)
            .expect("a house");
        let high = centres
            .iter()
            .copied()
            .reduce(Vector::max)
            .expect("a house");
        let [x, z] = plot.half;
        let [start_x, start_z] = plot.start(Owner::Neighbour);
        let ground = Ground {
            ground: (Vector::new(-x, 0.0, -z), Vector::new(x, 0.0, -0.5)),
            walls: vec![(low.with_y(0.0), high)],
            start: Vector::new(start_x, 0.0, start_z),
        };
        let mut rival = Rival::new(
            Owner::Neighbour,
            Character::pensioner(),
            ground,
            u64::from(seed),
        );
        rival.keep_peace();
        Self {
            guide: Guide::new(&sim, Lessons::default()),
            tools,
            rival,
            sim,
            jobs: Vec::new(),
            coins: 0,
            steps: 0,
            cards: Vec::new(),
            done: Vec::new(),
            hits: 0,
        }
    }

    fn seconds(&self) -> f32 {
        self.steps as f32 * STEP
    }

    fn step(&mut self, keys: &Keys) {
        if self.steps.is_multiple_of(15) {
            let holes = self.sim.holes();
            self.jobs = holes
                .iter()
                .map(|hole| Job {
                    id: hole.id as u32,
                    owner: hole.owner,
                    kind: JobKind::Hole,
                    at: hole.at,
                    out: hole.out,
                })
                .collect();
        }
        self.steps += 1;
        if self.steps == (PEACE / STEP) as u32 {
            self.rival.end_peace(0.0);
        }
        if keys.home {
            self.sim.go_home();
        }
        let you = Person {
            intent: keys.tools,
            eye: self.sim.person().eye(),
            down: self.sim.down(Owner::You) > 0.0,
            coins: self.coins,
        };
        let yours = (0..self.sim.pieces().len()).step_by(17);
        let targets: Vec<Vector> = yours
            .filter(|&i| self.sim.pieces()[i].owner == Owner::You && self.sim.piece_stands(i))
            .map(|i| self.sim.piece_pose(i).translation)
            .collect();
        let scene = Scene {
            foe: Foe {
                at: self.sim.person().feet,
                safe: you.down || self.sim.safe(Owner::You) > 0.0,
            },
            damage: self.sim.damage_share(Owner::Neighbour),
            foe_damage: self.sim.damage_share(Owner::You),
            coins: 0,
            targets: &targets,
            tools: &self.tools,
        };
        let them = self.rival.step(&scene, &Houses(&self.sim));
        self.sim.set_neighbour(Some(self.rival.view().at));
        self.tools
            .step(&[you, them], &self.jobs, &Houses(&self.sim));
        for order in self.tools.orders() {
            match *order {
                Order::Launch {
                    load,
                    owner,
                    at,
                    velocity,
                } => {
                    let (_, kind) = KINDS[KINDS.iter().position(|k| k.0 == load).expect("known")];
                    self.sim.launch(Missile {
                        kind,
                        owner,
                        at,
                        velocity,
                    });
                }
                Order::Patch { job, .. } => {
                    self.sim.patch(job as usize);
                    self.jobs.retain(|j| j.id != job);
                }
                Order::Pay {
                    owner: Owner::You,
                    coins,
                } => self.coins -= coins,
                _ => {}
            }
        }
        self.sim.step(&wars_sim::Intent {
            forward: keys.forward,
            right: keys.right,
            yaw: keys.tools.yaw,
            pitch: keys.tools.pitch,
            jump: false,
        });
        for seen in self.sim.events() {
            match *seen {
                Seen::Hit { kind, at, .. } => {
                    let (load, _) = KINDS[KINDS.iter().position(|k| k.1 == kind).expect("known")];
                    self.tools.hit(load, at);
                }
                Seen::KnockedOver {
                    owner: Owner::Neighbour,
                    ..
                } => {
                    self.rival.knock_over();
                }
                Seen::KnockedOver { .. } => self.hits += 1,
                _ => {}
            }
        }
        self.done.extend(self.tools.events());
        let events = self.tools.events();
        self.guide
            .step(&self.sim, &self.tools, events, self.coins, keys.tools.yaw);
        if let Some(lesson) = self.guide.lesson().filter(|l| self.cards.last() != Some(l)) {
            self.cards.push(lesson);
        }
    }
}

/// Turns from one angle towards another, the short way round.
fn turn(from: f32, to: f32) -> f32 {
    let way = (to - from + PI).rem_euclid(TAU) - PI;
    from + way.clamp(-HAND * STEP, HAND * STEP)
}

/// Does what the card says, `seconds` after it went up.
fn obey(fight: &Fight, lesson: Lesson, tip: &Tip, seconds: f32, view: Intent) -> Keys {
    let still = Intent {
        yaw: view.yaw,
        pitch: view.pitch,
        ..Intent::default()
    };
    let arrow = tip.way.map_or(view.yaw, |way| {
        turn(view.yaw, view.yaw + f32::from(way.degrees).to_radians())
    });
    match lesson {
        Lesson::Walk => Keys {
            forward: 1.0,
            tools: Intent {
                yaw: view.yaw + 0.4 * STEP,
                ..still
            },
            ..Keys::default()
        },
        // Whichever way, but quickly.
        Lesson::Dodge => Keys {
            right: 1.0,
            tools: still,
            ..Keys::default()
        },
        // The arrow leads around the house, and in the end to the other one.
        Lesson::Front | Lesson::SetUp => {
            let there = fight.sim.person().feet.z < 7.0;
            let looks = tip.way.is_some_and(|way| way.degrees == 0);
            Keys {
                forward: if there { 0.0 } else { 1.0 },
                tools: Intent {
                    yaw: arrow,
                    act: there && looks && seconds % 0.6 < 0.1,
                    ..still
                },
                ..Keys::default()
            }
        }
        Lesson::Fetch
        | Lesson::Stones
        | Lesson::Load
        | Lesson::Pile
        | Lesson::Fix
        | Lesson::Planks
        | Lesson::Prop => {
            // A stone is picked up by walking over it.
            let near = tip.way.is_some_and(|way| way.metres <= 1) && lesson != Lesson::Stones;
            let holds = matches!(lesson, Lesson::Fix | Lesson::Planks | Lesson::Prop);
            Keys {
                forward: if near { 0.0 } else { 1.0 },
                tools: Intent {
                    yaw: arrow,
                    act: holds || seconds % 0.6 < 0.1,
                    ..still
                },
                ..Keys::default()
            }
        }
        Lesson::Stuck => Keys {
            home: true,
            tools: still,
            ..Keys::default()
        },
        Lesson::Phone => {
            let eye = fight.sim.person().eye();
            // Looks along the house, because a part of the roof may be gone.
            let roof = Vector::new(3.0 * seconds.sin(), 4.5, -11.0);
            let wanted = aim(Weapon::Phone, eye, roof).expect("the phone reaches everything");
            Keys {
                tools: Intent {
                    yaw: turn(view.yaw, wanted.yaw),
                    pitch: turn(view.pitch, wanted.pitch),
                    tool: Tool::PLANE,
                    fire: seconds > 2.0 && seconds % 1.0 < 0.1,
                    ..still
                },
                ..Keys::default()
            }
        }
        Lesson::Throw | Lesson::Damage | Lesson::Hit => attack(fight, view),
    }
}

/// Holds the button and lets go, again and again, with a look at the other house.
fn attack(fight: &Fight, view: Intent) -> Keys {
    let to = Vector::new(0.0, 0.0, -12.0) - fight.sim.person().feet;
    Keys {
        tools: Intent {
            yaw: turn(view.yaw, to.x.atan2(-to.z)),
            pitch: turn(view.pitch, 0.35),
            fire: fight.seconds() % 1.4 < 1.0,
            ..Intent::default()
        },
        ..Keys::default()
    }
}

/// Plays for this many seconds.
fn play(seed: u32, seconds: f32) -> Fight {
    let mut fight = Fight::new(seed);
    let mut keys = Keys::default();
    let mut card = None;
    let mut since = 0.0;
    while fight.seconds() < seconds {
        fight.step(&keys);
        since += STEP;
        if fight.guide.lesson() != card {
            card = fight.guide.lesson();
            since = 0.0;
        }
        // A rich newcomer, because this is not about how fast coins come in.
        if fight.steps == (RICH_AFTER / STEP) as u32 {
            fight.coins += CALL_PRICE;
        }
        let view = keys.tools;
        let tip = fight.guide.view(&fight.sim, view.yaw).tip;
        keys = match (card, tip) {
            // Danger needs no reading.
            (Some(lesson), Some(tip))
                if !tip.done && (since > REACTION || lesson == Lesson::Dodge) =>
            {
                obey(&fight, lesson, &tip, since, view)
            }
            // Nobody throws before a card has told them how.
            _ if fight.cards.contains(&Lesson::Throw) => attack(&fight, view),
            _ => Keys {
                tools: Intent {
                    fire: false,
                    act: false,
                    ..view
                },
                ..Keys::default()
            },
        };
    }
    fight
}

#[test]
fn a_newcomer_who_believes_the_cards_uses_every_tool() {
    let fights: Vec<Fight> = std::thread::scope(|scope| {
        let players: Vec<_> = (1..=4)
            .map(|s| scope.spawn(move || play(s, 120.0)))
            .collect();
        players
            .into_iter()
            .map(|p| p.join().expect("no panic"))
            .collect()
    });
    for fight in fights {
        let story = format!("{:?}, hit {} times", fight.cards, fight.hits);
        println!("{story}");
        let mut guide = fight.guide;
        let learnt = guide.take_learnt().expect("something was new");
        for lesson in [
            Lesson::Walk,
            Lesson::Fetch,
            Lesson::SetUp,
            Lesson::Front,
            Lesson::Throw,
            Lesson::Damage,
            Lesson::Stones,
            Lesson::Load,
            Lesson::Phone,
        ] {
            assert!(learnt.knows(lesson), "{lesson:?} is not learnt: {story}");
        }
        assert!(fight.cards.contains(&Lesson::Throw), "{story}");
        assert!(fight.sim.damage_share(Owner::Neighbour) > 0.0, "{story}");
    }
}

#[test]
fn a_player_who_stands_still_and_throws_hears_about_more_than_walking() {
    let mut fight = Fight::new(1);
    fight.sim.stand_at(Vector::new(0.0, 0.0, 5.0));
    let mut keys = Keys::default();
    while fight.seconds() < 60.0 {
        fight.step(&keys);
        keys = attack(&fight, keys.tools);
    }
    let story = format!("{:?}", fight.cards);
    for lesson in [Lesson::Walk, Lesson::Damage] {
        assert!(fight.cards.contains(&lesson), "{lesson:?}: {story}");
    }
}
