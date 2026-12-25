//! People who are thrown about: how the renderer gets their limp bodies, and how you see your own
//! fall. For as long as you are down, the camera leaves your head and stays behind your body.

use std::f32::consts::{PI, TAU};

use wars_render::{Action, Kind, Limp, Person, measures};
use wars_sim::{Build, Doll, Limb, Sim, Vector, Who};

/// Seconds until the camera is out of your head, and until it is back.
const LEAVES: f32 = 0.3;
const RETURNS: f32 = 0.4;
/// It goes back this many seconds before you stand.
const EARLY: f32 = 0.35;
/// How far behind you it stays, and how far above your middle it looks, in metres.
const BEHIND: f32 = 3.6;
const ABOVE: f32 = 0.35;
/// It looks down at least this much, in radians, and at most this much.
const DOWN: f32 = 0.3;
const STEEP: f32 = 1.2;
/// Room between the camera and a wall, in metres.
const ROOM: f32 = 0.25;
/// With less room than this behind you it looks from another side, in metres.
const TIGHT: f32 = 1.8;
/// Awnings, shutters and doors have no bodies. So it stays this far from houses if it can, in metres.
const AWAY: f32 = 1.3;
/// Ways to look from, as turns away from your own view.
const SIDES: [f32; 9] = [0.0, 0.5, -0.5, 1.0, -1.0, 1.6, -1.6, 2.3, PI];
/// How fast it follows your body and turns to another side, as a share for each second.
const FOLLOWS: f32 = 9.0;
const TURNS: f32 = 5.0;
const BACKS_OFF: f32 = 4.0;
/// Your body is not in the picture while the camera is this close to your head, in metres.
const INSIDE: f32 = 1.1;

/// The measurements of a model for its limp body.
#[must_use]
pub fn build(kind: Kind) -> Build {
    let Some(sizes) = measures(kind) else {
        return Build::default();
    };
    let point = |at: [f32; 3]| Vector::from_array(at);
    Build {
        waist: sizes.waist,
        neck: point(sizes.neck.to_array()),
        head: point(sizes.head.to_array()),
        skull: sizes.skull,
        shoulder: point(sizes.shoulder.to_array()),
        arm: sizes.arm,
        hip: point(sizes.hip.to_array()),
        knee: sizes.knee,
        ankle: sizes.ankle,
        sole: sizes.sole,
        girth: sizes.girth,
    }
}

/// The limp body of somebody, if they are down.
#[must_use]
pub fn limp(sim: &Sim, who: impl Into<Who>, blend: f32) -> Option<Limp> {
    let doll = sim.doll(who)?;
    let parts = Limb::ALL.map(|limb| {
        let pose = doll.limb_between(limb, blend);
        (pose.translation.to_array(), pose.rotation.to_array())
    });
    let (lids, mouth) = face(doll);
    Some(Limp { parts, lids, mouth })
}

/// Wide eyes and a scream in the air, dizzy on the ground, and awake again on the way up.
fn face(doll: &Doll) -> (f32, f32) {
    if doll.rises() {
        (0.25, 1.1)
    } else if doll.flies() {
        (-0.5, 2.6)
    } else {
        (0.8, 1.5)
    }
}

/// Where the camera is and how it looks.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sight {
    pub eye: Vector,
    /// Yaw and pitch.
    pub look: [f32; 2],
}

/// The camera during your own fall.
#[derive(Clone, Copy, Debug, Default)]
pub struct Tumble {
    /// 0 in your head, and 1 behind your body.
    out: f32,
    /// What it looks at, how far away from that it is, and from which side.
    focus: Vector,
    far: f32,
    side: f32,
    /// The side that it turns to.
    wanted: f32,
}

impl Tumble {
    /// Whether you see yourself from outside at the moment, also partly.
    #[must_use]
    pub fn is_out(&self) -> bool {
        self.out > 0.0
    }

    /// Moves the camera on by `seconds`. `own` is the view from your head.
    pub fn sight(&mut self, sim: &Sim, own: Sight, blend: f32, seconds: f32) -> Sight {
        let doll = sim.doll(Who::You);
        let falls = doll.is_some() && (sim.down(Who::You) > EARLY);
        let before = self.out;
        self.out = if falls {
            (self.out + seconds / LEAVES).min(1.0)
        } else {
            (self.out - seconds / RETURNS).max(0.0)
        };
        if self.out <= 0.0 {
            return own;
        }
        let ease = |fast: f32| 1.0 - (-fast * seconds).exp();
        let body = doll.map_or(own.eye - Vector::Y * 0.5, |doll| doll.middle_between(blend));
        let target = body + Vector::Y * ABOVE;
        if before <= 0.0 {
            (self.focus, self.far) = (target, 0.4);
            (self.side, self.wanted) = (0.0, 0.0);
        }
        self.focus = self.focus.lerp(target, ease(FOLLOWS));
        let pitch = own.look[1].clamp(-STEEP, -DOWN);
        let room = |side: f32| {
            let back = -way(own.look[0] + side, pitch);
            let wall = sim.look_at(self.focus, back, BEHIND + ROOM);
            wall.map_or(BEHIND, |aim| aim.at.distance(self.focus) - ROOM)
        };
        let open = |side: &f32| {
            let room = room(*side);
            let eye = self.focus - way(own.look[0] + side, pitch) * room;
            room > TIGHT && !sim.beside_house(eye, AWAY)
        };
        // It stays on its side for as long as that is a good one.
        if !open(&self.wanted) {
            let best = SIDES.into_iter().find(open);
            self.wanted = best
                .or_else(|| SIDES.into_iter().find(|side| room(*side) > TIGHT))
                .unwrap_or(0.0);
        }
        let left = (self.wanted - self.side + PI).rem_euclid(TAU) - PI;
        self.side += left * ease(TURNS);
        // Out of a wall at once, and back again slowly.
        let free = room(self.side).max(0.3);
        self.far = free.min(self.far + (free - self.far) * ease(BACKS_OFF));
        let yaw = own.look[0] + self.side;
        let behind = Sight {
            eye: self.focus - way(yaw, pitch) * self.far,
            look: [yaw, pitch],
        };
        let k = self.out * self.out * (3.0 - 2.0 * self.out);
        let turn = |from: f32, to: f32| from + (to - from) * k;
        Sight {
            eye: own.eye.lerp(behind.eye, k),
            look: [
                turn(own.look[0], behind.look[0]),
                turn(own.look[1], behind.look[1]),
            ],
        }
    }

    /// Your body, if the camera can see it.
    #[must_use]
    pub fn you(&self, sim: &Sim, eye: Vector, blend: f32) -> Option<Person> {
        let limp = self
            .is_out()
            .then(|| limp(sim, Who::You, blend))
            .flatten()?;
        let head = sim.doll(Who::You)?.limb_between(Limb::Head, blend) * (Vector::Y * 1.5);
        (head.distance(eye) > INSIDE).then(|| Person {
            kind: Kind::Player,
            action: Action::Idle,
            seconds: 0.0,
            position: sim.person().feet.to_array(),
            yaw: 0.0,
            limp: Some(limp),
        })
    }
}

fn way(yaw: f32, pitch: f32) -> Vector {
    let ((sin, cos), (rise, level)) = (yaw.sin_cos(), pitch.sin_cos());
    Vector::new(sin * level, rise, -cos * level)
}

#[cfg(test)]
mod tests {
    use wars_sim::{Intent, STEP};

    use super::*;

    fn own(sim: &Sim, yaw: f32) -> Sight {
        Sight {
            eye: sim.person().eye_between(1.0),
            look: [yaw, 0.0],
        }
    }

    #[test]
    fn the_camera_leaves_and_comes_back_without_a_jump() {
        let campaign = wars_levels::campaign().expect("the levels load");
        for (push, yaw) in [(Vector::Y * 6.0, 0.0), (Vector::new(3.0, 4.0, 1.0), 2.5)] {
            let mut sim = Sim::new([&campaign.houses[1]; 2], &campaign.rules);
            let (mut camera, mut last) = (Tumble::default(), own(&sim, yaw));
            let (mut most, mut seen, mut farthest) = (0.0_f32, 0, 0.0_f32);
            sim.knock_over(Who::You, push);
            let intent = Intent {
                yaw,
                ..Intent::default()
            };
            for step in 0..240 {
                sim.step(&intent);
                let own = own(&sim, yaw);
                let now = camera.sight(&sim, own, 1.0, STEP);
                most = most.max(now.eye.distance(last.eye) / STEP);
                assert!(now.eye.y > 0.1, "under the lawn in step {step}: {now:?}");
                seen += u32::from(camera.you(&sim, now.eye, 1.0).is_some());
                farthest = farthest.max(now.eye.distance(own.eye));
                last = now;
            }
            assert!(most < 40.0, "{most} m/s");
            assert!(
                (120..=180).contains(&seen),
                "you see yourself in {seen} steps"
            );
            assert!(farthest > 2.0, "{farthest}");
            assert!(!camera.is_out());
            assert_eq!(last, own(&sim, yaw));
        }
    }

    /// Blasts all over the garden, with every view that somebody can have at that moment.
    #[test]
    fn no_wall_hides_your_fall() {
        let campaign = wars_levels::campaign().expect("the levels load");
        let mut sim = Sim::new([&campaign.houses[1]; 2], &campaign.rules);
        let start = sim.person().feet;
        let (mut all, mut hidden) = (0, 0);
        for fall in 0..24 {
            let turn = fall as f32;
            let yaw = turn * 1.3;
            let beside = Vector::new(turn.sin(), 0.3, turn.cos());
            let mut camera = Tumble::default();
            let intent = Intent {
                yaw,
                ..Intent::default()
            };
            sim.shock(sim.person().feet + beside, 4.0, 1.0);
            let mut bad = 0;
            for _ in 0..180 {
                sim.step(&intent);
                let own = own(&sim, yaw);
                let eye = camera.sight(&sim, own, 1.0, STEP).eye;
                let Some(doll) = sim.doll(Who::You).filter(|_| camera.out >= 1.0) else {
                    continue;
                };
                let way = eye - (doll.middle() + Vector::Y * 0.2);
                let far = way.length();
                let wall = sim.look_at(eye - way, way / far, far);
                all += 1;
                bad += u32::from(wall.is_some() || sim.beside_house(eye, 0.5));
            }
            println!("{fall}: {bad} at {} from {start} doll", sim.person().feet);
            hidden += bad;
            for _ in 0..240 {
                sim.step(&intent);
            }
        }
        println!("{hidden} of {all}");
        assert!(hidden * 50 < all, "{hidden} of {all}");
    }

    #[test]
    fn every_body_has_its_own_size() {
        let family = [Kind::Grandpa, Kind::Son];
        let kinds = Kind::NEIGHBOURS.into_iter().chain(family);
        let sizes: Vec<_> = kinds.map(|kind| build(kind).neck.y).collect();
        assert!(
            sizes.iter().all(|neck| (0.7..1.6).contains(neck)),
            "{sizes:?}"
        );
        assert_ne!(sizes[0], sizes[1]);
    }
}
