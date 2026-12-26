//! Plays parts of a fight with real houses and tools, and checks what the player would hear.

use std::collections::HashMap;

use wars_audio::{Command, Director, GUST_RISES, LoopId, Sound, Voice};
use wars_audio_events::{SoundLink, ear};
use wars_core::{Owner, Parcel};
use wars_rival::Event as Did;
use wars_sim::{Board, Burst, Furniture, Missile, MissileKind, STEP, Sim, Strike, Vector};
use wars_tools::{
    Aim, Flyer, Intent, Item, Kit, Load, Order, Person, Tool, Tools, Wall, Weapon, World, Yard,
    aim::aim,
};

const CATAPULT: Vector = Vector::new(-4.0, 0.0, 4.5);
const LANDINGS: [Sound; 7] = [
    Sound::WoodHit,
    Sound::Brick,
    Sound::Stone,
    Sound::Concrete,
    Sound::Glass,
    Sound::Metal,
    Sound::RoofTile,
];

struct Houses<'a>(&'a Sim);

impl World for Houses<'_> {
    fn ray(&self, from: Vector, to: Vector) -> Option<Vector> {
        let way = to - from;
        let reach = way.length();
        (reach > 0.0)
            .then(|| self.0.look_at(from, way / reach, reach))?
            .map(|seen| seen.at)
    }

    fn furniture(&self, near: Vector, reach: f32) -> Option<(Parcel, Vector)> {
        self.0.parcel(self.0.furniture_near(near, reach)?)
    }

    fn corner(&self, side: Owner, near: Vector) -> Option<Vector> {
        self.0.corner(side, near)
    }

    fn wood(&self, side: Owner, near: Vector) -> Option<Wall> {
        let (at, out) = self.0.wooden_wall(side, near)?;
        Some(Wall { at, out })
    }

    /// Only a piano, which is all that is ever sent back here.
    fn flying(&self) -> Vec<Flyer> {
        let all = self.0.flying().iter().map(|one| (one.id, one.missile));
        let pianos = all.filter(|(_, one)| one.kind == MissileKind::Piano);
        let flyer = |(id, one): (u32, Missile)| Flyer {
            id,
            load: Load::Piano,
            owner: one.owner,
            at: one.at,
            velocity: one.velocity,
        };
        pianos.map(flyer).collect()
    }
}

struct Fight {
    sim: Sim,
    tools: Tools,
    people: [Person; 2],
    link: SoundLink,
    director: Director,
    walk: wars_sim::Intent,
    did: Vec<Did>,
    steps: u32,
    plays: Vec<(f64, Sound, Voice)>,
    /// Each time a loop starts, changes or is stopped, and which one.
    loops: Vec<(f64, Option<Sound>)>,
    stopped: Vec<(f64, Sound)>,
    running: HashMap<LoopId, Sound>,
    /// The last voice of each loop that runs.
    voices: HashMap<Sound, Voice>,
    rumble: f32,
    collapsing: bool,
    /// Somebody has won, so the tools rest.
    over: bool,
}

impl Fight {
    fn new(house: usize) -> Self {
        Self::with(house, Kit::default())
    }

    /// Both sides bring the same tools.
    fn with(house: usize, kit: Kit) -> Self {
        let campaign = wars_levels::campaign().unwrap();
        let mut sim = Sim::new([&campaign.houses[house]; 2], &campaign.rules);
        // A fridge behind the front wall of each house.
        let fridge = |z: f32| Furniture::new([3.0, 0.95, z], 0.0, [0.35, 0.9, 0.35], 90.0);
        sim.furnish(&[9.2, -9.2].map(fridge));
        let turned = |p: Vector| Vector::new(-p.x, p.y, -p.z);
        let yards = Owner::BOTH.map(|owner| Yard {
            catapult: CATAPULT * owner.sign(),
            planks: (CATAPULT + Vector::X * 9.0) * owner.sign(),
            ..Yard::new(owner)
        });
        let person = |eye| Person {
            eye,
            coins: 1000,
            ..Person::default()
        };
        let eye = CATAPULT + Vector::new(0.8, 1.6, 0.8);
        Self {
            link: SoundLink::new(&sim, campaign.rules.win_share),
            sim,
            tools: Tools::with_kits(yards, [kit; 2], 3),
            people: [person(eye), person(turned(eye))],
            director: Director::new(1),
            walk: wars_sim::Intent::default(),
            did: Vec::new(),
            steps: 0,
            plays: Vec::new(),
            loops: Vec::new(),
            stopped: Vec::new(),
            running: HashMap::new(),
            voices: HashMap::new(),
            rumble: 0.0,
            collapsing: false,
            over: false,
        }
    }

    fn now(&self) -> f64 {
        f64::from(self.steps) * f64::from(STEP)
    }

    fn run(&mut self, seconds: f32) {
        for _ in 0..(seconds / STEP).round().max(1.0) as u32 {
            self.step();
        }
    }

    fn step(&mut self) {
        self.steps += 1;
        if !self.over {
            self.tools.step(&self.people, &[], &Houses(&self.sim));
        }
        let boards = self.tools.solids().map(|(id, solid)| Board {
            id,
            owner: solid.owner,
            at: solid.at,
            yaw: solid.yaw,
            half: solid.half,
        });
        self.sim.set_boards(boards);
        for order in self.tools.orders() {
            if let Order::Burn { from, to, .. } = *order {
                self.sim.burn(from, to);
            }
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
                Order::Hit {
                    at,
                    direction,
                    energy,
                    ..
                } => self.sim.swing(at, direction, energy),
                Order::Carry { object, at, yaw } => {
                    self.sim.hold_furniture(object.into(), at, yaw);
                }
                Order::Undermine {
                    side,
                    corner,
                    from,
                    to,
                } => self.sim.undermine(side, corner, from, to),
                Order::Bite { at, direction } => self.sim.bite(at, direction),
                Order::Burst { kind, owner, at } => self.sim.burst(Burst { kind, owner, at }),
                Order::Take { id } => self.sim.take(id),
                Order::Return {
                    id,
                    owner,
                    velocity,
                } => self.sim.send_back(id, owner, velocity),
                Order::Drop { object } => self.sim.drop_furniture(object.into()),
                _ => {}
            }
        }
        self.sim.step(&self.walk);
        for event in self.sim.events() {
            if let wars_sim::Event::Stopped { board, .. } = event {
                self.tools.bumped(*board, Load::Rock);
            }
            if let wars_sim::Event::Burst { kind, at, .. } = event {
                self.tools.went_off(*kind, *at);
            }
        }
        let feet = self.people[1].eye.with_y(0.0);
        self.link.step(
            &self.sim,
            (!self.over).then_some(&self.tools),
            &self.did,
            feet.into(),
            &mut self.director,
        );
        self.did.clear();
        let scene = self.link.scene(&self.sim);
        self.collapsing |= scene.collapsing;
        let ear = ear(self.sim.person().eye(), 0.0);
        let (now, mut commands) = (self.now(), Vec::new());
        self.director.update(now, STEP, &ear, &scene, &mut commands);
        for command in commands {
            match command {
                Command::Play {
                    sound,
                    start,
                    voice,
                    ..
                } => self.plays.push((start, sound, voice)),
                Command::Loop {
                    sound: Sound::Rumble,
                    voice,
                    ..
                } => self.rumble = voice.gain,
                Command::Loop { id, sound, voice } => {
                    self.voices.insert(sound, voice);
                    self.loops.push((now, Some(sound)));
                    self.running.insert(id, sound);
                }
                Command::LoopStop { id } => {
                    self.loops.push((now, None));
                    match self.running.remove(&id) {
                        Some(sound) => {
                            self.voices.remove(&sound);
                            self.stopped.push((now, sound));
                        }
                        None => self.rumble = 0.0,
                    }
                }
                _ => {}
            }
        }
    }

    fn first(&self, wanted: Sound) -> Option<f64> {
        self.plays
            .iter()
            .find(|(_, s, _)| *s == wanted)
            .map(|p| p.0)
    }

    fn count(&self, wanted: &[Sound], from: f64, to: f64) -> usize {
        self.plays
            .iter()
            .filter(|(t, s, _)| (from..to).contains(t) && wanted.contains(s))
            .count()
    }

    fn phone(&mut self, who: Owner, item: Item, target: Vector) {
        let eye = Vector::new(0.0, 14.0, 2.0 * who.sign());
        let Aim { yaw, pitch, .. } = aim(Weapon::Phone, eye, target).expect("always");
        let caller = &mut self.people[who.index()];
        caller.eye = eye;
        caller.intent = Intent {
            yaw,
            pitch,
            tool: Tool::Item(item),
            fire: true,
            ..Intent::default()
        };
        self.run(STEP);
        self.people[who.index()].intent.fire = false;
    }

    /// Gathers one load for a machine, puts it in or switches the machine on, and lets it fire at
    /// `target` by itself.
    fn start(&mut self, who: Owner, item: Item, target: Vector) {
        self.tools.fix_target(who.other(), Some(target));
        if let Some(supply) = item.supply() {
            self.run(STEP);
            let mut lying = self.tools.lying(who).iter();
            let at = lying.find(|one| one.supply == supply).expect("it lies").at;
            self.people[who.index()].eye = at + Vector::Y * 1.6;
            self.run(STEP);
            assert!(self.tools.carries(who, supply) >= 1);
        }
        let at = self.tools.body(who, item).map(|body| body.at);
        let at = at.unwrap_or(self.tools.catapult(who).at);
        let person = &mut self.people[who.index()];
        person.eye = at + Vector::new(0.0, 1.6, 1.2 * who.sign());
        person.intent.act = true;
        self.run(STEP);
        self.people[who.index()].intent.act = false;
        self.run(STEP);
    }

    /// When a loop is heard for the first and for the last time.
    fn heard(&self, wanted: Sound) -> Option<(f64, f64)> {
        let mut times = self.loops.iter().filter(|l| l.1 == Some(wanted));
        let first = times.next()?.0;
        Some((first, times.next_back().map_or(first, |l| l.0)))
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
        Load::BowlingBall => MissileKind::BowlingBall,
        Load::FryingPan => MissileKind::FryingPan,
        Load::FlowerPot => MissileKind::FlowerPot,
        Load::Rocket => MissileKind::Rocket,
        Load::Shard => MissileKind::Shard,
        Load::Mower => MissileKind::Mower,
        Load::TennisBall => MissileKind::TennisBall,
        Load::Balloon => MissileKind::Balloon,
        Load::Hailstone => MissileKind::Hailstone,
        Load::Furniture(parcel) => MissileKind::Furniture(parcel),
    }
}

/// The middle of a house, `up` metres above the lawn.
fn middle(sim: &Sim, owner: Owner, up: f32) -> Vector {
    let all = sim.pieces().iter().filter(|p| p.owner == owner);
    let (sum, n) = all.fold((Vector::ZERO, 0.0), |(s, n), p| (s + p.centre(), n + 1.0));
    (sum / n).with_y(up)
}

#[test]
fn the_neighbours_catapult_is_a_shout_a_shot_a_whistle_and_a_bang() {
    let mut fight = Fight::new(0);
    let target = middle(&fight.sim, Owner::You, 1.0);
    fight.start(Owner::Neighbour, Item::Catapult, target);
    // It turns to its target first.
    while fight.tools.threats(Owner::You).next().is_none() && fight.now() < 9.0 {
        fight.run(STEP);
    }
    let threat = fight.tools.threats(Owner::You).next().expect("on its way");
    let lands = fight.now() + f64::from(threat.left);
    fight.run(threat.left + 0.5);
    let shout = fight.first(Sound::NeighbourCatapult).expect("a shout");
    let shot = fight.first(Sound::CatapultFire).expect("a shot");
    let whistle = fight.first(Sound::Whistle).expect("a whistle");
    let bang = fight.first(Sound::Boulder).expect("a bang");
    assert!(shout < shot && shot <= whistle && whistle < bang);
    assert!(bang - shout >= 2.0, "{} s of warning", bang - shout);
    assert!((bang - lands).abs() < 0.2, "{bang} is not {lands}");
    // The winch turns until the shot, and never longer.
    let winch = |l: &&(f64, Option<Sound>)| l.1 == Some(Sound::Winch);
    assert!(fight.loops.iter().find(winch).is_some_and(|l| l.0 < shot));
    assert!(fight.loops.iter().any(|l| l.1.is_none()));
}

#[test]
fn a_house_that_loses_its_ground_creaks_falls_and_goes_quiet() {
    let mut fight = Fight::new(0);
    let mut feet: Vec<Vector> = fight.sim.footings(Owner::Neighbour).collect();
    feet.sort_by(|a, b| b.x.total_cmp(&a.x));
    let (east, west) = (feet[0].x, feet[feet.len() - 1].x);
    fight.run(1.0);
    let mut fell = None;
    // The last rooms creak for four seconds after the last footing has gone, and then they fall.
    for step in 0..35 * 60 {
        let reach = west - 0.1 + (step as f32 * STEP * 0.6).min(east - west + 0.2);
        while feet.last().is_some_and(|f| f.x <= reach) {
            let at = feet.pop().unwrap() - Vector::Y * 0.7;
            for _ in 0..3 {
                fight.sim.dig_at(at, 1.0);
            }
        }
        fight.step();
        if fell.is_none() && fight.count(&[Sound::RoomFalls, Sound::CollapseBig], 0.0, 99.0) > 0 {
            fell = Some(fight.now());
        }
    }
    let (fell, end) = (fell.expect("it has to fall"), fight.now());
    let creaks = [
        Sound::CreakSoft,
        Sound::CreakLoud,
        Sound::CreakUrgent,
        Sound::Groan,
    ];
    assert!(fight.count(&creaks, 0.0, fell) >= 1, "no warning");
    assert!(fight.collapsing, "the last house deserves its music");
    assert!(fight.first(Sound::NeighbourDespair).is_some());
    let falls = fight.count(
        &[Sound::CollapseBig, Sound::CollapseSmall, Sound::RoomFalls],
        0.0,
        end,
    );
    assert!(falls < 14, "{falls} crashes for one house");
    let landings = fight.count(&LANDINGS, fell, fell + 8.0);
    assert!((15..260).contains(&landings), "{landings} landings");
    let quiet = (1..=8)
        .map(|back| end - f64::from(back))
        .filter(|&t| fight.count(&LANDINGS, t, t + 1.0) == 0)
        .count();
    assert!(quiet >= 5, "only {quiet} of the last 8 seconds are quiet");
    assert!(fight.rumble < 0.1, "still rumbling at {}", fight.rumble);
}

#[test]
fn nothing_of_the_tools_is_heard_after_the_end() {
    let mut fight = Fight::with(0, Kit::new([Item::Laser]));
    let target = middle(&fight.sim, Owner::You, 1.5);
    fight.start(Owner::Neighbour, Item::Laser, target);
    fight.run(3.0);
    let (_, last) = fight.heard(Sound::LaserBurns).expect("a beam");
    assert!(fight.now() - last < 1.5, "it burns now");
    fight.over = true;
    fight.run(1.0);
    assert!(fight.loops.iter().any(|l| l.0 > last && l.1.is_none()));
    let end = fight.now();
    fight.run(1.0);
    // What still fades out may do so.
    let starts = |l: &&(f64, Option<Sound>)| l.0 > end && l.1.is_some();
    assert_eq!(fight.loops.iter().find(starts), None);
}

#[test]
fn a_potato_bursts_and_its_gas_hisses_until_it_is_gone() {
    let mut fight = Fight::with(0, Kit::new([Item::Gnomes]));
    fight.run(4.0);
    let target = middle(&fight.sim, Owner::Neighbour, 1.5);
    let from = target.with_z(-3.0);
    fight.sim.launch(Missile {
        kind: MissileKind::Potato,
        owner: Owner::You,
        at: from,
        velocity: (target - from).normalize() * 25.0,
    });
    fight.run(1.0);
    let burst = fight.first(Sound::Stink).expect("it stinks");
    assert!((burst - fight.first(Sound::Splat).expect("it lands")).abs() < 0.1);
    assert_eq!(fight.count(&[Sound::Stink], 0.0, 99.0), 1);
    let (gas, _) = fight.heard(Sound::AcidFizzes).expect("gas");
    assert!((gas - burst).abs() < 0.1);
    fight.run(12.0);
    assert!(fight.tools.clouds().is_empty());
    let end = fight.stopped.iter().find(|l| l.1 == Sound::AcidFizzes);
    let hisses = end.expect("it stops").0 - gas;
    assert!((8.0..10.0).contains(&hisses), "{hisses} s");
}

/// They come down within a second, and all of them at once would only be noise.
#[test]
fn eight_little_gnomes_do_not_bang_eight_times_at_once() {
    let mut fight = Fight::with(0, Kit::new([Item::Gnomes]));
    fight.run(4.0);
    for i in 0..8_u8 {
        fight.sim.launch(Missile {
            kind: MissileKind::Shard,
            owner: Owner::You,
            at: Vector::new(f32::from(i) - 4.0, 0.5 + 0.35 * f32::from(i), -4.0),
            velocity: Vector::new(0.0, -4.0, -1.0),
        });
    }
    let start = fight.now();
    let mut bursts = 0;
    for _ in 0..120 {
        fight.step();
        let went_off = |e: &&wars_sim::Event| matches!(e, wars_sim::Event::Burst { .. });
        bursts += fight.sim.events().iter().filter(went_off).count();
    }
    assert_eq!(bursts, 8);
    let bangs = |from: f64, to: f64| fight.count(&[Sound::LittleGnome], from, to);
    let all = bangs(start, start + 9.0);
    assert!((2..8).contains(&all), "{all} bangs");
    // Each one lasts for a quarter of a second.
    for i in 0..120 {
        let from = start + f64::from(i) * f64::from(STEP);
        let together = bangs(from, from + 0.25);
        assert!(together <= 2, "{together} at the same time");
    }
    let clay = fight.count(&[Sound::RockWall, Sound::RockLawn], start, start + 9.0);
    assert_eq!(clay, 0, "a little gnome is no rock");
}

const OVER_ME: Vector = Vector::new(1.0, 7.0, 10.5);

/// The sounds with the seconds after the call at which each is heard, and the loop with the seconds
/// between which it runs.
type Weather = (Item, &'static [(Sound, &'static [f64])], Sound, [f64; 2]);

#[test]
fn each_storm_is_heard_when_it_happens_and_is_quiet_at_the_end() {
    use Sound::*;
    const RISES: f64 = GUST_RISES as f64;
    let weather: [Weather; 4] = [
        (
            Item::Storm,
            &[(TornadoLands, &[13.0]), (StormGoes, &[22.0])],
            Tornado,
            [11.0, 23.2],
        ),
        (
            Item::Thundercloud,
            &[
                (Lightning, &[9.0, 11.0, 13.0, 15.0, 17.0, 19.0]),
                (StormGoes, &[20.5]),
            ],
            Rain,
            [6.0, 22.0],
        ),
        (Item::Hail, &[(StormGoes, &[21.0])], Hail, [8.5, 22.5]),
        (
            Item::Cyclone,
            &[
                (CycloneLands, &[14.0]),
                (CycloneGust, &[20.0 - RISES, 26.0 - RISES]),
                (StormGoes, &[28.0]),
            ],
            Cyclone,
            [12.0, 29.2],
        ),
    ];
    for (item, sounds, hum, [from, to]) in weather {
        let mut fight = Fight::with(0, Kit::new([item]));
        fight.phone(Owner::Neighbour, item, OVER_ME);
        let call = fight.now();
        assert_eq!(fight.count(&[NeighbourPlots], 0.0, 99.0), 1);
        fight.run(35.0);
        let all = [
            StormRumbles,
            Lightning,
            TornadoLands,
            CycloneLands,
            CycloneGust,
            StormGoes,
        ];
        for sound in all {
            let given = sounds.iter().find(|s| s.0 == sound).map(|s| s.1);
            let wanted = if sound == StormRumbles {
                &[3.0]
            } else {
                given.unwrap_or(&[])
            };
            let plays = fight.plays.iter().filter(|p| p.1 == sound);
            let (times, gains): (Vec<f64>, Vec<f32>) =
                plays.map(|p| (p.0 - call, p.2.gain)).unzip();
            assert_eq!(
                times.len(),
                wanted.len(),
                "{item:?}: {sound:?} at {times:?}"
            );
            for (time, wanted) in times.iter().zip(wanted) {
                assert!((time - wanted).abs() < 0.1, "{item:?}: {sound:?} at {time}");
            }
            // Each of them warns, except the last one.
            assert!(sound == StormGoes || gains.iter().all(|gain| *gain >= 0.5));
        }
        let hums: Vec<_> = fight.loops.iter().filter_map(|l| l.1).collect();
        assert!(hums.iter().all(|sound| *sound == hum), "{item:?}: {hums:?}");
        let (first, _) = fight.heard(hum).expect("it hums");
        let last = fight.stopped.last().expect("it stops").0;
        assert!(
            (first - call - from).abs() < 0.1,
            "{item:?} from {}",
            first - call
        );
        assert!(
            (last - call - to).abs() < 0.1,
            "{item:?} until {}",
            last - call
        );
        assert!(fight.running.is_empty(), "{:?}", fight.running);
        // Ice lands for as long as it hails, and is heard nowhere else.
        let stones = fight.count(&[Hailstone], call + from, call + to);
        assert_eq!(fight.count(&[Hailstone], 0.0, 99.0), stones);
        assert_eq!(
            stones >= 30,
            item == Item::Hail,
            "{item:?}: {stones} hailstones"
        );
    }
}

#[test]
fn two_clouds_stay_within_the_limits_and_end_with_the_fight() {
    let mut fight = Fight::with(0, Kit::new([Item::Hail, Item::Cyclone]));
    let over_them = OVER_ME * Vector::new(1.0, 1.0, -1.0);
    fight.phone(Owner::You, Item::Cyclone, over_them);
    fight.run(3.0);
    fight.phone(Owner::Neighbour, Item::Hail, OVER_ME);
    let mut most = 0;
    while fight.now() < 22.0 {
        fight.step();
        most = most.max(fight.running.len());
    }
    // Hail, and both sides of the cyclone.
    assert_eq!(most, 3);
    for &(at, ..) in &fight.plays {
        let before = at - 0.7..=at;
        let together = fight.plays.iter().filter(|p| before.contains(&p.0)).count();
        assert!(together <= 30, "{together} voices at {at}");
        let ice = |p: &&(f64, Sound, Voice)| p.1 == Sound::Hailstone && before.contains(&p.0);
        let ice = fight.plays.iter().filter(ice).count();
        assert!(ice <= 6, "{ice} hailstones at {at}");
    }
    let end = fight.now();
    fight.over = true;
    fight.run(6.0);
    assert!(fight.running.is_empty(), "{:?}", fight.running);
    assert!(fight.stopped.iter().all(|s| s.0 <= end + 0.1));
}

/// How loud a loop was at the end of each step, and where from left to right.
fn listen(fight: &mut Fight, seconds: f32, wanted: Sound) -> Vec<(f64, Voice)> {
    let mut heard = Vec::new();
    for _ in 0..(seconds / STEP) as u32 {
        fight.step();
        let voice = fight.voices.get(&wanted);
        heard.extend(voice.map(|voice| (fight.now(), *voice)));
    }
    heard
}

/// Every tool that needs a good moment uses the same sign, so one of them is enough.
#[test]
fn the_right_moment_to_click_can_be_heard() {
    let mut fight = Fight::with(0, Kit::new([Item::Trampoline]));
    fight.people[0].intent.tool = Tool::Item(Item::Trampoline);
    fight.run(4.0);
    let above = fight.people[0].eye.with_y(24.0) + Vector::X;
    let drop = |fight: &mut Fight| {
        fight.sim.launch(Missile {
            kind: MissileKind::Piano,
            owner: Owner::Neighbour,
            at: above,
            velocity: Vector::ZERO,
        });
    };
    drop(&mut fight);
    let taps = listen(&mut fight, 4.0, Sound::CueRises);
    let hit = fight.first(Sound::Piano).expect("nobody stops it");
    let tick = fight.first(Sound::CueTick).expect("a tick");
    assert!((0.4..0.55).contains(&(hit - tick)), "{} s", hit - tick);
    let (first, last) = (taps[0], taps[taps.len() - 1]);
    assert!((1.4..1.6).contains(&(hit - first.0)), "{}", hit - first.0);
    assert!((0.05..0.2).contains(&(hit - last.0)), "{}", hit - last.0);
    assert!(taps.is_sorted_by(|a, b| a.1.rate <= b.1.rate));
    assert!(first.1.rate < 1.05 && last.1.rate > 1.95);
    assert_eq!(fight.count(&[Sound::CueTick], 0.0, 99.0), 1);

    // A click on the tick is a perfect block.
    drop(&mut fight);
    while fight.count(&[Sound::CueTick], 0.0, 99.0) < 2 {
        fight.step();
    }
    fight.people[0].intent.fire = true;
    fight.run(1.0);
    assert_eq!(fight.count(&[Sound::SpringsShoot], 0.0, 99.0), 1);
    assert_eq!(fight.count(&[Sound::BoingBig], 0.0, 99.0), 1);
    assert_eq!(fight.count(&[Sound::Coin], 0.0, 99.0), 3);
    assert!(!fight.voices.contains_key(&Sound::CueRises));
}

#[test]
fn bees_in_the_net_are_quiet_until_they_are_thrown_back() {
    let mut fight = Fight::with(0, Kit::new([Item::ButterflyNet, Item::Bees]));
    let me = Vector::new(0.0, 1.6, 5.4);
    fight.phone(Owner::Neighbour, Item::Bees, me);
    fight.people[0].eye = me;
    fight.people[0].intent.tool = Tool::Item(Item::ButterflyNet);
    let click = |fight: &mut Fight| {
        fight.people[0].intent.fire = true;
        fight.step();
        fight.people[0].intent.fire = false;
    };
    while !fight.tools.cue(Owner::You).is_some_and(|cue| cue.perfect) {
        fight.step();
        assert!(fight.now() < 20.0, "they never came");
    }
    assert!(fight.voices.contains_key(&Sound::Bees));
    click(&mut fight);
    fight.run(1.0);
    assert_eq!(fight.count(&[Sound::NetSwings], 0.0, 99.0), 1);
    assert_eq!(fight.count(&[Sound::NetCatches], 0.0, 99.0), 1);
    assert!(!fight.voices.contains_key(&Sound::Bees));

    click(&mut fight);
    fight.run(0.2);
    assert_eq!(fight.count(&[Sound::NetThrows], 0.0, 99.0), 1);
    assert!(fight.voices.contains_key(&Sound::Bees));
}

/// Whoever claps on every beat hears the whole tune, and only the drum says when.
#[test]
fn clapping_on_the_beat_plays_a_tune() {
    let mut fight = Fight::with(0, Kit::new([Item::PartySpeaker]));
    // Next to the houses, where no wall is in between.
    for (person, z) in fight.people.iter_mut().zip([4.0, -4.0]) {
        person.eye = Vector::new(0.0, 1.6, z);
    }
    fight.people[0].intent.tool = Tool::Item(Item::PartySpeaker);
    fight.run(1.0);
    let click = |fight: &mut Fight| {
        fight.people[0].intent.fire = true;
        fight.step();
        fight.people[0].intent.fire = false;
    };
    click(&mut fight);
    let start = fight.now();
    for beat in 3..=13 {
        // Some clicks come a little early and some a little late.
        let off = if beat % 2 == 0 { 0.1 } else { -0.1 };
        while fight.now() < start + f64::from(beat) * 0.6 + off {
            fight.step();
        }
        click(&mut fight);
    }
    fight.run(1.0);
    let heard = |sound: Sound| fight.plays.iter().filter(move |play| play.1 == sound);
    let beats: Vec<f64> = heard(Sound::PartyBeat).map(|play| play.0 - start).collect();
    // The last click comes before the last beat, so the last chord is there instead of the drum.
    assert_eq!(beats.len(), 12);
    for (n, at) in beats.iter().enumerate() {
        assert!((at - 0.6 * (n + 1) as f64).abs() < 0.02, "beat {n} at {at}");
    }
    let tune: Vec<i32> = heard(Sound::PartyNote)
        .map(|play| (play.2.rate.log2() * 12.0).round() as i32)
        .collect();
    assert_eq!(tune, [-3, 0, 2, 5, 2, -3, -2, 2, 0, 4]);
    assert_eq!(heard(Sound::PartyEnds).count(), 1);
    assert_eq!(heard(Sound::CueTick).count(), 0);
}
