//! Sounds of the fight in words, for players who can't hear them or play without sound.
//!
//! What means "run" is not here: the display shows that to everybody in the middle of the screen.

use wars_sim::{BurstKind, Event as Seen, MissileKind, Owner, STEP, Sim, Vector, Who};
use wars_tools::{Event, Item, Moment, StormKind};
use wars_ui::guide::{Caption, MAX_CAPTIONS, Side};

/// How long a line stays, in seconds.
const LINE_SECONDS: f32 = 2.2;
/// A house creaks again and again. One line in this many seconds is enough.
const CREAK_PAUSE: f32 = 7.0;
/// Strain from which creaks are loud, and from which a house groans.
const CREAKS: f32 = 0.3;
const GROANS: f32 = 0.72;
/// Smaller falls get no line of their own.
const LOUD_FALL: f32 = 0.03;

#[derive(Clone, Copy, Debug)]
struct Line {
    text: &'static str,
    at: Vector,
    /// Lines about the player's own house go before the others.
    weight: u8,
    left: f32,
}

#[derive(Debug, Default)]
pub struct Captions {
    lines: Vec<Line>,
    /// Seconds until a house may creak in words again, and how loud it was.
    creak_wait: f32,
    groaned: bool,
}

impl Captions {
    pub fn step(&mut self, sim: &Sim, events: &[Event]) {
        for line in &mut self.lines {
            line.left -= STEP;
        }
        self.lines.retain(|line| line.left > 0.0);
        for event in sim.events() {
            self.listen_to_houses(event);
        }
        self.listen_for_creaks(sim);
        for event in events {
            self.listen_to_tools(event);
        }
    }

    fn listen_to_houses(&mut self, event: &Seen) {
        match *event {
            Seen::Fell { at, owner, share } if share >= LOUD_FALL => {
                self.say(
                    of(
                        owner,
                        "Part of your house falls",
                        "Part of their house falls",
                    ),
                    at,
                    weight(owner),
                );
            }
            Seen::Hit {
                kind,
                owner: Owner::Neighbour,
                at,
                material: Some(_),
                ..
            } => {
                let text = match kind {
                    MissileKind::Rock => "A rock hits your house",
                    MissileKind::Potato => "A potato hits your house",
                    MissileKind::TennisBall => "A tennis ball bounces off your house",
                    MissileKind::Hailstone => "Hail batters your house",
                    MissileKind::Furniture(_) => "Furniture flies into your house",
                    MissileKind::Stone | MissileKind::Piano | MissileKind::Bathtub => {
                        "A crash in your house"
                    }
                    MissileKind::Gnome => "A garden gnome shatters on your house",
                    // Heard when it goes off.
                    MissileKind::Shard | MissileKind::Balloon => return,
                    MissileKind::BowlingBall => "A bowling ball rolls through your house",
                    MissileKind::FlowerPot => "A flower pot smashes into your house",
                    MissileKind::FryingPan => "A frying pan clangs against your house",
                    MissileKind::Rocket => "A firework bangs on your house",
                    MissileKind::Mower => "A lawnmower rams your house",
                };
                self.say(text, at, 1);
            }
            // Only what goes off on your side, because the rest can be seen.
            Seen::Burst { kind, at, .. } if Owner::of_side(at.z) == Owner::You => {
                self.say(went_off(kind), at, 1);
            }
            Seen::KnockedOver {
                who: Who::Neighbour,
                at,
            } => self.say("Neighbour: \u{201c}Oof!\u{201d}", at, 0),
            _ => {}
        }
    }

    fn listen_for_creaks(&mut self, sim: &Sim) {
        self.creak_wait -= STEP;
        let strain = sim.strain();
        let groans = strain.worst >= GROANS;
        let louder = groans && !self.groaned;
        // While something falls, everything creaks.
        if strain.worst < CREAKS || sim.moving_bodies() > 0 {
            self.groaned = false;
        } else if self.creak_wait <= 0.0 || louder {
            self.groaned = groans;
            self.creak_wait = CREAK_PAUSE;
            let owner = Owner::of_side(strain.at.z);
            let text = if groans {
                of(owner, "Your house groans", "Their house groans")
            } else {
                of(owner, "Your house creaks", "Their house creaks")
            };
            self.say(text, strain.at, weight(owner));
        }
    }

    fn listen_to_tools(&mut self, event: &Event) {
        const THEM: Owner = Owner::Neighbour;
        match *event {
            Event::WindUp { owner: THEM, at } => self.say("Their catapult creaks", at, 2),
            Event::PlaneHeard {
                owner: THEM, at, ..
            } => self.say("A plane hums", at, 2),
            Event::Used {
                owner: THEM,
                item,
                moment,
                at,
            } if let Some(kind) = item.storm() => self.say(
                match (kind, moment) {
                    (_, Moment::Warns) => "A dark cloud rumbles over your house",
                    (StormKind::Thunder, Moment::Fires) => "Lightning strikes",
                    (_, Moment::Fires) => "A gust howls",
                    (StormKind::Tornado, Moment::Works) => "A tornado roars",
                    (StormKind::Cyclone, Moment::Works) => "A cyclone roars. Find a roof!",
                    (_, Moment::Works) => "Hail begins to fall",
                    (_, Moment::Stopped | Moment::Ends) => "The cloud moves away",
                    _ => return,
                },
                at,
                2,
            ),
            Event::Used {
                owner,
                item,
                moment,
                at,
            } => {
                let text = match (owner, item, moment) {
                    (Owner::You, Item::Barbecue, Moment::Works) => "Ding! Your sausage is golden",
                    (Owner::You, Item::Barbecue, Moment::Spoils) => "Your sausage burns",
                    (Owner::You, Item::Barbecue, Moment::Stopped) => "Your barbecue falls over",
                    (THEM, Item::RemoteCar, Moment::Fires) => "A toy car buzzes towards you",
                    (THEM, Item::RemoteCar, Moment::Works) => {
                        "Their toy car takes something of yours"
                    }
                    (THEM, Item::PartySpeaker, Moment::Fires) => {
                        "Their party speaker plays. Get behind your house!"
                    }
                    _ => return,
                };
                self.say(text, at, 2);
            }
            Event::Hammered { owner: THEM, at } => self.say("Hammering next door", at, 0),
            Event::MachineBroke { owner, at } => self.say(
                of(owner, "Your catapult breaks", "Their catapult breaks"),
                at,
                weight(owner),
            ),
            _ => {}
        }
    }

    /// The same sound again keeps its line up instead of adding another.
    fn say(&mut self, text: &'static str, at: Vector, weight: u8) {
        self.lines.retain(|line| line.text != text);
        self.lines.push(Line {
            text,
            at,
            weight,
            left: LINE_SECONDS,
        });
    }

    pub fn view(&self, eye: [f32; 3], yaw: f32) -> [Option<Caption>; MAX_CAPTIONS] {
        let mut shown = [None; MAX_CAPTIONS];
        let mut lines: Vec<&Line> = self.lines.iter().collect();
        // The sort keeps the order of equals, so that lines do not swap places. New ones go first
        // when there are too many.
        lines.reverse();
        lines.sort_by_key(|line| std::cmp::Reverse(line.weight));
        for (slot, line) in shown.iter_mut().zip(lines) {
            *slot = Some(Caption {
                text: line.text,
                side: Some(Side::new(eye, line.at.to_array(), yaw)),
                urgent: false,
            });
        }
        shown
    }
}

fn went_off(kind: BurstKind) -> &'static str {
    match kind {
        BurstKind::Pop => "A garden gnome bursts in the air",
        BurstKind::LittleGnome => "Little gnomes go bang",
        BurstKind::Strike => "A bowling ball explodes, and pins fall",
        BurstKind::Gong => "A pan rings like a gong",
        BurstKind::Pollen => "A flower pot puffs. Somebody sneezes",
        BurstKind::Thud => "The ground shakes",
        BurstKind::Chord => "A piano plays its last chord",
        BurstKind::Splash => "A bathtub bursts",
        BurstKind::Stink => "A rotten potato lets off gas",
        BurstKind::Stars => "Fireworks crackle",
        BurstKind::Backfire => "The mower's engine blows up",
        BurstKind::Foam => "Foam gushes out",
        BurstKind::Lightning => "Lightning cracks",
        BurstKind::Dust => "A bag of dust bursts",
        BurstKind::Paint => "A paint balloon bursts",
    }
}

fn of(owner: Owner, yours: &'static str, theirs: &'static str) -> &'static str {
    match owner {
        Owner::You => yours,
        Owner::Neighbour => theirs,
    }
}

fn weight(owner: Owner) -> u8 {
    match owner {
        Owner::You => 2,
        Owner::Neighbour => 1,
    }
}
