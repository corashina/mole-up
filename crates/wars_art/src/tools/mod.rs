//! Things that two neighbours throw, build and carry. All of them look as if somebody made them
//! in a hurry from what lay about at home.
//!
//! The front is -Z. Things that stand have their origin on the ground, and things that fly have it
//! in their middle.

pub mod arms;
pub mod calls;
pub mod catapult;
pub mod cyclone;
pub mod drops;
pub mod garden;
pub mod guard;
pub mod hands;
pub mod house;
pub mod phone;
pub mod plane;
pub mod repair;
pub mod rock;
pub mod storm;
pub mod support;
pub mod toys;

use crate::mesh::{Grain, Material, Mesh, Surface};
use crate::palette::Rgb;
use glam::{Mat4, Quat, Vec3};
use std::f32::consts::{FRAC_PI_2, TAU};

const fn v(x: f32, y: f32, z: f32) -> Vec3 {
    Vec3::new(x, y, z)
}

fn shiny(c: Rgb) -> Surface {
    Surface::new(c, Material::Shiny)
}

fn cloth(c: Rgb) -> Surface {
    Surface::new(c, Material::Cloth)
}

fn wood(c: Rgb, grain: Grain) -> Surface {
    Surface::wood(c, grain)
}

/// Turns by `turn` about a point.
fn about(point: Vec3, turn: Quat) -> Mat4 {
    Mat4::from_translation(point) * Mat4::from_quat(turn) * Mat4::from_translation(-point)
}

/// Spins a profile around the X axis: `(radius, x)` points from left to right.
#[inline(never)]
fn spool(m: &mut Mesh, at: Vec3, profile: &[(f32, f32)], segs: u32, s: Surface) {
    let mut part = Mesh::new();
    part.lathe(Vec3::ZERO, profile, segs, s);
    let turn = Quat::from_rotation_z(-FRAC_PI_2);
    m.append_at(&part, glam::Affine3A::from_rotation_translation(turn, at));
}

/// A spoked wheel with a tyre, turning about X.
#[inline(never)]
fn wheel(m: &mut Mesh, at: Vec3, r: f32, rim: Rgb, joint: u8) {
    let tyre = Surface::paint(crate::palette::CABLE_BLACK).joint(joint);
    let w = r * 0.22;
    let ring = [
        (r * 0.78, -w * 0.8),
        (r * 0.95, -w),
        (r, -w * 0.4),
        (r, w * 0.4),
        (r * 0.95, w),
        (r * 0.78, w * 0.8),
        (r * 0.78, -w * 0.8),
    ];
    spool(m, at, &ring, 14, tyre);
    let metal = shiny(rim).joint(joint);
    let hub = [
        (0.0, -w * 1.3),
        (r * 0.2, -w * 1.1),
        (r * 0.2, w * 1.1),
        (0.0, w * 1.3),
    ];
    spool(m, at, &hub, 8, metal);
    for i in 0..5 {
        let (s, c) = (i as f32 * TAU / 5.0).sin_cos();
        let out = v(0.0, c, s);
        m.beam(
            at + out * r * 0.12,
            at + out * r * 0.82,
            (w * 0.9, r * 0.16),
            0.8,
            r * 0.03,
            metal,
        );
    }
}

/// A fat square nail head that looks along `out`, for 10 triangles.
fn nail(m: &mut Mesh, at: Vec3, out: Vec3) {
    let (x, out, z) = crate::mesh::frame(out);
    let s = shiny(crate::palette::METAL);
    let ring = |r: f32, up: f32| {
        [(-1.0, 1.0), (1.0, 1.0), (1.0, -1.0), (-1.0, -1.0)]
            .map(|(a, b)| at + x * (a * r) + z * (b * r) + out * up)
    };
    let (low, high) = (ring(0.017, -0.002), ring(0.011, 0.009));
    m.panel(high, s);
    for i in 0..4 {
        let k = (i + 1) % 4;
        m.panel([low[i], low[k], high[k], high[i]], s);
    }
}

#[cfg(test)]
mod tests {
    use super::support::Roast;
    use super::*;
    use wars_core::StormKind;

    /// Everything here is on screen together with two houses, two gardens and two people.
    #[test]
    fn models_stay_small() {
        let all = [
            ("rock", rock::build(1), 200),
            ("stone", rock::boulder(), 400),
            ("catapult", catapult::build(), 3_800),
            ("plane", plane::build(), 5_400),
            ("piano", drops::piano(), 2_200),
            ("bathtub", drops::bathtub(), 2_400),
            ("left hand", hands::build(0), 3_250),
            ("right hand", hands::build(1), 3_250),
            ("phone", phone::build(), 900),
            ("plank", repair::plank(), 200),
            ("patch", repair::patch(1.2, 1.0, 1), 900),
            ("support", repair::support(), 900),
            ("pile", repair::pile(), 900),
            ("hammer", repair::hammer(), 300),
            ("cannon", arms::cannon(), 1_000),
            ("cannon barrel", arms::cannon_barrel(), 950),
            ("potato", arms::potato(), 90),
            ("laser", arms::laser(), 700),
            ("laser head", arms::laser_head(), 750),
            ("beam", arms::beam(), 20),
            ("beam line", arms::beam_line(), 20),
            ("glare", arms::glare(), 100),
            ("mattress", arms::mattress(), 500),
            ("torn mattress", arms::mattress_torn(), 650),
            ("mirror", arms::mirror(), 450),
            ("broken mirror", arms::mirror_broken(), 450),
            ("water truck", calls::water_truck(), 2_500),
            ("water", calls::water(), 200),
            ("crane", calls::crane(), 2_500),
            ("crane arm", calls::crane_arm(), 500),
            ("cable", calls::cable(), 30),
            ("wrecking ball", calls::wrecking_ball(), 600),
            ("courier", calls::courier(), 2_300),
            ("gnome", garden::gnome(), 900),
            ("shard", garden::shard(), 150),
            ("bowling ball", garden::bowling_ball(), 350),
            ("flower pot", garden::flower_pot(), 700),
            ("frying pan", garden::frying_pan(), 500),
            ("slingshot", garden::slingshot(), 1_100),
            ("band", garden::band(), 30),
            ("firework box", garden::firework_box(), 1_500),
            ("rocket", garden::rocket(), 250),
            ("lawnmower", garden::lawnmower(), 2_200),
            ("jet", garden::jet(), 200),
            ("puddle", garden::splash(), 350),
            ("nozzle", garden::nozzle(), 700),
            ("leaf blower", garden::leaf_blower(), 900),
            ("gust", garden::gust(), 60),
            ("tennis ball", house::tennis_ball(), 150),
            ("tennis machine", house::tennis_machine(), 1_500),
            ("tennis barrel", house::tennis_barrel(), 750),
            ("vacuum", house::vacuum(), 1_400),
            ("washer", house::washer(), 1_600),
            ("magnet", house::magnet(), 1_900),
            ("trampoline", toys::trampoline(), 1_000),
            ("spring", toys::spring(), 600),
            ("paint", toys::paint(), 480),
            ("balloon", toys::balloon(), 300),
            ("butterfly net", guard::net(), 900),
            ("caught bees", guard::caught_bees(), 900),
            ("rug", guard::rug(), 400),
            ("rolled rug", guard::rug_rolled(), 550),
            ("cord", guard::cord(), 60),
            ("cardboard house", guard::cardboard_house(), 800),
            ("torn cardboard", guard::cardboard_torn(), 1_100),
            ("folded cardboard", guard::cardboard_folded(), 350),
            ("grill", support::grill(), 700),
            ("folded grill", support::grill_folded(), 700),
            ("pale sausages", support::sausages(Roast::Pale), 400),
            ("golden sausages", support::sausages(Roast::Golden), 400),
            ("black sausages", support::sausages(Roast::Black), 400),
            ("toy car", support::toy_car(), 700),
            ("remote control", support::remote_control(), 300),
            ("party speaker", support::party_speaker(), 700),
            ("tornado", storm::build(StormKind::Tornado), 1_450),
            ("thundercloud", storm::build(StormKind::Thunder), 1_450),
            ("hail cloud", storm::build(StormKind::Hail), 1_450),
            ("cyclone", storm::build(StormKind::Cyclone), 1_450),
            ("hailstone", storm::hailstone(), 100),
        ];
        for (name, mesh, most) in all {
            let n = mesh.triangle_count();
            println!("{name}: {n}");
            assert!(n <= most, "{name} has {n} triangles");
            for t in mesh.indices.chunks(3) {
                let [a, b, c] = [t[0], t[1], t[2]].map(|i| mesh.vertices[i as usize]);
                let out = (b.position() - a.position()).cross(c.position() - a.position());
                let normal = a.normal_vec() + b.normal_vec() + c.normal_vec();
                assert!(
                    out.dot(normal) >= -1e-5,
                    "{name} has a face that looks inwards at {}",
                    a.position()
                );
            }
        }
    }
}
