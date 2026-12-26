//! What goes on sounding after a weapon went off: acid that eats a wall, and gas that hangs in the
//! air. Pollen, foam, embers and smoke are only seen.

use wars_audio::Sound;
use wars_core::Owner;
use wars_tools::{Cloud, CloudKind};

use super::{Cx, Hum, Used};

/// Each side has one sound of each kind, at the cloud that is closest to the player. A jet of acid
/// leaves many, and they would only add up to noise.
pub fn hums(used: &mut Used, owner: Owner, cx: &Cx) {
    let ear = cx.sim.person().eye();
    let far = |cloud: &Cloud| cloud.at.distance_squared(ear);
    for (kind, hum, pitch) in [
        (CloudKind::Acid, Hum::Acid, 1.0),
        // The same fizz is a leaking pipe when it is played slowly.
        (CloudKind::Stink, Hum::Gas, 0.55),
    ] {
        let here = |cloud: &&Cloud| cloud.kind == kind && Owner::of_side(cloud.at.z) == owner;
        let all = cx.tools.clouds().iter().filter(here);
        if let Some(cloud) = all.min_by(|a, b| far(a).total_cmp(&far(b))) {
            used.run(hum, owner, Sound::AcidFizzes, cloud.at, pitch);
        }
    }
}
