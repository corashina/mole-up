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
pub enum Missile {
    /// Thrown by hand.
    Rock,
    /// Thrown by a catapult.
    Boulder,
    /// Dropped from a plane.
    Piano,
    /// Dropped from a plane.
    Bathtub,
}

/// An attack that is big enough for a warning.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[expect(missing_docs, reason = "the names say it all")]
pub enum BigTool {
    Catapult,
    Plane,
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
/// each of the ten neighbours one number between 0.75 and 1.4 and keep it.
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
/// Length of [`Sound::Whistle`] in seconds.
const WHISTLE: f32 = 1.6;
/// Energy at which something lands as loud as it gets: a rock from a strong arm, in joules.
const HARD_THROW: f32 = 400.0;

/// What the fight has to remember.
#[derive(Clone, Copy, Debug, Default)]
pub(super) struct Mood {
    /// How lively the fight is, 0 to 1. Every throw and hit adds to it, and it cools by itself.
    pub heat: f32,
    /// Until when a big attack is on its way.
    pub danger_until: f64,
    /// Until when the neighbour speaks, and how much it matters.
    talking: (f64, u8),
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
            Fight::Winding { side, at } => self.loop_on(winch(side), Sound::Winch, at),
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
            Fight::PlaneAt { side, at } => self.loop_on(plane(side), Sound::Plane, at),
            Fight::PlaneGone { side } => {
                let id = plane(side);
                if let Some(running) = self.loops.iter_mut().find(|l| l.id == id) {
                    running.leaving = true;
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
                self.sting(Stinger::Caught, true);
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
        // A bad number becomes a soft hit.
        let force = unit(energy / HARD_THROW).sqrt();
        match missile {
            Missile::Rock => {
                self.fight.warm(0.08);
                let gain = 0.4 + 0.6 * force;
                match on {
                    None => self.play_at(Sound::RockLawn, at, gain, 1.0),
                    // A window does not knock.
                    Some(Material::Glass) => self.play_at(Sound::Glass, at, 1.0, 0.94),
                    Some(material) => {
                        self.play_at(Sound::RockWall, at, gain, 1.08 - 0.12 * force);
                        // The knock is the same everywhere; the wall behind it is not.
                        self.play_at(material.sound(), at, 0.7 * gain, 0.95);
                    }
                }
            }
            Missile::Boulder | Missile::Piano | Missile::Bathtub => {
                self.fight.warm(0.4);
                self.fight.danger_until = self.fight.danger_until.min(self.now + 0.6);
                let sound = match missile {
                    Missile::Piano => Sound::Piano,
                    Missile::Bathtub => Sound::Bathtub,
                    Missile::Rock | Missile::Boulder => Sound::Boulder,
                };
                // On the lawn there is no wall to help.
                let gain = if on.is_some() { 1.0 } else { 0.7 };
                self.play_at(sound, at, gain, 1.0);
                self.shake(at, 0.35 * gain);
                self.make_room(1.0, -6.0);
            }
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
        };
        let mut heard = self.place(sound, at, 1.0);
        // Neither walls nor distance may hide it.
        heard.gain = heard.gain.max(0.55);
        heard.cutoff = heard.cutoff.max(3000.0);
        heard.rate = pitch(voice);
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
        let (until, rank) = self.fight.talking;
        let mine = line as u8;
        if self.now < until && mine <= rank {
            return;
        }
        let (sound, seconds) = match line {
            Line::Grumble => (Sound::NeighbourGrumble, 1.2),
            Line::Throw => (Sound::NeighbourThrow, 0.35),
            Line::Laugh => (Sound::NeighbourLaugh, 1.1),
            Line::Angry => (Sound::NeighbourAngry, 0.8),
            Line::Oof => (Sound::NeighbourOof, 0.6),
            Line::Despair => (Sound::NeighbourDespair, 1.4),
            Line::Beaten => (Sound::NeighbourBeaten, 1.5),
        };
        // An answer comes after a breath, not in the same instant as what caused it.
        let delay = match line {
            Line::Throw => 0.0,
            Line::Oof => 0.05,
            _ => 0.3,
        };
        let mut heard = self.place(sound, at, 1.0);
        heard.rate = pitch(voice);
        self.play(sound, Bus::Effects, heard, delay);
        self.fight.talking = (self.now + delay + seconds, mine);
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

fn pitch(voice: f32) -> f32 {
    if voice.is_finite() {
        voice.clamp(0.6, 1.8)
    } else {
        1.0
    }
}

impl From<Fight> for Event {
    fn from(event: Fight) -> Self {
        Self::Fight(event)
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::{Game, plays};
    use super::super::{Command, Ear};
    use super::*;

    const OVER_THERE: Vec3 = [14.0, 0.5, 0.0];

    fn fight() -> Game {
        let mut game = Game::new();
        game.ear = Ear {
            at: [0.0, 1.6, 0.0],
            ..Ear::default()
        };
        game.scene.fight = true;
        game.frame();
        game
    }

    fn sounds(game: &mut Game, event: Fight) -> Vec<Sound> {
        game.director.event(event.into());
        plays(&game.frame()).iter().map(|p| p.0).collect()
    }

    fn says(line: Line) -> Fight {
        Fight::Says {
            line,
            at: OVER_THERE,
            voice: 1.0,
        }
    }

    #[test]
    fn a_warning_is_heard_far_away_and_in_the_middle_of_a_disaster() {
        let mut game = fight();
        for i in 0..60 {
            game.director.event(Event::Break {
                material: Material::Wood,
                at: [i as f32 * 0.1, 1.0, 0.0],
                pieces: 5,
            });
            game.director.event(Event::Impact {
                material: Material::Brick,
                at: [i as f32 * 0.1, 0.0, 0.0],
                energy: 9000.0,
            });
            game.frame();
        }
        game.director.event(
            Fight::Warning {
                tool: BigTool::Catapult,
                at: [40.0, 0.5, 0.0],
                voice: 0.8,
                seconds: 4.0,
            }
            .into(),
        );
        let commands = game.frame();
        let played = plays(&commands);
        let shout = played.iter().find(|p| p.0 == Sound::NeighbourCatapult);
        let voice = shout.expect("the neighbour shouts").1;
        assert!(voice.gain > 0.5 && voice.pan > 0.5, "{voice:?}");
        assert!(voice.rate < 0.85, "{voice:?}");
        let ducked = commands
            .iter()
            .any(|c| matches!(c, Command::BusGain { bus: Bus::Duck, gain, .. } if *gain < 0.5));
        assert!(ducked, "the music does not make room");
    }

    #[test]
    fn each_big_tool_has_its_own_warning() {
        let warnings = [BigTool::Catapult, BigTool::Plane].map(|tool| {
            sounds(
                &mut fight(),
                Fight::Warning {
                    tool,
                    at: OVER_THERE,
                    voice: 1.0,
                    seconds: 3.0,
                },
            )
        });
        assert!(warnings.iter().all(|w| w.len() == 1));
        assert_ne!(warnings[0], warnings[1]);
    }

    #[test]
    fn the_whistle_ends_when_the_piano_lands() {
        for seconds in [0.9_f32, 1.6, 2.4, 5.0] {
            let mut game = fight();
            game.director.event(
                Fight::ComesDown {
                    at: [3.0, 0.0, 2.0],
                    seconds,
                }
                .into(),
            );
            let from = game.now;
            let (sound, voice, start) = plays(&game.frame())[0];
            assert_eq!(sound, Sound::Whistle);
            let end = start + f64::from(WHISTLE / voice.rate);
            let late = end - from - f64::from(seconds);
            assert!(late.abs() < 0.03, "{seconds} s: {late} s late");
        }
    }

    #[test]
    fn the_neighbour_says_one_thing_at_a_time() {
        let mut game = fight();
        assert_eq!(
            sounds(&mut game, says(Line::Grumble)),
            [Sound::NeighbourGrumble]
        );
        // What matters less or as much has to wait, what matters more does not.
        assert!(sounds(&mut game, says(Line::Grumble)).is_empty());
        assert_eq!(
            sounds(&mut game, says(Line::Despair)),
            [Sound::NeighbourDespair]
        );
        assert!(sounds(&mut game, says(Line::Laugh)).is_empty());
        game.run(2.5);
        assert_eq!(
            sounds(&mut game, says(Line::Laugh)),
            [Sound::NeighbourLaugh]
        );
    }

    #[test]
    fn a_plane_sounds_higher_when_it_comes_and_lower_when_it_goes() {
        let mut game = fight();
        let mut heard = Vec::new();
        for i in 0..240 {
            let x = i as f32 * 0.5 - 60.0;
            game.director.event(
                Fight::PlaneAt {
                    side: Side::Theirs,
                    at: [x, 16.0, 4.0],
                }
                .into(),
            );
            for command in game.frame() {
                if let Command::Loop { voice, .. } = command {
                    heard.push((x, voice));
                }
            }
        }
        let near = |place: f32| {
            let by = |x: f32| (x - place).abs();
            let at = heard.iter().min_by(|a, b| by(a.0).total_cmp(&by(b.0)));
            at.expect("the plane is heard").1
        };
        let (coming, above, going) = (near(-35.0), near(0.0), near(35.0));
        assert!(coming.rate > 1.12 && going.rate < 0.9);
        assert!(above.gain > coming.gain && above.gain > going.gain);
        assert!(coming.pan < -0.5 && going.pan > 0.5);

        let side = Side::Theirs;
        game.director.event(Fight::PlaneGone { side }.into());
        let stopped = |c: &Command| matches!(c, Command::LoopStop { .. });
        assert!(!game.frame().iter().any(stopped), "it cuts off");
        assert_eq!(game.run(3.0).into_iter().filter(stopped).count(), 1);
    }

    #[test]
    fn winding_stops_when_the_catapult_is_ready_or_abandoned() {
        for ready in [true, false] {
            let mut game = fight();
            let (side, at) = (Side::Mine, [1.0, 0.0, 1.0]);
            for _ in 0..30 {
                game.director.event(Fight::Winding { side, at }.into());
                game.frame();
            }
            game.director.event(Fight::Wound { side, at, ready }.into());
            let commands = game.frame();
            let stops = |c: &&Command| matches!(c, Command::LoopStop { .. });
            assert_eq!(commands.iter().filter(stops).count(), 1);
            assert_eq!(plays(&commands).len(), usize::from(ready));
        }
    }

    #[test]
    fn a_rock_on_brick_differs_from_glass_and_grass() {
        let on = |on| {
            let missile = Missile::Rock;
            sounds(
                &mut fight(),
                Fight::Lands {
                    missile,
                    on,
                    at: [5.0, 1.0, 0.0],
                    energy: 200.0,
                },
            )
        };
        assert_eq!(on(None), [Sound::RockLawn]);
        assert_eq!(on(Some(Material::Glass)), [Sound::Glass]);
        assert_eq!(on(Some(Material::Brick)), [Sound::RockWall, Sound::Brick]);
    }

    #[test]
    fn a_room_creaks_before_it_falls() {
        let (side, at) = (Side::Mine, [-6.0, 1.0, 0.0]);
        let mut game = fight();
        let warning = sounds(&mut game, Fight::RoomCracks { side, at });
        assert!(warning.contains(&Sound::CreakUrgent));
        game.run(1.5);
        let size = 0.12;
        let fall = sounds(&mut game, Fight::RoomFalls { side, at, size });
        assert_eq!(fall, [Sound::RoomFalls]);
    }

    #[test]
    fn the_music_follows_the_fight() {
        let mut game = fight();
        let quiet = game.run(4.0);
        assert_eq!(game.director.music.playing, crate::music::Mood::Feud);
        let groove = |commands: &[Command]| {
            let mut last = 0.0;
            for c in commands {
                if let Command::LayerGain { layer, gain, .. } = c
                    && *layer == crate::music::Layer::Groove
                {
                    last = *gain;
                }
            }
            last
        };
        assert_eq!(groove(&quiet), 0.0);
        let mut busy = Vec::new();
        for _ in 0..12 {
            game.director.event(
                Fight::Lands {
                    missile: Missile::Rock,
                    on: Some(Material::Wood),
                    at: [8.0, 1.0, 0.0],
                    energy: 200.0,
                }
                .into(),
            );
            busy.extend(game.run(0.5));
        }
        assert!(groove(&busy) > 0.6, "{}", groove(&busy));
        let after = game.run(30.0);
        assert!(groove(&after) < 0.02, "{}", groove(&after));
    }

    #[test]
    fn nothing_goes_on_after_the_fight() {
        let mut game = fight();
        let (side, at) = (Side::Theirs, OVER_THERE);
        game.director.event(Fight::Winding { side, at }.into());
        game.director.event(Fight::PlaneAt { side, at }.into());
        game.frame();
        let end = Fight::Won {
            neighbour: at,
            voice: 1.0,
        };
        game.director.event(end.into());
        let commands = game.run(3.0);
        let stops = |c: &&Command| matches!(c, Command::LoopStop { .. });
        assert_eq!(commands.iter().filter(stops).count(), 2);
        assert!(!commands.iter().any(|c| matches!(c, Command::Loop { .. })));
    }

    #[test]
    fn bad_numbers_do_no_harm() {
        let mut game = fight();
        for bad in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY, -1.0, 1e30] {
            let at = [bad, bad, bad];
            let side = Side::Theirs;
            let voice = bad;
            for event in [
                Fight::Warning {
                    tool: BigTool::Plane,
                    at,
                    voice,
                    seconds: bad,
                },
                Fight::ComesDown { at, seconds: bad },
                Fight::PlaneAt { side, at },
                Fight::RoomFalls {
                    side,
                    at,
                    size: bad,
                },
                Fight::Lands {
                    missile: Missile::Piano,
                    on: None,
                    at,
                    energy: bad,
                },
                Fight::KnockedOver { side, at, voice },
                Fight::Step {
                    side,
                    ground: Ground::Floor,
                    at,
                    strength: bad,
                },
            ] {
                game.director.event(event.into());
            }
            for command in game.run(0.3) {
                let voice = match command {
                    Command::Play { voice, start, .. } => {
                        assert!(start.is_finite());
                        voice
                    }
                    Command::Loop { voice, .. } => voice,
                    _ => continue,
                };
                assert!(voice.gain.is_finite() && voice.pan.is_finite(), "{voice:?}");
                assert!(voice.rate.is_finite() && voice.rate > 0.0, "{voice:?}");
                assert!(voice.cutoff > 0.0, "{voice:?}");
            }
        }
    }
}
