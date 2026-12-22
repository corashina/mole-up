//! Everybody who lives in one house.

use mole_levels::{House, Rules};

use crate::home::Home;
use crate::person::{Moment, Neighbour, Person, ResidentView, Temper};
use crate::random::Random;
use crate::{Doorway, Look, STEP, Surroundings};

/// Most people in one house. Each costs up to 3,700 triangles when the mole is near.
const MOST: usize = 5;
/// One person lives in the smallest house, and one more for each of these metres that a square
/// house of the same floor space is wide.
const WIDTH_EACH: f32 = 5.5;
/// A door opens for people this near, in metres, and this fast, in radians per second.
const DOOR_REACH: f32 = 1.4;
const DOOR_SPEED: f32 = 16.0;

/// Something a resident did in the last step, for sounds and dust.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Event {
    /// Place in [`Residents::people`], which stays the same for the whole level.
    pub resident: usize,
    pub look: Look,
    pub at: [f32; 3],
    pub what: Happening,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Happening {
    /// Heard the house creak.
    WokeUp,
    /// Screams and runs for the door.
    Fled,
    /// Bursts through a door that was shut.
    OpenedDoor,
    ReachedSafety,
    /// The last one is out. Comes once in a level.
    AllOut,
    /// Sees a large part of the house come down.
    Gasped,
    /// Sees the mole on the lawn.
    SawMole,
    /// Jumps aside for rubble, a hole or the mole.
    Dodged,
}

/// The residents of one house. Make new ones when the level starts again.
pub struct Residents {
    home: Option<Home>,
    people: Vec<Person>,
    everybody: Vec<Neighbour>,
    events: Vec<Event>,
    random: Random,
    screams: usize,
    all_out: bool,
    steps: u32,
}

impl Residents {
    /// `seed` decides where people are and how brave they are.
    ///
    /// # Panics
    /// If a material is missing from `rules`. `mole_levels::problems` reports that first.
    #[must_use]
    pub fn new(house: &House, rules: &Rules, seed: u64) -> Self {
        let mut random = Random::new(seed);
        let home = Home::new(house, rules);
        let people = home.as_ref().map_or_else(Vec::new, |home| {
            let starts = home.living_places(count(house), &mut random);
            let mut places = home.standing_places(starts.len());
            // Whoever runs in circles does it alone, or the others would collide.
            let circles = random.below(starts.len().max(1));
            starts
                .into_iter()
                .enumerate()
                .map(|(id, start)| {
                    let temper = match id {
                        _ if id == circles => Temper::Circles,
                        _ if random.below(3) == 0 => Temper::Stares,
                        _ => Temper::Screams,
                    };
                    let place = places.swap_remove(random.below(places.len()));
                    Person::new(id, temper, start, place, home, &mut random)
                })
                .collect()
        });
        Self {
            home,
            people,
            everybody: Vec::new(),
            events: Vec::new(),
            random,
            screams: 0,
            all_out: false,
            steps: 0,
        }
    }

    /// Moves everybody on by [`STEP`] seconds.
    pub fn step(&mut self, around: &Surroundings) {
        self.events.clear();
        self.steps += 1;
        let Some(home) = &mut self.home else {
            return;
        };
        self.everybody.clear();
        self.everybody
            .extend(self.people.iter().map(|p| p.neighbour(home)));
        let now = Moment {
            around,
            home,
            everybody: &self.everybody,
            screams: self.screams,
            time: self.steps as f32 * STEP,
        };
        for person in &mut self.people {
            person.step(&now, &mut self.random, &mut self.events);
        }
        let fled = self.events.iter().filter(|e| e.what == Happening::Fled);
        self.screams = fled.count();

        for door in &mut home.doors {
            if door.is_shut() {
                let near =
                    |p: &&Person| p.is_fleeing() && p.spot().distance(door.middle) < DOOR_REACH;
                let Some(first) = self.people.iter().find(near) else {
                    continue;
                };
                self.events.push(first.event(Happening::OpenedDoor));
            }
            door.swing(DOOR_SPEED * STEP);
        }
        if !self.all_out && self.all_out() {
            self.all_out = true;
            let last = self.events.last().map_or(0, |e| e.resident);
            let event = self.people.get(last).map(|p| p.event(Happening::AllOut));
            self.events.extend(event);
        }
    }

    /// What happened in the last step.
    #[must_use]
    pub fn events(&self) -> &[Event] {
        &self.events
    }

    /// Everybody as they look `blend` of the way from the step before to the last one, always in
    /// the same order.
    pub fn people(&self, blend: f32) -> impl Iterator<Item = ResidentView> + '_ {
        self.people.iter().map(move |p| p.view(blend))
    }

    #[must_use]
    pub fn doors(&self) -> &[Doorway] {
        self.home.as_ref().map_or(&[], |home| &home.doors)
    }

    /// Whether nobody is left in the house.
    #[must_use]
    pub fn all_out(&self) -> bool {
        self.people.iter().all(Person::is_outside)
    }
}

fn count(house: &House) -> usize {
    let space = house
        .blocks
        .iter()
        .map(|b| b.size[0] * b.size[1] * b.storeys as f32);
    let width = space.sum::<f32>().sqrt();
    (1 + (width / WIDTH_EACH) as usize).min(MOST)
}
