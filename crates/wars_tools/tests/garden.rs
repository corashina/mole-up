//! Plays with the tools for the hand and the garden on a lawn with two boxes for houses.

use std::f32::consts::PI;

use wars_core::Owner;
use wars_tools::{
    Event, Intent, Item, Kit, Load, Model, Moment, Order, Part, Person, Readiness, STEP, Tool,
    Tools, Vec3, Weapon, World, Yard, aim::aim,
};

/// Two boxes of 10 x 8 m, 6 m high and 16 m apart.
struct Lawn;

impl World for Lawn {
    fn ray(&self, from: Vec3, to: Vec3) -> Option<Vec3> {
        let way = to - from;
        let mut first = f32::INFINITY;
        if from.y > 0.0 && to.y <= 0.0 {
            first = from.y / (from.y - to.y);
        }
        for side in [-1.0, 1.0] {
            let middle = Vec3::new(0.0, 3.0, 12.0 * side);
            let half = Vec3::new(5.0, 3.0, 4.0);
            let (mut enter, mut leave) = (0.0_f32, 1.0_f32);
            for i in 0..3 {
                if way[i].abs() < 1e-6 {
                    if (from[i] - middle[i]).abs() > half[i] {
                        enter = 2.0;
                    }
                    continue;
                }
                let pair = [-1.0, 1.0].map(|s| (middle[i] + s * half[i] - from[i]) / way[i]);
                enter = enter.max(pair[0].min(pair[1]));
                leave = leave.min(pair[0].max(pair[1]));
            }
            if enter <= leave {
                first = first.min(enter);
            }
        }
        (first <= 1.0).then(|| from + way * first)
    }
}

const YOU: Owner = Owner::You;
const THEM: Owner = Owner::Neighbour;

struct Fight {
    tools: Tools,
    people: [Person; 2],
    events: Vec<Event>,
    orders: Vec<Order>,
}

impl Fight {
    fn new(yours: &[Item], theirs: &[Item]) -> Self {
        let kits = [yours, theirs].map(|items| Kit::new(items.iter().copied()));
        let person = |z: f32, yaw| Person {
            eye: Vec3::new(0.0, 1.6, z),
            coins: 500,
            intent: Intent {
                yaw,
                ..Intent::default()
            },
            ..Person::default()
        };
        Self {
            tools: Tools::with_kits(Owner::BOTH.map(Yard::new), kits, 7),
            people: [person(4.0, 0.0), person(-4.0, PI)],
            events: Vec::new(),
            orders: Vec::new(),
        }
    }

    fn step(&mut self) {
        self.tools.step(&self.people, &[], &Lawn);
        self.events.extend_from_slice(self.tools.events());
        self.orders.extend_from_slice(self.tools.orders());
    }

    fn wait(&mut self, seconds: f32) {
        for _ in 0..(seconds / STEP).round() as usize {
            self.step();
        }
    }

    fn intent(&mut self, who: Owner) -> &mut Intent {
        &mut self.people[who.index()].intent
    }

    /// Takes hold of a machine or takes a tool in the hand.
    fn take(&mut self, who: Owner, item: Item) {
        if let Some(body) = self.tools.body(who, item) {
            let stand = body.stand();
            // Whoever took hold of it steps back from there.
            let near = body.at.lerp(stand, 0.8);
            self.people[who.index()].eye = near + Vec3::Y * 1.6;
            self.intent(who).act = true;
            self.step();
            self.intent(who).act = false;
            self.step();
            assert_eq!(self.tools.holds(who), Some(item));
            self.people[who.index()].eye = stand + Vec3::Y * 1.6;
        } else {
            self.intent(who).tool = Tool::Item(item);
            self.step();
        }
    }

    /// Loads a machine or switches it on, and gives it a place to shoot at.
    fn start(&mut self, who: Owner, item: Item, target: Vec3) {
        self.tools.fix_target(who.other(), Some(target));
        self.tools.make_ready(who, item);
    }

    /// Aims a weapon at a place and shoots.
    fn shoot(&mut self, who: Owner, weapon: Weapon, target: Vec3) {
        let item = weapon.item().expect("an item");
        let from = match self.tools.body(who, item) {
            Some(body) => weapon.muzzle(body.at),
            None => self.people[who.index()].eye,
        };
        let aim = aim(weapon, from, target).expect("in reach");
        *self.intent(who) = Intent {
            yaw: aim.yaw,
            pitch: aim.pitch,
            ..*self.intent(who)
        };
        self.intent(who).fire = true;
        self.wait(aim.hold.max(STEP));
        self.intent(who).fire = false;
        self.step();
    }

    fn moments(&self, item: Item, moment: Moment) -> usize {
        let same = |e: &&Event| matches!(e, Event::Used { item: i, moment: m, .. } if (*i, *m) == (item, moment));
        self.events.iter().filter(same).count()
    }

    fn strikes(&self, load: Load) -> Vec<(Owner, Vec3)> {
        let strikes = self.orders.iter().filter_map(|order| match order {
            Order::Strike {
                load: l, owner, at, ..
            } if *l == load => Some((*owner, *at)),
            _ => None,
        });
        strikes.collect()
    }

    fn knocks(&self, who: Owner) -> usize {
        let same = |order: &&Order| matches!(order, Order::KnockOver { who: one } if *one == who);
        self.orders.iter().filter(same).count()
    }

    fn launched(&self) -> Vec<(Load, Vec3, Vec3)> {
        let launches = self.orders.iter().filter_map(|order| match order {
            Order::Launch {
                load, at, velocity, ..
            } => Some((*load, *at, *velocity)),
            _ => None,
        });
        launches.collect()
    }

    fn parts(&self, model: Model) -> Vec<Part> {
        let mut parts = Vec::new();
        self.tools.show(&mut parts);
        parts.retain(|part| part.model == model);
        parts
    }
}

const WALL: Vec3 = Vec3::new(1.0, 1.4, -8.0);

/// Where a throw comes down.
fn lands(from: Vec3, velocity: Vec3) -> Vec3 {
    wars_tools::aim::landing(&Lawn, from, velocity).at
}

#[test]
fn an_aimed_gnome_hits_and_the_next_one_takes_a_while() {
    let mut fight = Fight::new(&[Item::Gnomes], &[]);
    fight.take(YOU, Item::Gnomes);
    fight.shoot(YOU, Weapon::Gnomes, WALL);
    let [(load, at, velocity)] = fight.launched()[..] else {
        panic!("one gnome: {:?}", fight.launched());
    };
    assert_eq!(load, Load::Gnome);
    assert!(lands(at, velocity).distance(WALL) < 0.6);
    fight.shoot(YOU, Weapon::Gnomes, WALL);
    assert_eq!(fight.launched().len(), 1, "too soon");
    fight.wait(3.0);
    fight.shoot(YOU, Weapon::Gnomes, WALL);
    assert_eq!(fight.launched().len(), 2);
}

#[test]
fn the_ball_clears_the_fence() {
    let mut fight = Fight::new(&[Item::BowlingBall], &[]);
    fight.take(YOU, Item::BowlingBall);
    fight.shoot(YOU, Weapon::BowlingBall, WALL);
    let (_, at, velocity) = fight.launched()[0];
    let seconds = at.z / -velocity.z;
    let height = at.y + velocity.y * seconds - 9.81 / 2.0 * seconds * seconds;
    assert!(height > 1.2, "{height} m above the lawn at the fence");
    assert!(lands(at, velocity).z > -8.0, "it rolls the last bit");
}

#[test]
fn the_pan_comes_back_and_a_click_catches_it() {
    for catches in [true, false] {
        let mut fight = Fight::new(&[Item::FryingPan], &[]);
        fight.people[1].eye.x = 4.0;
        fight.take(YOU, Item::FryingPan);
        fight.shoot(YOU, Weapon::FryingPan, WALL);
        let mut clicked = false;
        for _ in 0..240 {
            let eye = fight.people[0].eye;
            let pans = fight.parts(Model::FryingPan);
            let back = !fight.strikes(Load::FryingPan).is_empty();
            let near = pans.first().is_some_and(|pan| pan.at.distance(eye) < 3.0);
            clicked |= catches && back && near;
            fight.intent(YOU).fire = catches && back && near;
            fight.step();
        }
        let hits = fight.strikes(Load::FryingPan);
        assert_eq!(hits.len(), 1, "{hits:?}");
        assert!(hits[0].1.distance(WALL) < 0.6, "{hits:?}");
        assert_eq!(clicked, catches);
        assert_eq!(fight.knocks(YOU), usize::from(!catches));
        let ready = fight.tools.readiness(YOU, Item::FryingPan) == Readiness::Ready;
        assert_eq!(ready, catches, "a lost pan takes longer");
        assert_eq!(fight.moments(Item::FryingPan, Moment::Fires), 1);
    }
}

#[test]
fn the_pan_knocks_the_neighbour_over() {
    let mut fight = Fight::new(&[Item::FryingPan], &[]);
    fight.take(YOU, Item::FryingPan);
    let chest = fight.people[1].eye - Vec3::Y * 0.4;
    fight.shoot(YOU, Weapon::FryingPan, chest);
    fight.wait(2.0);
    assert_eq!(fight.knocks(THEM), 1);
}

#[test]
fn the_slingshot_warns_for_two_seconds_and_hits_there() {
    let mut fight = Fight::new(&[Item::Slingshot], &[]);
    fight.take(YOU, Item::Slingshot);
    fight.shoot(YOU, Weapon::Slingshot, WALL);
    let threat = fight.tools.threats(THEM).next().expect("a warning");
    assert!(threat.left > 1.95, "{threat:?}");
    assert!(threat.at.distance(WALL) < 1.0, "{threat:?}");
    fight.wait(1.3);
    let (load, at, velocity) = fight.launched()[0];
    assert_eq!(load, Load::FlowerPot);
    assert!(lands(at, velocity).distance(WALL) < 1.0);
    fight.wait(1.5);
    assert_eq!(fight.tools.threats(THEM).count(), 0);
}

#[test]
fn the_slingshot_sends_a_piano_back() {
    let mut fight = Fight::new(&[Item::Slingshot], &[]);
    let lawn = Vec3::new(2.0, 0.1, 5.0);
    fight.tools.hit(Load::Piano, lawn);
    fight.tools.hit(Load::Piano, lawn + Vec3::X);
    assert_eq!(fight.parts(Model::LyingPiano).len(), 1, "it only bounced");
    fight.people[0].eye = Vec3::new(3.0, 1.6, 4.6);
    fight.step();
    assert_eq!(fight.moments(Item::Slingshot, Moment::Works), 1);
    fight.take(YOU, Item::Slingshot);
    fight.shoot(YOU, Weapon::Slingshot, WALL);
    fight.wait(1.3);
    assert_eq!(fight.launched()[0].0, Load::Piano);
    fight.wait(8.0);
    fight.shoot(YOU, Weapon::Slingshot, WALL);
    fight.wait(1.3);
    assert_eq!(fight.launched()[1].0, Load::FlowerPot, "one shot each");
}

#[test]
fn what_lies_on_the_other_side_stays_there() {
    let mut fight = Fight::new(&[Item::Slingshot], &[]);
    fight.tools.hit(Load::Piano, Vec3::new(0.0, 0.1, -3.0));
    assert!(fight.parts(Model::LyingPiano).is_empty());
}

#[test]
fn six_rockets_fly_after_a_warning() {
    let mut fight = Fight::new(&[Item::Fireworks], &[]);
    fight.people[1].eye.x = 4.5;
    fight.start(YOU, Item::Fireworks, WALL);
    fight.step();
    let threat = fight.tools.threats(THEM).next().expect("a warning");
    fight.wait(1.4);
    assert_eq!(fight.moments(Item::Fireworks, Moment::Fires), 0);
    fight.wait(threat.left - 1.4 + 0.3);
    let hits = fight.strikes(Load::Rocket);
    assert_eq!(hits.len(), 6, "{hits:?}");
    assert!(
        hits.iter()
            .all(|(_, at)| at.distance(WALL) < threat.radius + 1.0)
    );
    fight.wait(3.0);
    assert_eq!(fight.moments(Item::Fireworks, Moment::Fires), 6, "it waits");
    fight.wait(150.0);
    let all = 6 * Item::Fireworks.most_loads() as usize;
    assert_eq!(fight.moments(Item::Fireworks, Moment::Fires), all);
    let empty = fight.tools.readiness(YOU, Item::Fireworks);
    assert_eq!(empty, Readiness::Empty);
}

#[test]
fn a_rocket_makes_a_plane_drop_its_load_early() {
    let mut fight = Fight::new(&[Item::Fireworks], &[Item::Plane]);
    // The neighbour calls a plane for your roof.
    let roof = Vec3::new(0.0, 5.9, 9.0);
    let eye = fight.people[1].eye;
    let mark = aim(Weapon::Phone, eye, roof).expect("always");
    *fight.intent(THEM) = Intent {
        yaw: mark.yaw,
        pitch: mark.pitch,
        tool: Tool::PLANE,
        fire: true,
        ..Intent::default()
    };
    fight.step();
    let goal = fight.tools.plane(THEM).expect("it comes").at;
    fight.start(YOU, Item::Fireworks, WALL);
    fight.wait(0.5);
    fight.wait(12.0);
    assert!(fight.moments(Item::Fireworks, Moment::Stopped) >= 1);
    let (load, at, _) = fight.launched()[0];
    assert!(matches!(load, Load::Piano | Load::Bathtub));
    assert!(at.z < goal.z - 2.0, "{at}, it should have been {goal}");
    assert_eq!(fight.launched().len(), 1, "it has only one load");
}

#[test]
fn the_lawnmower_rams_the_house_three_times() {
    let mut fight = Fight::new(&[Item::Lawnmower], &[]);
    fight.people[1].eye.x = 4.5;
    fight.start(YOU, Item::Lawnmower, WALL);
    fight.step();
    assert_eq!(fight.moments(Item::Lawnmower, Moment::Warns), 1);
    let mut warned = 0.0;
    while fight.strikes(Load::Mower).is_empty() {
        fight.step();
        if fight.tools.threats(THEM).next().is_some() {
            warned += STEP;
        }
        assert!(warned < 10.0, "it never arrives");
    }
    assert!(warned > 2.0, "{warned} s");
    fight.wait(8.0);
    let hits = fight.strikes(Load::Mower);
    assert_eq!(hits.len(), 3);
    assert!(
        hits.iter()
            .all(|(owner, at)| *owner == YOU && at.z > -8.2 && at.y < 0.6)
    );
    assert_eq!(fight.moments(Item::Lawnmower, Moment::Stopped), 1);
    assert!(fight.tools.body(YOU, Item::Lawnmower).expect("theirs").away);
    fight.wait(27.0);
    let starts = fight.moments(Item::Lawnmower, Moment::Fires);
    assert_eq!(starts, 2, "it goes again by itself");
}

#[test]
fn a_rock_turns_the_lawnmower_around() {
    let mut fight = Fight::new(&[Item::Lawnmower], &[]);
    fight.people = fight.people.map(|p| Person {
        eye: p.eye + Vec3::X * 4.8,
        ..p
    });
    fight.start(YOU, Item::Lawnmower, WALL);
    fight.wait(3.0);
    let mower = fight.parts(Model::Lawnmower)[0];
    fight.tools.hit(Load::Rock, mower.at);
    fight.wait(9.0);
    let hits = fight.strikes(Load::Mower);
    assert!(
        hits.iter().all(|(owner, at)| *owner == THEM && at.z > 0.0),
        "{hits:?}"
    );
}

#[test]
fn the_lawnmower_breaks_a_machine_in_its_way() {
    let mut fight = Fight::new(&[Item::Lawnmower], &[Item::Slingshot]);
    let machine = fight.tools.body(THEM, Item::Slingshot).expect("there").at;
    fight.start(YOU, Item::Lawnmower, machine);
    fight.wait(8.0);
    let hits = fight.strikes(Load::Mower);
    assert!(
        hits.iter().any(|(_, at)| at.distance(machine) < 1.3),
        "{hits:?}, it is at {machine}"
    );
}

#[test]
fn water_reaches_the_wall_and_runs_out() {
    let mut fight = Fight::new(&[Item::Hose], &[]);
    fight.people[0].eye.z = 1.0;
    fight.take(YOU, Item::Hose);
    let aim = aim(Weapon::Hose, fight.people[0].eye, WALL).expect("in reach");
    *fight.intent(YOU) = Intent {
        yaw: aim.yaw,
        pitch: aim.pitch,
        fire: true,
        ..*fight.intent(YOU)
    };
    fight.wait(1.0);
    let soaked = |fight: &Fight| {
        let orders = fight.orders.iter();
        orders
            .filter_map(|o| match o {
                Order::Soak { at, .. } => Some(*at),
                _ => None,
            })
            .collect::<Vec<_>>()
    };
    let wet = soaked(&fight);
    assert!(
        wet.len() >= 4 && wet.iter().all(|at| at.distance(WALL) < 0.8),
        "{wet:?}"
    );
    assert!(fight.parts(Model::Jet).len() > 3);
    fight.wait(6.0);
    let all = soaked(&fight).len();
    assert!(all <= 32, "{all}: the tank is empty after 6 s");
    assert!(fight.parts(Model::Splash).is_empty());
}

#[test]
fn the_leaf_blower_sends_rockets_and_pans_back() {
    let mut fight = Fight::new(&[Item::LeafBlower], &[Item::Fireworks, Item::FryingPan]);
    let you = fight.people[0].eye;
    fight.start(THEM, Item::Fireworks, you - Vec3::Y * 0.3);
    let box_of_rockets = fight.tools.body(THEM, Item::Fireworks).expect("there");
    fight.people[1].eye = box_of_rockets.stand() + Vec3::Y * 1.6;
    fight.take(YOU, Item::LeafBlower);
    // Between the box that the rockets come from and the house.
    let way = Vec3::new(3.5, 0.0, -8.0) - you;
    fight.intent(YOU).yaw = way.x.atan2(-way.z);
    fight.wait(1.2);
    fight.intent(YOU).fire = true;
    fight.wait(3.0);
    assert!(
        fight
            .orders
            .iter()
            .any(|o| matches!(o, Order::Blow { owner: YOU, .. }))
    );
    assert_eq!(fight.knocks(YOU), 0, "nothing gets through the wind");
    fight.intent(YOU).fire = false;
    fight.wait(1.5);
    let back = fight.strikes(Load::Rocket);
    let hits = back.iter().filter(|(owner, _)| *owner == YOU).count();
    assert!(hits + fight.knocks(THEM) > 0, "{back:?}");
}

#[test]
fn nothing_works_that_is_not_in_the_kit() {
    let mut fight = Fight::new(&[], &[]);
    for item in Item::ALL {
        fight.intent(YOU).tool = Tool::Item(*item);
        fight.intent(YOU).fire = true;
        fight.wait(0.3);
        fight.intent(YOU).fire = false;
        fight.wait(0.3);
    }
    assert!(fight.launched().is_empty() && fight.orders.is_empty());
}

#[test]
fn a_broken_slingshot_does_not_shoot() {
    let mut fight = Fight::new(&[Item::Slingshot], &[]);
    fight.take(YOU, Item::Slingshot);
    fight.shoot(YOU, Weapon::Slingshot, WALL);
    let at = fight
        .tools
        .body(YOU, Item::Slingshot)
        .expect("there")
        .middle();
    fight.tools.hit(Load::Piano, at);
    fight.wait(3.0);
    assert!(fight.launched().is_empty());
    assert_eq!(fight.tools.threats(THEM).count(), 0);
    assert_eq!(
        fight.tools.readiness(YOU, Item::Slingshot),
        Readiness::Broken
    );
}

#[test]
fn rockets_and_a_mower_do_not_stop_in_the_middle_when_the_fight_is_over() {
    let mut fight = Fight::new(&[Item::Fireworks, Item::Lawnmower], &[]);
    fight.people[1].eye.x = 4.5;
    fight.start(YOU, Item::Fireworks, WALL);
    fight.start(YOU, Item::Lawnmower, WALL);
    let places = |fight: &Fight, model: Model| -> Vec<Vec3> {
        let mut parts = Vec::new();
        fight.tools.show(&mut parts);
        // Rockets for the next box lie on the lawn.
        let lies = |part: &Part| model == Model::Rocket && part.at.y < 0.5;
        let those = parts.iter().filter(|part| part.model == model);
        those
            .filter(|part| !lies(part))
            .map(|part| part.at)
            .collect()
    };
    let home = fight.tools.body(YOU, Item::Lawnmower).expect("yours").at;
    while places(&fight, Model::Rocket).is_empty() || places(&fight, Model::Lawnmower) == [home] {
        fight.step();
    }
    let loads = fight.tools.body(YOU, Item::Fireworks).expect("yours").loads;
    let mut mower = 0;
    for step in 0..(60.0 / STEP) as u32 {
        let before = [Model::Rocket, Model::Lawnmower].map(|model| places(&fight, model));
        fight.tools.rest(&fight.people, &Lawn);
        assert_eq!(fight.tools.orders(), []);
        for (model, before) in [Model::Rocket, Model::Lawnmower].into_iter().zip(before) {
            let now = places(&fight, model);
            let moved = now != before || now.is_empty() || now == [home];
            // The mower stands for a moment between a wall and its way back.
            mower += u32::from(!moved);
            assert!(
                moved || model == Model::Lawnmower,
                "{model:?} hangs, step {step}"
            );
        }
    }
    assert!(mower < 10, "the mower stands around for {mower} steps");
    assert_eq!(places(&fight, Model::Rocket), []);
    assert_eq!(places(&fight, Model::Lawnmower), [home]);
    // Nothing new began, and nothing is lost from the display.
    let body = fight.tools.body(YOU, Item::Fireworks).expect("yours");
    assert_eq!(body.loads, loads);
    assert!(fight.tools.body(YOU, Item::Lawnmower).expect("yours").on);
}
