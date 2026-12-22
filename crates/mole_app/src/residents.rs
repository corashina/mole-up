//! Lets the residents feel and see the simulation, and hands them and their doors to the drawing.
//! It knows nothing about the browser.

use mole_art::characters::{Action as Pose, Kind};
use mole_levels::{House, Rules};
use mole_render::Person;
use mole_residents::{Doing, Look, Rubble, Surroundings};
use mole_sim::{Event, Pose as Placement, Rotation, STEP, Sim, Vector};

/// A piece that is this far from where it was built is rubble, in metres.
const MOVED: f32 = 0.3;
/// Steps between two looks at where the rubble is.
const LOOK: u32 = 3;
/// How deep below the lawn there must be soil for people to stand on, in metres.
const TURF: f32 = 0.3;
/// Doors are thinner than any wall, in metres.
const DOOR_LEAF: f32 = 0.07;

pub struct Residents {
    people: mole_residents::Residents,
    rubble: Vec<Rubble>,
    /// Pieces that belong to a door, each with the place of the door in the list.
    leaves: Vec<(usize, usize)>,
    steps: u32,
}

impl Residents {
    /// `seed` decides where people are and how brave they are.
    #[must_use]
    pub fn new(house: &House, rules: &Rules, sim: &Sim, seed: u64) -> Self {
        let people = mole_residents::Residents::new(house, rules, seed);
        let leaf = |(i, piece): (usize, &mole_sim::Piece)| {
            let door = people.doors().iter().position(|d| d.part == piece.part)?;
            (piece.slab.thickness < DOOR_LEAF).then_some((i, door))
        };
        Self {
            leaves: sim.pieces().iter().enumerate().filter_map(leaf).collect(),
            people,
            rubble: Vec::new(),
            steps: 0,
        }
    }

    /// Moves everybody on after a step of the simulation. `charges` are the explosives that tick.
    pub fn step(&mut self, sim: &Sim, charges: &[[f32; 3]]) {
        self.steps = self.steps.wrapping_add(1);
        if self.steps.is_multiple_of(LOOK) && sim.moving_bodies() > 0 {
            self.find_rubble(sim);
        }
        let mut cracked = false;
        let mut fell: f32 = 0.0;
        for event in sim.events() {
            match *event {
                Event::Cracked { .. } => cracked = true,
                Event::Fell { share, .. } => fell = fell.max(share),
                _ => {}
            }
        }
        let mole = sim.mole();
        self.people.step(&Surroundings {
            strain: sim.strain().worst,
            cracked,
            fell,
            mole: (mole.eye().y > 0.0).then(|| mole.position.to_array()),
            charges,
            rubble: &self.rubble,
            lawn: &|[x, z]| sim.soil().sample(Vector::new(x, -TURF, z)) > 0.0,
        });
    }

    fn find_rubble(&mut self, sim: &Sim) {
        self.rubble.clear();
        for (i, piece) in sim.pieces().iter().enumerate() {
            let at = sim.piece_pose(i).translation;
            if at.distance(piece.slab.pose.translation) > MOVED {
                let before = sim.piece_pose_between(i, 0.0).translation;
                self.rubble.push(Rubble {
                    at: at.to_array(),
                    velocity: ((at - before) / STEP).to_array(),
                    radius: piece.half.length(),
                });
            }
        }
    }

    /// What they did in the last step, for sounds.
    #[must_use]
    pub fn events(&self) -> &[mole_residents::Event] {
        self.people.events()
    }

    /// Everybody to draw, always in the same order, `blend` of the way from the step before to the
    /// last one.
    pub fn people(&self, blend: f32) -> impl Iterator<Item = Person> + '_ {
        self.people.people(blend).map(|person| Person {
            kind: match person.look {
                Look::Tall => Kind::ResidentTall,
                Look::Small => Kind::ResidentSmall,
            },
            action: match person.doing {
                Doing::Dozing => Pose::Idle,
                Doing::Listening => Pose::Alert,
                Doing::Walking => Pose::Walk,
                Doing::Panicking => Pose::Panic,
            },
            seconds: person.seconds,
            position: person.at,
            yaw: person.yaw,
        })
    }

    /// Where to draw the pieces of doors that are open. To the simulation they stay shut, because
    /// they are part of the wall. A door that falls takes its turn along.
    pub fn open_doors(&self, sim: &Sim, blend: f32) -> impl Iterator<Item = (usize, Placement)> {
        self.leaves.iter().filter_map(move |&(piece, door)| {
            let door = self.people.doors()[door];
            if door.turned == 0.0 {
                return None;
            }
            let hinge = Vector::from_array(door.hinge);
            let turn = Rotation::from_rotation_y(door.turned);
            let shut = sim.pieces()[piece].slab.pose;
            let open = Placement::from_parts(
                hinge + turn * (shut.translation - hinge),
                turn * shut.rotation,
            );
            let moved = sim.piece_pose_between(piece, blend) * shut.inverse();
            Some((piece, moved * open))
        })
    }
}

#[cfg(test)]
mod tests {
    use mole_levels::campaign;
    use mole_sim::{Claws, Intent};

    use super::*;

    const CLAWS: Claws = Claws {
        speed: 60.0,
        hardness: 9,
        radius: 1.0,
    };

    fn play(number: usize) -> (Sim, Residents) {
        let campaign = campaign().expect("the levels load");
        let house = &campaign.houses[number];
        let sim = Sim::new(house, &campaign.rules);
        let residents = Residents::new(house, &campaign.rules, &sim, 1);
        (sim, residents)
    }

    #[test]
    fn they_sleep_until_the_mole_undermines_the_house() {
        let (mut sim, mut residents) = play(2);
        for _ in 0..120 {
            sim.step(&Intent::default());
            residents.step(&sim, &[]);
        }
        assert!(residents.people(1.0).all(|p| p.action == Pose::Idle));
        assert_eq!(residents.open_doors(&sim, 1.0).count(), 0);

        let feet: Vec<Vector> = sim.footings().collect();
        for foot in feet {
            sim.dig_at(foot - Vector::Y * 0.7, &CLAWS);
        }
        for _ in 0..60 * 8 {
            sim.step(&Intent::default());
            residents.step(&sim, &[]);
        }
        assert!(residents.people.all_out());
        assert!(
            residents
                .people(1.0)
                .all(|p| p.position[2] > 3.2 && p.position[1] == 0.0)
        );
    }

    #[test]
    fn every_door_has_a_leaf_that_turns_around_its_hinge() {
        for number in 0..10 {
            let (sim, mut residents) = play(number);
            for door in 0..residents.people.doors().len() {
                let leaves = residents.leaves.iter().filter(|leaf| leaf.1 == door);
                assert!(leaves.count() > 0, "house {number}, door {door}");
            }
            let shaking = Surroundings {
                strain: 0.9,
                ..Surroundings::default()
            };
            (0..300).for_each(|_| residents.people.step(&shaking));
            let mut turned = 0;
            for (piece, open) in residents.open_doors(&sim, 1.0) {
                let shut = sim.piece_pose(piece).translation;
                let door = residents.leaves.iter().find(|leaf| leaf.0 == piece);
                let hinge = residents.people.doors()[door.expect("a leaf").1].hinge;
                let hinge = Vector::from_array(hinge);
                let far = |at: Vector| (at - hinge).length();
                assert!((far(open.translation) - far(shut)).abs() < 1e-3);
                assert!(open.translation.distance(shut) > 0.1);
                turned += 1;
            }
            assert!(turned > 0, "house {number}");
        }
    }
}
