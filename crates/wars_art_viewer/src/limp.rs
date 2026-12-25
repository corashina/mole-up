//! Hands limp bodies from the simulation to the renderer, as the game does.

use wars_render::{Kind, Limp, measures};
use wars_sim::{Build, Doll, Limb, Vector};

pub fn build(kind: Kind) -> Build {
    let point = |at: glam::Vec3| Vector::from_array(at.to_array());
    measures(kind).map_or_else(Build::default, |sizes| Build {
        waist: sizes.waist,
        neck: point(sizes.neck),
        head: point(sizes.head),
        skull: sizes.skull,
        shoulder: point(sizes.shoulder),
        arm: sizes.arm,
        hip: point(sizes.hip),
        knee: sizes.knee,
        ankle: sizes.ankle,
        sole: sizes.sole,
        girth: sizes.girth,
    })
}

pub fn limp(doll: &Doll, blend: f32) -> Limp {
    let parts = Limb::ALL.map(|limb| {
        let pose = doll.limb_between(limb, blend);
        (pose.translation.to_array(), pose.rotation.to_array())
    });
    let (lids, mouth) = match (doll.rises(), doll.flies()) {
        (true, _) => (0.25, 1.1),
        (_, true) => (-0.5, 2.6),
        _ => (0.8, 1.5),
    };
    Limp { parts, lids, mouth }
}
