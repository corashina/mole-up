//! One fight while it is played: the simulation, the tools and the neighbour, and everything that
//! joins them. It decides who wins. It knows nothing about the browser.

use wars_core::Relative;
use wars_levels::{House, Plot, Rules, Side};
use wars_rival::{Character, Command, Foe, Rival, Scene, View as Seen, Yard as Ground};
use wars_sim::{
    Board, Event, Missile, MissileKind, Owner, RoomState, RoomStatus, STEP, Sim, Strike, Vector,
};
use wars_tools::{
    Event as Used, Job, JobKind, Kit, Load, Order, Parcel, Person, Tool, Tools, Wall, World, Yard,
};

use crate::{Dust, Family, Helper, Intent, obstacles};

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
    /// Seconds since the end.
    over: f32,
}

impl Fight {
    /// `sim` must be new and have the same `houses`: yours and the neighbour's. `kits` are what you
    /// and the neighbour bring. `seed` decides what happens by chance.
    #[must_use]
    pub fn new(sim: Sim, houses: [&House; 2], rules: &Rules, kits: [Kit; 2], seed: u64) -> Self {
        let plot = Plot::new(houses, rules);
        let character = Character::of(&houses[Owner::Neighbour.index()].id);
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
            over: 0.0,
            sim,
        }
    }

    /// Takes some of your family along. Call it once, before the first step.
    pub fn invite(&mut self, helpers: &[Helper]) {
        self.family.invite(helpers);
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
            self.tools.rest();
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
                Event::Stopped { board, kind, .. } if playing => {
                    self.tools.bumped(board, load(kind));
                }
                Event::Cracking { at, .. } if playing => self.tools.creaks(at),
                Event::KnockedOver {
                    owner: Owner::Neighbour,
                    ..
                } => _ = self.rival.knock_over(),
                _ => {}
            }
        }
        if playing {
            self.family.hits(&self.sim, |kind| load(kind).reach());
        }
        // The tools rest after the end, so what they report is old.
        let used = if playing { self.tools.events() } else { &[] };
        self.since_throw += STEP;
        if used.iter().any(threw) {
            self.since_throw = 0.0;
        }
        self.dust.step(&self.sim, used);
        self.count();
    }

    /// The way you walk. With a machine in your hands you go to the place behind it by yourself,
    /// unless you walk away from it.
    fn walk(&self, intent: &Intent) -> wars_sim::Intent {
        let mut walk = intent.walk();
        let pace = self.tools.pace(Owner::You);
        walk.forward *= pace;
        walk.right *= pace;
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
        let busy = self.tools.holds(you).is_some() || self.tools.work(you).is_some();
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
        self.sim.set_neighbour(Some(self.rival.view().at));
        self.sim
            .set_boards(self.tools.solids().map(|(id, solid)| Board {
                id,
                owner: solid.owner,
                at: solid.at,
                half: solid.half,
                yaw: solid.yaw,
            }));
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
                Order::KnockOver { who } => self.sim.knock_over(who),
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
    let [start_x, start_z] = plot.start(owner);
    Ground {
        ground: match owner {
            Owner::You => (Vector::new(-x, 0.0, FENCE), Vector::new(x, 0.0, z)),
            Owner::Neighbour => (Vector::new(-x, 0.0, -z), Vector::new(x, 0.0, -FENCE)),
        },
        walls: vec![(low.into(), high.into())],
        start: Vector::new(start_x, 0.0, start_z),
    }
}

#[cfg(test)]
mod tests {
    use wars_levels::campaign;
    use wars_tools::{Item, Tool, Weapon, aim::aim};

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
    fn moles_and_goats_pay_for_what_they_break() {
        // The garden shed is all wood.
        for item in [Item::Moles, Item::Goats] {
            let mut fight = with(Kit::new([item]));
            // This neighbour never sees the animals, and holds no room up.
            let campaign = campaign().expect("the levels load");
            let houses = campaign.pair(0);
            let who = Character {
                alertness: 0.0,
                repair_pause: None,
                ..Character::pensioner()
            };
            let plot = Plot::new(houses, &campaign.rules);
            let yard = ground(&plot, Owner::Neighbour, houses[1]);
            fight.rival = Rival::new(Owner::Neighbour, who, yard, 1);
            let eye = fight.sim.person().eye();
            let wall = Vector::new(3.0, 1.0, -8.0);
            let aim = aim(Weapon::Phone, eye, wall).expect("in sight");
            let send = |fire| Intent {
                yaw: aim.yaw,
                pitch: aim.pitch,
                tool: Tool::Item(item),
                fire,
                ..Intent::default()
            };
            fight.step(&send(false));
            fight.step(&send(true));
            assert!(!fight.tools.animals().is_empty(), "{item:?}");
            for _ in 0..3600 {
                fight.step(&send(false));
            }
            assert!(fight.tools.animals().is_empty(), "{item:?}");
            assert!(fight.damage(Owner::Neighbour) > 0.02, "{item:?}");
            assert!(fight.coins(Owner::You) > 10, "{item:?}");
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
    fn a_catapult_is_in_the_way() {
        let mut fight = first();
        let at = fight.tools.catapult(Owner::You).at;
        let aside = Intent {
            right: -1.0,
            ..Intent::default()
        };
        run(&mut fight, 2.0, aside);
        let beside = fight.sim.person().feet.x - at.x;
        assert!((0.9..1.1).contains(&beside), "it is in the way: {beside}");
    }

    #[test]
    fn you_stand_behind_the_slingshot_that_you_hold() {
        let slingshot = Item::Slingshot;
        let mut fight = with(Kit::new([slingshot]));
        let body = fight.tools.body(Owner::You, slingshot);
        let at = body.expect("it stands").at;
        for _ in 0..600 {
            let way = at - fight.sim.person().feet;
            if way.length() < 1.8 {
                break;
            }
            // At yaw 0, forward is along -Z.
            let [right, forward] = [way.x, -way.z].map(|m| m.clamp(-1.0, 1.0));
            fight.step(&Intent {
                right,
                forward,
                ..Intent::default()
            });
        }
        let act = true;
        fight.step(&Intent {
            act,
            ..Intent::default()
        });
        for yaw in [0.0, 0.9, -0.9] {
            let aim = Intent {
                yaw,
                ..Intent::default()
            };
            run(&mut fight, 2.0, aim);
            assert_eq!(
                fight.tools.holds(Owner::You),
                Some(slingshot),
                "turned to {yaw}"
            );
            let way = at - fight.sim.person().feet;
            let ahead = way.dot(aim.walk().look());
            assert!((ahead - 2.1).abs() < 0.1, "turned to {yaw}: {way}");
            assert!((way.length() - 2.28).abs() < 0.1, "turned to {yaw}: {way}");
        }
        let forward = -1.0;
        run(
            &mut fight,
            1.0,
            Intent {
                forward,
                ..Intent::default()
            },
        );
        assert_eq!(fight.tools.holds(Owner::You), None, "walking away lets go");
    }

    #[test]
    fn supports_are_offered_only_where_they_stand() {
        let mut fight = first();
        let corner = Vector::new(5.0, 0.0, 8.0);
        let mut feet: Vec<Vector> = fight.sim.footings(Owner::You).collect();
        feet.sort_by(|a, b| a.distance(corner).total_cmp(&b.distance(corner)));
        let mut feet = feet.into_iter();
        while fight.cracking(Owner::You) == 0 {
            let foot = feet.next().expect("a room cracks before the last one");
            fight.sim.dig_at(foot - Vector::Y * 0.4, 1.0);
            fight.step(&Intent::default());
        }
        let cracking = fight.sim.rooms().iter().position(cracks);
        let id = cracking.expect("one cracks");
        let (low, high) = (fight.sim.rooms()[id].min, fight.sim.rooms()[id].max);
        let eye = fight.sim.person().eye();
        let at = support(&fight.sim, id, eye).expect("there is some ground left");
        assert!(at.cmpge(low).all() && at.cmple(high).all());
        assert!(fight.sim.prop(id, at));

        for x in 0..6 {
            for z in 0..6 {
                let share = Vector::new(x as f32, 0.0, z as f32) / 5.0;
                let below = low + (high - low) * share;
                fight.sim.dig_at(below - Vector::Y * 0.5, 1.5);
            }
        }
        assert_eq!(support(&fight.sim, id, eye), None);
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
}
