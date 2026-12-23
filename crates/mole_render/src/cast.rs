//! Keeps the people and the animals on the lawn from jumping between two poses.

use glam::{Mat4, Quat};
use mole_art::animals::{self, AnimalAction, AnimalKind};
use mole_art::characters::{Action, BLEND_SECONDS, Character, Kind};
use mole_art::shader::MAX_JOINTS;

use crate::{Animal, Person};

/// What one of them did last, and what it did before that.
struct Acting<K, A> {
    kind: K,
    now: (A, f32),
    before: (A, f32),
    /// Since the last change.
    since: f32,
}

/// Remembers them by their place in the list. `K` is what they are and `A` what they do.
pub struct Cast<K, A>(Vec<Acting<K, A>>);

/// An action and the seconds since it began.
type At<A> = (A, f32);

impl<K, A> Default for Cast<K, A> {
    fn default() -> Self {
        Self(Vec::new())
    }
}

impl<K: Copy + PartialEq, A: Copy + PartialEq> Cast<K, A> {
    /// Each of them has a kind, an action and the seconds since it began.
    fn remember(&mut self, all: impl ExactSizeIterator<Item = (K, A, f32)>, dt: f32) {
        self.0.truncate(all.len());
        for (i, (kind, action, seconds)) in all.enumerate() {
            let now = (action, seconds);
            let fresh = Acting {
                kind,
                now,
                before: now,
                since: BLEND_SECONDS,
            };
            let Some(a) = self.0.get_mut(i) else {
                self.0.push(fresh);
                continue;
            };
            if a.kind != kind {
                *a = fresh;
                continue;
            }
            a.since += dt;
            // The clock of an action that starts again goes back.
            if a.now.0 != now.0 || now.1 < a.now.1 {
                (a.before, a.since) = (a.now, 0.0);
            }
            a.now = now;
        }
    }

    /// The last two actions of number `i`, each with its seconds, and how far it is from the first
    /// to the second. None if it is not in the middle of a change.
    fn between(&self, i: usize) -> Option<(At<A>, At<A>, f32)> {
        let a = self.0.get(i).filter(|a| a.since < BLEND_SECONDS)?;
        Some((a.before, a.now, a.since / BLEND_SECONDS))
    }
}

impl Cast<Kind, Action> {
    /// Call once a frame, before [`Self::pose`].
    pub fn follow(&mut self, people: &[Person], dt: f32) {
        self.remember(people.iter().map(|p| (p.kind, p.action, p.seconds)), dt);
    }

    /// The joints of person `i`, on the lawn.
    pub fn pose(&self, i: usize, p: &Person, character: &Character) -> [Mat4; MAX_JOINTS] {
        let place =
            Mat4::from_rotation_translation(Quat::from_rotation_y(p.yaw), p.position.into());
        match self.between(i) {
            Some((from, to, k)) => character.pose_between(from, to, k, place),
            None => character.pose(p.action, p.seconds, place),
        }
    }
}

impl Cast<AnimalKind, AnimalAction> {
    /// Call once a frame, before [`Self::pose`].
    pub fn follow(&mut self, animals: &[Animal], dt: f32) {
        self.remember(animals.iter().map(|a| (a.kind, a.action, a.seconds)), dt);
    }

    /// The joints of animal `i`, on the lawn at `place`.
    pub fn pose(
        &self,
        i: usize,
        a: &Animal,
        body: &animals::Animal,
        place: Mat4,
    ) -> [Mat4; MAX_JOINTS] {
        match self.between(i) {
            Some((from, to, k)) => body.pose_between(from, to, k, place),
            None => body.pose(a.action, a.seconds, place),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mole_art::characters;

    fn person(action: Action, seconds: f32) -> Person {
        Person {
            kind: Kind::Homeowner,
            action,
            seconds,
            position: [1.0, 0.0, 2.0],
            yaw: 0.5,
        }
    }

    /// The furthest any joint goes between two poses.
    fn step(a: &[Mat4; MAX_JOINTS], b: &[Mat4; MAX_JOINTS]) -> f32 {
        let far = |m: &Mat4| m.transform_point3(glam::Vec3::Y * 0.3);
        a.iter()
            .zip(b)
            .map(|(a, b)| far(a).distance(far(b)))
            .fold(0.0, f32::max)
    }

    /// The new action without a blend.
    fn cast_free(c: &Character, old: &Person) -> [Mat4; MAX_JOINTS] {
        Cast::<Kind, Action>::default().pose(0, &person(Action::Panic, old.seconds), c)
    }

    #[test]
    fn a_new_action_starts_from_the_old_pose() {
        let c = characters::build(Kind::Homeowner);
        let mut cast = Cast::<Kind, Action>::default();
        let dt = 1.0 / 60.0;
        let old = person(Action::Walk, 1.0);
        cast.follow(&[old], dt);
        let mut last = cast.pose(0, &old, &c);
        assert_eq!(
            last,
            c.pose(
                Action::Walk,
                1.0,
                Mat4::from_rotation_translation(Quat::from_rotation_y(0.5), old.position.into(),)
            )
        );
        let jump = step(&last, &cast_free(&c, &old));
        assert!(jump > 0.8, "{jump}");
        for i in 0..20 {
            let p = person(Action::Panic, i as f32 * dt);
            cast.follow(&[p], dt);
            let next = cast.pose(0, &p, &c);
            assert!(
                step(&last, &next) < 0.5 * jump,
                "frame {i}: {}",
                step(&last, &next)
            );
            last = next;
        }
        assert!(cast.0[0].since > BLEND_SECONDS);
    }

    #[test]
    fn a_different_person_does_not_blend() {
        let mut cast = Cast::<Kind, Action>::default();
        cast.follow(&[person(Action::Walk, 1.0)], 0.016);
        let dog = Person {
            kind: Kind::Dog,
            ..person(Action::Idle, 0.0)
        };
        cast.follow(&[dog], 0.016);
        assert!(cast.0[0].since >= BLEND_SECONDS);
        cast.follow(&[], 0.016);
        assert!(cast.0.is_empty());
    }
}
