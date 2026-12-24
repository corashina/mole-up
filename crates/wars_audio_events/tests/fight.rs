//! Plays parts of a fight with real houses and tools, and checks what the player would hear.

use std::collections::HashMap;

use wars_audio::{Command, Director, LoopId, Sound, Voice};
use wars_audio_events::{SoundLink, ear};
use wars_core::{Air, Owner, Parcel};
use wars_rival::Event as Did;
use wars_sim::{Board, Furniture, Missile, MissileKind, STEP, Sim, Strike, Vector};
use wars_tools::{
    Aim, Intent, Item, Kit, Load, Order, Person, Tool, Tools, Wall, Weapon, World, Yard, aim::aim,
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
    air: Air,
    /// Thunder far away in the next step.
    thunder: bool,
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
            air: Air::default(),
            thunder: false,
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

    /// Runs until a sound has been heard so many times. Machines take their own time.
    fn until(&mut self, wanted: Sound, times: usize) {
        while self.count(&[wanted], 0.0, f64::INFINITY) < times {
            assert!(self.now() < 120.0, "{wanted:?} is not heard {times} times");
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
                Order::Carry { object, at } => self.sim.hold_furniture(object.into(), at),
                Order::Undermine {
                    side,
                    corner,
                    from,
                    to,
                } => self.sim.undermine(side, corner, from, to),
                Order::Bite { at, direction } => self.sim.bite(at, direction),
                Order::Drop { object } => self.sim.drop_furniture(object.into()),
                _ => {}
            }
        }
        self.sim.step(&self.walk);
        for event in self.sim.events() {
            if let wars_sim::Event::Stopped { board, .. } = event {
                self.tools.bumped(*board, Load::Rock);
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
        let thunder = std::mem::take(&mut self.thunder);
        self.link.weather(self.air, thunder, &mut self.director);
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

    /// Puts a person behind one of their machines, with their hands on it and their eyes on `target`.
    fn hold(&mut self, who: Owner, item: Item, target: Vector) {
        let at = self.tools.body(who, item).expect("in the kit").at;
        let person = &mut self.people[who.index()];
        person.eye = at + Vector::new(0.0, 1.6, 1.2 * who.sign());
        let way = target - person.eye;
        person.intent = Intent {
            yaw: way.x.atan2(-way.z),
            pitch: way.y.atan2(way.x.hypot(way.z)),
            act: true,
            ..Intent::default()
        };
        self.run(STEP);
        self.people[who.index()].intent.act = false;
        assert_eq!(self.tools.holds(who), Some(item));
        self.run(1.0);
    }

    fn press(&mut self, who: Owner, seconds: f32) {
        self.people[who.index()].intent.fire = true;
        self.run(seconds);
        self.people[who.index()].intent.fire = false;
    }

    /// When a loop is heard for the first and for the last time.
    fn heard(&self, wanted: Sound) -> Option<(f64, f64)> {
        let mut times = self.loops.iter().filter(|l| l.1 == Some(wanted));
        let first = times.next()?.0;
        Some((first, times.next_back().map_or(first, |l| l.0)))
    }

    /// When this loop stops for the first time.
    fn stops(&self, wanted: Sound) -> f64 {
        let mut stops = self.stopped.iter().filter(|l| l.1 == wanted);
        stops.next().expect("it stops").0
    }

    fn call(&mut self, who: Owner, target: Vector) {
        self.phone(who, Item::Plane, target);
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
fn in_a_quiet_garden_only_the_neighbour_says_hello() {
    // Nobody picks up stones without a catapult.
    let mut fight = Fight::with(0, Kit::new([Item::Gnomes]));
    fight.link.person = wars_audio::Person::Farmer;
    fight.run(5.0);
    let heard: Vec<Sound> = fight.plays.iter().map(|p| p.1).collect();
    assert_eq!(heard, [Sound::OfFarmer]);
    assert_eq!(fight.rumble, 0.0);
}

#[test]
fn feet_are_heard_on_the_lawn_as_long_as_they_walk() {
    let mut fight = Fight::new(0);
    fight.walk.right = 1.0;
    fight.run(2.0);
    let steps = fight.count(&[Sound::StepGrass, Sound::StepFloor], 0.0, 9.0);
    assert!((3..=8).contains(&steps), "{steps} steps in 2 seconds");
    fight.walk.right = 0.0;
    fight.run(0.5);
    let before = fight.plays.len();
    fight.run(1.0);
    assert_eq!(fight.plays.len(), before);
}

#[test]
fn a_rock_is_thrown_then_hits_the_wall_and_the_neighbour_complains() {
    let mut fight = Fight::new(0);
    let target = middle(&fight.sim, Owner::Neighbour, 1.2);
    let from = Vector::new(target.x, 1.6, 2.0);
    let way = (target - from).normalize();
    fight.sim.launch(Missile {
        kind: MissileKind::Rock,
        owner: Owner::You,
        at: from,
        velocity: way * 18.0 + Vector::Y * 2.0,
    });
    fight.run(2.0);
    let (thrown, angry) = (
        fight.first(Sound::Throw),
        fight.first(Sound::NeighbourAngry),
    );
    let hit = fight.first(Sound::RockWall).or(fight.first(Sound::Glass));
    assert!(thrown.is_some() && thrown < hit && hit < angry);
    assert_eq!(fight.count(&[Sound::NeighbourAngry], 0.0, 9.0), 1);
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
fn my_own_catapult_does_not_make_the_neighbour_shout() {
    let mut fight = Fight::new(0);
    let target = middle(&fight.sim, Owner::Neighbour, 1.0);
    fight.start(Owner::You, Item::Catapult, target);
    fight.run(5.0);
    assert!(fight.first(Sound::CatapultFire).is_some());
    assert!(fight.first(Sound::Boulder).is_some());
    assert_eq!(fight.first(Sound::NeighbourCatapult), None);
    assert!(fight.first(Sound::CatapultReady).is_none());
    fight.until(Sound::CatapultReady, 1);
}

#[test]
fn a_plane_is_announced_comes_drops_and_leaves() {
    let mut fight = Fight::new(0);
    let target = middle(&fight.sim, Owner::You, 3.0);
    fight.call(Owner::Neighbour, target);
    let call = fight.now();
    fight.run(20.0);
    assert_eq!(
        fight.count(&[Sound::NeighbourPlane], call - 0.1, call + 0.1),
        1
    );
    let whistle = fight.first(Sound::Whistle).expect("a whistle");
    let bang = fight
        .first(Sound::Piano)
        .or(fight.first(Sound::Bathtub))
        .expect("a landing");
    assert!(whistle < bang);
    let plane = |l: &&(f64, Option<Sound>)| l.1 == Some(Sound::Plane);
    let heard = fight.loops.iter().find(plane).expect("a plane").0;
    assert!(bang - heard >= 4.0, "heard {} s before", bang - heard);
    let last = fight.loops.iter().rfind(plane).unwrap().0;
    assert!(fight.loops.iter().any(|l| l.0 > last && l.1.is_none()));
    // Pressing the button again while it flies does nothing, and says so.
    assert_eq!(fight.first(Sound::UiDenied), None);
    fight.call(Owner::You, middle(&fight.sim, Owner::Neighbour, 3.0));
    fight.run(0.2);
    fight.call(Owner::You, middle(&fight.sim, Owner::Neighbour, 3.0));
    assert!(fight.first(Sound::UiDenied).is_some());
}

#[test]
fn the_neighbour_is_heard_at_every_mood() {
    for (did, wanted) in [
        (Did::Startled, Sound::NeighbourStartled),
        (Did::Hides, Sound::NeighbourGrumble),
        (Did::Gloats, Sound::OfPensioner),
        (Did::Footstep { strength: 1.0 }, Sound::StepGrass),
    ] {
        let mut fight = Fight::new(0);
        fight.did.push(did);
        fight.run(0.1);
        assert!(fight.first(wanted).is_some(), "{did:?}");
    }
    // Every second dance comes with a laugh instead of their own line.
    let mut fight = Fight::new(0);
    for _ in 0..2 {
        fight.did.push(Did::Gloats);
        fight.run(4.0);
    }
    assert!(fight.first(Sound::NeighbourLaugh).is_some());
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
fn a_cannon_shoots_three_potatoes_fills_up_and_is_ready() {
    let mut fight = Fight::with(0, Kit::new([Item::Cannon]));
    let target = middle(&fight.sim, Owner::Neighbour, 1.5);
    fight.start(Owner::You, Item::Cannon, target);
    fight.until(Sound::CannonReady, 1);
    assert_eq!(fight.count(&[Sound::CannonShot], 0.0, 99.0), 3);
    // A potato that flies on through a hole is heard once more, at the next wall.
    let splats = fight.count(&[Sound::Splat], 0.0, 99.0);
    assert!((3..=6).contains(&splats), "{splats} splats");
    let (fills, ready) = (
        fight.first(Sound::CannonFills),
        fight.first(Sound::CannonReady),
    );
    assert!(fight.first(Sound::Splat) < ready && fills < ready);
    // A rock makes another sound.
    assert_eq!(fight.first(Sound::RockWall), None);
}

#[test]
fn a_laser_warns_burns_and_cools() {
    let mut fight = Fight::with(0, Kit::new([Item::Laser]));
    let target = middle(&fight.sim, Owner::You, 1.5);
    fight.start(Owner::Neighbour, Item::Laser, target);
    fight.run(20.0);
    let shout = fight.first(Sound::NeighbourPlots).expect("a shout");
    let hum = fight.first(Sound::LaserWarms).expect("a warning");
    let (burns, _) = fight.heard(Sound::LaserBurns).expect("a beam");
    assert!((shout - hum).abs() < 0.1);
    assert!(burns - hum > 1.9, "{} s of warning", burns - hum);
    assert!(fight.heard(Sound::LaserSizzles).is_some());
    let off = fight.first(Sound::PowerDown).expect("it ends");
    assert!((off - burns - 4.0).abs() < 0.2);
    // Both loops stop with it.
    let stops = |l: &&(f64, Option<Sound>)| l.1.is_none() && (l.0 - off).abs() < 0.1;
    assert_eq!(fight.loops.iter().filter(stops).count(), 2);
    // It goes on by itself once it is cool.
    assert_eq!(fight.count(&[Sound::LaserWarms], 0.0, off + 10.0), 1);
    fight.until(Sound::LaserWarms, 2);
}

#[test]
fn a_mattress_goes_boing_and_a_mirror_breaks() {
    for (item, moves, stops, breaks) in [
        (
            Item::Mattress,
            Sound::MattressMoves,
            Sound::Mattress,
            Sound::MattressTears,
        ),
        (
            Item::Mirror,
            Sound::MirrorMoves,
            Sound::MirrorMoves,
            Sound::MirrorBreaks,
        ),
    ] {
        let mut fight = Fight::with(0, Kit::new([item]));
        let at = fight.tools.body(Owner::Neighbour, item).unwrap().at;
        fight.hold(Owner::Neighbour, item, at);
        assert!(fight.first(moves).is_some(), "{item:?} is lifted");
        assert_eq!(fight.first(Sound::WoodHit), None);
        fight.people[1].intent.act = true;
        fight.run(STEP);
        fight.people[1].intent.act = false;
        fight.run(0.5);
        let before = fight.plays.len();
        let mut solids = fight.tools.solids().map(|(_, solid)| solid);
        let shield = solids.find(|solid| solid.owner == Owner::Neighbour);
        let place = shield.expect("it stands again").at;
        drop(solids);
        for _ in 0..8 {
            let front = Vector::Z;
            fight.sim.launch(Missile {
                kind: MissileKind::Rock,
                owner: Owner::You,
                at: place + front * 2.0,
                velocity: front * -15.0,
            });
            fight.run(0.5);
        }
        let after: Vec<Sound> = fight.plays[before..].iter().map(|p| p.1).collect();
        assert!(after.contains(&stops), "{item:?}: {after:?}");
        assert!(after.contains(&breaks), "{item:?}: {after:?}");
        assert!(!after.contains(&Sound::MachineBreaks));
    }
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
fn a_crane_comes_beeps_and_swings_three_times() {
    let mut fight = Fight::with(0, Kit::new([Item::Crane]));
    let target = middle(&fight.sim, Owner::You, 3.0);
    fight.phone(Owner::Neighbour, Item::Crane, target);
    let call = fight.now();
    fight.run(35.0);
    assert!(
        fight
            .first(Sound::NeighbourPlots)
            .is_some_and(|t| t < call + 0.2)
    );
    let (engine, gone) = fight.heard(Sound::TruckRuns).expect("an engine");
    let (beeps, still) = fight.heard(Sound::CraneBeeps).expect("beeps");
    let stops = fight.first(Sound::TruckBrakes).expect("brakes");
    let swing = fight.first(Sound::CraneSwings).expect("a swing");
    let hit = fight.first(Sound::WreckingBall).expect("a hit");
    assert!(engine < stops && stops <= beeps + 0.1 && still < swing && swing < hit);
    assert!(hit - beeps > 2.0, "{} s of beeps", hit - beeps);
    assert_eq!(fight.count(&[Sound::CraneSwings], 0.0, 99.0), 3);
    assert_eq!(fight.count(&[Sound::TruckBrakes], 0.0, 99.0), 1);
    assert!(gone < fight.now() - 1.0, "it is still here");
}

#[test]
fn a_water_truck_pours_for_six_seconds() {
    let mut fight = Fight::with(0, Kit::new([Item::WaterTruck]));
    let target = Vector::new(0.0, 0.0, 3.0);
    fight.phone(Owner::Neighbour, Item::WaterTruck, target);
    fight.run(30.0);
    let stops = fight.first(Sound::TruckBrakes).expect("brakes");
    let (from, _) = fight.heard(Sound::WaterSplashes).expect("water");
    let to = fight.stops(Sound::WaterSplashes);
    assert!(stops < from);
    assert!((5.0..7.0).contains(&(to - from)), "{} s", to - from);
    assert!(fight.heard(Sound::HoseSprays).is_some());
}

#[test]
fn a_courier_rings_until_somebody_opens() {
    let mut fight = Fight::with(0, Kit::new([Item::Pizza]));
    fight.phone(Owner::Neighbour, Item::Pizza, Vector::Z);
    fight.run(30.0);
    let rings = fight.count(&[Sound::Doorbell], 0.0, 99.0);
    assert!((5..=7).contains(&rings), "{rings} rings");
    assert_eq!(fight.first(Sound::Courier), None);
    let (comes, _) = fight.heard(Sound::ScooterRuns).expect("a scooter");
    assert!(Some(comes) < fight.first(Sound::Doorbell));
}

/// The neighbour stands in their garden with something in the hand and looks at `target`.
fn in_hand(item: Item, target: Vector) -> Fight {
    let mut fight = Fight::with(0, Kit::new([item]));
    let them = &mut fight.people[1];
    them.eye = Vector::new(0.0, 1.6, -3.0);
    let way = target - them.eye;
    them.intent = Intent {
        yaw: way.x.atan2(-way.z),
        pitch: way.y.atan2(way.x.hypot(way.z)),
        tool: Tool::Item(item),
        ..Intent::default()
    };
    // Until they have said hello.
    fight.run(4.0);
    fight
}

#[test]
fn a_mower_starts_comes_closer_rams_the_wall_and_gives_up() {
    let mut fight = Fight::with(0, Kit::new([Item::Lawnmower]));
    let target = middle(&fight.sim, Owner::You, 1.0);
    fight.start(Owner::Neighbour, Item::Lawnmower, target);
    while fight.first(Sound::MowerChokes).is_none() && fight.now() < 25.0 {
        fight.run(STEP);
    }
    let cord = fight.first(Sound::MowerStarts).expect("the cord");
    assert!(fight.first(Sound::NeighbourPlots).is_some());
    let (from, to) = fight.heard(Sound::MowerRuns).expect("an engine");
    let ram = fight.first(Sound::MachineBreaks).expect("a hit");
    let chokes = fight.first(Sound::MowerChokes).expect("the end");
    assert!(cord < from && from < ram && ram < chokes && to <= chokes + 0.1);
    assert!(ram - cord > 2.0, "{} s of warning", ram - cord);
}

#[test]
fn six_rockets_are_lit_fly_and_bang() {
    let mut fight = Fight::with(0, Kit::new([Item::Fireworks]));
    let target = middle(&fight.sim, Owner::You, 3.0);
    fight.start(Owner::Neighbour, Item::Fireworks, target);
    fight.run(8.0);
    let fuse = fight.first(Sound::Fuse).expect("a fuse");
    let bang = fight.first(Sound::RocketBangs).expect("a bang");
    assert!(bang - fuse > 1.5);
    assert_eq!(fight.count(&[Sound::RocketFlies], 0.0, 99.0), 6);
    let bangs = fight.count(&[Sound::RocketBangs], 0.0, 99.0);
    assert!((5..=6).contains(&bangs), "{bangs} bangs");
}

#[test]
fn a_slingshot_stretches_and_fires() {
    let mut fight = Fight::with(0, Kit::new([Item::Slingshot]));
    let target = middle(&fight.sim, Owner::You, 6.0);
    fight.hold(Owner::Neighbour, Item::Slingshot, target);
    fight.press(Owner::Neighbour, 1.0);
    fight.run(6.0);
    let (from, to) = fight.heard(Sound::SlingStretches).expect("rubber");
    let fires = fight.first(Sound::SlingFires).expect("a shot");
    assert!(fires - from > 2.0 && to < fires);
    let smash = fight.first(Sound::GnomeSmashes).expect("a flower pot");
    assert!(smash > fires);
    assert!(fight.first(Sound::Whistle).is_some_and(|t| t >= fires));
}

#[test]
fn a_pan_whirrs_out_and_back() {
    let mut fight = in_hand(Item::FryingPan, Vector::new(0.0, 6.0, 9.0));
    fight.press(Owner::Neighbour, 0.8);
    fight.run(6.0);
    let thrown = fight.first(Sound::NeighbourThrow).expect("a throw");
    let (from, to) = fight.heard(Sound::PanFlies).expect("a whirr");
    assert!((from - thrown).abs() < 0.1 && to - from > 0.8);
    let mut hits = fight.plays.iter().filter(|p| p.1 == Sound::PanHits);
    let end = hits.next_back().expect("nobody catches it").0;
    assert!((end - to).abs() < 0.2, "{end} is not {to}");
    assert!(fight.loops.last().unwrap().0 <= fight.now() - 1.0);
}

#[test]
fn a_ball_rolls_and_a_gnome_smashes() {
    let mut fight = in_hand(Item::BowlingBall, Vector::new(0.0, 0.0, 4.0));
    fight.press(Owner::Neighbour, 0.8);
    fight.run(6.0);
    let (rolls, _) = fight.heard(Sound::BallRollsGrass).expect("it rolls");
    let hup = fight.first(Sound::NeighbourThrow).expect("a throw");
    assert!(hup < rolls);

    let target = Vector::new(0.0, 2.5, 8.0);
    let mut fight = in_hand(Item::Gnomes, target);
    fight.press(Owner::Neighbour, 0.9);
    fight.run(4.0);
    assert!(fight.first(Sound::GnomeSmashes).is_some());
}

#[test]
fn a_hose_and_a_blower_run_as_long_as_the_button_is_down() {
    for (item, sounds) in [
        (Item::Hose, &[Sound::HoseSprays, Sound::WaterSplashes][..]),
        (Item::LeafBlower, &[Sound::LeafBlower][..]),
    ] {
        let mut fight = in_hand(item, Vector::new(0.0, 2.0, 6.0));
        fight.press(Owner::Neighbour, 2.0);
        fight.run(1.0);
        for &sound in sounds {
            assert!(fight.heard(sound).is_some(), "{sound:?}");
        }
        let ended = fight.loops.iter().filter(|l| l.1.is_none()).count();
        assert_eq!(ended, sounds.len());
        assert!(fight.loops.last().unwrap().0 < fight.now() - 0.8);
    }
}

#[test]
fn a_tennis_machine_starts_and_shoots_until_it_is_empty() {
    let mut fight = Fight::with(0, Kit::new([Item::TennisMachine]));
    fight.run(4.0);
    let target = Vector::new(0.0, 1.0, 5.0);
    fight.start(Owner::Neighbour, Item::TennisMachine, target);
    fight.run(16.0);
    let start = fight.first(Sound::TennisStarts).expect("it starts");
    let first = fight.first(Sound::TennisShot).expect("it shoots");
    assert!((1.4..1.7).contains(&(first - start)), "{}", first - start);
    assert_eq!(fight.count(&[Sound::TennisShot], 0.0, 99.0), 30);
    assert_eq!(fight.count(&[Sound::NeighbourPlots], start - 0.1, first), 1);
    assert!(fight.first(Sound::TennisBounces).is_some());
    assert_eq!(fight.count(&[Sound::PowerDown], 0.0, 99.0), 1);
}

#[test]
fn a_vacuum_cleaner_sucks_howls_and_shoots_a_fridge() {
    let mut fight = Fight::with(0, Kit::new([Item::Vacuum]));
    let looks = |eye: Vector, at: Vector| {
        let way = at - eye;
        let (yaw, pitch) = (way.x.atan2(-way.z), way.y.atan2(way.x.hypot(way.z)));
        let tool = Tool::Item(Item::Vacuum);
        Intent {
            yaw,
            pitch,
            tool,
            ..Intent::default()
        }
    };
    let eye = Vector::new(3.0, 1.6, 5.5);
    fight.people[0].eye = eye;
    fight.people[0].intent = looks(eye, Vector::new(3.0, 0.95, 9.2));
    fight.run(1.0);
    assert_eq!(fight.heard(Sound::VacuumRuns), None, "it is off");
    fight.press(Owner::You, 0.1);
    fight.run(1.5);
    assert_eq!(fight.count(&[Sound::VacuumCatches], 0.0, 99.0), 1);
    fight.people[0].intent = looks(eye, Vector::new(0.0, 9.0, -8.0));
    fight.press(Owner::You, 1.0);
    fight.run(5.0);
    assert_eq!(fight.count(&[Sound::VacuumCatches], 0.0, 99.0), 2);
    let off = fight.stops(Sound::VacuumRuns);
    let shot = fight.first(Sound::Throw).expect("it shoots");
    assert!((off - shot).abs() < 0.1, "off at {off}, shot at {shot}");
    assert!(fight.first(Sound::MachineBreaks).is_some(), "it lands");
}

#[test]
fn a_vacuum_cleaner_is_quiet_when_it_is_put_away() {
    let mut fight = Fight::with(0, Kit::new([Item::Vacuum]));
    fight.people[0].eye = Vector::new(3.0, 1.6, 5.5);
    fight.people[0].intent.yaw = std::f32::consts::PI;
    fight.people[0].intent.tool = Tool::Item(Item::Vacuum);
    fight.press(Owner::You, 0.1);
    fight.run(1.5);
    let before = fight.now();
    fight.people[0].intent.tool = Tool::Rocks;
    fight.run(0.5);
    fight.people[0].intent.tool = Tool::Item(Item::Vacuum);
    fight.run(2.0);
    let off = fight.stops(Sound::VacuumRuns);
    assert!(
        (off - before).abs() < 0.1,
        "off at {off}, put away at {before}"
    );
    let last = fight.heard(Sound::VacuumRuns).unwrap().1;
    assert!(last < off, "it goes on by itself at {last}");
}

#[test]
fn a_washing_machine_hops_rattles_and_drains() {
    let mut fight = Fight::with(0, Kit::new([Item::Washer]));
    fight.run(4.0);
    let target = middle(&fight.sim, Owner::You, 1.5);
    fight.start(Owner::Neighbour, Item::Washer, target);
    fight.run(20.0);
    let hops = fight.count(&[Sound::WasherHops], 0.0, 99.0);
    assert!(hops >= 5, "{hops} hops");
    let (spins, stops) = fight.heard(Sound::WasherSpins).expect("it spins");
    let first = fight.heard(Sound::WasherRattles).expect("it rattles").0;
    let last = fight.stops(Sound::WasherRattles);
    let drains = fight.first(Sound::WasherDrains).expect("it ends");
    assert!(spins < stops && stops <= first);
    assert!((4.5..5.5).contains(&(last - first)), "{}", last - first);
    assert!((drains - last).abs() < 0.1);
    assert_eq!(
        fight.count(&[Sound::NeighbourPlots], spins - 0.2, spins + 0.5),
        1
    );
}

#[test]
fn a_magnet_hums_pulls_and_lets_go() {
    let mut fight = Fight::with(0, Kit::new([Item::Magnet, Item::Cannon]));
    let cannon = fight.tools.body(Owner::Neighbour, Item::Cannon).unwrap().at;
    fight.start(Owner::You, Item::Magnet, cannon + Vector::Y * 0.5);
    fight.run(22.0);
    let first = fight.heard(Sound::MagnetHums).expect("it hums").0;
    let last = fight.stops(Sound::MagnetHums);
    let clang = fight.first(Sound::MagnetCatches).expect("it catches");
    let off = fight.first(Sound::PowerDown).expect("it lets go");
    assert!((3.7..4.1).contains(&(clang - first)), "{}", clang - first);
    assert!((off - last).abs() < 0.1, "off at {off}, quiet at {last}");
}

/// Sends animals against a wooden house after the neighbour has said hello.
fn lets_go(who: Owner, item: Item) -> Fight {
    let mut fight = Fight::with(0, Kit::new([item]));
    fight.run(4.0);
    let eye = Vector::new(0.0, 1.6, 4.0 * who.sign());
    let way = Vector::new(3.0, 1.0, -8.0 * who.sign()) - eye;
    let person = &mut fight.people[who.index()];
    person.eye = eye;
    person.intent = Intent {
        yaw: way.x.atan2(-way.z),
        pitch: way.y.atan2(way.x.hypot(way.z)),
        tool: Tool::Item(item),
        ..Intent::default()
    };
    fight.press(who, 0.1);
    assert_eq!(fight.count(&[Sound::FingerWhistle], 3.9, 4.2), 1);
    let shouts = usize::from(who == Owner::Neighbour);
    assert_eq!(fight.count(&[Sound::NeighbourPlots], 3.9, 5.0), shouts);
    fight
}

#[test]
fn moles_pop_up_dig_and_squeak_when_a_rock_lands() {
    let mut fight = lets_go(Owner::Neighbour, Item::Moles);
    fight.run(32.0);
    let hills = fight.count(&[Sound::Molehill], 0.0, 99.0);
    assert!((4..12).contains(&hills), "{hills} hills");
    // Eight seconds of digging.
    let digs = fight.count(&[Sound::MolesDig], 0.0, 99.0);
    assert!((6..=10).contains(&digs), "{digs} digs");
    assert_eq!(fight.first(Sound::MolesSqueak), None);

    let mut fight = lets_go(Owner::You, Item::Moles);
    fight.run(5.0);
    let at = fight.tools.animals()[0].at;
    fight.tools.hit(Load::Rock, at);
    fight.run(1.0);
    assert_eq!(fight.count(&[Sound::MolesSqueak], 0.0, 99.0), 1);
}

#[test]
fn a_dog_barks_growls_and_runs_home() {
    let mut fight = lets_go(Owner::Neighbour, Item::Dog);
    fight.run(20.0);
    let barks = fight.first(Sound::DogBarks).expect("at the fence");
    let growls = fight.first(Sound::DogGrowls).expect("it steals");
    let runs = fight.heard(Sound::DogRuns).expect("paws");
    assert!(runs.0 < barks && barks < growls && growls < runs.1);
    assert_eq!(fight.count(&[Sound::DogBarks], 0.0, 99.0), 1);
    assert!(fight.tools.animals().is_empty(), "it is home");
    let quiet = fight.stopped.iter().rfind(|l| l.1 == Sound::DogRuns);
    assert!(quiet.expect("it stops").0 > growls);
    assert!(fight.running.is_empty(), "{:?}", fight.running);
}

#[test]
fn goats_bleat_eat_and_complain() {
    let mut fight = lets_go(Owner::You, Item::Goats);
    fight.run(10.0);
    let bleat = fight.first(Sound::GoatBleats).expect("at the fence");
    assert!(bleat < fight.first(Sound::GoatEats).expect("they eat"));
    assert_eq!(fight.count(&[Sound::GoatBleats], 0.0, 99.0), 1);
    let at = fight.tools.animals()[0].at;
    fight.tools.hit(Load::Rock, at);
    fight.run(1.0);
    assert_eq!(fight.count(&[Sound::GoatBleats], 0.0, 99.0), 2);
}

#[test]
fn two_swarms_buzz_until_each_is_home() {
    let mut fight = Fight::with(0, Kit::new([Item::Bees]));
    fight.run(4.0);
    for who in Owner::BOTH {
        let eye = Vector::new(0.0, 1.6, 4.0 * who.sign());
        let way = Vector::new(3.0, 1.0, -8.0 * who.sign()) - eye;
        let person = &mut fight.people[who.index()];
        person.eye = eye;
        person.intent = Intent {
            yaw: way.x.atan2(-way.z),
            pitch: way.y.atan2(way.x.hypot(way.z)),
            tool: Tool::Item(Item::Bees),
            ..Intent::default()
        };
    }
    fight.press(Owner::You, 0.1);
    fight.run(1.0);
    fight.press(Owner::Neighbour, 0.1);
    fight.run(1.0);
    let buzz = |f: &Fight| f.running.values().filter(|s| **s == Sound::Bees).count();
    assert_eq!(buzz(&fight), fight.tools.animals().len());
    assert!(buzz(&fight) >= 1);
    fight.run(30.0);
    assert!(fight.tools.animals().is_empty());
    assert_eq!(buzz(&fight), 0);
}

/// How loud each loop was at the end of each step, and where from left to right.
fn listen(fight: &mut Fight, seconds: f32, wanted: Sound) -> Vec<(f64, Voice)> {
    let mut heard = Vec::new();
    for _ in 0..(seconds / STEP) as u32 {
        fight.step();
        let voice = fight.voices.get(&wanted);
        heard.extend(voice.map(|voice| (fight.now(), *voice)));
    }
    heard
}

const OVER_ME: Vector = Vector::new(1.0, 7.0, 10.5);

#[test]
fn every_moment_of_a_storm_is_heard_once_at_its_place() {
    let mut fight = Fight::with(0, Kit::new([Item::Storm]));
    fight.run(4.0);
    fight.phone(Owner::Neighbour, Item::Storm, OVER_ME);
    let call = fight.now();
    assert_eq!(fight.count(&[Sound::NeighbourPlots], call - 0.1, 99.0), 1);
    assert_eq!(fight.count(&[Sound::PhoneDial], call - 0.1, 99.0), 1);
    let tornado = listen(&mut fight, 45.0, Sound::Tornado);
    let after = |sound| fight.first(sound).expect("it is heard") - call;
    for (sound, times, first) in [
        (Sound::StormRumbles, 1, 3.0),
        (Sound::Lightning, 3, 9.5),
        (Sound::TornadoLands, 1, 17.0),
        (Sound::StormGoes, 1, 26.0),
    ] {
        assert_eq!(fight.count(&[sound], 0.0, 99.0), times, "{sound:?}");
        assert!((after(sound) - first).abs() < 0.1, "{}", after(sound));
    }
    // The warning is never softer than this, and the storm is quiet again at the end.
    let mut plays = fight.plays.iter();
    let rumble = plays.find(|p| p.1 == Sound::StormRumbles).unwrap().2;
    assert!(rumble.gain >= 0.5, "{rumble:?}");
    let (rain, _) = fight.heard(Sound::Rain).expect("rain");
    assert!((7.0..7.2).contains(&(rain - call)), "{}", rain - call);
    assert!(fight.running.is_empty(), "{:?}", fight.running);
    // The tornado is heard before it touches the ground, and goes from one side to the other.
    let (first, last) = (tornado[0], tornado[tornado.len() - 1]);
    assert!((14.9..15.2).contains(&(first.0 - call)));
    let (from, to) = (first.1.pan, last.1.pan);
    assert!(from * to < 0.0 && (from - to).abs() > 0.5, "{from} to {to}");
    let loudest = tornado.iter().map(|t| t.1.gain).fold(0.0, f32::max);
    assert!(first.1.gain < 0.1 && last.1.gain < 0.1 && loudest > 0.4);
}

#[test]
fn a_storm_over_the_neighbour_is_softer_and_nobody_shouts() {
    let gain = |who: Owner, target: Vector| {
        let mut fight = Fight::with(0, Kit::new([Item::Storm]));
        fight.run(4.0);
        fight.phone(who, Item::Storm, target);
        let from = fight.now();
        fight.run(11.0);
        let shouts = fight.count(&[Sound::NeighbourPlots], from - 0.1, 99.0);
        assert_eq!(shouts, usize::from(who == Owner::Neighbour));
        let mut plays = fight.plays.iter();
        plays
            .find(|p| p.1 == Sound::Lightning)
            .expect("a bolt")
            .2
            .gain
    };
    let theirs = gain(Owner::You, OVER_ME * Vector::new(1.0, 1.0, -1.0));
    assert!(gain(Owner::Neighbour, OVER_ME) > theirs);
}

#[test]
fn a_leaf_blower_ends_the_tornado_with_a_friendly_sound() {
    let mut fight = Fight::with(0, Kit::new([Item::Storm, Item::LeafBlower]));
    fight.phone(Owner::You, Item::Storm, Vector::new(0.0, 0.0, -6.0));
    fight.until(Sound::TornadoLands, 1);
    let lands = fight.now();
    while fight.first(Sound::StormGoes).is_none() && fight.now() < lands + 8.0 {
        let Some((foot, _)) = fight.tools.storms().next().and_then(|s| s.tornado) else {
            break;
        };
        let person = &mut fight.people[1];
        person.eye = foot + Vector::new(0.0, 1.6, 4.0);
        person.intent = Intent {
            pitch: -0.2,
            tool: Tool::Item(Item::LeafBlower),
            fire: true,
            ..Intent::default()
        };
        fight.step();
    }
    fight.people[1].intent.fire = false;
    let goes = fight.first(Sound::StormGoes).expect("it is blown away");
    assert!(goes - lands < 6.0, "after {} s", goes - lands);
    fight.run(15.0);
    assert_eq!(fight.count(&[Sound::StormGoes], 0.0, 99.0), 1);
    assert!(fight.stops(Sound::Tornado) < goes + 1.5);
    assert!(fight.running.is_empty(), "{:?}", fight.running);
}

#[test]
fn rain_and_wind_follow_the_air_and_stop_at_the_end() {
    let mut fight = Fight::with(0, Kit::new([Item::Gnomes]));
    // A sunny day has a little wind, and fog and snow are quiet.
    fight.air = Air {
        fog: 1.0,
        snow: 0.8,
        wind: 0.25,
        ..Air::default()
    };
    fight.run(5.0);
    assert!(fight.running.is_empty(), "{:?}", fight.running);
    let mut last = 0.0;
    for strength in [0.4, 0.7, 1.0] {
        fight.air = Air {
            rain: strength,
            wind: strength,
            ..Air::default()
        };
        fight.thunder = true;
        fight.run(5.0);
        let gain = fight.voices[&Sound::Rain].gain;
        assert!(gain > last * 1.2 && gain < 0.3, "{gain} after {last}");
        last = gain;
    }
    assert_eq!(fight.running.len(), 2);
    assert_eq!(fight.count(&[Sound::ThunderFar], 0.0, 99.0), 3);
    fight.over = true;
    fight.thunder = true;
    fight.run(6.0);
    assert!(fight.running.is_empty(), "{:?}", fight.running);
    assert_eq!(fight.count(&[Sound::ThunderFar], 0.0, 99.0), 3);
}

#[test]
fn two_storms_stay_within_the_limits_and_end_with_the_fight() {
    let mut fight = Fight::with(0, Kit::new([Item::Storm]));
    fight.air = Air {
        rain: 1.0,
        wind: 1.0,
        ..Air::default()
    };
    fight.phone(
        Owner::You,
        Item::Storm,
        OVER_ME * Vector::new(1.0, 1.0, -1.0),
    );
    fight.run(0.5);
    fight.phone(Owner::Neighbour, Item::Storm, OVER_ME);
    let mut most = 0;
    while fight.now() < 22.0 {
        fight.step();
        most = most.max(fight.running.len());
    }
    // Rain and wind for all, and rain and a tornado for each side.
    assert_eq!(most, 6);
    assert_eq!(fight.count(&[Sound::Lightning], 0.0, 99.0), 6);
    for &(at, ..) in &fight.plays {
        let together = fight
            .plays
            .iter()
            .filter(|p| (at - 0.7..=at).contains(&p.0));
        assert!(together.count() <= 30, "too many voices at {at}");
    }
    let end = fight.now();
    fight.over = true;
    fight.run(6.0);
    assert!(fight.running.is_empty(), "{:?}", fight.running);
    let late = |sound| {
        fight
            .stopped
            .iter()
            .any(|s| s.1 == sound && s.0 > end + 0.1)
    };
    assert!(!late(Sound::Tornado), "it goes on after the end");
}
