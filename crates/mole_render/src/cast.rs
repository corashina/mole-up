//! Keeps the people on the lawn from jumping between two poses.

use glam::{Mat4, Quat};
use mole_art::characters::{Action, BLEND_SECONDS, Character, Kind};
use mole_art::shader::MAX_JOINTS;

use crate::Person;

/// What one person did last, and what they did before that.
struct Acting {
    kind: Kind,
    now: (Action, f32),
    before: (Action, f32),
    /// Since the last change.
    since: f32,
}

/// Remembers people by their place in the list.
#[derive(Default)]
pub struct Cast(Vec<Acting>);

impl Cast {
    /// Call once a frame, before [`Self::pose`].
    pub fn follow(&mut self, people: &[Person], dt: f32) {
        self.0.truncate(people.len());
        for (i, p) in people.iter().enumerate() {
            let now = (p.action, p.seconds);
            let fresh = Acting {
                kind: p.kind,
                now,
                before: now,
                since: BLEND_SECONDS,
            };
            let Some(a) = self.0.get_mut(i) else {
                self.0.push(fresh);
                continue;
            };
            if a.kind != p.kind {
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

    /// The joints of person `i`, on the lawn.
    pub fn pose(&self, i: usize, p: &Person, character: &Character) -> [Mat4; MAX_JOINTS] {
        let place =
            Mat4::from_rotation_translation(Quat::from_rotation_y(p.yaw), p.position.into());
        match self.0.get(i) {
            Some(a) if a.since < BLEND_SECONDS => {
                character.pose_between(a.before, a.now, a.since / BLEND_SECONDS, place)
            }
            _ => character.pose(p.action, p.seconds, place),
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
        Cast::default().pose(0, &person(Action::Panic, old.seconds), c)
    }

    #[test]
    fn a_new_action_starts_from_the_old_pose() {
        let c = characters::build(Kind::Homeowner);
        let mut cast = Cast::default();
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
        let mut cast = Cast::default();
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
