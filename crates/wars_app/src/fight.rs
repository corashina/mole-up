//! One fight while it is played: the simulation, the tools and the neighbour, and everything that
//! joins them. It decides who wins. It knows nothing about the browser.

use wars_core::Relative;
use wars_levels::{House, Plot, Rules, Side};
use wars_rival::{Character, Command, Foe, Rival, Scene, View as Seen, Yard as Ground};
use wars_sim::{
    Board, Burst, Event, Missile, MissileKind, Owner, RoomState, RoomStatus, STEP, Sim, Strike,
    Vector, Whirl, Who,
};
use wars_tools::{
    Event as Used, Job, JobKind, Kit, Load, Order, Parcel, Person, Tool, Tools, Wall, World, Yard,
};

use wars_render::Kind;

use crate::{
    Dust, Family, Helper, Intent, Sky, neighbours, obstacles, opening::Cue, truce::Truce, tumble,
};

/// Coins for a whole house. They come in with the damage.
const COINS: f32 = 700.0;
/// Steps between two looks at the whole houses, for holes and for places to aim at.
const LOOK_STEPS: u32 = 15;
/// Places on your house that the neighbour chooses from.
const TARGETS: usize = 60;
/// When your house is down and the other one is falling too, it gets this many seconds to follow.
/// Both houses in the same fall are a win for you.
const LAST_CHANCE: f32 = 2.0;
/// From the neighbour's feet to their eyes.
const EYE: Vector = Vector::new(0.0, 1.6, 0.0);
/// Seconds from the end of the truce until the neighbour may attack.
const ANSWERS: f32 = 1.5;
/// How near the neighbour comes to the fence, in metres.
const FENCE: f32 = 0.5;

/// The things that fly, as the tools and the simulation call them.
const LOADS: [(Load, MissileKind); 13] = [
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
    (Load::TennisBall, MissileKind::TennisBall),
];

fn kind(load: Load) -> MissileKind {
    if let Load::Furniture(parcel) = load {
        return MissileKind::Furniture(parcel);
    }
    let known = LOADS.iter().find(|one| one.0 == load);
    known.map_or(MissileKind::Rock, |one| one.1)
}

fn load(kind: MissileKind) -> Load {
    if let MissileKind::Furniture(parcel) = kind {
        return Load::Furniture(parcel);
    }
    let known = LOADS.iter().find(|one| one.1 == kind);
    known.map_or(Load::Rock, |one| one.0)
}

fn threw(event: &Used) -> bool {
    matches!(event, Used::Threw { who, .. } if who.side() == Owner::Neighbour)
}

/// What the tools may ask about the houses.
struct Houses<'a> {
    sim: &'a Sim,
    doors: [Vector; 2],
}

impl World for Houses<'_> {
    fn ray(&self, from: Vector, to: Vector) -> Option<Vector> {
        let way = to - from;
        let reach = way.length();
        (reach > 0.0)
            .then(|| self.sim.look_at(from, way / reach, reach))?
            .map(|seen| seen.at)
    }

    fn furniture(&self, near: Vector, reach: f32) -> Option<(Parcel, Vector)> {
        self.sim.parcel(self.sim.furniture_near(near, reach)?)
    }

    fn ahead(&self, eye: Vector, look: Vector, reach: f32) -> Option<(Parcel, Vector)> {
        self.sim.parcel(self.sim.furniture_ahead(eye, look, reach)?)
    }

    fn door(&self, owner: Owner) -> Vector {
        self.doors[owner.index()]
    }

    fn corner(&self, side: Owner, near: Vector) -> Option<Vector> {
        self.sim.corner(side, near)
    }

    fn wood(&self, side: Owner, near: Vector) -> Option<Wall> {
        let (at, out) = self.sim.wooden_wall(side, near)?;
        Some(Wall { at, out })
    }
}

/// The coins of one side.
#[derive(Clone, Copy, Debug, Default)]
struct Purse {
    /// For the damage to the other house so far.
    earned: u32,
    /// From the other person, for example for a pizza that nobody wanted.
    given: u32,
    spent: u32,
}

impl Purse {
    fn coins(self) -> u32 {
        (self.earned + self.given).saturating_sub(self.spent)
    }
}

pub struct Fight {
    sim: Sim,
    tools: Tools,
    rival: Rival,
    family: Family,
    /// The neighbour one step ago.
    rival_before: Seen,
    /// Seconds since the neighbour threw a rock.
    since_throw: f32,
    dust: Dust,
    sky: Sky,
    purses: [Purse; 2],
    jobs: Vec<Job>,
    targets: Vec<Vector>,
    /// Where visitors ring, by [`Owner::index`].
    doors: [Vector; 2],
    /// Somebody has nailed planks over a hole since the last picture.
    nailed: bool,
    /// The door that you look at from close by, and whether it is open.
    door: Option<(usize, bool)>,
    /// Whether the use key was down in the step before.
    acted: bool,
    /// The key was pressed for a door and is still down.
    at_door: bool,
    steps: u32,
    win_share: f32,
    /// Seconds since your house was down.
    lost_for: f32,
    winner: Option<Owner>,
    /// While both sides still get ready.
    truce: Option<Truce>,
    /// How the neighbour acts in the scene before the fight.
    acts: Option<Seen>,
    /// Seconds since the end.
    over: f32,
}

impl Fight {
    /// `sim` must be new and have the same `houses`: yours and the neighbour's. `kits` are what you
    /// and the neighbour bring. `seed` decides what happens by chance.
    #[must_use]
    pub fn new(
        mut sim: Sim,
        houses: [&House; 2],
        rules: &Rules,
        kits: [Kit; 2],
        seed: u64,
    ) -> Self {
        let plot = Plot::new(houses, rules);
        let id = &houses[Owner::Neighbour.index()].id;
        sim.set_build(Owner::You, tumble::build(Kind::Player));
        sim.set_build(Owner::Neighbour, tumble::build(neighbours::body(id)));
        let character = Character::of(id);
        let mut tools = Tools::with_kits(Owner::BOTH.map(Yard::new), kits, seed as u32);
        tools.stare(Owner::Neighbour, character.machines_stare);
        let rival = Rival::new(
            Owner::Neighbour,
            character,
            ground(&plot, Owner::Neighbour, houses[Owner::Neighbour.index()]),
            seed,
        );
        let yours = ground(&plot, Owner::You, houses[Owner::You.index()]);
        Self {
            tools,
            rival_before: rival.view(),
            since_throw: f32::INFINITY,
            rival,
            family: Family::new(yours, seed),
            dust: Dust::new(&sim),
            sky: Sky::new(seed),
            purses: [Purse::default(); 2],
            jobs: Vec::new(),
            targets: Vec::new(),
            doors: Owner::BOTH.map(|owner| door(&plot, owner, houses[owner.index()])),
            nailed: false,
            door: None,
            acted: false,
            at_door: false,
            steps: 0,
            win_share: rules.win_share,
            lost_for: 0.0,
            winner: None,
            truce: None,
            acts: None,
            over: 0.0,
            sim,
        }
    }

    /// Takes some of your family along. Call it once, before the first step.
    pub fn invite(&mut self, helpers: &[Helper]) {
        self.family.invite(helpers);
        for one in self.family.shown(1.0) {
            self.sim.set_build(one.who, tumble::build(one.kind));
        }
        // So that they understand an order before the first step.
        self.look_at_houses();
    }

    /// Asks one of your family for what fits to the place that you look at. Returns false if there is
    /// nothing to do there.
    pub fn call(&mut self, who: Relative, intent: &Intent) -> bool {
        let command = self.order(intent).filter(|_| self.winner.is_none());
        let Some(command) = command else {
            return false;
        };
        if let Command::Attack {
            tool: Tool::Item(item),
            ..
        } = command
            && self.tools.holds(Owner::You) == Some(item)
        {
            self.tools.hand_over(Owner::You);
        }
        self.family.ask(who, command)
    }

    /// What you would ask for now.
    #[must_use]
    pub fn order(&self, intent: &Intent) -> Option<Command> {
        let (them, look) = (self.rival.view().at, intent.walk().look());
        let family = &self.family;
        family.order(&self.sim, &self.tools, them, look, intent.tool)
    }

    #[must_use]
    pub fn family(&self) -> &Family {
        &self.family
    }

    /// Begins at the back of your garden, with the machines of both sides in their sheds. Call it
    /// before the first step, with the same houses.
    pub fn get_ready(&mut self, houses: [&House; 2], rules: &Rules) {
        let plot = Plot::new(houses, rules);
        let stalls = |owner: Owner| plot.stalls(owner, houses[owner.index()]);
        self.tools
            .stow(Owner::BOTH.map(|owner| stalls(owner).map(Vector::from)));
        let [x, z] = plot.back(Owner::You);
        self.sim.start_at(Vector::new(x, 0.0, z));
        self.rival.keep_peace();
        self.family.keep_peace();
        self.truce = Some(Truce::new(&self.tools));
    }

    /// One step of the scene before the fight. Nobody uses a tool, and only what is thrown moves.
    pub fn play(&mut self, cue: &Cue) {
        self.since_throw += STEP;
        self.acts = Some(cue.neighbour);
        if let Some(missile) = cue.throws {
            self.sim.launch(missile);
            self.since_throw = 0.0;
        }
        self.sim.set_machines(obstacles::machines(&self.tools));
        self.sim.step(&wars_sim::Intent::default());
        self.dust.step(&self.sim, &[], &[]);
        self.count();
    }

    /// The scene is over. `missile` is what was still to be thrown in it.
    pub fn end_scene(&mut self, missile: Option<Missile>) {
        self.acts = None;
        if let Some(missile) = missile {
            self.sim.launch(missile);
        }
    }

    /// Seconds for which the neighbour certainly holds fire, while both sides get ready.
    #[must_use]
    pub fn truce(&self) -> Option<f32> {
        self.truce.map(|truce| truce.left())
    }

    /// Moves the fight on by one step of the simulation.
    pub fn step(&mut self, intent: &Intent) {
        if self.steps.is_multiple_of(LOOK_STEPS) {
            self.look_at_houses();
        }
        self.steps += 1;
        self.rival_before = self.rival.view();
        let playing = self.winner.is_none();
        let intent = &self.use_doors(intent);
        if playing {
            self.use_tools(intent);
        } else {
            self.over += STEP;
            self.rest();
        }
        self.sim.set_machines(obstacles::machines(&self.tools));
        self.sim.step(&self.walk(intent));
        for event in self.sim.events() {
            match *event {
                Event::Hit {
                    kind, at, owner, ..
                } if playing => {
                    self.tools.hit(load(kind), at);
                    let over = Owner::of_side(at.z) == Owner::Neighbour;
                    if owner == Owner::You && over {
                        self.rival.landed(at);
                    }
                }
                Event::Burst { kind, at, .. } if playing => self.tools.went_off(kind, at),
                Event::Stopped { board, kind, .. } if playing => {
                    self.tools.bumped(board, load(kind));
                }
                Event::Cracking { at, .. } if playing => self.tools.creaks(at),
                Event::KnockedOver {
                    who: Who::Neighbour,
                    ..
                } => _ = self.rival.knock_over(),
                Event::KnockedOver {
                    who: Who::Family(number),
                    ..
                } => self.family.knock_over(number),
                _ => {}
            }
        }
        if let Some((at, yaw)) = self.sim.landed(Owner::Neighbour) {
            self.rival.move_to(at, yaw);
        }
        self.family.lie(&self.sim);
        // The tools rest after the end, so what they report is old.
        let used = if playing { self.tools.events() } else { &[] };
        self.since_throw += STEP;
        if used.iter().any(threw) {
            self.since_throw = 0.0;
        }
        self.dust.step(&self.sim, used, self.tools.clouds());
        self.sky.step(&self.tools);
        self.count();
    }

    /// The way you walk. With a machine in your hands you go to the place behind it by yourself,
    /// unless you walk away from it.
    fn walk(&self, intent: &Intent) -> wars_sim::Intent {
        let mut walk = intent.walk();
        let pace = self.tools.pace(Owner::You);
        walk.forward *= pace;
        walk.right *= pace;
        walk.jump &= self.tools.moves(Owner::You).is_none();
        let free = walk.forward != 0.0 || walk.right != 0.0 || walk.jump;
        let Some(stand) = self.tools.stand(Owner::You) else {
            return walk;
        };
        if free || self.winner.is_some() {
            return walk;
        }
        let way = stand - self.sim.person().feet;
        let ahead = wars_sim::Intent { pitch: 0.0, ..walk }.look();
        let aside = Vector::new(-ahead.z, 0.0, ahead.x);
        // Full speed from half a metre away, and slower on the last bit.
        let [forward, right] = [ahead, aside]
            .map(|side| way.dot(side))
            .map(|metres| (metres * 2.0).clamp(-1.0, 1.0));
        wars_sim::Intent {
            forward,
            right,
            ..walk
        }
    }

    /// Opens or closes the door that you look at. The key then does nothing else.
    fn use_doors(&mut self, intent: &Intent) -> Intent {
        let you = Owner::You;
        let busy = self.tools.holds(you).is_some()
            || self.tools.moves(you).is_some()
            || self.tools.work(you).is_some();
        let free = !busy && self.sim.down(you) <= 0.0;
        let look = intent.walk().look();
        self.door = free.then(|| self.sim.door_ahead(look)).flatten();
        let pressed = intent.act && !self.acted;
        self.acted = intent.act;
        self.at_door &= intent.act;
        if pressed && let Some((door, _)) = self.door {
            self.sim.use_door(door);
            self.at_door = true;
        }
        Intent {
            act: intent.act && self.door.is_none() && !self.at_door,
            ..*intent
        }
    }

    /// The fight is over. Vehicles, animals and all else that is on its way moves on.
    fn rest(&mut self) {
        let eyes = [self.sim.person().eye(), self.rival.view().at + EYE];
        let people = eyes.map(|eye| Person {
            eye,
            ..Person::default()
        });
        let world = Houses {
            sim: &self.sim,
            doors: self.doors,
        };
        self.tools.rest(&people, &world);
        self.obey();
    }

    /// Both people use their tools, and the simulation does what comes of it.
    fn use_tools(&mut self, intent: &Intent) {
        let you = Person {
            intent: intent.tools(),
            eye: self.sim.person().eye(),
            down: self.sim.down(Owner::You) > 0.0,
            coins: self.coins(Owner::You),
        };
        let scene = Scene {
            foe: Foe {
                at: self.sim.person().feet,
                safe: you.down || self.sim.safe(Owner::You) > 0.0,
            },
            damage: self.damage(Owner::Neighbour),
            foe_damage: self.damage(Owner::You),
            coins: self.coins(Owner::Neighbour),
            targets: &self.targets,
            tools: &self.tools,
        };
        let world = Houses {
            sim: &self.sim,
            doors: self.doors,
        };
        let them = self.rival.step(&scene, &world);
        let scene = Scene {
            foe: Foe {
                at: self.rival.view().at,
                safe: self.rival.is_safe(),
            },
            damage: scene.foe_damage,
            foe_damage: scene.damage,
            coins: you.coins,
            ..scene
        };
        let family = self.family.step(you.feet(), &scene, &world);
        self.tools
            .step_with(&[you, them], &family, &self.jobs, &world);
        self.family.heard(self.tools.events());
        if self
            .truce
            .as_mut()
            .is_some_and(|truce| truce.step(&self.tools))
        {
            self.truce = None;
            self.rival.end_peace(ANSWERS);
            self.family.end_peace();
        }
        let rival = self.rival.view();
        self.sim
            .stand_at(Owner::Neighbour, Some(rival.at), rival.yaw);
        self.family.stand(&mut self.sim);
        self.sim
            .set_boards(self.tools.solids().map(|(id, solid)| Board {
                id,
                owner: solid.owner,
                at: solid.at,
                half: solid.half,
                yaw: solid.yaw,
            }));
        self.obey();
    }

    /// The simulation does what the tools want.
    fn obey(&mut self) {
        for order in self.tools.orders() {
            match *order {
                Order::Launch {
                    load,
                    owner,
                    at,
                    velocity,
                } => self.sim.launch(Missile {
                    kind: kind(load),
                    owner,
                    at,
                    velocity,
                }),
                Order::Patch { job, .. } => {
                    self.sim.patch(job as usize);
                    self.nailed = true;
                    self.jobs
                        .retain(|one| one.kind != JobKind::Hole || one.id != job);
                }
                Order::Burn { from, to, .. } => {
                    self.sim.burn(from, to);
                    self.dust.burn(to);
                }
                Order::Pay { owner, coins } => self.purses[owner.index()].spent += coins,
                Order::Give { from, coins } => {
                    self.purses[from.index()].spent += coins;
                    self.purses[from.other().index()].given += coins;
                }
                Order::Mud { at, radius } => self.sim.turn_to_mud(at, radius),
                Order::Hit {
                    at,
                    direction,
                    energy,
                    ..
                } => self.sim.swing(at, direction, energy),
                Order::KnockOver { who, push } => self.sim.knock_over(who, push),
                Order::Strike {
                    load,
                    owner,
                    at,
                    velocity,
                } => self.sim.strike(Strike {
                    kind: kind(load),
                    owner,
                    at,
                    velocity,
                }),
                Order::Soak {
                    at,
                    radius,
                    seconds,
                } => self.sim.soak(at, radius, seconds),
                Order::Blow {
                    owner,
                    from,
                    look,
                    reach,
                } => self.sim.blow(owner, from, look, reach),
                Order::Carry { object, at, yaw } => {
                    self.sim.hold_furniture(object.into(), at, yaw);
                }
                Order::Drop { object } => self.sim.drop_furniture(object.into()),
                Order::Prop { job, .. } => {
                    let this = |one: &Job| one.kind == JobKind::Cracking && one.id == job;
                    if let Some(place) = self.jobs.iter().position(this) {
                        let at = self.jobs.swap_remove(place).at;
                        self.sim.prop(job as usize, at);
                    }
                }
                Order::Undermine {
                    side,
                    corner,
                    from,
                    to,
                } => self.sim.undermine(side, corner, from, to),
                Order::Bite { at, direction } => self.sim.bite(at, direction),
                Order::Burst { kind, owner, at } => self.sim.burst(Burst { kind, owner, at }),
                Order::Eat {
                    at,
                    radius,
                    seconds,
                } => self.sim.eat(at, radius, seconds),
                Order::Whirl {
                    at,
                    radius,
                    height,
                    speed,
                } => self.sim.whirl(Whirl {
                    at,
                    radius,
                    height,
                    speed,
                }),
            }
        }
    }

    fn look_at_houses(&mut self) {
        self.jobs.clear();
        self.jobs.extend(self.sim.holes().iter().map(|hole| Job {
            id: hole.id as u32,
            owner: hole.owner,
            kind: JobKind::Hole,
            at: hole.at,
            out: hole.out,
        }));
        let eyes = [self.sim.person().eye(), self.rival.view().at + EYE];
        let rooms = self.sim.rooms().iter().enumerate();
        let cracking = rooms
            .filter(|(_, room)| cracks(room))
            .filter_map(|(id, room)| {
                Some(Job {
                    id: id as u32,
                    owner: room.owner,
                    kind: JobKind::Cracking,
                    at: support(&self.sim, id, eyes[room.owner.index()])?,
                    out: Vector::Y,
                })
            });
        self.jobs.extend(cracking);
        let pieces = self.sim.pieces();
        let yours: Vec<usize> = (0..pieces.len())
            .filter(|&i| pieces[i].owner == Owner::You && pieces[i].centre().y > 0.3)
            .filter(|&i| self.sim.piece_stands(i))
            .collect();
        self.targets.clear();
        let every = yours.len().div_ceil(TARGETS).max(1);
        self.targets.extend(
            yours
                .iter()
                .step_by(every)
                .map(|&i| self.sim.piece_pose(i).translation),
        );
        self.family.look(&self.sim, &self.tools);
    }

    /// Pays for the damage of this step and looks who has won.
    fn count(&mut self) {
        for owner in Owner::BOTH {
            let purse = &mut self.purses[owner.index()];
            let earned = (self.sim.damage_share(owner.other()) * COINS) as u32;
            purse.earned = purse.earned.max(earned);
        }
        if self.winner.is_none() {
            let down = |owner| self.damage(owner) >= self.win_share;
            if down(Owner::Neighbour) {
                self.winner = Some(Owner::You);
            } else if down(Owner::You) {
                self.lost_for += STEP;
                if self.lost_for > LAST_CHANCE {
                    self.winner = Some(Owner::Neighbour);
                }
            }
        }
    }

    /// Brings you back to your garden, for a player who is stuck. Returns whether it did.
    pub fn go_home(&mut self) -> bool {
        // The short way home is not for machines.
        self.tools.leave_behind(Owner::You);
        self.sim.go_home()
    }

    /// Soil chunks to draw again, at most `limit` of them.
    pub fn take_changed_chunks(&mut self, limit: usize) -> Vec<usize> {
        self.sim.take_changed_chunks(limit)
    }

    /// Pieces to draw as planks, if there are new ones. They may have been in an earlier list too.
    pub fn take_patched(&mut self) -> Vec<usize> {
        if !std::mem::take(&mut self.nailed) {
            return Vec::new();
        }
        let pieces = 0..self.sim.pieces().len();
        pieces.filter(|&i| self.sim.piece_patched(i)).collect()
    }

    pub fn dust_mut(&mut self) -> &mut Dust {
        &mut self.dust
    }

    #[must_use]
    pub fn sky(&self) -> &Sky {
        &self.sky
    }

    pub fn sky_mut(&mut self) -> &mut Sky {
        &mut self.sky
    }

    #[must_use]
    pub fn into_sim(self) -> Sim {
        self.sim
    }

    #[must_use]
    pub fn sim(&self) -> &Sim {
        &self.sim
    }

    #[must_use]
    pub fn tools(&self) -> &Tools {
        &self.tools
    }

    /// Makes the machines against this person fire at one place. For tests.
    pub fn fix_target(&mut self, foe: Owner, place: Option<Vector>) {
        self.tools.fix_target(foe, place);
    }

    #[must_use]
    pub fn rival(&self) -> &Rival {
        &self.rival
    }

    /// Whether the use key opens a door now, which is then closed, or closes one.
    #[must_use]
    pub fn opens_door(&self) -> Option<bool> {
        self.door.map(|(_, open)| !open)
    }

    /// What the tools did in the last step.
    #[must_use]
    pub fn tool_events(&self) -> &[wars_tools::Event] {
        if self.over > 0.0 {
            &[]
        } else {
            self.tools.events()
        }
    }

    /// The neighbour, `blend` of the way from the step before to the last one.
    #[must_use]
    pub fn neighbour(&self, blend: f32) -> Seen {
        if let Some(acts) = self.acts {
            return acts;
        }
        let (before, now) = (self.rival_before, self.rival.view());
        Seen {
            at: before.at.lerp(now.at, blend),
            ..now
        }
    }

    /// Seconds since the neighbour threw a rock, endless if they never did.
    #[must_use]
    pub fn since_throw(&self) -> f32 {
        self.since_throw
    }

    /// Share of a house that has come down, from 0 to 1.
    #[must_use]
    pub fn damage(&self, owner: Owner) -> f32 {
        self.sim.damage_share(owner)
    }

    /// How many rooms of a house have lost their support and fall soon.
    #[must_use]
    pub fn cracking(&self, owner: Owner) -> usize {
        let rooms = self.sim.rooms().iter();
        rooms
            .filter(|room| room.owner == owner && cracks(room))
            .count()
    }

    /// Share of a house that has to come down.
    #[must_use]
    pub fn win_share(&self) -> f32 {
        self.win_share
    }

    #[must_use]
    pub fn coins(&self, owner: Owner) -> u32 {
        self.purses[owner.index()].coins()
    }

    /// Who has won, if the fight is over, and for how many seconds it has been.
    #[must_use]
    pub fn winner(&self) -> Option<(Owner, f32)> {
        self.winner.map(|owner| (owner, self.over))
    }
}

fn cracks(room: &RoomState) -> bool {
    matches!(room.status, RoomStatus::Cracking { .. })
}

/// Where a support goes: the place in the room that is closest to the person, so that they can reach
/// it. None if there is nothing solid below the whole room.
fn support(sim: &Sim, id: usize, eye: Vector) -> Option<Vector> {
    let room = &sim.rooms()[id];
    let inside = Vector::splat(0.6);
    let (low, high) = (room.min + inside, room.max - inside);
    let closest = eye.clamp(low, high);
    let share = [0.0, 0.5, 1.0];
    let others = share.into_iter().flat_map(|x| {
        share.map(|z| {
            let at = low + (high - low) * Vector::new(x, 0.0, z);
            at.with_y(closest.y)
        })
    });
    std::iter::once(closest)
        .chain(others)
        .filter(|&at| sim.can_prop(id, at))
        .min_by(|a, b| a.distance(eye).total_cmp(&b.distance(eye)))
}

/// Where visitors ring: on the lawn, in front of the door that leads to the fence.
fn door(plot: &Plot, owner: Owner, house: &House) -> Vector {
    /// From the wall to a visitor, in metres.
    const APART: f32 = 1.1;
    let front = house.outline()[3];
    let doors = house.blocks.iter().flat_map(|block| {
        let [x, _] = block.at;
        let south = block.garden_doors().filter(|door| door.side == Side::South);
        south.map(move |door| x + door.at)
    });
    let x = doors.min_by(|a, b| a.abs().total_cmp(&b.abs()));
    plot.place(owner, [x.unwrap_or(0.0), 0.0, front + APART])
        .into()
}

/// Where the people played by the computer walk on this side.
fn ground(plot: &Plot, owner: Owner, house: &House) -> Ground {
    let [x, z] = plot.half;
    let [west, back, east, front] = house.outline();
    let (low, high) = plot.place_box(owner, [west, 0.0, back], [east, 3.0, front]);
    let [x0, z0, x1, z1] = house.shed().footprint();
    let shed = plot.place_box(owner, [x0, 0.0, z0], [x1, 2.0, z1]);
    let [start_x, start_z] = plot.start(owner);
    Ground {
        ground: match owner {
            Owner::You => (Vector::new(-x, 0.0, FENCE), Vector::new(x, 0.0, z)),
            Owner::Neighbour => (Vector::new(-x, 0.0, -z), Vector::new(x, 0.0, -FENCE)),
        },
        walls: vec![(low.into(), high.into()), (shed.0.into(), shed.1.into())],
        start: Vector::new(start_x, 0.0, start_z),
    }
}

#[cfg(test)]
mod tests {
    use wars_levels::campaign;
    use wars_tools::{Tool, Weapon, aim::aim};

    use super::*;

    fn first() -> Fight {
        with(Kit::default())
    }

    /// The first fight, with other tools for you.
    fn with(kit: Kit) -> Fight {
        let campaign = campaign().expect("the levels load");
        let houses = campaign.pair(0);
        let sim = Sim::new(houses, &campaign.rules);
        Fight::new(sim, houses, &campaign.rules, [kit, Kit::default()], 1)
    }

    /// Digs all footings of one house away.
    fn undermine(fight: &mut Fight, owner: Owner) {
        let feet: Vec<Vector> = fight.sim.footings(owner).collect();
        for foot in feet {
            fight.sim.dig_at(foot - Vector::Y * 0.4, 1.2);
        }
    }

    fn run(fight: &mut Fight, seconds: f32, intent: Intent) {
        for _ in 0..(seconds / STEP) as usize {
            fight.step(&intent);
        }
    }

    #[test]
    fn whoever_loses_their_house_loses_the_fight() {
        for (undermined, winner) in [
            (&[Owner::Neighbour][..], Owner::You),
            (&[Owner::You], Owner::Neighbour),
            (&Owner::BOTH, Owner::You),
        ] {
            let mut fight = first();
            for owner in undermined {
                undermine(&mut fight, *owner);
            }
            run(&mut fight, 9.0, Intent::default());
            let (won, seconds) = fight.winner().expect("it is over");
            assert_eq!(won, winner);
            assert!(seconds > 1.0, "the rest may fall in peace");
        }
    }

    #[test]
    fn damage_pays_and_a_call_costs() {
        let mut fight = first();
        fight.purses[0].earned = 150;
        let eye = fight.sim.person().eye();
        // Over the edge of the roof, not at the wall below it.
        let roof = Vector::new(0.5, 7.0, -10.5);
        let aim = aim(Weapon::Phone, eye, roof).expect("in sight");
        let call = |fire| Intent {
            yaw: aim.yaw,
            pitch: aim.pitch,
            tool: Tool::PLANE,
            fire,
            ..Intent::default()
        };
        fight.step(&call(false));
        fight.step(&call(true));
        assert_eq!(fight.coins(Owner::You), 50);
        run(&mut fight, 13.0, call(false));
        let earned = (fight.damage(Owner::Neighbour) * COINS) as u32;
        assert!(earned > 10, "{earned}");
        assert_eq!(fight.purses[0].earned, earned.max(150));
    }

    #[test]
    fn a_plane_flies_away_after_the_last_hit() {
        let mut fight = first();
        fight.purses[0].earned = 100;
        let roof = Vector::new(0.5, 7.0, -10.5);
        let aim = aim(Weapon::Phone, fight.sim.person().eye(), roof).expect("in sight");
        let call = |fire| Intent {
            yaw: aim.yaw,
            pitch: aim.pitch,
            tool: Tool::PLANE,
            fire,
            ..Intent::default()
        };
        fight.step(&call(false));
        fight.step(&call(true));
        undermine(&mut fight, Owner::Neighbour);
        while fight.winner().is_none() {
            fight.step(&call(false));
        }
        for _ in 0..240 {
            let place = |fight: &Fight| fight.tools.planes().next().map(|one| one.position(1.0));
            let before = place(&fight).expect("it is in the air");
            fight.step(&call(false));
            let now = place(&fight).expect("it is in the air");
            assert!(now.distance(before) > 0.2, "it hangs at {now}");
        }
    }

    #[test]
    fn the_neighbour_waits_and_then_attacks() {
        let mut fight = first();
        run(&mut fight, 9.5, Intent::default());
        assert_eq!(fight.damage(Owner::You), 0.0);
        run(&mut fight, 60.0, Intent::default());
        assert!(fight.damage(Owner::You) > 0.0);
    }

    #[test]
    fn a_stuck_player_comes_back_to_the_garden() {
        let mut fight = first();
        let start = fight.sim.person().feet;
        let walk = Intent {
            forward: -1.0,
            right: 1.0,
            ..Intent::default()
        };
        run(&mut fight, 2.0, walk);
        assert!(fight.sim.person().feet.distance(start) > 3.0);
        assert!(fight.go_home());
        assert_eq!(fight.sim.person().feet, start);
    }

    #[test]
    fn a_rock_knocks_grandpa_over_and_he_goes_on_after_that() {
        let mut fight = with(Kit::new([]));
        fight.invite(&[Helper {
            who: Relative::Grandpa,
            rest: 1.0,
        }]);
        run(&mut fight, 1.0, Intent::default());
        let order = Command::Attack {
            tool: Tool::Rocks,
            at: Vector::new(-2.0, 1.5, -8.0),
        };
        assert!(fight.family.ask(Relative::Grandpa, order));
        let grandpa = |fight: &Fight| fight.family.states().next().expect("he is here");
        let shown = fight.family.shown(1.0).next().expect("he is here");
        let chest = shown.seen.at + Vector::Y;
        fight.sim.launch(Missile {
            kind: MissileKind::Rock,
            owner: Owner::Neighbour,
            at: chest - Vector::Z * 3.0,
            velocity: Vector::Z * 14.0,
        });
        run(&mut fight, 0.5, Intent::default());
        assert!(grandpa(&fight).down);
        run(&mut fight, 6.0, Intent::default());
        assert!(!grandpa(&fight).down);
        assert_eq!(grandpa(&fight).command, Some(order));
    }
}
