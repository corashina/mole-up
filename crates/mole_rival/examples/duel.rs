//! Lets the neighbour fight a scripted player, with the real tools and two real houses that break.
//! Shows how long fights take and who wins. The quick tests in `tests/fight.rs` use the damage
//! that this measures.
//! Usage: duel [id of a house] [fights] [beginner | average] [the neighbour's tools...]
//! For example `duel brick_cottage 8 average catapult moles`. The player has the usual tools.

use mole_core::Owner;
use mole_levels::{Campaign, House, PartKind, Plot};
use mole_rival::{Character, Foe, Rival, Scene, Yard};
use mole_sim::{Event as Seen, Missile, MissileKind, RoomStatus, Sim, Strike};
use mole_tools::{
    Event, Item, Job, JobKind, Kit, Load, Moment, Order, STEP, Tools, Vec3, Wall, World,
};

const WIN: f32 = 0.7;
const COINS_FOR_A_HOUSE: f32 = 700.0;
/// Fights that take longer end without a winner, in seconds.
const LIMIT: f32 = 900.0;
const CHEST: Vec3 = Vec3::new(0.0, 0.9, 0.0);

struct Houses<'a>(&'a Sim);

impl World for Houses<'_> {
    fn ray(&self, from: Vec3, to: Vec3) -> Option<Vec3> {
        let way = to - from;
        let reach = way.length();
        (reach > 0.0)
            .then(|| self.0.look_at(from, way / reach, reach))?
            .map(|seen| seen.at)
    }

    fn corner(&self, side: Owner, near: Vec3) -> Option<Vec3> {
        self.0.corner(side, near)
    }

    fn wood(&self, side: Owner, near: Vec3) -> Option<Wall> {
        let (at, out) = self.0.wooden_wall(side, near)?;
        Some(Wall { at, out })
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
    shots: [u32; 4],
    damage: [f32; 4],
    patched: u32,
    propped: u32,
    knocked: u32,
    rooms: u32,
}

/// The place of animals in [`Count`], after everything that flies.
const ANIMALS: usize = 3;

fn which(kind: MissileKind) -> usize {
    match kind {
        MissileKind::Rock | MissileKind::Potato | MissileKind::TennisBall => 0,
        MissileKind::Stone | MissileKind::Furniture(_) => 1,
        MissileKind::Piano | MissileKind::Bathtub => 2,
        // The neighbour does not use the other tools yet.
        _ => 0,
    }
}

struct Outcome {
    seconds: f32,
    damage: [f32; 2],
    counts: [Count; 2],
}

fn fight(campaign: &Campaign, house: &House, player: &Character, kit: Kit, seed: u64) -> Outcome {
    let houses = [house; 2];
    let plot = Plot::new(houses, &campaign.rules);
    let mut sim = Sim::new(houses, &campaign.rules);
    let on_side = |owner: Owner, x: f32, z: f32| Vec3::new(x * owner.sign(), 0.0, z * owner.sign());
    let yard = |owner: Owner| mole_tools::Yard {
        catapult: on_side(owner, -3.0, 4.0),
        planks: on_side(owner, 6.5, 6.0),
        ..mole_tools::Yard::new(owner)
    };
    let mut tools = Tools::with_kits(Owner::BOTH.map(yard), [Kit::default(), kit], seed as u32);
    let mut rivals = Owner::BOTH.map(|owner| {
        let [x, z] = plot.half;
        let (a, b) = (on_side(owner, -x, 0.5), on_side(owner, x, z));
        let [west, back, east, front] = house.outline();
        let (min, max) = plot.place_box(owner, [west, 0.0, back], [east, 0.0, front]);
        let [sx, sz] = plot.start(owner);
        let yard = Yard {
            ground: (a.min(b), a.max(b)),
            walls: vec![(min.into(), max.into())],
            start: Vec3::new(sx, 0.0, sz),
        };
        let who = match owner {
            Owner::You => player.clone(),
            Owner::Neighbour => Character::pensioner(),
        };
        Rival::new(owner, who, yard, seed * 2 + owner.index() as u64)
    });

    let mut coins = [0.0_f32; 2];
    let mut before = [0.0_f32; 2];
    let mut counts = [Count::default(), Count::default()];
    // What hit each house last, to say what the damage came from.
    let mut last_hit = [0_usize; 2];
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
            safe: rivals[o.index()].is_safe(),
        });
        let people = Owner::BOTH.map(|owner| {
            let foe = owner.other();
            let scene = Scene {
                foe: at[foe.index()],
                damage: sim.damage_share(owner),
                foe_damage: sim.damage_share(foe),
                coins: coins[owner.index()] as u32,
                targets: &spots[foe.index()],
                tools: &tools,
            };
            rivals[owner.index()].step(&scene, &Houses(&sim))
        });
        sim.set_neighbour(Some(rivals[1].view().at));
        tools.step(&people, &work, &Houses(&sim));
        for order in tools.orders() {
            match *order {
                Order::Launch {
                    load,
                    owner,
                    at,
                    velocity,
                } => {
                    counts[owner.index()].shots[which(kind(load))] += 1;
                    sim.launch(Missile {
                        kind: kind(load),
                        owner,
                        at,
                        velocity,
                    });
                }
                Order::Patch { owner, job } => {
                    counts[owner.index()].patched += u32::from(sim.patch(job as usize));
                    work.retain(|j| j.kind != JobKind::Hole || j.id != job);
                }
                Order::Strike {
                    load,
                    owner,
                    at,
                    velocity,
                } => sim.strike(Strike {
                    kind: kind(load),
                    owner,
                    at,
                    velocity,
                }),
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
                Order::Mud { at, radius } => sim.turn_to_mud(at, radius),
                Order::Hit {
                    at,
                    direction,
                    energy,
                    ..
                } => sim.swing(at, direction, energy),
                Order::KnockOver { who } => sim.knock_over(who),
                Order::Carry { object, at } => sim.hold_furniture(object.into(), at),
                Order::Drop { object } => sim.drop_furniture(object.into()),
                Order::Give {
                    from,
                    coins: handed,
                } => {
                    coins[from.index()] -= handed as f32;
                    coins[from.other().index()] += handed as f32;
                }
                Order::Burn { from, to, .. } => sim.burn(from, to),
                Order::Undermine {
                    side,
                    corner,
                    from,
                    to,
                } => {
                    sim.undermine(side, corner, from, to);
                    last_hit[side.index()] = ANIMALS;
                }
                Order::Bite { at, direction } => {
                    sim.bite(at, direction);
                    last_hit[Owner::of_side(at.z).index()] = ANIMALS;
                }
            }
        }
        for seen in tools.events() {
            if let Event::Used {
                owner,
                item: Item::Moles | Item::Dog | Item::Goats | Item::Bees,
                moment: Moment::Fires,
                ..
            } = *seen
            {
                counts[owner.index()].shots[ANIMALS] += 1;
            }
        }
        sim.step(&mole_sim::Intent::default());

        // The script plays the player too, so the simulation does not know where they stand.
        let you = rivals[0].view().at + CHEST;
        let theirs = |owner: Owner| owner == Owner::Neighbour;
        let mut struck = sim.flying().iter().any(|f| {
            f.lies.is_none() && theirs(f.missile.owner) && f.missile.at.distance(you) < 0.6
        });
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
                    struck |= theirs(owner) && at.distance(you) < load(kind).reach();
                    if material.is_some() && Owner::of_side(at.z) != owner {
                        last_hit[owner.other().index()] = which(kind);
                    }
                }
                Seen::Cracking { room, .. } => {
                    counts[sim.rooms()[room].owner.index()].rooms += 1;
                }
                Seen::KnockedOver {
                    owner: Owner::Neighbour,
                    ..
                } => counts[1].knocked += u32::from(rivals[1].knock_over()),
                _ => {}
            }
        }
        if struck {
            counts[0].knocked += u32::from(rivals[0].knock_over());
        }
        let damage = Owner::BOTH.map(|o| sim.damage_share(o));
        for owner in Owner::BOTH {
            let (i, foe) = (owner.index(), owner.other().index());
            let more = damage[foe] - before[foe];
            coins[i] += more * COINS_FOR_A_HOUSE;
            counts[i].damage[last_hit[foe]] += more;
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

fn main() {
    let mut words = std::env::args().skip(1);
    let id = words.next().unwrap_or("brick_cottage".into());
    let fights: u64 = words.next().map_or(8, |n| n.parse().expect("a number"));
    let player = match words.next().as_deref() {
        Some("beginner") => Character::beginner(),
        _ => Character::average(),
    };
    let kit: Vec<Item> = words
        .map(|id| Item::from_id(&id).expect("an item with this id"))
        .collect();
    let kit = if kit.is_empty() {
        Kit::default()
    } else {
        Kit::new(kit)
    };
    let campaign = mole_levels::campaign().expect("levels load");
    let house = campaign.houses.iter().find(|h| h.id == id);
    let house = house.expect("a house with this id");
    let threads = std::thread::available_parallelism().map_or(1, |n| n.get() as u64);
    let mut all: Vec<Outcome> = std::thread::scope(|scope| {
        let (campaign, player) = (&campaign, &player);
        let runs: Vec<_> = (0..threads)
            .map(|t| {
                scope.spawn(move || {
                    let seeds = (0..fights).filter(|s| s % threads == t);
                    seeds
                        .map(|seed| fight(campaign, house, player, kit, seed))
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
        "player wins {won} of {}, half of the fights take less than {:.0} s",
        all.len(),
        all[all.len() / 2].seconds
    );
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
        for (k, what) in ["rocks", "stones", "planes", "animals"]
            .into_iter()
            .enumerate()
        {
            let shots = mean(&|c| c.shots[k] as f32);
            let each = mean(&|c| c.damage[k] * 100.0) / shots.max(0.01);
            print!(" {shots:.0} {what} at {each:.2}% each,");
        }
        println!(
            " {:.1} holes closed, {:.1} of {:.1} cracking rooms held up, knocked over {:.1} times",
            mean(&|c| c.patched as f32),
            mean(&|c| c.propped as f32),
            mean(&|c| c.rooms as f32),
            mean(&|c| c.knocked as f32),
        );
    }
}
