//! Lets the neighbour fight a scripted player, with the real tools and two real houses that break.
//! Shows how long fights take and who wins. The quick tests in `tests/rules/fight.rs` use the damage
//! that this measures.
//! Usage: duel [id of a house | all] [fights] [beginner | average | skilled | stubborn] [here | family | grandpa | son | with:<tools> | +<tools> | defended] [toughness]
//!
//! The person who lives in the house plays it, with the tools that they bring. The player lives in
//! the brick cottage and has what the prizes of all fights before this one can pay for. With `here`
//! at the end everybody fights in the cottage, which compares the people without their houses. With
//! `family` the player buys their family as soon as they can, and gives orders in the fight, or with
//! `grandpa` or `son` only that one. `with:catapult,gnomes` gives the player exactly these tools.
//! `+trampoline,paint_balloon` gives both sides these tools too. With `defended` the neighbour never
//! attacks, but has ten tools to defend and support, and blocks at the perfect moment. A number at
//! the end takes the place of the toughness in the file of the house, to try one out.

use std::collections::{BTreeMap, BTreeSet};

use wars_core::{Owner, Parcel, Relative, Who};
use wars_levels::{Campaign, House, PartKind, Plot};
use wars_rival::{Character, Command, Foe, Rival, Scene, Yard};
use wars_sim::{Burst, Event as Seen, Missile, MissileKind, RoomStatus, Sim, Strike, Whirl};
use wars_tools::{
    BurstKind, Event, Flyer, Item, Job, JobKind, Kit, Load, Moment, Order, STEP, Tool, Tools, Vec3,
    Wall, Way, World,
};

const WIN: f32 = 0.7;
const COINS_FOR_A_HOUSE: f32 = 700.0;
/// What a player still has of these coins after a win, when they phoned once or twice.
const KEPT: u32 = 350;
/// Fights that take longer end without a winner, in seconds.
const LIMIT: f32 = 900.0;

/// Ten tools that break no wall by themselves.
const DEFENDS: &[(&str, f32)] = &[
    ("trampoline", 0.9),
    ("butterfly_net", 0.9),
    ("rug", 0.9),
    ("leaf_blower", 0.9),
    ("cardboard_house", 0.9),
    ("mattress", 0.9),
    ("mirror", 0.9),
    ("barbecue", 0.8),
    ("party_speaker", 0.8),
    ("paint_balloon", 0.8),
];

/// Who the script and the neighbour are in the simulation. The script walks by itself, so it is not
/// "you".
const WHO: [Who; 2] = [Who::Family(0), Who::Neighbour];
/// Takes the place of the first helper there, whose number the script has. Nothing can knock over a
/// second one.
const HELPER: Who = Who::Family(1);
/// The script gives an order this often, in seconds.
const ORDER_PAUSE: f32 = 15.0;

struct Houses<'a>(&'a Sim);

impl World for Houses<'_> {
    fn ray(&self, from: Vec3, to: Vec3) -> Option<Vec3> {
        let way = to - from;
        let reach = way.length();
        (reach > 0.0)
            .then(|| self.0.look_at(from, way / reach, reach))?
            .map(|seen| seen.at)
    }

    fn furniture(&self, near: Vec3, reach: f32) -> Option<(Parcel, Vec3)> {
        self.0.parcel(self.0.furniture_near(near, reach)?)
    }

    fn corner(&self, side: Owner, near: Vec3) -> Option<Vec3> {
        self.0.corner(side, near)
    }

    fn wood(&self, side: Owner, near: Vec3) -> Option<Wall> {
        let (at, out) = self.0.wooden_wall(side, near)?;
        Some(Wall { at, out })
    }

    fn flying(&self) -> Vec<Flyer> {
        let flying = self.0.flying().iter().filter(|one| one.lies.is_none());
        let flying = flying.map(|one| Flyer {
            id: one.id,
            load: load(one.missile.kind),
            owner: one.missile.owner,
            at: one.missile.at,
            velocity: one.missile.velocity,
        });
        flying.collect()
    }
}

fn kind(load: Load) -> MissileKind {
    match load {
        Load::Rock => MissileKind::Rock,
        Load::Stone => MissileKind::Stone,
        Load::Piano => MissileKind::Piano,
        Load::Bathtub => MissileKind::Bathtub,
        Load::Potato => MissileKind::Potato,
        Load::Gnome => MissileKind::Gnome,
        Load::Shard => MissileKind::Shard,
        Load::BowlingBall => MissileKind::BowlingBall,
        Load::FlowerPot => MissileKind::FlowerPot,
        Load::FryingPan => MissileKind::FryingPan,
        Load::Rocket => MissileKind::Rocket,
        Load::Mower => MissileKind::Mower,
        Load::TennisBall => MissileKind::TennisBall,
        Load::Balloon => MissileKind::Balloon,
        Load::Hailstone => MissileKind::Hailstone,
        Load::Furniture(parcel) => MissileKind::Furniture(parcel),
    }
}

fn load(kind: MissileKind) -> Load {
    match kind {
        MissileKind::Rock => Load::Rock,
        MissileKind::Stone => Load::Stone,
        MissileKind::Piano => Load::Piano,
        MissileKind::Bathtub => Load::Bathtub,
        MissileKind::Potato => Load::Potato,
        MissileKind::Gnome => Load::Gnome,
        MissileKind::Shard => Load::Shard,
        MissileKind::BowlingBall => Load::BowlingBall,
        MissileKind::FlowerPot => Load::FlowerPot,
        MissileKind::FryingPan => Load::FryingPan,
        MissileKind::Rocket => Load::Rocket,
        MissileKind::Mower => Load::Mower,
        MissileKind::TennisBall => Load::TennisBall,
        MissileKind::Balloon => Load::Balloon,
        MissileKind::Hailstone => Load::Hailstone,
        MissileKind::Furniture(parcel) => Load::Furniture(parcel),
    }
}

/// Middles of the walls and the roof of a house that still stand.
fn targets(sim: &Sim, owner: Owner) -> Vec<Vec3> {
    let pieces = sim.pieces().iter().enumerate();
    pieces
        .filter(|(i, p)| {
            let hard = matches!(p.kind, PartKind::Wall | PartKind::Roof);
            p.owner == owner && hard && p.centre().y > 0.3 && sim.piece_stands(*i)
        })
        .map(|(_, p)| p.centre())
        .collect()
}

fn jobs(sim: &Sim, eyes: [Vec3; 2]) -> Vec<Job> {
    let holes = sim.holes().into_iter().map(|hole| Job {
        id: hole.id as u32,
        owner: hole.owner,
        kind: JobKind::Hole,
        at: hole.at,
        out: hole.out,
    });
    let rooms = sim.rooms().iter().enumerate();
    let rooms = rooms
        .filter(|(_, r)| matches!(r.status, RoomStatus::Cracking { .. }))
        .map(|(i, room)| Job {
            id: i as u32,
            owner: room.owner,
            kind: JobKind::Cracking,
            // The place in the room that is closest to the person.
            at: eyes[room.owner.index()].clamp(room.min + 0.6, room.max - 0.6),
            out: Vec3::Y,
        });
    holes.chain(rooms).collect()
}

#[derive(Default)]
struct Count {
    /// How often each tool was used, and which share of the house it broke.
    tools: BTreeMap<&'static str, (u32, f32)>,
    patched: u32,
    propped: u32,
    knocked: u32,
    rooms: u32,
    /// Blocks, the perfect ones first, and the coins for them.
    blocks: [u32; 3],
}

fn name(load: Load) -> &'static str {
    match load {
        Load::Rock => "rocks",
        Load::Stone => "stones",
        Load::Piano | Load::Bathtub => "planes",
        Load::Potato => "potatoes",
        Load::Gnome | Load::Shard => "gnomes",
        Load::BowlingBall => "bowling balls",
        Load::FlowerPot => "flower pots",
        Load::FryingPan => "pans",
        Load::Rocket => "rockets",
        Load::Mower => "mowers",
        Load::TennisBall => "tennis balls",
        Load::Balloon => "paint",
        Load::Hailstone => "hailstones",
        Load::Furniture(_) => "furniture",
    }
}

/// The tool behind something that went off without flying there.
fn blast(kind: BurstKind) -> &'static str {
    match kind {
        BurstKind::Stars => "rockets",
        BurstKind::Backfire => "mowers",
        BurstKind::Lightning => "lightning",
        BurstKind::Dust => "furniture",
        _ => "swings",
    }
}

impl Count {
    fn uses(&mut self, tool: &'static str) {
        self.tools.entry(tool).or_default().0 += 1;
    }
}

/// The orders of a player who looks around now and then: the first helper attacks, the second one
/// loads the machines, and both repair once your own house is far behind.
fn command(number: usize, turn: usize, scene: &Scene) -> Command {
    let kit = scene.tools.kit(Owner::You);
    let machines = kit.items().any(|item| item.way() == Way::Machine);
    if number == 1 && scene.damage > scene.foe_damage + 0.1 {
        Command::Repair
    } else if number == 1 && machines {
        Command::Machines
    } else {
        // Three orders for each place, so that a wall gets a hole.
        let at = scene.targets[(turn / 3 * 97 + number * 31) % scene.targets.len()];
        let tool = Tool::Rocks;
        Command::Attack { tool, at }
    }
}

struct Outcome {
    seconds: f32,
    damage: [f32; 2],
    counts: [Count; 2],
}

fn fight(
    campaign: &Campaign,
    houses: [&House; 2],
    people: [&Character; 2],
    kits: [Kit; 2],
    family: &[Relative],
    seed: u64,
) -> Outcome {
    let plot = Plot::new(houses, &campaign.rules);
    let mut sim = Sim::new(houses, &campaign.rules);
    let on_side = |owner: Owner, x: f32, z: f32| Vec3::new(x * owner.sign(), 0.0, z * owner.sign());
    let mut tools = Tools::with_kits(Owner::BOTH.map(wars_tools::Yard::new), kits, seed as u32);
    for owner in Owner::BOTH {
        tools.stare(owner, people[owner.index()].machines_stare);
    }
    let yard = |owner: Owner| {
        let [x, z] = plot.half;
        let (a, b) = (on_side(owner, -x, 0.5), on_side(owner, x, z));
        let [west, back, east, front] = houses[owner.index()].outline();
        let (min, max) = plot.place_box(owner, [west, 0.0, back], [east, 0.0, front]);
        let [x, z] = plot.start(owner);
        Yard {
            ground: (a.min(b), a.max(b)),
            walls: vec![(min.into(), max.into())],
            start: Vec3::new(x, 0.0, z),
        }
    };
    let mut rivals = Owner::BOTH.map(|owner| {
        let who = people[owner.index()].clone();
        Rival::new(owner, who, yard(owner), seed * 2 + owner.index() as u64)
    });
    let helpers = family.iter().enumerate().map(|(number, who)| {
        let who = match who {
            Relative::Grandpa => Character::grandpa(),
            Relative::Son => Character::son(),
        };
        Rival::helper(number, who, yard(Owner::You), seed + 1 + number as u64)
    });
    let mut helpers: Vec<_> = helpers.collect();

    let mut coins = [0.0_f32; 2];
    let mut before = [0.0_f32; 2];
    let mut counts = [Count::default(), Count::default()];
    // What hit each house last, to say what the damage came from.
    let mut last_hit = ["nothing"; 2];
    let mut burnt = [-1_i32; 2];
    let mut spots = [Vec::new(), Vec::new()];
    let mut work = Vec::new();
    let mut step = 0;
    loop {
        if step % 30 == 0 {
            spots = Owner::BOTH.map(|o| targets(&sim, o));
        }
        if step % 15 == 0 {
            let eyes = [0, 1].map(|i| rivals[i].view().at + Vec3::Y * 1.6);
            work = jobs(&sim, eyes);
        }
        let at = Owner::BOTH.map(|o| Foe {
            at: rivals[o.index()].view().at,
            safe: rivals[o.index()].is_safe() || tools.hidden(o),
        });
        let people = Owner::BOTH.map(|owner| {
            let foe = owner.other();
            let scene = Scene {
                foe: at[foe.index()],
                damage: sim.damage_share(owner),
                foe_damage: sim.damage_share(foe),
                coins: coins[owner.index()] as u32 + tools.earned(owner),
                targets: &spots[foe.index()],
                tools: &tools,
            };
            rivals[owner.index()].step(&scene, &Houses(&sim))
        });
        let scene = Scene {
            foe: at[1],
            damage: sim.damage_share(Owner::You),
            foe_damage: sim.damage_share(Owner::Neighbour),
            coins: coins[0] as u32 + tools.earned(Owner::You),
            targets: &spots[1],
            tools: &tools,
        };
        let family: Vec<_> = helpers
            .iter_mut()
            .enumerate()
            .map(|(number, helper)| {
                let every = (ORDER_PAUSE / STEP) as usize;
                if (step as usize).is_multiple_of(every) && !scene.targets.is_empty() {
                    helper.ask(command(number, step as usize / every, &scene));
                }
                helper.mind([at[0].at]);
                helper.step(&scene, &Houses(&sim))
            })
            .collect();
        if let Some(helper) = helpers.first() {
            let view = helper.view();
            sim.stand_at(HELPER, Some(view.at), view.yaw);
        }
        for (who, rival) in WHO.into_iter().zip(&rivals) {
            let view = rival.view();
            sim.stand_at(who, Some(view.at), view.yaw);
        }
        tools.step_with(&people, &family, &work, &Houses(&sim));
        for order in tools.orders() {
            match *order {
                Order::Launch {
                    load,
                    owner,
                    at,
                    velocity,
                } => {
                    counts[owner.index()].uses(name(load));
                    sim.launch(Missile {
                        kind: kind(load),
                        owner,
                        at,
                        velocity,
                    });
                }
                Order::Take { id } => sim.take(id),
                Order::Return {
                    id,
                    owner,
                    velocity,
                } => sim.send_back(id, owner, velocity),
                Order::Patch { owner, job } => {
                    counts[owner.index()].patched += u32::from(sim.patch(job as usize));
                    work.retain(|j| j.kind != JobKind::Hole || j.id != job);
                }
                Order::Strike {
                    load,
                    owner,
                    at,
                    velocity,
                } => {
                    counts[owner.index()].uses(name(load));
                    last_hit[owner.other().index()] = name(load);
                    sim.strike(Strike {
                        kind: kind(load),
                        owner,
                        at,
                        velocity,
                    });
                }
                Order::Soak {
                    at,
                    radius,
                    seconds,
                } => sim.soak(at, radius, seconds),
                Order::Blow {
                    owner,
                    from,
                    look,
                    reach,
                } => sim.blow(owner, from, look, reach),
                Order::Prop { owner, job } => {
                    let this = |j: &Job| j.kind == JobKind::Cracking && j.id == job;
                    if let Some(place) = work.iter().position(this) {
                        let at = work.swap_remove(place).at;
                        counts[owner.index()].propped += u32::from(sim.prop(job as usize, at));
                    }
                }
                Order::Pay {
                    owner,
                    coins: price,
                } => coins[owner.index()] -= price as f32,
                Order::Mud { at, radius } => {
                    let foe = Owner::of_side(at.z);
                    counts[foe.other().index()].uses("floods");
                    last_hit[foe.index()] = "floods";
                    sim.turn_to_mud(at, radius);
                }
                Order::Hit {
                    owner,
                    at,
                    direction,
                    energy,
                } => {
                    counts[owner.index()].uses("swings");
                    last_hit[owner.other().index()] = "swings";
                    sim.swing(at, direction, energy);
                }
                Order::KnockOver { who, push } => {
                    sim.knock_over(WHO[who.side().index()], push);
                }
                Order::Carry { object, at, yaw } => sim.hold_furniture(object.into(), at, yaw),
                Order::Drop { object } => sim.drop_furniture(object.into()),
                Order::Give {
                    from,
                    coins: handed,
                } => {
                    coins[from.index()] -= handed as f32;
                    coins[from.other().index()] += handed as f32;
                }
                Order::Burn { owner, from, to } => {
                    if step > burnt[owner.index()] + 1 {
                        counts[owner.index()].uses("beams");
                    }
                    burnt[owner.index()] = step;
                    last_hit[Owner::of_side(to.z).index()] = "beams";
                    sim.burn(from, to);
                }
                Order::Undermine {
                    side,
                    corner,
                    from,
                    to,
                } => {
                    last_hit[side.index()] = Item::Moles.id();
                    sim.undermine(side, corner, from, to);
                }
                Order::Bite { at, direction } => {
                    last_hit[Owner::of_side(at.z).index()] = Item::Goats.id();
                    sim.bite(at, direction);
                }
                Order::Burst { kind, owner, at } => {
                    last_hit[owner.other().index()] = blast(kind);
                    sim.burst(Burst { kind, owner, at });
                }
                Order::Eat {
                    at,
                    radius,
                    seconds,
                } => sim.eat(at, radius, seconds),
                Order::Whirl {
                    at,
                    radius,
                    height,
                    speed,
                } => {
                    let hit = Owner::of_side(at.z);
                    let storm = tools.storms().find(|s| Owner::of_side(s.at.z) == hit);
                    let of = |item: &&Item| item.storm() == storm.map(|s| s.kind);
                    let item = Item::ALL.iter().find(of).unwrap_or(&Item::Storm);
                    last_hit[hit.index()] = item.id();
                    sim.whirl(Whirl {
                        at,
                        radius,
                        height,
                        speed,
                    });
                }
            }
        }
        for seen in tools.events() {
            if let Event::Blocked {
                owner,
                coins,
                perfect,
                ..
            } = *seen
            {
                let blocks = &mut counts[owner.index()].blocks;
                blocks[usize::from(!perfect)] += 1;
                blocks[2] += coins;
            }
            if let Event::Used {
                owner,
                item,
                moment: Moment::Warns,
                ..
            } = *seen
                && item.storm().is_some()
            {
                counts[owner.index()].uses(item.id());
            }
            if let Event::Used {
                owner,
                item,
                moment,
                ..
            } = *seen
            {
                let what = match (item, moment) {
                    (Item::Barbecue, Moment::Ends) => "golden sausage",
                    (Item::Barbecue, Moment::Spoils) => "burnt sausage",
                    (Item::Barbecue, Moment::Stopped) => "grill knocked over",
                    (Item::RemoteCar, Moment::Works) => "car takes something",
                    (Item::RemoteCar, Moment::Ends) => "car comes home",
                    (Item::RemoteCar, Moment::Stopped) => "car is lost",
                    (Item::PartySpeaker, Moment::Fires) => "party",
                    (Item::PartySpeaker, Moment::Works) => "beat",
                    _ => "",
                };
                if !what.is_empty() {
                    counts[owner.index()].uses(what);
                }
            }
            if let Event::Used {
                owner,
                item: item @ (Item::Moles | Item::Dog | Item::Goats | Item::Bees),
                moment: Moment::Fires,
                ..
            } = *seen
            {
                counts[owner.index()].uses(item.id());
            }
        }
        sim.step(&wars_sim::Intent::default());

        for seen in sim.events() {
            match *seen {
                Seen::Hit {
                    kind,
                    owner,
                    at,
                    material,
                    ..
                } => {
                    tools.hit(load(kind), at);
                    if owner != Owner::of_side(at.z) {
                        rivals[owner.other().index()].landed(at);
                    }
                    if material.is_some() && Owner::of_side(at.z) != owner {
                        last_hit[owner.other().index()] = name(load(kind));
                    }
                }
                Seen::BlownBack { id, owner, .. } => tools.blown_back(owner, id),
                Seen::Burst { kind, at, .. } => {
                    tools.went_off(kind, at);
                }
                Seen::Cracking { room, .. } => {
                    counts[sim.rooms()[room].owner.index()].rooms += 1;
                }
                Seen::KnockedOver { who, .. } => {
                    if let (HELPER, Some(helper)) = (who, helpers.first_mut()) {
                        helper.knock_over();
                    } else if let Some(i) = WHO.iter().position(|one| *one == who) {
                        counts[i].knocked += u32::from(rivals[i].knock_over());
                    }
                }
                _ => {}
            }
        }
        for (who, rival) in WHO.into_iter().zip(&mut rivals) {
            if let Some((at, yaw)) = sim.landed(who) {
                rival.move_to(at, yaw);
            }
        }
        if let (Some((at, yaw)), Some(helper)) = (sim.landed(HELPER), helpers.first_mut()) {
            helper.move_to(at, yaw);
        }
        let damage = Owner::BOTH.map(|o| sim.damage_share(o));
        for owner in Owner::BOTH {
            let (i, foe) = (owner.index(), owner.other().index());
            let more = damage[foe] - before[foe];
            coins[i] += more * COINS_FOR_A_HOUSE;
            counts[i].tools.entry(last_hit[foe]).or_default().1 += more;
        }
        before = damage;
        step += 1;
        let seconds = step as f32 * STEP;
        if damage.iter().any(|d| *d >= WIN) || seconds >= LIMIT {
            return Outcome {
                seconds,
                damage,
                counts,
            };
        }
    }
}

/// What a player can have bought when they have beaten so many neighbours: of all that is in the
/// shop and that the prizes pay for, the ten tools that they like best.
fn bought(campaign: &Campaign, beaten: usize, family: &[Relative]) -> (Kit, Vec<Relative>) {
    let player = Character::average();
    let goods = campaign.stock.goods.iter().filter(|one| {
        let mut past = campaign.neighbours[..beaten].iter();
        one.after.is_some_and(|after| after <= beaten) || past.any(|n| n.favourite == one.id)
    });
    let goods: Vec<_> = goods.collect();
    let prizes = campaign.houses[..beaten]
        .iter()
        .map(|house| house.payout + KEPT);
    let mut purse = campaign.stock.start_coins + prizes.sum::<u32>();
    let mut pay = |price: u32| {
        let enough = price <= purse;
        purse -= if enough { price } else { 0 };
        enough
    };
    let mut come = Vec::new();
    for one in goods.iter() {
        let relative = family.iter().copied().find(|who| who.id() == one.id);
        come.extend(relative.filter(|_| pay(one.price)));
    }
    let items = goods
        .iter()
        .filter_map(|one| Some((Item::from_id(&one.id)?, one.price)));
    let mut liked: Vec<_> = items
        .filter(|(item, _)| player.likes(*item) > 0.0)
        .collect();
    liked.sort_by(|(a, _), (b, _)| player.likes(*b).total_cmp(&player.likes(*a)));
    let kit = liked.into_iter().filter(|(_, price)| pay(*price));
    (Kit::new(kit.map(|(item, _)| item)), come)
}

fn main() {
    let words: Vec<String> = std::env::args().skip(1).collect();
    let word = |i: usize| words.get(i).map(String::as_str);
    let id = word(0).unwrap_or("brick_cottage");
    let fights: u64 = word(1).map_or(8, |n| n.parse().expect("a number"));
    let player = match word(2) {
        Some("beginner") => Character::beginner(),
        Some("skilled") => Character::skilled(),
        // Found a weak spot, and keeps hitting it.
        Some("stubborn") => Character {
            stubborn: 40,
            cunning: 1.0,
            ..Character::skilled()
        },
        _ => Character::average(),
    };
    let mut campaign = wars_levels::campaign().expect("levels load");
    for number in 0..campaign.houses.len() {
        if id == "all" || campaign.houses[number].id == id {
            if let Some(toughness) = word(4) {
                campaign.houses[number].toughness = toughness.parse().expect("a number");
            }
            let details = id != "all";
            measure(&campaign, number, fights, &player, word(3), details);
        }
    }
}

fn measure(
    campaign: &Campaign,
    number: usize,
    fights: u64,
    player: &Character,
    how: Option<&str>,
    details: bool,
) {
    let mut houses = campaign.pair(number);
    let lives = &campaign.houses[number].id;
    let neighbour = campaign.neighbour(lives).expect("somebody lives there");
    let brings = neighbour.brings.iter().filter_map(|id| Item::from_id(id));
    let wanted: Vec<_> = Relative::ALL
        .into_iter()
        .filter(|who| how == Some("family") || how == Some(who.id()))
        .collect();
    let (yours, family) = bought(campaign, number, &wanted);
    let yours = match how.and_then(|how| how.strip_prefix("with:")) {
        Some(ids) => Kit::new(ids.split(',').filter_map(Item::from_id)),
        None => yours,
    };
    // Such as "+trampoline,net": both sides have these tools too.
    let more = how.and_then(|how| how.strip_prefix('+')).unwrap_or("");
    let more: Vec<_> = more.split(',').filter_map(Item::from_id).collect();
    let with_more = |kit: Kit| Kit::new(kit.items().chain(more.iter().copied()));
    let mut kits = [yours, Kit::new(brings)].map(with_more);
    if how == Some("here") {
        houses[1] = houses[0];
    }
    let mut them = Character::of(lives);
    if how == Some("defended") {
        kits[1] = Kit::new(DEFENDS.iter().filter_map(|one| Item::from_id(one.0)));
        them = Character {
            likes_rocks: 0.0,
            likes: DEFENDS,
            timing: (1.0, 0.0),
            ..them
        };
    }
    let family = &family;
    let threads = std::thread::available_parallelism().map_or(1, |n| n.get() as u64);
    let mut all: Vec<Outcome> = std::thread::scope(|scope| {
        let them = &them;
        let runs: Vec<_> = (0..threads)
            .map(|t| {
                scope.spawn(move || {
                    let seeds = (0..fights).filter(|s| s % threads == t);
                    seeds
                        .map(|seed| fight(campaign, houses, [player, them], kits, family, seed))
                        .collect::<Vec<_>>()
                })
            })
            .collect();
        let done = runs.into_iter().map(|r| r.join().expect("no panic"));
        done.flatten().collect()
    });
    let wins = |o: &&Outcome| o.damage[1] >= WIN;
    let won = all.iter().filter(wins).count();
    all.sort_by(|a, b| a.seconds.total_cmp(&b.seconds));
    println!(
        "{:15} player wins {won:3} of {}, half of the fights take less than {:.0} s",
        neighbour.who,
        all.len(),
        all[all.len() / 2].seconds
    );
    let tools: Vec<_> = yours.items().map(Item::id).collect();
    println!("    player has {family:?} {tools:?}");
    if !details {
        return;
    }
    for end in &all {
        let [you, them] = end.damage.map(|d| d * 100.0);
        println!(
            "{:4.0} s: player lost {you:3.0}%, neighbour lost {them:3.0}%",
            end.seconds
        );
    }
    for (i, name) in ["player", "neighbour"].into_iter().enumerate() {
        let mean = |f: &dyn Fn(&Count) -> f32| {
            all.iter().map(|o| f(&o.counts[i])).sum::<f32>() / all.len() as f32
        };
        print!("{name:9}");
        let used: BTreeSet<_> = all.iter().flat_map(|o| o.counts[i].tools.keys()).collect();
        for what in used {
            let of = |c: &Count| c.tools.get(what).copied().unwrap_or_default();
            let shots = mean(&|c| of(c).0 as f32);
            let each = mean(&|c| of(c).1 * 100.0) / shots.max(0.01);
            print!(" {shots:.0} {what} at {each:.2}% each,");
        }
        println!(
            " {:.1} holes closed, {:.1} of {:.1} cracking rooms held up, knocked over {:.1} times, \
             {:.1} perfect and {:.1} near blocks for {:.0} coins",
            mean(&|c| c.patched as f32),
            mean(&|c| c.propped as f32),
            mean(&|c| c.rooms as f32),
            mean(&|c| c.knocked as f32),
            mean(&|c| c.blocks[0] as f32),
            mean(&|c| c.blocks[1] as f32),
            mean(&|c| c.blocks[2] as f32),
        );
    }
}
