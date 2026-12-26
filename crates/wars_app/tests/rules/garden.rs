//! Uses the tools for the hand and the garden in a whole fight, on the real houses.

use wars_app::{Fight, Intent};
use wars_levels::campaign;
use wars_sim::{Event, MissileKind, Owner, STEP, Sim, Vector};
use wars_tools::{Item, Kit, Supply, Tool, Weapon, aim::aim};

const YOU: Owner = Owner::You;
const THEM: Owner = Owner::Neighbour;

/// A fight that you bring one tool to. The neighbour has none.
struct Garden {
    fight: Fight,
    intent: Intent,
    hits: Vec<(MissileKind, Owner)>,
}

impl Garden {
    fn new(item: Item) -> Self {
        let campaign = campaign().expect("the levels load");
        let houses = campaign.pair(0);
        let sim = Sim::new(houses, &campaign.rules);
        let kits = [Kit::new([item]), Kit::new([])];
        Self {
            fight: Fight::new(sim, houses, &campaign.rules, kits, 3),
            intent: Intent::default(),
            hits: Vec::new(),
        }
    }

    fn step(&mut self) {
        self.fight.step(&self.intent);
        for event in self.fight.sim().events() {
            if let Event::Hit {
                kind,
                owner,
                material: Some(_),
                ..
            } = *event
            {
                self.hits.push((kind, owner));
            }
        }
    }

    fn wait(&mut self, seconds: f32) {
        for _ in 0..(seconds / STEP) as usize {
            self.step();
        }
    }

    /// Walks until a place is no more than `near` metres away.
    fn walk_to(&mut self, at: Vector, near: f32) {
        for _ in 0..1200 {
            let way = at - self.fight.sim().person().feet;
            if way.with_y(0.0).length() < near {
                break;
            }
            self.intent.yaw = way.x.atan2(-way.z);
            self.intent.forward = 1.0;
            self.step();
        }
        self.intent.forward = 0.0;
    }

    /// Walks up to a machine and presses the use key, as a player does.
    fn press_key(&mut self, item: Item) {
        let at = self.fight.tools().body(YOU, item).expect("it is there").at;
        self.walk_to(at, 1.6);
        self.intent.act = true;
        self.step();
        self.intent.act = false;
    }

    fn take_hold(&mut self, item: Item) {
        self.press_key(item);
        self.wait(1.5);
        assert_eq!(self.fight.tools().holds(YOU), Some(item));
    }

    /// Aims at a wall of the neighbour and shoots once.
    fn shoot(&mut self, weapon: Weapon) {
        let item = weapon.item().expect("an item");
        let from = match self.fight.tools().body(YOU, item) {
            Some(body) => weapon.muzzle(body.at),
            None => {
                self.intent.tool = Tool::Item(item);
                self.fight.sim().person().eye()
            }
        };
        let pieces = self.fight.sim().pieces().iter();
        let front = pieces
            .filter(|piece| piece.owner == THEM)
            .map(|piece| piece.centre())
            .filter(|at| (0.8..1.6).contains(&at.y))
            .min_by(|a, b| a.distance(from).total_cmp(&b.distance(from)))
            .expect("a wall");
        let aim = aim(weapon, from, front).expect("in reach");
        (self.intent.yaw, self.intent.pitch) = (aim.yaw, aim.pitch);
        self.step();
        self.intent.fire = true;
        self.wait(aim.hold.max(2.0 * STEP));
        self.intent.fire = false;
        self.step();
    }

    fn count(&self, kind: MissileKind) -> usize {
        self.hits.iter().filter(|hit| **hit == (kind, YOU)).count()
    }
}

/// Uses a tool once and tells how often it hit the house.
fn use_once(weapon: Weapon, kind: MissileKind) -> usize {
    let item = weapon.item().expect("an item");
    let mut garden = Garden::new(item);
    if garden.fight.tools().body(YOU, item).is_some() {
        garden.take_hold(item);
    }
    garden.shoot(weapon);
    garden.wait(14.0);
    let damage = garden.fight.damage(THEM);
    println!(
        "{item:?}: {:?} hits, {:.2}% damage",
        garden.hits.len(),
        100.0 * damage
    );
    assert!(damage > 0.0, "{item:?} does nothing");
    garden.count(kind)
}

#[test]
fn a_gnome_rains_little_gnomes_on_the_house() {
    assert!(use_once(Weapon::Gnomes, MissileKind::Shard) >= 4);
}

#[test]
fn a_bowling_ball_rolls_into_the_house() {
    assert!(use_once(Weapon::BowlingBall, MissileKind::BowlingBall) >= 1);
}

#[test]
fn a_frying_pan_hits_the_house_once() {
    assert_eq!(use_once(Weapon::FryingPan, MissileKind::FryingPan), 1);
}

#[test]
fn a_slingshot_shoots_a_flower_pot() {
    // A heavy pot breaks through the first wall and hits what is behind it.
    assert!(use_once(Weapon::Slingshot, MissileKind::FlowerPot) >= 1);
}

#[test]
fn most_rockets_hit_the_house() {
    let mut garden = Garden::new(Item::Fireworks);
    garden.step();
    // A bundle lies in the grass, and one is enough.
    let bundle = garden.fight.tools().lying(YOU)[0];
    garden.walk_to(bundle.at, 0.5);
    assert_eq!(garden.fight.tools().carries(YOU, Supply::Rockets), 1);
    garden.press_key(Item::Fireworks);
    garden.wait(8.0);
    let hits = garden.count(MissileKind::Rocket);
    assert!((3..=6).contains(&hits), "{hits}");
}

#[test]
fn a_lawnmower_rams_the_house() {
    let mut garden = Garden::new(Item::Lawnmower);
    garden.press_key(Item::Lawnmower);
    garden.wait(6.0);
    let hits = garden.count(MissileKind::Mower);
    assert!((1..=3).contains(&hits), "{hits}");
}

#[test]
fn a_hose_makes_walls_wet() {
    let mut garden = Garden::new(Item::Hose);
    garden.shoot(Weapon::Hose);
    let sim = garden.fight.sim();
    let wet = |owner| {
        let pieces = sim.pieces().iter().enumerate();
        pieces
            .filter(|(i, piece)| piece.owner == owner && sim.piece_wet(*i) > 0.0)
            .count()
    };
    assert!(wet(THEM) > 3, "{} wet pieces", wet(THEM));
    assert_eq!(wet(YOU), 0);
}

#[test]
fn a_leaf_blower_saves_you_from_a_rock() {
    let mut garden = Garden::new(Item::LeafBlower);
    garden.intent.tool = Tool::Item(Item::LeafBlower);
    let mut saved = 0;
    // The neighbour throws rocks at you or your house, and you blow at each that comes.
    for _ in 0..(90.0 / STEP) as usize {
        let sim = garden.fight.sim();
        let eye = sim.person().eye();
        let comes = sim.flying().iter().find(|one| {
            let way = one.missile.at - eye;
            one.missile.owner == THEM && way.length() < 6.5 && way.z < 0.0
        });
        garden.intent.fire = comes.is_some();
        if let Some(rock) = comes {
            let way: Vector = rock.missile.at - eye;
            garden.intent.yaw = way.x.atan2(-way.z);
            garden.intent.pitch = way.y.atan2(way.x.hypot(way.z));
        }
        garden.step();
        let back = |event: &&Event| matches!(event, Event::BlownBack { owner: YOU, .. });
        saved += garden.fight.sim().events().iter().filter(back).count();
    }
    assert!(saved >= 1, "no rock went back");
}

#[test]
fn nobody_walks_off_when_the_car_stops() {
    let mut garden = Garden::new(Item::RemoteCar);
    garden.intent.tool = Item::RemoteCar.held().expect("it has a remote control");
    let click = |garden: &mut Garden| {
        garden.intent.fire = true;
        garden.wait(0.1);
        garden.intent.fire = false;
        garden.wait(0.1);
    };
    garden.wait(0.1);
    let start = garden.fight.sim().person().feet;
    let walked = |garden: &Garden| garden.fight.sim().person().feet.distance(start);
    click(&mut garden);
    garden.intent.forward = 1.0;
    garden.wait(0.5);
    // The second click stops the car, and the key is still down.
    click(&mut garden);
    garden.wait(0.5);
    assert!(!garden.fight.tools().drives(YOU));
    assert!(walked(&garden) < 0.1, "{}", walked(&garden));
    garden.intent.forward = 0.0;
    garden.wait(0.1);
    garden.intent.forward = 1.0;
    garden.wait(0.5);
    assert!(walked(&garden) > 0.5, "{}", walked(&garden));
}
