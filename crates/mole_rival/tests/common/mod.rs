//! A plot with two boxes for houses, 16 m apart.

use mole_core::Owner;
use mole_rival::Yard;
use mole_tools::{Kit, Tools, Vec3, Wall, World};

/// A box of the house on one side, as smallest and largest corner.
pub fn house(owner: Owner) -> (Vec3, Vec3) {
    let z = 12.0 * owner.sign();
    (Vec3::new(-5.0, 0.0, z - 4.0), Vec3::new(5.0, 6.0, z + 4.0))
}

/// From the point of view of your side to the side of `owner`.
pub fn turned(owner: Owner, p: Vec3) -> Vec3 {
    Vec3::new(p.x * owner.sign(), p.y, p.z * owner.sign())
}

pub struct Plot;

impl World for Plot {
    fn ray(&self, from: Vec3, to: Vec3) -> Option<Vec3> {
        let way = to - from;
        let mut first = f32::INFINITY;
        if from.y > 0.0 && to.y <= 0.0 {
            first = from.y / (from.y - to.y);
        }
        for owner in Owner::BOTH {
            let (min, max) = house(owner);
            let (mut enter, mut leave) = (0.0_f32, 1.0_f32);
            for i in 0..3 {
                let pair = [min[i], max[i]].map(|edge| (edge - from[i]) / way[i]);
                enter = enter.max(pair[0].min(pair[1]));
                leave = leave.min(pair[0].max(pair[1]));
            }
            if enter <= leave {
                first = first.min(enter);
            }
        }
        (first <= 1.0).then(|| from + way * first)
    }

    fn corner(&self, side: Owner, near: Vec3) -> Option<Vec3> {
        let (min, max) = house(side);
        let middle = min.midpoint(max);
        let pick = |i: usize| if near[i] < middle[i] { min[i] } else { max[i] };
        Some(Vec3::new(pick(0), 0.0, pick(2)))
    }

    /// The front of a house is all wood.
    fn wood(&self, side: Owner, near: Vec3) -> Option<Wall> {
        let (min, max) = house(side);
        let front = if side == Owner::You { min.z } else { max.z };
        Some(Wall {
            at: Vec3::new(near.x.clamp(min.x, max.x), 1.0, front),
            out: Vec3::Z * -side.sign(),
        })
    }
}

pub fn yard(owner: Owner) -> Yard {
    let z = if owner == Owner::You {
        [0.5, 20.0]
    } else {
        [-20.0, -0.5]
    };
    Yard {
        ground: (Vec3::new(-12.0, 0.0, z[0]), Vec3::new(12.0, 0.0, z[1])),
        walls: vec![house(owner)],
        start: turned(owner, Vec3::new(0.0, 0.0, 4.0)),
    }
}

fn yards() -> [mole_tools::Yard; 2] {
    Owner::BOTH.map(|owner| mole_tools::Yard {
        catapult: turned(owner, Vec3::new(-3.0, 0.0, 4.0)),
        planks: turned(owner, Vec3::new(8.0, 0.0, 6.0)),
        ..mole_tools::Yard::new(owner)
    })
}

#[allow(dead_code)]
pub fn tools(seed: u32) -> Tools {
    Tools::new(yards(), seed)
}

/// The same for both sides.
#[allow(dead_code)]
pub fn tools_with(seed: u32, kit: Kit) -> Tools {
    tools_with_kits(seed, [kit, kit])
}

#[allow(dead_code)]
pub fn tools_with_kits(seed: u32, kits: [Kit; 2]) -> Tools {
    Tools::with_kits(yards(), kits, seed)
}
