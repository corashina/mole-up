//! The party speaker. For as long as its owner claps along, the neighbour has to dance.

use std::f32::consts::PI;

use glam::Vec3;

use crate::{
    Body, Context, Cue, Effect, Gadget, Input, Item, Model, Moment, Part, Readiness, Refusal, STEP,
    garden::Wait, intent::direction,
};

/// Seconds between two beats. That is 100 beats a minute.
const BEAT: f32 = 0.6;
/// The first beats are only there to listen, and the music is over after this many.
const LISTENS: u32 = 2;
const BEATS: u32 = 13;
/// A click counts this long before and after a beat, in seconds.
const NEAR: f32 = 0.15;
/// The music ends when so many beats in a row pass without a good click.
const MISSES: u32 = 2;
/// People hear it from this far away, in metres, unless a wall is in between.
const REACH: f32 = 14.0;
/// The feet stop this long after the last note, in seconds.
const ECHO: f32 = 0.2;
/// Seconds until it can play again.
const REST: f32 = 60.0;

/// The music that plays now.
#[derive(Clone, Copy, Debug)]
struct Song {
    age: f32,
    /// The beat that the next click is for.
    next: u32,
    /// Beats in a row that passed without a good click.
    missed: u32,
}

impl Song {
    /// Seconds until the beat that the next click is for. Less than 0 after it.
    fn left(&self) -> f32 {
        self.next as f32 * BEAT - self.age
    }

    fn miss(&mut self) {
        self.next += 1;
        self.missed += 1;
    }

    /// Returns whether the click was on the beat. One that comes too early costs its beat. One just
    /// after a beat that has passed costs nothing more.
    fn click(&mut self) -> bool {
        let left = self.left();
        if left.abs() <= NEAR {
            self.next += 1;
            self.missed = 0;
            return true;
        }
        if left < BEAT / 2.0 {
            self.miss();
        }
        false
    }

    /// Whether a beat sounds in this step.
    fn sounds(&self) -> bool {
        let beat = |age: f32| (age / BEAT).floor();
        beat(self.age) > beat(self.age - STEP)
    }
}

#[derive(Debug, Default)]
pub(crate) struct PartySpeaker {
    song: Option<Song>,
    wait: Wait,
    /// Its owner has let go of it since the last step.
    dropped: bool,
    /// Where it is held, and the way the person looks.
    held: Option<(Vec3, f32)>,
}

/// Whether the person on the other side hears it.
fn is_heard(input: &Input, cx: &Context) -> bool {
    let (from, to) = (input.person.eye, input.foe.eye);
    from.distance(to) < REACH && cx.world.ray(from, to).is_none()
}

impl PartySpeaker {
    fn end(&mut self, moment: Moment, at: Vec3, cx: &mut Context) {
        self.song = None;
        self.wait.begin(REST * cx.tuning.wait);
        cx.happens(Item::PartySpeaker, moment, at);
    }
}

impl Gadget for PartySpeaker {
    fn step(&mut self, input: &Input, cx: &mut Context) {
        self.wait.pass();
        let person = input.person;
        let look = direction(person.intent.yaw, 0.0);
        let at = person.feet() + look * 0.5 + Vec3::Y * 0.95;
        self.held = input.used.then_some((at, person.intent.yaw));
        let dropped = std::mem::take(&mut self.dropped);
        let Some(song) = &mut self.song else {
            if !input.pressed {
                return;
            }
            if !self.wait.over() {
                return cx.refuse(Refusal::Loading);
            }
            if !is_heard(input, cx) {
                return cx.refuse(Refusal::NotHeard);
            }
            self.song = Some(Song {
                age: 0.0,
                next: LISTENS + 1,
                missed: 0,
            });
            return cx.happens(Item::PartySpeaker, Moment::Fires, at);
        };
        if dropped || !input.used {
            return self.end(Moment::Stopped, at, cx);
        }
        song.age += STEP;
        if input.pressed && song.click() {
            cx.happens(Item::PartySpeaker, Moment::Works, at);
        }
        if song.left() < -NEAR {
            song.miss();
        }
        if song.missed >= MISSES {
            return self.end(Moment::Stopped, at, cx);
        }
        if song.next > BEATS {
            return self.end(Moment::Ends, at, cx);
        }
        if song.sounds() {
            cx.happens(Item::PartySpeaker, Moment::Warns, at);
        }
        if is_heard(input, cx) {
            cx.effects.push(Effect::Dance {
                owner: cx.owner.other(),
                seconds: ECHO,
            });
        }
    }

    fn let_go(&mut self) {
        self.dropped = true;
    }

    fn cue(&self) -> Option<Cue> {
        let left = self.song?.left();
        // While its owner only listens, the ring closes on every beat too.
        let next = if left > BEAT { left % BEAT } else { left };
        Some(Cue {
            close: (1.0 - (next - NEAR) / (BEAT - NEAR)).clamp(0.0, 1.0),
            perfect: left.abs() <= NEAR,
        })
    }

    fn readiness(&self) -> Readiness {
        if self.song.is_some() {
            Readiness::Waiting(1.0)
        } else if self.wait.over() {
            Readiness::Ready
        } else {
            Readiness::Waiting(self.wait.share())
        }
    }

    fn show(&self, _body: Option<&Body>, out: &mut Vec<Part>) {
        let Some((at, yaw)) = self.held else { return };
        // It jumps a little on every beat.
        let share = self.song.map_or(1.0, |song| song.age / BEAT % 1.0);
        let hop = libm::sinf((share * 2.0).min(1.0) * PI);
        out.push(Part {
            stretch: 1.0 + hop * 0.12,
            ..Part::new(Model::PartySpeaker, at, yaw)
        });
    }
}
