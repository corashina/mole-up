//! Walks through every house and garden, as if each of them were yours.

use std::collections::{HashMap, HashSet, VecDeque};
use std::f32::consts::TAU;
use std::sync::Mutex;

use wars_app::obstacles;
use wars_art::mesh::Mesh;
use wars_levels::{Campaign, House, Plot};
use wars_sim::{Furniture, Hold, Intent, Owner, Sim, Solid, Vector};
use wars_tools::Yard;

const YOU: Owner = Owner::You;
/// Distance between two places to stand, in metres.
const GRID: f32 = 0.15;
/// Nothing that you see may be this close to the middle of a body, between these heights.
const CORE: f32 = 0.08;
const BODY: [f32; 2] = [0.5, 1.55];

type Spot = (i32, i32, i32);

struct Walk {
    house: House,
    plot: Plot,
    sim: Sim,
    /// Every place that you reach from the start, and from where you get there.
    spots: HashMap<Spot, Vector>,
    /// Steps between two of them.
    steps: Vec<(Spot, Spot)>,
}

fn spot(at: Vector) -> Spot {
    let [x, z] = [at.x, at.z].map(|v| (v / GRID).round() as i32);
    // Every step of the stairs is a place of its own.
    (x, z, (at.y / 0.2).round() as i32)
}

impl Walk {
    fn new(campaign: &Campaign, house: &House, open: bool) -> Self {
        let houses = [house, &campaign.houses[0]];
        let plot = Plot::new(houses, &campaign.rules);
        let mut sim = Sim::new(houses, &campaign.rules);
        let home = wars_homes::home(house);
        let furniture: Vec<Furniture> = wars_homes::furniture(&home, &plot, YOU)
            .map(|b| Furniture {
                hangs: b.hangs.map(|at| at.to_array().into()),
                ..Furniture::new(b.middle.to_array(), b.yaw, b.half.to_array(), b.mass)
            })
            .collect();
        sim.furnish(&furniture);
        let solids = wars_homes::solids(&home, house, &plot, YOU);
        let solids: Vec<Solid> = solids.iter().map(obstacles::solid).collect();
        sim.stand(&solids);
        if open {
            for door in sim.doors(YOU).collect::<Vec<_>>() {
                sim.use_door(door);
            }
            for _ in 0..60 {
                sim.step(&Intent::default());
            }
        }
        let mut walk = Self {
            house: house.clone(),
            plot,
            sim,
            spots: HashMap::new(),
            steps: Vec::new(),
        };
        walk.explore();
        walk
    }

    fn explore(&mut self) {
        let start = self.sim.person().feet;
        let mut next = VecDeque::from([start]);
        self.spots.insert(spot(start), start);
        while let Some(from) = next.pop_front() {
            for (x, z) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
                let (a, b, _) = spot(from);
                let to = Vector::new((a + x) as f32, 0.0, (b + z) as f32) * GRID;
                let there = self.sim.try_step(from, to.with_y(from.y));
                // Walls push back, or a little to the side.
                if (there - from).with_y(0.0).length() < 0.05 {
                    continue;
                }
                self.steps.push((spot(from), spot(there)));
                if let std::collections::hash_map::Entry::Vacant(free) =
                    self.spots.entry(spot(there))
                {
                    free.insert(there);
                    next.push_back(there);
                }
            }
        }
    }

    /// Rooms that you do not get into.
    fn closed_rooms(&self) -> Vec<String> {
        let rooms = self.house.rooms().into_iter();
        let living = rooms.filter(|r| !r.id.ends_with(".stack"));
        living
            .filter(|room| {
                let (lo, hi) = self.plot.place_box(YOU, room.min, room.max);
                !self.spots.values().any(|at| {
                    let head = [at.x, at.y + 1.0, at.z];
                    (0..3).all(|i| (lo[i] + 0.3..hi[i] - 0.3).contains(&head[i]))
                })
            })
            .map(|room| room.id)
            .collect()
    }

    /// Places from which you do not get back to the start.
    fn traps(&mut self) -> Vec<Vector> {
        let mut back: HashMap<Spot, Vec<Spot>> = HashMap::new();
        for (from, to) in &self.steps {
            back.entry(*to).or_default().push(*from);
        }
        let start = spot(self.sim.person().feet);
        let mut home = HashSet::from([start]);
        let mut next = vec![start];
        while let Some(at) = next.pop() {
            for from in back.get(&at).into_iter().flatten() {
                if home.insert(*from) {
                    next.push(*from);
                }
            }
        }
        let lost = self.spots.iter().filter(|(spot, _)| !home.contains(spot));
        let lost: Vec<Vector> = lost.map(|(_, at)| *at).collect();
        // The steps between spots are long. Short ones get around more corners.
        let sim = &mut self.sim;
        let mut gets_out = |from: Vector| {
            (0..16).any(|way| {
                let (x, z) = (way as f32 * TAU / 16.0).sin_cos();
                let mut at = from;
                (0..40).any(|_| {
                    at = sim.try_step(at, at + Vector::new(x, 0.0, z) * 0.05);
                    home.contains(&spot(at))
                })
            })
        };
        lost.into_iter().filter(|at| !gets_out(*at)).collect()
    }

    /// Everything drawn that goes through a body somewhere, with one such place.
    fn ghosts(&self) -> Vec<String> {
        let mut near: HashMap<(i32, i32), Vec<Vector>> = HashMap::new();
        // On a table, your head may be in the lamp.
        let floors = [0.0, 0.2, self.house.blocks[0].storey_height + 0.2];
        let on_floor = |at: &&Vector| floors.iter().any(|floor| (at.y - floor).abs() < 0.12);
        for at in self.spots.values().filter(on_floor) {
            let (x, z, _) = spot(*at);
            near.entry((x, z)).or_default().push(*at);
        }
        let through = |points: &[Vector]| {
            points.iter().find_map(|p| {
                let (x, z, _) = spot(*p);
                let around = (-1..=1).flat_map(|i| (-1..=1).map(move |k| (x + i, z + k)));
                let mut feet = around.filter_map(|place| near.get(&place)).flatten();
                feet.find(|at| {
                    let way = *p - **at;
                    way.x.hypot(way.z) < CORE && (BODY[0]..BODY[1]).contains(&way.y)
                })
            })
        };
        let home = wars_homes::home(&self.house);
        let place = |at: Vector| Vector::from(self.plot.place(YOU, at.to_array()));
        let mut found = Vec::new();
        let mut check = |what: String, points: Vec<Vector>| {
            if let Some(feet) = through(&points) {
                let (lo, hi) = points
                    .iter()
                    .fold((Vector::INFINITY, Vector::NEG_INFINITY), |(lo, hi), p| {
                        (lo.min(*p), hi.max(*p))
                    });
                found.push(format!(
                    "{what} from {lo:.2} to {hi:.2}, for you at {feet:.2}"
                ));
            }
        };
        for (i, f) in home.fittings.iter().enumerate() {
            let what = format!("fitting {i} (inside {})", f.inside);
            check(what, dots(&f.mesh).into_iter().map(place).collect());
        }
        let lot = wars_homes::lot(&home, &self.house, &self.plot, YOU);
        let stands = |mesh: &Mesh, at: [f32; 2], yaw: f32| -> Vec<Vector> {
            let (sin, cos) = yaw.sin_cos();
            let turned = |p: Vector| {
                Vector::new(p.x * cos + p.z * sin, p.y, p.z * cos - p.x * sin)
                    + Vector::new(at[0], 0.0, at[1])
            };
            dots(mesh).into_iter().map(turned).collect()
        };
        for (i, thing) in home.things.iter().enumerate() {
            let (at, yaw) = lot.on_plot(thing.at.into(), thing.yaw);
            check(format!("thing {i}"), stands(&thing.mesh, at.into(), yaw));
        }
        for (i, one) in lot
            .planted((self.plot.half[0], self.plot.half[1]))
            .iter()
            .enumerate()
        {
            check(
                format!("plant {i}"),
                stands(&one.mesh, one.at.into(), one.yaw),
            );
        }
        found
    }
}

/// Points all over the surface of a mesh, close together.
fn dots(mesh: &Mesh) -> Vec<Vector> {
    let mut dots = Vec::new();
    for t in mesh.indices.chunks_exact(3) {
        let [a, b, c] = [t[0], t[1], t[2]]
            .map(|i| Vector::from(mesh.vertices[i as usize].position().to_array()));
        let long = a.distance(b).max(b.distance(c)).max(c.distance(a));
        let n = (long / 0.08).ceil().max(1.0) as i32;
        for i in 0..=n {
            for k in 0..=n - i {
                dots.push(a + (b - a) * (i as f32 / n as f32) + (c - a) * (k as f32 / n as f32));
            }
        }
    }
    dots
}

/// Does something for every house, for a few at the same time.
fn everywhere<T: Send>(what: impl Fn(&Campaign, &House) -> T + Sync) -> Vec<(String, T)> {
    let campaign = wars_levels::campaign().expect("the levels load");
    let next = Mutex::new(campaign.houses.iter());
    let done = Mutex::new(Vec::new());
    std::thread::scope(|scope| {
        for _ in 0..4 {
            scope.spawn(|| {
                loop {
                    let Some(house) = next.lock().expect("no panic").next() else {
                        break;
                    };
                    let found = what(&campaign, house);
                    done.lock()
                        .expect("no panic")
                        .push((house.id.clone(), found));
                }
            });
        }
    });
    done.into_inner().expect("no panic")
}

#[test]
fn you_get_into_every_room_and_through_nothing_that_you_see() {
    let mut wrong = Vec::new();
    for (house, (rooms, traps, ghosts)) in everywhere(|campaign, house| {
        let mut walk = Walk::new(campaign, house, true);
        (walk.closed_rooms(), walk.traps(), walk.ghosts())
    }) {
        wrong.extend(
            rooms
                .iter()
                .map(|room| format!("{house}: no way to {room}")),
        );
        wrong.extend(
            traps
                .iter()
                .take(3)
                .map(|at| format!("{house}: no way back from {at:.2}")),
        );
        wrong.extend(ghosts.iter().map(|what| format!("{house}: {what}")));
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

#[test]
fn closed_doors_keep_you_out() {
    for (house, rooms) in everywhere(|campaign, house| {
        let walk = Walk::new(campaign, house, false);
        let all = house
            .rooms()
            .iter()
            .filter(|r| !r.id.ends_with(".stack"))
            .count();
        (walk.closed_rooms().len(), all)
    }) {
        assert_eq!(rooms.0, rooms.1, "{house}: a way in without a door");
    }
}

#[test]
fn the_places_for_machines_are_free() {
    let yard = Yard::new(YOU);
    for (house, close) in everywhere(|campaign, house| {
        let mut walk = Walk::new(campaign, house, false);
        let places = yard.machines.into_iter().chain([yard.catapult]);
        let machines: Vec<Solid> = places
            .map(|at| Solid {
                middle: at + Vector::Y * 0.5,
                half: Vector::new(0.6, 0.5, 0.8),
                yaw: 0.0,
                edge: 0.1,
                hold: Hold::Ground,
            })
            .collect();
        walk.sim.set_machines(machines.iter().copied());
        walk.spots.clear();
        walk.steps.clear();
        walk.explore();
        let lost = walk.traps().len();
        let close: Vec<f32> = machines
            .iter()
            .map(|machine| {
                let ways = walk.spots.values().map(|at| *at - machine.middle);
                ways.map(|way| way.x.hypot(way.z))
                    .fold(f32::INFINITY, f32::min)
            })
            .collect();
        (close, lost)
    }) {
        // From further away nobody can take hold of one.
        assert!(close.0.iter().all(|way| *way < 1.5), "{house}: {close:?}");
        assert_eq!(close.1, 0, "{house}: machines lock you in");
    }
}
