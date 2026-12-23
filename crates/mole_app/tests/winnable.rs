//! A scripted mole plays all ten houses, with the guards in them. Each house must be possible to
//! win with the claws it asks for.

use mole_app::Guards;
use mole_guards::Happening;
use mole_levels::{Campaign, House};
use mole_sim::{Claws, Event, Intent, STEP, Sim, Vector};

/// Play seconds after which the mole gives up on a house.
const PATIENCE: f32 = 400.0;
/// How far below a footing the mole digs, in metres.
const BELOW: f32 = 0.7;
/// The mole has reached a point this close to it, in metres.
const THERE: f32 = 0.45;
/// Seconds it spends on one point at most, and on soil that its claws cannot scratch.
const TOO_LONG: f32 = 8.0;
const TOO_HARD: f32 = 0.5;
/// The mole sees a guard's warning this many seconds late, and then flees for this many.
const REACTION: f32 = 0.35;
const FLIGHT: f32 = 3.0;
/// A strike further away than this does no harm, in metres.
const DANGER: f32 = 4.0;

/// What the mole does at the start, before it goes from each footing to the nearest next one.
#[derive(Clone, Copy, Debug)]
enum Approach {
    Straight,
    /// First goes round to this side of the house, as `[x, z]`. Rock can block the straight way.
    From([f32; 2]),
}

const APPROACHES: [Approach; 5] = [
    Approach::Straight,
    Approach::From([-1.0, 0.0]),
    Approach::From([1.0, 0.0]),
    Approach::From([0.0, 1.0]),
    Approach::From([0.0, -1.0]),
];

struct Attempt<'a> {
    sim: Sim,
    guards: Guards,
    /// Points to dig to, the next one last.
    route: Vec<Vector>,
    footings: Vec<Vector>,
    /// Where a guard is about to strike, and in how many seconds the mole notices.
    warning: Option<(Vector, f32)>,
    house: &'a House,
}

impl<'a> Attempt<'a> {
    fn new(campaign: &Campaign, house: &'a House, level: usize, approach: Approach) -> Self {
        let mut sim = Sim::new(house, &campaign.rules);
        let claws = &campaign.shop.claws[level - 1];
        sim.set_claws(Claws {
            speed: claws.dig_speed,
            hardness: claws.max_hardness,
            radius: campaign.rules.tunnel_radius,
        });
        let footings: Vec<Vector> = sim
            .footings()
            .map(|footing| footing - Vector::Y * BELOW)
            .collect();
        let route = match approach {
            Approach::Straight => Vec::new(),
            Approach::From([x, z]) => {
                let reach = |axis: fn(&Vector) -> f32| {
                    footings.iter().map(axis).map(f32::abs).fold(0.0, f32::max)
                };
                let (across, along) = (reach(|f| f.x), reach(|f| f.z));
                let side = |out: f32| Vector::new(x * (across + out), -2.0, z * (along + out));
                vec![side(1.0), side(4.0)]
            }
        };
        Self {
            guards: Guards::new(house, &sim, 1),
            sim,
            route,
            footings,
            warning: None,
            house,
        }
    }

    /// Plays until the mole wins, is caught or has nothing left to dig.
    fn play(mut self, win_share: f32) -> Result<f32, String> {
        let (mut spent, mut refused, mut time, mut flight) = (0.0, 0.0, 0.0, 0.0);
        let mut shelter = Vector::ZERO;
        while time < PATIENCE {
            time += STEP;
            if self.route.is_empty() {
                let next = self.take_nearest_footing();
                self.route.extend(next);
                spent = 0.0;
            }
            if let Some(danger) = self.notices_danger() {
                shelter = self.shelter_from(danger);
                flight = FLIGHT;
            }
            flight -= STEP;
            let goal = if flight > 0.0 {
                Some(shelter)
            } else {
                self.route.last().copied()
            };
            let intent = goal.map_or_else(Intent::default, |point| {
                heading(point - self.sim.mole().eye())
            });
            self.sim.step(&intent);
            for event in self.sim.events() {
                match event {
                    Event::Dug { .. } => refused = 0.0,
                    Event::TooHard { .. } => refused += 0.16,
                    _ => {}
                }
            }
            self.guards.step(&mut self.sim);
            for event in self.guards.events() {
                if let Happening::WindingUp { target, .. } = event.what {
                    self.warning = Some((Vector::new(target.x, target.y, target.z), REACTION));
                }
            }
            spent += STEP;
            if let Some(point) = self.route.last()
                && (point.distance(self.sim.mole().position) < THERE
                    || spent > TOO_LONG
                    || refused > TOO_HARD)
            {
                self.route.pop();
                (spent, refused) = (0.0, 0.0);
            }
            let down = self.sim.damage_share();
            if down >= win_share {
                return Ok(time);
            }
            if self.guards.squad().hits_left() == 0 {
                return Err(format!(
                    "caught after {time:.0} s, {:.0}% down",
                    down * 100.0
                ));
            }
        }
        let down = self.sim.damage_share() * 100.0;
        Err(format!("{} still stands, {down:.0}% down", self.house.name))
    }

    /// The place of a strike near the mole, in the step in which the mole becomes aware of it.
    fn notices_danger(&mut self) -> Option<Vector> {
        let (target, wait) = self.warning.as_mut()?;
        *wait -= STEP;
        if *wait > 0.0 {
            return None;
        }
        let target = *target;
        self.warning = None;
        let way = target - self.sim.mole().position;
        (way.x.hypot(way.z) < DANGER).then_some(target)
    }

    /// Deep down and out of reach, on the side of the mole that is away from the strike.
    fn shelter_from(&self, danger: Vector) -> Vector {
        let mole = self.sim.mole().position;
        let away = Vector::new(mole.x - danger.x, 0.0, mole.z - danger.z);
        let away = away.try_normalize().unwrap_or(Vector::X);
        let shelter = mole + away * (DANGER + 1.0);
        Vector::new(shelter.x, -2.5, shelter.z)
    }

    /// Leaves out footings that already hang over a tunnel.
    fn take_nearest_footing(&mut self) -> Option<Vector> {
        let soil = self.sim.soil();
        self.footings.retain(|point| soil.sample(*point) > 0.0);
        let mole = self.sim.mole().position;
        let distance = |footing: &Vector| footing.distance(mole);
        let nearest = (0..self.footings.len())
            .min_by(|a, b| distance(&self.footings[*a]).total_cmp(&distance(&self.footings[*b])))?;
        Some(self.footings.swap_remove(nearest))
    }
}

/// Looks along `way` and digs forward, as a player does.
fn heading(way: Vector) -> Intent {
    Intent {
        forward: 1.0,
        dig: true,
        yaw: way.x.atan2(-way.z),
        pitch: way.y.atan2(way.x.hypot(way.z)),
        ..Intent::default()
    }
}

/// Tries one approach after the other until one wins.
fn check(id: &str) {
    let campaign = mole_levels::campaign().expect("the levels load");
    let house = campaign.houses.iter().find(|house| house.id == id);
    let house = house.expect("the house exists");
    let mut failures = Vec::new();
    for approach in APPROACHES {
        let attempt = Attempt::new(&campaign, house, house.claws_needed, approach);
        match attempt.play(campaign.rules.win_share) {
            Ok(time) => return println!("{id}: won in {time:.0} s, {approach:?}"),
            Err(error) => failures.push(format!("{approach:?}: {error}")),
        }
    }
    panic!("no approach won: {failures:#?}");
}

/// One test for each house, so that they run side by side.
macro_rules! houses {
    ($($id:ident)*) => {
        $(#[test]
        fn $id() {
            check(stringify!($id));
        })*

        #[test]
        fn no_house_is_missing_here() {
            let campaign = mole_levels::campaign().expect("the levels load");
            let ids: Vec<_> = campaign.houses.iter().map(|house| house.id.as_str()).collect();
            assert_eq!(ids, [$(stringify!($id)),*]);
        }
    };
}

houses! {
    garden_shed holiday_cabin brick_cottage bungalow beach_house
    garden_villa town_house farmhouse glass_villa grand_mansion
}
