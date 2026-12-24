//! Lets people go limp and stand again without a jump in the picture.

use glam::{Mat4, Quat, Vec3};
use wars_art::characters::{Character, Limp};
use wars_art::shader::MAX_JOINTS;

use crate::Person;

/// Seconds until a body is limp after a hit, and until it moves by itself again.
const GOES: f32 = 0.09;
const COMES: f32 = 0.22;
/// Eyes and mouth change this fast, as a share for each second.
const FACE: f32 = 9.0;

#[derive(Clone, Copy)]
struct Body {
    last: Limp,
    /// From 0, on their feet, to 1.
    limp: f32,
}

/// Remembers bodies by the place of their person in the list.
#[derive(Default)]
pub struct Bodies(Vec<Option<Body>>);

impl Bodies {
    /// Call once a frame, before [`Self::pose`].
    pub fn follow(&mut self, people: &[Person], dt: f32) {
        self.0.resize(people.len(), None);
        for (body, person) in self.0.iter_mut().zip(people) {
            let Some(mut next) = person.limp else {
                let left = body.map(|old| Body {
                    limp: old.limp - dt / COMES,
                    ..old
                });
                *body = left.filter(|b| b.limp > 0.0);
                continue;
            };
            let limp = body.map_or(0.0, |old| {
                let share = (dt * FACE).min(1.0);
                next.lids = old.last.lids + (next.lids - old.last.lids) * share;
                next.mouth = old.last.mouth + (next.mouth - old.last.mouth) * share;
                old.limp
            });
            *body = Some(Body {
                last: next,
                limp: (limp + dt / GOES).min(1.0),
            });
        }
    }

    /// The joints of person `i`, who would do `acts` if they stood.
    pub fn pose(
        &self,
        i: usize,
        character: &Character,
        acts: [Mat4; MAX_JOINTS],
    ) -> [Mat4; MAX_JOINTS] {
        let Some(body) = self.0.get(i).and_then(Option::as_ref) else {
            return acts;
        };
        let lies = character.limp(&body.last);
        if body.limp >= 1.0 {
            return lies;
        }
        let k = body.limp * body.limp * (3.0 - 2.0 * body.limp);
        character.mix(&acts, &lies, k)
    }
}

/// The middle of somebody, to see whether they are in the picture.
pub fn middle(person: &Person) -> Vec3 {
    match &person.limp {
        // Their belly, from the rest pose.
        Some(limp) => {
            let (at, turn) = limp.parts[0];
            Vec3::from(at) + Quat::from_array(turn) * Vec3::Y * 0.8
        }
        None => Vec3::from(person.position) + Vec3::Y,
    }
}

#[cfg(test)]
mod tests {
    use wars_art::characters::{self, Action, Kind, PARTS};

    use super::*;

    const DT: f32 = 1.0 / 60.0;

    fn person(limp: Option<Limp>) -> Person {
        Person {
            kind: Kind::Player,
            action: Action::Idle,
            seconds: 0.0,
            position: [0.0; 3],
            yaw: 0.0,
            limp,
        }
    }

    #[test]
    fn a_hit_and_getting_up_never_jump() {
        let character = characters::build(Kind::Player);
        let stands = character.pose(Action::Idle, 0.0, Mat4::IDENTITY);
        let lies = Limp {
            parts: [([0.0, 0.2, 0.0], Quat::from_rotation_x(1.2).to_array()); PARTS],
            lids: 1.0,
            mouth: 1.5,
        };
        let mut bodies = Bodies::default();
        let mut last = stands;
        let mut far = 0.0_f32;
        for frame in 0..90 {
            bodies.follow(&[person((frame < 45).then_some(lies))], DT);
            let now = bodies.pose(0, &character, stands);
            let step = |m: &[Mat4; MAX_JOINTS]| m[2].transform_point3(character.joints[2].pivot);
            assert!(step(&now).distance(step(&last)) < 0.55, "frame {frame}");
            far = far.max(step(&now).distance(step(&stands)));
            last = now;
        }
        assert!(far > 1.0, "{far}");
        assert_eq!(last, stands);
    }
}
