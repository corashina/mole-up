//! The fight between two neighbours: tools, hits, falling rooms, and what the neighbour says.
//!
//! The order in which a big attack is heard matters more than how loud it is. First the neighbour
//! calls out and the music stops to listen, then the machine is heard at work, then something
//! whistles down, and only then it lands. A player who looks the other way has all of that time.

use super::{
    Bus, Director, Event, FLAT, LoopId, Material, Sound, Stinger, Vec3, Voice, distance, unit,
};

/// Which of the two neighbours it is about.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Side {
    /// The player.
    Mine,
    /// The neighbour next door.
    Theirs,
}

/// What flies through the air.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[expect(missing_docs, reason = "the names say it all")]
pub enum Missile {
    /// Thrown by hand.
    Rock,
    /// Thrown by a catapult.
    Boulder,
    /// Dropped from a plane.
    Piano,
    /// Dropped from a plane.
    Bathtub,
    /// From the potato cannon.
    Potato,
    /// A garden gnome, or anything else of clay.
    Gnome,
    /// A little gnome out of a large one. Eight land within a second.
    Shard,
    BowlingBall,
    FryingPan,
    TennisBall,
    /// A ball of ice from a cloud. Five land within a second.
    Hailstone,
    Firework,
    /// Somebody's own chair or table, out of the vacuum cleaner or the slingshot.
    Furniture,
}

impl Missile {
    /// What it sounds like where it lands, and whether that shakes the house.
    fn landing(self) -> (Sound, bool) {
        match self {
            Self::Rock => (Sound::RockWall, false),
            Self::Boulder => (Sound::Boulder, true),
            Self::Piano => (Sound::Piano, true),
            Self::Bathtub => (Sound::Bathtub, true),
            Self::Potato => (Sound::Splat, false),
            Self::Gnome => (Sound::GnomeSmashes, false),
            // Only a click, because it goes off right after it.
            Self::Shard => (Sound::RoofTile, false),
            Self::BowlingBall => (Sound::BallHits, false),
            Self::FryingPan => (Sound::PanHits, false),
            Self::TennisBall => (Sound::TennisBounces, false),
            Self::Hailstone => (Sound::Hailstone, false),
            Self::Firework => (Sound::RocketBangs, false),
            Self::Furniture => (Sound::MachineBreaks, false),
        }
    }
}

/// The ten neighbours, in the order in which the player meets them. Everybody has their own pitch
/// and their own [`Fight::Greets`]; the other lines are shared.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
#[expect(missing_docs, reason = "the names say it all")]
pub enum Person {
    Homeowner,
    Camper,
    #[default]
    Pensioner,
    DogOwner,
    Surfer,
    Gardener,
    TvFan,
    Farmer,
    Millionaire,
    PestController,
}

impl Person {
    /// Everybody.
    pub const ALL: [Self; 10] = [
        Self::Homeowner,
        Self::Camper,
        Self::Pensioner,
        Self::DogOwner,
        Self::Surfer,
        Self::Gardener,
        Self::TvFan,
        Self::Farmer,
        Self::Millionaire,
        Self::PestController,
    ];

    /// The `voice` of this person in every [`Fight`] event.
    #[must_use]
    pub fn voice(self) -> f32 {
        match self {
            Self::Homeowner => 1.0,
            Self::Camper => 1.15,
            Self::Pensioner => 0.92,
            Self::DogOwner => 1.3,
            Self::Surfer => 1.07,
            Self::Gardener => 0.96,
            Self::TvFan => 1.22,
            Self::Farmer => 0.81,
            Self::Millionaire => 0.87,
            Self::PestController => 0.76,
        }
    }

    fn greeting(self) -> Sound {
        match self {
            Self::Homeowner => Sound::OfHomeowner,
            Self::Camper => Sound::OfCamper,
            Self::Pensioner => Sound::OfPensioner,
            Self::DogOwner => Sound::OfDogOwner,
            Self::Surfer => Sound::OfSurfer,
            Self::Gardener => Sound::OfGardener,
            Self::TvFan => Sound::OfTvFan,
            Self::Farmer => Sound::OfFarmer,
            Self::Millionaire => Sound::OfMillionaire,
            Self::PestController => Sound::OfPestController,
        }
    }
}

/// An attack that is big enough for a warning.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[expect(missing_docs, reason = "the names say it all")]
pub enum BigTool {
    Catapult,
    Plane,
    /// Everything else shares one shout, because the tool itself is heard too.
    Other,
}

/// What the neighbour has to say, from least to most important. While they speak, they do not
/// start on anything that matters less or just as much.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Line {
    /// Is busy with something.
    Grumble,
    /// Throws something.
    Throw,
    /// Has hit your house.
    Laugh,
    /// Their house was hit.
    Angry,
    /// Sees something big come down.
    Startled,
    /// Is knocked over.
    Oof,
    /// Has lost a room.
    Despair,
    /// Has lost the fight.
    Beaten,
}

/// What somebody walks on.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[expect(missing_docs, reason = "the names say it all")]
pub enum Ground {
    Lawn,
    Floor,
}

/// Something that happens in the fight. Wrap it in [`Event::Fight`].
///
/// `voice` is the pitch of the neighbour: 1 is ordinary, less is deeper and more is higher. Give
/// each neighbour the number from [`Person::voice`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Fight {
    /// A foot comes down. `strength` is 0 to 1.
    Step {
        side: Side,
        ground: Ground,
        at: Vec3,
        strength: f32,
    },
    /// An arm swings and lets go of a rock. The neighbour's own "hup!" is a [`Line::Throw`].
    Throw { side: Side, at: Vec3 },
    /// Something hits a wall of this material, or the lawn if it is `None`. `energy` is in joules.
    /// Report the parts that break as [`Event::Break`], and the ones that land as
    /// [`Event::Impact`], as always.
    Lands {
        missile: Missile,
        on: Option<Material>,
        at: Vec3,
        energy: f32,
    },
    /// A mattress stops something.
    Stopped { at: Vec3 },
    /// Something big will land here in `seconds`. Its whistle ends when it does.
    ComesDown { at: Vec3, seconds: f32 },

    /// The neighbour will use this in `seconds`: they shout, and the music makes room. Report it
    /// before [`Fight::Winding`] or [`Fight::PhoneCall`]. The most important sound of the fight.
    Warning {
        tool: BigTool,
        at: Vec3,
        voice: f32,
        seconds: f32,
    },
    /// A catapult is being wound up.
    Winding { side: Side, at: Vec3 },
    /// It is loaded, or somebody has stopped winding. `ready` is false in the second case.
    Wound { side: Side, at: Vec3, ready: bool },
    /// A catapult fires.
    Fires { side: Side, at: Vec3 },
    /// Something hits a machine, and it holds.
    MachineHit { at: Vec3 },
    /// A catapult or another machine is broken.
    MachineBreaks { at: Vec3 },
    /// Somebody dials, and a pilot answers.
    PhoneCall { side: Side, at: Vec3 },
    /// The plane is here now. Report it as often as it moves.
    PlaneAt { side: Side, at: Vec3 },
    /// The plane has left.
    PlaneGone { side: Side },

    /// A tool or an animal makes this sound once, at `pitch` times its own pitch. `force` is 0
    /// to 1. The loudest ones, such as a wrecking ball, also shake the house.
    Makes {
        sound: Sound,
        at: Vec3,
        force: f32,
        pitch: f32,
    },
    /// The same for the sound that warns of an attack in `seconds`. Neither distance nor anything
    /// else that goes on can hide it.
    Announces {
        sound: Sound,
        at: Vec3,
        seconds: f32,
    },
    /// A note of the party speaker, `after` seconds from now. The score is silent as long as they
    /// come, because it has another tempo.
    Sings {
        sound: Sound,
        at: Vec3,
        pitch: f32,
        after: f32,
    },
    /// Something runs and is here now: an engine, a hose, a swarm. Report it as often as it moves
    /// or changes its pitch, always with the same `id` below 1000, until [`Fight::Stops`]. `level`
    /// is how much of it there is, 0 to 1.
    Runs {
        id: u32,
        sound: Sound,
        at: Vec3,
        pitch: f32,
        level: f32,
    },
    /// It does not run any more.
    Stops { id: u32 },
    /// The neighbour says their own line: at the start, and when they dance.
    Greets { who: Person, at: Vec3 },

    /// The sign for the right moment to click, for the ear: a soft tone that climbs while `close`
    /// goes from 0 to 1, and a tick when `perfect` becomes true. Only for what the player has in the
    /// hand. Report it in every step, until [`Fight::CueEnds`].
    Cue { close: f32, perfect: bool },
    /// There is no such sign now.
    CueEnds,
    /// A block has paid the player some coins. Report all that come in one step together.
    Pays { perfect: bool },

    /// One blow of the hammer: a plank, a support or a repair.
    Hammer { at: Vec3 },
    /// The last blow: the plank, the support or the machine holds again.
    Mended { at: Vec3 },
    /// Hands close on something: the grip of a machine, or planks from the pile.
    Takes { side: Side, at: Vec3 },
    /// A room has lost its support and falls in a moment. Report it once, when it starts to crack.
    RoomCracks { side: Side, at: Vec3 },
    /// One room falls and the rest stays up. `size` is the share of the house in it, 0 to 1.
    RoomFalls { side: Side, at: Vec3, size: f32 },
    /// Somebody is knocked over for a few seconds. Unhurt. `voice` is only used for the neighbour.
    KnockedOver { side: Side, at: Vec3, voice: f32 },
    /// The neighbour says something.
    Says { line: Line, at: Vec3, voice: f32 },

    /// The neighbour's house is gone.
    Won { neighbour: Vec3, voice: f32 },
    /// Your house is gone.
    Lost { neighbour: Vec3, voice: f32 },
}

/// Loop numbers next to [`super::RUMBLE`], where no other loop can be.
const LOOPS: u32 = u32::MAX - 8;
const CUE: LoopId = LoopId(LOOPS + 4);
/// Length of [`Sound::Whistle`] in seconds.
const WHISTLE: f32 = 1.6;
/// Energy at which something lands as loud as it gets: a rock from a strong arm, in joules.
const HARD_THROW: f32 = 400.0;
/// Sounds of this many decibels and more shake the house.
const CRASH: f32 = -10.5;

/// A creak of the house needs this many seconds without loud party music.
const CREAKS_FOR: f64 = 1.1;

/// What the fight has to remember.
#[derive(Clone, Copy, Debug, Default)]
pub(super) struct Mood {
    /// How lively the fight is, 0 to 1. Every throw and hit adds to it, and it cools by itself.
    pub heat: f32,
    /// Until when a big attack is on its way.
    pub danger_until: f64,
    /// Until when the neighbour speaks, and how much it matters.
    talking: (f64, u8),
    /// Whether a click was perfect in the last [`Fight::Cue`], and when that was.
    perfect: bool,
    cued: f64,
}

impl Mood {
    pub fn cool(&mut self, dt: f32) {
        self.heat *= (-dt / 9.0).exp();
    }

    fn warm(&mut self, amount: f32) {
        self.heat = (self.heat + amount).min(1.0);
    }
}

fn winch(side: Side) -> LoopId {
    LoopId(LOOPS + side as u32)
}

fn plane(side: Side) -> LoopId {
    LoopId(LOOPS + 2 + side as u32)
}

impl Director {
    pub(super) fn fight(&mut self, event: Fight) {
        match event {
            Fight::Step {
                side,
                ground,
                at,
                strength,
            } => {
                let sound = match ground {
                    Ground::Lawn => Sound::StepGrass,
                    Ground::Floor => Sound::StepFloor,
                };
                self.from(side, sound, at, 0.4 + 0.6 * unit(strength));
            }
            Fight::Throw { side, at } => {
                self.fight.warm(0.05);
                self.from(side, Sound::Throw, at, 1.0);
            }
            Fight::Lands {
                missile,
                on,
                at,
                energy,
            } => self.lands(missile, on, at, energy),
            Fight::Stopped { at } => {
                self.fight.warm(0.06);
                self.play_at(Sound::Mattress, at, 1.0, 1.0);
            }
            Fight::ComesDown { at, seconds } => self.comes_down(at, seconds),

            Fight::Warning {
                tool,
                at,
                voice,
                seconds,
            } => self.warn(tool, at, voice, seconds),
            Fight::Winding { side, at } => self.loop_on(winch(side), Sound::Winch, at, 1.0, 1.0),
            Fight::Wound { side, at, ready } => {
                self.loop_off(winch(side));
                if ready {
                    self.from(side, Sound::CatapultReady, at, 1.0);
                }
            }
            Fight::Fires { side, at } => {
                self.loop_off(winch(side));
                self.fight.warm(0.2);
                self.from(side, Sound::CatapultFire, at, 1.0);
            }
            Fight::MachineHit { at } => {
                self.fight.warm(0.08);
                self.play_at(Sound::WoodHit, at, 1.0, 1.1);
                self.play_at(Sound::Metal, at, 0.6, 1.0);
            }
            Fight::MachineBreaks { at } => {
                self.fight.warm(0.15);
                self.play_at(Sound::MachineBreaks, at, 1.0, 1.0);
            }
            Fight::PhoneCall { side, at } => {
                self.from(side, Sound::PhoneDial, at, 1.0);
                let mut voice = self.place(Sound::PhonePilot, at, 1.0);
                if side == Side::Mine {
                    voice = FLAT;
                }
                self.play(Sound::PhonePilot, Bus::Effects, voice, 1.35);
            }
            Fight::PlaneAt { side, at } => self.loop_on(plane(side), Sound::Plane, at, 1.0, 1.0),
            Fight::PlaneGone { side } => {
                let id = plane(side);
                if let Some(running) = self.loops.iter_mut().find(|l| l.id == id) {
                    running.leaving = true;
                }
            }

            Fight::Makes {
                sound,
                at,
                force,
                pitch,
            } => self.makes(sound, at, unit(force), pitch),
            Fight::Announces { sound, at, seconds } => {
                let mut heard = self.place(sound, at, 1.0);
                heard.gain = heard.gain.max(0.5);
                self.play(sound, Bus::Effects, heard, 0.0);
                self.make_room(1.2, -6.0);
                if seconds.is_finite() {
                    self.expect(seconds);
                }
            }
            Fight::Sings {
                sound,
                at,
                pitch,
                after,
            } => {
                let warned = self.now < self.last_creak + CREAKS_FOR;
                let mut voice = self.place(sound, at, if warned { 0.5 } else { 1.0 });
                voice.rate = sane_pitch(pitch);
                self.play(sound, Bus::Effects, voice, f64::from(after));
                // Until the next beat, and a little longer.
                self.make_room(0.9, -30.0);
            }
            Fight::Runs {
                id,
                sound,
                at,
                pitch,
                level,
            } => self.loop_on(LoopId(id), sound, at, sane_pitch(pitch), unit(level)),
            Fight::Stops { id } => self.loop_off(LoopId(id)),
            Fight::Greets { who, at } => self.speaks(
                who.greeting(),
                Line::Laugh as u8,
                (0.3, 1.4),
                at,
                who.voice(),
            ),

            Fight::Cue { close, perfect } => self.cue(unit(close), perfect),
            Fight::CueEnds => {
                self.fight.perfect = false;
                self.loop_off(CUE);
            }
            Fight::Pays { perfect } => {
                // After the block itself, so that both are heard. A perfect one jingles upwards.
                let run: &[(f64, f32)] = if perfect {
                    &[(0.22, 1.0), (0.3, 1.26), (0.38, 1.5)]
                } else {
                    &[(0.15, 1.0)]
                };
                for &(delay, rate) in run {
                    self.play(Sound::Coin, Bus::Interface, Voice { rate, ..FLAT }, delay);
                }
            }

            Fight::Hammer { at } => self.play_at(Sound::Hammer, at, 1.0, 1.0),
            Fight::Mended { at } => {
                self.play_at(Sound::Hammer, at, 1.0, 0.85);
                self.play_at(Sound::WoodHit, at, 0.8, 0.8);
            }
            Fight::Takes { side, at } => self.from(side, Sound::WoodHit, at, 0.3),
            Fight::RoomCracks { side, at } => self.room_cracks(side, at),
            Fight::RoomFalls { side, at, size } => self.room_falls(side, at, size),
            Fight::KnockedOver { side, at, voice } => {
                self.from(side, Sound::KnockedOver, at, 1.0);
                match side {
                    Side::Mine => self.play(Sound::Dazed, Bus::Effects, FLAT, 0.55),
                    Side::Theirs => self.says(Line::Oof, at, voice),
                }
            }
            Fight::Says { line, at, voice } => self.says(line, at, voice),

            Fight::Won { neighbour, voice } => {
                self.end_fight();
                self.says(Line::Beaten, neighbour, voice);
                self.sting(Stinger::HouseDown, true);
            }
            Fight::Lost { neighbour, voice } => {
                self.end_fight();
                self.says(Line::Laugh, neighbour, voice);
                self.sting(Stinger::Lost, true);
            }
        }
    }

    /// What the player does is heard from inside, what the neighbour does from over there.
    fn from(&mut self, side: Side, sound: Sound, at: Vec3, gain: f32) {
        match side {
            Side::Mine => self.play_here(sound, gain),
            Side::Theirs => self.play_at(sound, at, gain, 1.0),
        }
    }

    fn lands(&mut self, missile: Missile, on: Option<Material>, at: Vec3, energy: f32) {
        let (sound, heavy) = missile.landing();
        if heavy {
            // On the lawn there is no wall to help.
            self.crash(sound, at, if on.is_some() { 1.0 } else { 0.7 }, 1.0);
            return;
        }
        // A bad number becomes a soft hit.
        let force = unit(energy / HARD_THROW).sqrt();
        let gain = 0.4 + 0.6 * force;
        self.fight.warm(0.08);
        match (missile, on) {
            (Missile::Rock, None) => self.play_at(Sound::RockLawn, at, gain, 1.0),
            // A window does not knock.
            (Missile::Rock, Some(Material::Glass)) => self.play_at(Sound::Glass, at, 1.0, 0.94),
            (Missile::Rock, Some(material)) => {
                self.play_at(sound, at, gain, 1.08 - 0.12 * force);
                // The knock is the same everywhere; the wall behind it is not.
                self.play_at(material.sound(), at, 0.7 * gain, 0.95);
            }
            // A ball only bounces, and a firework bangs wherever it is.
            (Missile::TennisBall | Missile::Firework, _) => self.play_at(sound, at, 1.0, 1.0),
            (Missile::Shard, _) => self.play_at(sound, at, gain, 1.15),
            // One sound each, because so many come. They make room for a warning, as their cloud does.
            (Missile::Hailstone, _) => {
                let (gain, pitch) = if on.is_some() {
                    (gain, 1.0)
                } else {
                    (0.5 * gain, 0.75)
                };
                self.play_at(sound, at, gain * (1.0 - self.hush), pitch);
            }
            (Missile::BowlingBall, None) => self.play_at(Sound::RockLawn, at, 1.0, 0.7),
            (_, None) => self.play_at(sound, at, 0.6 + 0.4 * force, 1.0),
            (_, Some(material)) => {
                self.play_at(sound, at, 0.6 + 0.4 * force, 1.0);
                self.play_at(material.sound(), at, 0.6 * gain, 1.0);
            }
        }
    }

    fn makes(&mut self, sound: Sound, at: Vec3, force: f32, pitch: f32) {
        let spec = sound.spec();
        let pitch = sane_pitch(pitch);
        if spec.loudness >= CRASH {
            self.crash(sound, at, force, pitch);
        } else {
            self.fight.warm(0.05 * f32::from(spec.priority) * force);
            self.play_at(sound, at, force, pitch);
        }
    }

    /// Something so heavy lands that the house shakes, and the attack is over with it.
    fn crash(&mut self, sound: Sound, at: Vec3, gain: f32, rate: f32) {
        self.fight.warm(0.4);
        self.fight.danger_until = self.fight.danger_until.min(self.now + 0.6);
        self.play_at(sound, at, gain, rate);
        self.shake(at, 0.35 * gain);
        self.make_room(1.0, -6.0);
    }

    fn cue(&mut self, close: f32, perfect: bool) {
        self.fight.cued = self.now;
        let before = std::mem::replace(&mut self.fight.perfect, perfect);
        if perfect && !before {
            self.play(Sound::CueTick, Bus::Effects, FLAT, 0.0);
        }
        if close >= 1.0 && !perfect {
            // Too late for a perfect click.
            if before {
                self.loop_off(CUE);
            }
            return;
        }
        // One octave, evenly to the ear.
        let (pitch, level) = (close.exp2(), 0.6 + 0.4 * close);
        self.loop_on(CUE, Sound::CueRises, self.ear.at, pitch, level);
        self.make_room(0.1, -4.0);
    }

    /// A fight that the player pauses reports nothing, and then the taps would go on for ever.
    pub(super) fn end_old_cue(&mut self) {
        if self.now > self.fight.cued + 0.25 {
            self.loop_off(CUE);
        }
    }

    fn comes_down(&mut self, at: Vec3, seconds: f32) {
        // A shorter one would still whistle after the bang.
        if !seconds.is_finite() || seconds < 0.8 {
            return;
        }
        // A long way down starts silent, a short one starts in the middle of the tune, a bit higher.
        let rate = (WHISTLE / seconds).clamp(0.75, 2.0);
        let wait = (seconds - WHISTLE / rate).max(0.0);
        let mut voice = self.place(Sound::Whistle, at, 1.0);
        voice.gain = voice.gain.max(0.45);
        voice.rate = rate;
        self.play(Sound::Whistle, Bus::Effects, voice, f64::from(wait));
        self.expect(seconds);
    }

    /// Keeps the music nervous until a big attack has landed.
    fn expect(&mut self, seconds: f32) {
        let end = self.now + f64::from(seconds.min(30.0));
        self.fight.danger_until = self.fight.danger_until.max(end);
    }

    fn warn(&mut self, tool: BigTool, at: Vec3, voice: f32, seconds: f32) {
        let sound = match tool {
            BigTool::Catapult => Sound::NeighbourCatapult,
            BigTool::Plane => Sound::NeighbourPlane,
            BigTool::Other => Sound::NeighbourPlots,
        };
        let mut heard = self.place(sound, at, 1.0);
        // Distance may not hide it.
        heard.gain = heard.gain.max(0.55);
        heard.rate = sane_pitch(voice);
        self.play(sound, Bus::Effects, heard, 0.0);
        self.fight.talking = (self.now + 1.2, u8::MAX);
        self.sting(Stinger::BigAttack, false);
        self.make_room(1.5, -8.0);
        if seconds.is_finite() {
            self.expect(seconds.max(1.0));
        }
    }

    /// A snap, the loudest creak there is, and dust. Yours is the one you can still save, so the
    /// music makes room for it.
    fn room_cracks(&mut self, side: Side, at: Vec3) {
        self.fight.warm(0.2);
        self.play_at(Sound::WoodBreak, at, 0.7, 0.9);
        let creak = self.place(Sound::CreakUrgent, at, 1.0);
        self.play(Sound::CreakUrgent, Bus::Effects, creak, 0.12);
        self.play_at(Sound::Dust, at, 1.0, 1.0);
        // The usual creaks wait, so that this one is not lost among them.
        self.last_creak = self.now;
        if side == Side::Mine {
            self.make_room(1.5, -7.0);
        }
    }

    fn room_falls(&mut self, side: Side, at: Vec3, size: f32) {
        // A bad number is a small room.
        let size = unit(size * 4.0);
        self.fight.warm(0.6);
        self.play_at(Sound::RoomFalls, at, 0.75 + 0.25 * size, 1.06 - 0.12 * size);
        self.rumble_at = at;
        self.rumble = self.rumble.max(0.3 + 0.3 * size);
        // Your own room is bad news, and there is a moment to hear it.
        let decibels = if side == Side::Mine { -8.0 } else { -5.0 };
        self.make_room(1.3, decibels);
    }

    fn says(&mut self, line: Line, at: Vec3, voice: f32) {
        let (sound, seconds) = match line {
            Line::Grumble => (Sound::NeighbourGrumble, 1.2),
            Line::Throw => (Sound::NeighbourThrow, 0.35),
            Line::Laugh => (Sound::NeighbourLaugh, 1.1),
            Line::Angry => (Sound::NeighbourAngry, 0.8),
            Line::Startled => (Sound::NeighbourStartled, 1.1),
            Line::Oof => (Sound::NeighbourOof, 0.6),
            Line::Despair => (Sound::NeighbourDespair, 1.4),
            Line::Beaten => (Sound::NeighbourBeaten, 1.5),
        };
        // An answer comes after a breath, not in the same instant as what caused it.
        let delay = match line {
            Line::Throw => 0.0,
            Line::Startled | Line::Oof => 0.05,
            _ => 0.3,
        };
        self.speaks(sound, line as u8, (delay, seconds), at, voice);
    }

    /// Says something, unless they are busy with something that matters as much. `rank` is how
    /// much it matters, as by [`Line`]. The times are how long they wait, and how long it takes.
    fn speaks(
        &mut self,
        sound: Sound,
        rank: u8,
        (delay, seconds): (f64, f64),
        at: Vec3,
        voice: f32,
    ) {
        let (until, last) = self.fight.talking;
        if self.now < until && rank <= last {
            return;
        }
        let mut heard = self.place(sound, at, 1.0);
        heard.rate = sane_pitch(voice);
        self.play(sound, Bus::Effects, heard, delay);
        self.fight.talking = (self.now + delay + seconds, rank);
    }

    /// Nothing of the fight goes on after it.
    fn end_fight(&mut self) {
        self.stop_everything();
        self.fight = Mood {
            talking: (0.0, 0),
            ..Mood::default()
        };
    }

    /// Moves the plane that is loop number `i`. Its pitch bends as it passes, more than in reality,
    /// because that is what tells a player whether it is coming or going.
    pub(super) fn fly(&mut self, i: usize, dt: f32, voice: &mut Voice) {
        /// Speed of sound in this cartoon, in metres a second.
        const SOUND: f32 = 170.0;
        /// Seconds until it is as loud as its distance says.
        const FADE: f32 = 1.5;
        let running = &mut self.loops[i];
        let away = distance(running.at, self.ear.at);
        let speed = match running.away {
            Some(before) if dt > 0.0 && away.is_finite() && before.is_finite() => {
                ((away - before) / dt).clamp(-60.0, 60.0)
            }
            _ => 0.0,
        };
        let wanted = SOUND / (SOUND + speed);
        running.away = Some(away);
        // Follows within a tenth of a second, so that a jerky position does not warble.
        running.rate += (wanted - running.rate) * (1.0 - (-dt / 0.1).exp());
        let step = if running.leaving { -dt } else { dt };
        running.fade = (running.fade + step / FADE).clamp(0.0, 1.0);
        voice.rate = running.rate;
        voice.gain *= running.fade;
    }
}

fn sane_pitch(pitch: f32) -> f32 {
    if pitch.is_finite() {
        pitch.clamp(0.4, 2.5)
    } else {
        1.0
    }
}

impl From<Fight> for Event {
    fn from(event: Fight) -> Self {
        Self::Fight(event)
    }
}
