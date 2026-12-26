//! The barbecue. A sausage that comes off at the right moment makes its whole side quick for a
//! while. One that burns leaves smoke, and nobody can aim at whoever stands in it.

use std::f32::consts::FRAC_PI_2;

use glam::Vec3;

use crate::{
    CloudKind, Context, Cue, Effect, Gadget, Input, Item, Load, Model, Moment, Part, Readiness,
    Refusal, STEP, Use, garden::Wait, intent::direction, mover::is_free, over,
};

/// It stands this far in front of whoever puts it down, and at least so far from the fence, in
/// metres.
const AHEAD: f32 = 1.3;
const FROM_FENCE: f32 = 0.8;
/// The grate, above the lawn, in metres.
const GRATE: f32 = 0.85;
/// A sausage is golden from the first to the second, and burns after that, in seconds.
const GOLDEN: [f32; 2] = [6.0, 8.0];
/// The side is quick for this long, in seconds.
const STRONG: f32 = 20.0;
/// Seconds until the next sausage, and until then after somebody knocked the grill over.
const REST: f32 = 45.0;
const SPILLED: f32 = 15.0;
/// A black sausage lies there for as long as it smokes, in seconds.
const SMOKES: f32 = 10.0;
/// What lands closer than this knocks it over, in metres.
const KNOCKS: f32 = 0.8;

/// What the use key does at the barbecue.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cooking {
    PutOn,
    TakeOff,
    /// It lies on its side.
    SetUp,
}

#[derive(Clone, Copy, Debug)]
struct Grill {
    at: Vec3,
    yaw: f32,
    fallen: bool,
    /// Seconds since the sausage went on.
    sausage: Option<f32>,
    /// Seconds for which a black one still smokes.
    black: f32,
}

#[derive(Debug, Default)]
pub(crate) struct Barbecue {
    grill: Option<Grill>,
    wait: Wait,
    /// The use key went down there since the last step.
    keyed: bool,
    /// Something has knocked it over since the last step.
    knocked: bool,
    /// Where it is held, and the way the person looks.
    held: Option<(Vec3, f32)>,
}

impl Barbecue {
    fn put_down(&mut self, input: &Input, cx: &mut Context) {
        if self.grill.is_some_and(|grill| grill.sausage.is_some()) {
            return cx.refuse(Refusal::Loading);
        }
        let (person, sign) = (input.person, cx.owner.sign());
        let yaw = person.intent.yaw;
        let mut at = person.feet().with_y(0.0) + direction(yaw, 0.0) * AHEAD;
        at.z = sign * (at.z * sign).max(FROM_FENCE);
        if !is_free(cx.world, cx.owner, at) {
            return cx.refuse(Refusal::NoRoom);
        }
        self.grill = Some(Grill {
            at,
            yaw,
            fallen: false,
            sausage: None,
            black: 0.0,
        });
        cx.happens(Item::Barbecue, Moment::Fires, at);
    }

    fn step_at_grill(&mut self, cx: &mut Context) {
        let Some(grill) = &mut self.grill else {
            return;
        };
        let at = grill.at + Vec3::Y * GRATE;
        grill.black = (grill.black - STEP).max(0.0);
        if std::mem::take(&mut self.knocked) && !grill.fallen {
            grill.fallen = true;
            if grill.sausage.take().is_some() {
                self.wait.begin(SPILLED * cx.tuning.wait);
            }
            cx.happens(Item::Barbecue, Moment::Stopped, at);
        }
        if let Some(age) = &mut grill.sausage {
            let before = *age;
            *age += STEP;
            if before < GOLDEN[0] && *age >= GOLDEN[0] {
                cx.happens(Item::Barbecue, Moment::Works, at);
            }
            if *age > GOLDEN[1] {
                grill.sausage = None;
                grill.black = SMOKES;
                self.wait.begin(REST * cx.tuning.wait);
                cx.effects.push(Effect::Leave {
                    kind: CloudKind::Smoke,
                    at: grill.at + Vec3::Y,
                });
                return cx.happens(Item::Barbecue, Moment::Spoils, at);
            }
        }
        if !std::mem::take(&mut self.keyed) {
            return;
        }
        if grill.fallen {
            grill.fallen = false;
            return cx.happens(Item::Barbecue, Moment::Fires, at);
        }
        match grill.sausage {
            None if self.wait.over() => {
                grill.sausage = Some(0.0);
                grill.black = 0.0;
                cx.happens(Item::Barbecue, Moment::Warns, at);
            }
            Some(age) if age >= GOLDEN[0] => {
                grill.sausage = None;
                self.wait.begin(REST * cx.tuning.wait);
                cx.effects.push(Effect::Feed {
                    owner: cx.owner,
                    seconds: STRONG,
                });
                cx.happens(Item::Barbecue, Moment::Ends, at);
            }
            // It is still raw, so it stays.
            _ => cx.refuse(Refusal::Raw),
        }
    }
}

impl Gadget for Barbecue {
    fn step(&mut self, input: &Input, cx: &mut Context) {
        self.wait.pass();
        self.step_at_grill(cx);
        let person = input.person;
        self.held = input.used.then(|| {
            let look = direction(person.intent.yaw, 0.0);
            (
                person.feet() + look * 0.6 + Vec3::Y * 0.75,
                person.intent.yaw,
            )
        });
        if input.pressed {
            self.put_down(input, cx);
        }
    }

    fn key(&self, _item: Item) -> Option<(Vec3, Use)> {
        let grill = self.grill?;
        let does = match grill.sausage {
            _ if grill.fallen => Cooking::SetUp,
            Some(_) => Cooking::TakeOff,
            None if self.wait.over() => Cooking::PutOn,
            None => return None,
        };
        Some((grill.at + Vec3::Y * GRATE, Use::Cook(does)))
    }

    fn lies(&self) -> Option<Vec3> {
        self.grill.map(|grill| grill.at)
    }

    fn use_key(&mut self) {
        self.keyed = true;
    }

    fn landed(&mut self, load: Load, at: Vec3) {
        let near = |grill: &Grill| at.distance(grill.at + Vec3::Y * 0.5) < load.reach().max(KNOCKS);
        self.knocked |= load.harm() > 0 && self.grill.as_ref().is_some_and(near);
    }

    fn cue(&self) -> Option<Cue> {
        let age = self.grill?.sausage?;
        Some(Cue {
            close: (age / GOLDEN[0]).min(1.0),
            perfect: age >= GOLDEN[0],
        })
    }

    fn readiness(&self) -> Readiness {
        if self.wait.over() {
            Readiness::Ready
        } else {
            Readiness::Waiting(self.wait.share())
        }
    }

    fn show(&self, _body: Option<&crate::Body>, out: &mut Vec<Part>) {
        let Some(grill) = self.grill else {
            let folded = self
                .held
                .map(|(at, yaw)| Part::new(Model::GrillFolded, at, yaw));
            return out.extend(folded);
        };
        out.push(Part {
            roll: if grill.fallen { FRAC_PI_2 } else { 0.0 },
            ..Part::new(Model::Grill, grill.at, grill.yaw)
        });
        let model = match grill.sausage {
            Some(age) if age >= GOLDEN[0] => Model::SausageGolden,
            Some(_) => Model::SausagePale,
            None if !over(grill.black) && !grill.fallen => Model::SausageBlack,
            None => return,
        };
        let at = grill.at + Vec3::Y * GRATE;
        out.push(Part::new(model, at, grill.yaw));
    }
}
