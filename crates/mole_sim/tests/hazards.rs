//! Pipes, cables, sand and charges, in the houses that have them.

use mole_sim::{Claws, Event, Intent, STEP, Sim, UtilityKind, Vector};

const CLAWS: Claws = Claws {
    speed: 60.0,
    hardness: 9,
    radius: 1.0,
};
const COTTAGE: usize = 2;
const BUNGALOW: usize = 3;
const BEACH: usize = 4;
const GLASS_VILLA: usize = 8;

fn level(house: usize) -> Sim {
    let campaign = mole_levels::campaign().expect("levels load");
    Sim::new(&campaign.houses[house], &campaign.rules)
}

fn wait(sim: &mut Sim, seconds: f32) -> Vec<Event> {
    let mut events = Vec::new();
    for _ in 0..(seconds / STEP) as usize {
        sim.step(&Intent::default());
        events.extend_from_slice(sim.events());
    }
    events
}

/// Heads for a point like a player would: look at it and dig. Stops when `done` says so.
fn dig_towards(sim: &mut Sim, target: Vector, done: impl Fn(&Sim) -> bool) {
    for _ in 0..60 * 30 {
        let way = target - sim.mole().eye();
        if way.length() < 0.3 || done(sim) {
            return;
        }
        sim.step(&Intent {
            forward: 1.0,
            dig: true,
            yaw: way.x.atan2(-way.z),
            pitch: way.y.atan2(way.x.hypot(way.z)),
            ..Intent::default()
        });
    }
}

/// Opens a tunnel at once.
fn tunnel(sim: &mut Sim, from: Vector, to: Vector) {
    let bites = (from.distance(to) / 0.5).ceil() as usize;
    for i in 0..=bites {
        let at = from.lerp(to, i as f32 / bites as f32);
        (0..3).for_each(|_| sim.dig_at(at, &CLAWS));
    }
    sim.step(&Intent::default());
}

fn soil_at(sim: &Sim, at: Vector) -> &str {
    let soil = sim.soil();
    &soil.kinds()[soil.kind_near(at)].name
}

fn first_break(sim: &Sim, kind: UtilityKind) -> Option<Vector> {
    let mut broken = sim.utilities().iter().filter(|u| u.kind == kind);
    broken.find_map(|u| u.broken_at)
}

fn highest(sim: &Sim) -> f32 {
    (0..sim.pieces().len())
        .map(|i| sim.piece_pose(i).translation.y)
        .fold(0.0, f32::max)
}

/// Fallen pieces whose middle is more than a soil cell inside solid ground.
fn buried(sim: &Sim) -> usize {
    let places = (0..sim.pieces().len()).map(|i| sim.piece_pose(i).translation);
    places.filter(|p| sim.soil().sample(*p) >= 1.0).count()
}

#[test]
fn claws_that_hit_a_pipe_flood_the_clay_around_it() {
    let mut sim = level(COTTAGE);
    let (_, pipe) = sim
        .nearest_utility(UtilityKind::WaterPipe, sim.mole().position)
        .expect("the cottage has a pipe");
    let broken = |sim: &Sim| first_break(sim, UtilityKind::WaterPipe).is_some();
    dig_towards(&mut sim, pipe, broken);
    let at = first_break(&sim, UtilityKind::WaterPipe).expect("the claws broke it");
    assert!(at.distance(pipe) < 1.0, "it broke at {at}, not near {pipe}");
    assert_eq!(
        sim.nearest_utility(UtilityKind::WaterPipe, at),
        None,
        "a broken pipe is no longer offered"
    );

    let beside = at + Vector::new(0.0, -2.0, 0.0);
    let outside = at + Vector::new(0.0, -3.5, 0.0);
    assert_eq!(soil_at(&sim, beside), "clay");
    let events = wait(&mut sim, 5.0);
    assert_eq!(soil_at(&sim, beside), "mud");
    assert_eq!(soil_at(&sim, outside), "clay");
    assert_eq!(sim.floods().len(), 1);
    let ended = |e: &Event| matches!(e, Event::UtilityEnded { .. });
    assert!(!events.iter().any(ended));

    assert!(wait(&mut sim, 25.0).iter().any(ended));
    assert!(sim.floods().is_empty());
    assert_eq!(soil_at(&sim, beside), "mud", "the mud stays");
}

#[test]
fn the_mole_wades_slowly_through_water() {
    let crawl = |flooded: bool| {
        let mut sim = level(COTTAGE);
        let down = sim.mole().position + Vector::new(0.0, -2.0, -2.0);
        dig_towards(&mut sim, down, |_| false);
        tunnel(&mut sim, down, down + Vector::new(-8.0, 0.0, 0.0));
        if flooded {
            sim.flood(down, 6.0, 20.0);
        }
        wait(&mut sim, 6.0);
        let start = sim.mole().position;
        for _ in 0..60 {
            sim.step(&Intent {
                forward: 1.0,
                yaw: -std::f32::consts::FRAC_PI_2,
                ..Intent::default()
            });
        }
        sim.mole().position.distance(start)
    };
    let (dry, wet) = (crawl(false), crawl(true));
    assert!(dry > 2.5, "only {dry} m in a dry tunnel");
    assert!((0.5..0.7).contains(&(wet / dry)), "{wet} m, dry {dry} m");
}

/// Breaks a pipe or cable without any effect on the house.
fn break_at(sim: &mut Sim, at: Vector) {
    sim.explode(at, 0.2, 0.0);
    sim.step(&Intent::default());
}

#[test]
fn a_burst_pipe_alone_brings_no_house_down() {
    let breaks: Vec<(usize, Vector)> = (0..10)
        .flat_map(|house| {
            let sim = level(house);
            let pipes = sim.utilities().iter();
            pipes
                .filter(|u| u.kind == UtilityKind::WaterPipe)
                .flat_map(|u| u.path[1..].to_vec())
                .map(|at| (house, at))
                .collect::<Vec<_>>()
        })
        .collect();
    assert!(breaks.len() > 10);
    std::thread::scope(|scope| {
        for chunk in breaks.chunks(breaks.len().div_ceil(4)) {
            scope.spawn(move || {
                for &(house, at) in chunk {
                    let mut sim = level(house);
                    break_at(&mut sim, at);
                    assert!(first_break(&sim, UtilityKind::WaterPipe).is_some());
                    wait(&mut sim, 15.0);
                    let down = sim.damage_share();
                    assert!(down < 0.05, "house {}: {down} at {at}", house + 1);
                }
            });
        }
    });
}

#[test]
fn mud_under_the_cottage_saves_digging() {
    // Digs away most of the back wall, but not the part above the pipe.
    let undermine = |flooded: bool| {
        let mut sim = level(COTTAGE);
        let pipe = Vector::new(0.0, -1.4, -2.6);
        if flooded {
            break_at(&mut sim, pipe);
            wait(&mut sim, 4.0);
        }
        let mut feet: Vec<Vector> = sim.footings().filter(|f| f.distance(pipe) > 2.9).collect();
        feet.sort_by(|a, b| a.distance(pipe).total_cmp(&b.distance(pipe)));
        for foot in &feet[..56] {
            let at = *foot - Vector::Y * 0.7;
            if sim.soil().sample(at) > 0.0 {
                (0..3).for_each(|_| sim.dig_at(at, &CLAWS));
                sim.step(&Intent::default());
            }
        }
        wait(&mut sim, 14.0);
        sim.damage_share()
    };
    let (dry, wet) = (undermine(false), undermine(true));
    assert!(dry < 0.5 && wet > 0.7, "dry {dry}, wet {wet}");
}

#[test]
fn a_cut_cable_blinds_the_guards_for_a_while() {
    let mut sim = level(BUNGALOW);
    assert!(sim.guard_sight() == 1.0 && !sim.scanner_off() && sim.blackout() == 0.0);
    let (cable, at) = sim
        .nearest_utility(UtilityKind::PowerCable, Vector::ZERO)
        .expect("the bungalow has a cable");
    tunnel(&mut sim, at - Vector::Y * 1.2, at - Vector::Y * 1.2);
    assert_eq!(sim.blackout(), 0.0, "the dog's paws cut nothing");
    sim.explode(at, 1.2, 1.0);
    sim.step(&Intent::default());
    let broke = |e: &Event| matches!(e, Event::UtilityBroke { utility, .. } if *utility == cable);
    assert!(sim.events().iter().any(broke));
    assert!(sim.guard_sight() < 1.0 && sim.scanner_off());
    assert!(sim.floods().is_empty());
    assert_eq!(wait(&mut sim, 34.0).iter().filter(|e| broke(e)).count(), 0);
    assert!(sim.blackout() > 0.0);
    let ended = |e: &Event| matches!(e, Event::UtilityEnded { utility, .. } if *utility == cable);
    assert!(wait(&mut sim, 2.0).iter().any(ended));
    assert!(sim.guard_sight() == 1.0 && !sim.scanner_off() && sim.blackout() == 0.0);
}

#[test]
fn a_tunnel_in_sand_fills_in_and_one_in_clay_stays() {
    // The sand pocket of the glass villa is 2 m deep. Rock lies below it.
    let mut sim = level(GLASS_VILLA);
    let (sand, soil) = (Vector::new(0.0, -1.0, 9.0), Vector::new(0.0, -1.2, 16.0));
    assert_eq!(soil_at(&sim, sand), "sand");
    for at in [sand, soil] {
        tunnel(&mut sim, at - Vector::X * 3.0, at + Vector::X * 3.0);
        assert!(sim.soil().sample(at) < 0.0);
    }
    let early = wait(&mut sim, 11.0);
    assert!(!early.iter().any(|e| matches!(e, Event::CavedIn { .. })));
    assert!(sim.soil().sample(sand) < 0.0);
    let volume: f32 = wait(&mut sim, 15.0)
        .iter()
        .map(|e| match e {
            Event::CavedIn { volume, .. } => *volume,
            _ => 0.0,
        })
        .sum();
    assert!(sim.soil().sample(sand) > 0.0, "the sand is back");
    assert!(sim.soil().sample(soil) < 0.0, "the other tunnel is open");
    // A tunnel 6 m long and about 2 m wide, with round ends.
    assert!((12.0..26.0).contains(&volume), "{volume} cubic metres");
}

#[test]
fn sand_never_covers_the_mole_and_lets_it_out() {
    let mut sim = level(BEACH);
    let start = sim.mole().position;
    dig_towards(&mut sim, start + Vector::new(2.0, -1.3, -2.0), |_| false);
    dig_towards(&mut sim, start + Vector::new(8.0, -1.3, -2.0), |_| false);
    let place = sim.mole().position;
    assert!(place.y < -0.8, "the mole is in its tunnel: {place}");
    let mut caved = false;
    for _ in 0..60 * 30 {
        sim.step(&Intent::default());
        caved |= sim
            .events()
            .iter()
            .any(|e| matches!(e, Event::CavedIn { .. }));
        assert!(sim.soil().sample(sim.mole().position) < 0.0);
    }
    assert!(caved);
    let behind = start + Vector::new(4.0, -1.3, -2.0);
    assert!(sim.soil().sample(behind) > 0.0, "the tunnel behind is full");
    dig_towards(&mut sim, behind, |_| false);
    let way = sim.mole().position.distance(behind);
    assert!(way < 0.8, "still {way} m from the way out");
}

#[test]
fn sand_that_slides_back_does_not_hold_up_the_house() {
    let mut sim = level(BEACH);
    let feet: Vec<Vector> = sim.footings().collect();
    for foot in feet {
        let at = foot - Vector::Y * 0.4;
        (0..3).for_each(|_| sim.dig_at(at, &CLAWS));
    }
    let events = wait(&mut sim, 40.0);
    assert!(events.iter().any(|e| matches!(e, Event::CavedIn { .. })));
    let (down, buried) = (sim.damage_share(), buried(&sim));
    assert!(down > 0.7, "only {down} came down");
    assert_eq!(buried, 0, "sand does not cover rubble");
}

#[test]
fn a_charge_opens_rock_that_the_claws_cannot_dig() {
    let mut sim = level(GLASS_VILLA);
    let rock = Vector::new(0.0, -3.5, -14.0);
    assert_eq!(soil_at(&sim, rock), "rock");
    let weak = Claws {
        hardness: 1,
        ..CLAWS
    };
    sim.dig_at(rock, &weak);
    assert!(sim.soil().sample(rock) > 0.0);
    sim.explode(rock, 1.2, 1.0);
    assert!(sim.soil().sample(rock) > 0.0, "it waits for the next step");
    sim.step(&Intent::default());
    assert!(sim.soil().sample(rock) < 0.0);
    assert!(sim.soil().sample(rock + Vector::X * 1.3) > 0.0);
    let exploded = |e: &&Event| matches!(e, Event::Exploded { .. });
    assert_eq!(sim.events().iter().filter(exploded).count(), 1);
    sim.step(&Intent::default());
    assert_eq!(sim.events().iter().filter(exploded).count(), 0);
}

/// Steps on, and returns how high the highest piece got.
fn peak(sim: &mut Sim, seconds: f32) -> f32 {
    let mut peak = 0.0f32;
    for _ in 0..(seconds / STEP) as usize {
        sim.step(&Intent::default());
        peak = peak.max(highest(sim));
    }
    peak
}

/// Charges under a standing house, then in its rubble. Pieces must stay near the ground.
fn blows_up_well(house: usize, shift: Vector) -> Result<(), String> {
    let mut sim = level(house);
    let top = highest(&sim);
    let feet: Vec<Vector> = sim.footings().collect();
    let mut flew = top;
    for at in [0.0, 0.3, 0.6, 0.9].map(|share| feet[(share * feet.len() as f32) as usize]) {
        sim.explode(at - Vector::Y * 0.6 + shift, 1.7, 1.7);
        flew = flew.max(peak(&mut sim, 3.0));
    }
    for foot in feet {
        let at = foot - Vector::Y * 0.7 + shift;
        (0..3).for_each(|_| sim.dig_at(at, &CLAWS));
    }
    flew = flew.max(peak(&mut sim, 10.0));
    for x in [-1.5, 0.0, 1.5] {
        sim.explode(Vector::new(x, 0.3, 0.0) + shift, 1.7, 1.7);
        flew = flew.max(peak(&mut sim, 4.0));
    }
    let (buried, moving) = (buried(&sim), sim.moving_bodies());
    // The strongest charge throws a piece 6 m up, from the top of a pile.
    if buried == 0 && flew < (top + 2.0).max(7.5) && moving < 40 {
        return Ok(());
    }
    Err(format!(
        "house {} with {shift}: {buried} pieces in the ground, {moving} still moving. One piece flew \
         {flew} m high (the roof is at {top} m)",
        house + 1
    ))
}

#[test]
fn charges_throw_pieces_but_not_away() {
    let runs: Vec<(usize, f32)> = [0, 0, 0, 0, COTTAGE, COTTAGE, BEACH, BUNGALOW]
        .iter()
        .enumerate()
        .map(|(n, house)| (*house, n as f32 * 0.004))
        .collect();
    let failures: Vec<String> = std::thread::scope(|scope| {
        let runs: Vec<_> = runs
            .chunks(2)
            .map(|runs| {
                scope.spawn(move || {
                    let run = |&(house, n): &(usize, f32)| {
                        blows_up_well(house, Vector::new(n, 0.0, n / 2.0)).err()
                    };
                    runs.iter().filter_map(run).collect::<Vec<_>>()
                })
            })
            .collect();
        let runs = runs.into_iter();
        runs.flat_map(|r| r.join().expect("no panic")).collect()
    });
    assert!(failures.is_empty(), "{failures:#?}");
}

#[test]
fn a_charge_pushes_the_mole_and_does_not_bury_it() {
    let mut sim = level(COTTAGE);
    let start = sim.mole().position;
    dig_towards(&mut sim, start + Vector::new(-2.0, -2.0, 0.0), |_| false);
    let place = sim.mole().position;
    sim.explode(place + Vector::new(0.8, 0.0, 0.0), 1.2, 1.0);
    sim.step(&Intent::default());
    assert!(sim.mole().velocity.x < -1.0, "{}", sim.mole().velocity);
    wait(&mut sim, 2.0);
    let end = sim.mole().position;
    assert!(sim.soil().sample(end) < 0.0);
    assert!(end.distance(place) < 3.0, "from {place} to {end}");
}

#[test]
fn the_same_hazards_give_the_same_result() {
    let play = || {
        let mut sim = level(BEACH);
        for (i, foot) in sim.footings().collect::<Vec<_>>().iter().enumerate() {
            if i % 3 != 0 {
                sim.dig_at(*foot - Vector::Y * 0.5, &CLAWS);
            }
        }
        sim.explode(Vector::new(-4.0, -1.8, 2.0), 1.7, 1.7);
        let events = wait(&mut sim, 16.0);
        let count = sim.pieces().len();
        let places: Vec<Vector> = (0..count).map(|i| sim.piece_pose(i).translation).collect();
        (events, places)
    };
    assert!(play() == play());
}
