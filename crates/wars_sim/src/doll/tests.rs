use super::*;
use crate::people::{thrown_by, thrown_from};

const SECONDS: f32 = 1.0 / STEP;

fn lawn() -> Soil {
    let campaign = wars_levels::campaign().expect("the levels load");
    let plot = wars_levels::Plot::new(campaign.pair(0), &campaign.rules);
    Soil::new(&plot, &[])
}

/// A body on an empty lawn.
struct Fall {
    soil: Soil,
    yard: Yard,
    doll: Doll,
    obstacles: Vec<Obstacle>,
}

impl Fall {
    fn new(feet: Vector, seed: f32) -> Self {
        let soil = lawn();
        Self {
            yard: Yard::new(Owner::You, &soil),
            doll: Doll::new(&Build::default(), feet, 0.0, Vector::ZERO, seed),
            obstacles: Vec::new(),
            soil,
        }
    }

    fn blast(mut self, from: Vector, near: f32) -> Self {
        let blow = thrown_from(from, self.doll.middle(), near, 1.0);
        self.doll.hit(&blow, &self.yard);
        self
    }

    fn step(&mut self) {
        let around = Around {
            soil: &self.soil,
            yard: self.yard,
            obstacles: &self.obstacles,
        };
        self.doll.step(&around, &mut Vec::new());
    }

    fn run(&mut self, seconds: f32) {
        for _ in 0..(seconds * SECONDS) as usize {
            self.step();
        }
    }

    /// The widest gap in a joint, in metres, and how far one bends too far, in radians.
    fn strain(&self) -> (f32, f32) {
        let doll = &self.doll;
        let joints = doll.joints.iter().zip(&doll.bends);
        joints.fold((0.0, 0.0), |(gap, over), (joint, last)| {
            let [a, b] = [(joint.parent, joint.at[0]), (joint.child, joint.at[1])]
                .map(|(bone, at)| doll.bones[bone].point(at));
            let bent = whole(doll.bent(joint), *last);
            let kept = bent.clamp(joint.reach[0], joint.reach[1]);
            (a.distance(b).max(gap), (bent - kept).length().max(over))
        })
    }

    fn fastest(&self) -> f32 {
        let speeds = self.doll.bones.iter().map(|bone| bone.velocity.length());
        speeds.fold(0.0, f32::max)
    }
}

const START: Vector = Vector::new(0.0, 0.0, 4.0);

#[test]
fn a_blast_sends_somebody_flying_and_they_come_to_rest() {
    for seed in 0..12 {
        let mut fall = Fall::new(START, seed as f32).blast(START + Vector::new(1.0, 0.0, 0.3), 0.8);
        let (mut top, mut gap, mut over) = (0.0f32, 0.0f32, 0.0f32);
        for _ in 0..(2.6 * SECONDS) as usize {
            fall.step();
            top = top.max(fall.doll.middle().y);
            let (g, o) = fall.strain();
            (gap, over) = (gap.max(g), over.max(o));
            assert!(fall.fastest() < 14.0);
        }
        let at = fall.doll.middle();
        println!(
            "{seed}: {top:.2} m high, {:.2} m far, rests at {:.2}, {:.2} m/s, gap {:.3}, bends {over:.2} too far",
            (at - START).with_y(0.0).length(),
            at.y,
            fall.fastest(),
            gap
        );
        assert!(top > 1.8, "{top} m high");
        assert!((at - START).with_y(0.0).length() > 2.0, "{at}");
        assert!((0.1..0.6).contains(&at.y), "they lie: {at}");
        // Arms may still twitch or roll after the body.
        assert!(fall.doll.mood.speed < 0.7, "{} m/s", fall.doll.mood.speed);
        assert!(fall.fastest() < 1.6, "{} m/s", fall.fastest());
        assert!(gap < 0.03, "a joint opens by {gap} m");
        assert!(over < 0.35, "a joint bends {over} too far");
    }
}

#[test]
fn a_rock_topples_somebody_close_to_where_they_stood() {
    let mut fall = Fall::new(START, 1.0);
    let middle = START + Vector::Y * 1.2;
    let blow = thrown_by(
        3.0,
        Vector::new(0.0, 0.0, 14.0),
        middle - Vector::Z * 0.3,
        middle,
    );
    fall.doll.hit(&blow, &fall.yard);
    fall.run(1.6);
    let at = fall.doll.middle();
    println!("{at}");
    assert!(at.y < 0.6, "{at}");
    assert!((0.4..3.2).contains(&(at.z - START.z)), "{at}");
}

#[test]
fn nobody_crosses_a_fence() {
    let soil = lawn();
    let (low, high) = soil.bounds();
    for (i, side) in Owner::BOTH.into_iter().cycle().take(48).enumerate() {
        let angle = i as f32 * 0.7;
        let feet = Vector::new(
            [low.x + 0.8, 0.0, high.x - 0.8][i % 3],
            0.0,
            side.sign() * [0.4, 3.0, high.z - 0.8][i / 3 % 3],
        );
        let mut fall = Fall::new(feet, i as f32);
        fall.yard = Yard::new(side, &soil);
        let from = feet + Vector::new(libm::sinf(angle), 0.0, libm::cosf(angle));
        let mut fall = fall.blast(from, 1.0);
        for _ in 0..(2.0 * SECONDS) as usize {
            fall.step();
            let (from, to) = fall.doll.bounds();
            assert!(from.x > low.x && to.x < high.x, "{from} {to}");
            assert!(from.z > low.z && to.z < high.z, "{from} {to}");
            let over = (from.z * side.sign()).min(to.z * side.sign());
            assert!(over > 0.0, "over the fence by {over}");
        }
    }
}

#[test]
fn they_get_up_where_they_are_told_to() {
    for seed in 0..12 {
        let mut fall = Fall::new(START, seed as f32).blast(START + Vector::X, 0.5);
        fall.run(1.85);
        let spot = fall.doll.middle().with_y(0.0);
        fall.doll.get_up(spot, Some(0.7), 1.15);
        let mut before = fall.doll.bones.map(|bone| bone.at);
        for step in 0..69 {
            fall.step();
            let now = fall.doll.bones.map(|bone| bone.at);
            for (i, (a, b)) in before.iter().zip(&now).enumerate() {
                let far = a.distance(*b) / STEP;
                assert!(far < 11.0, "{seed}: part {i} at {far} m/s in step {step}");
            }
            let (low, _) = fall.doll.bounds();
            assert!(low.y > -0.12, "{} in step {step}", low.y);
            assert!(fall.strain().0 < 1e-3);
            before = now;
        }
        let end = Doll::new(&Build::default(), spot, 0.7, Vector::ZERO, 0.0);
        for limb in [Limb::Belly, Limb::Head, Limb::LeftFoot, Limb::RightShin] {
            let (is, should) = (
                fall.doll.limb_between(limb, 1.0),
                end.limb_between(limb, 1.0),
            );
            assert!(
                is.translation.distance(should.translation) < 0.08,
                "{limb:?}: {is:?} {should:?}"
            );
            assert!(is.rotation.dot(should.rotation).abs() > 0.99, "{limb:?}");
        }
    }
}

#[test]
fn a_wall_stops_them() {
    let wall = Obstacle {
        pose: Pose::from_translation(START + Vector::new(1.5, 1.5, 0.0)),
        half: Vector::new(0.05, 1.5, 3.0),
        edge: 0.0,
        velocity: Vector::ZERO,
        gives: None,
    };
    for seed in 0..10 {
        let mut fall = Fall::new(START, seed as f32).blast(START - Vector::X, 1.0);
        fall.obstacles.push(wall);
        fall.run(2.0);
        for (at, _) in fall.doll.touches() {
            let through = at.x > START.x + 1.5 && at.y < 3.0;
            assert!(!through, "{seed}: {at}");
        }
    }
}

#[test]
fn the_same_hit_gives_the_same_fall() {
    let play = |seed| {
        let mut fall = Fall::new(START, seed).blast(START + Vector::X, 0.6);
        fall.run(1.5);
        fall.doll.bones.map(|bone| bone.at.to_array())
    };
    assert_eq!(play(3.0), play(3.0));
    assert_ne!(play(3.0), play(4.0));
}
