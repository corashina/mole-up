//! The little maths that the neighbour needs besides `glam`.

use wars_tools::Vec3;

/// Points as seen from above.
pub(crate) trait Ground {
    /// The same point moved onto the lawn.
    fn on_ground(self) -> Self;
    /// Distance seen from above, ignoring height.
    fn ground_distance(self, other: Self) -> f32;
}

impl Ground for Vec3 {
    fn on_ground(self) -> Self {
        self.with_y(0.0)
    }

    fn ground_distance(self, other: Self) -> f32 {
        self.on_ground().distance(other.on_ground())
    }
}

/// Small seeded generator (SplitMix64), so a fight can be repeated exactly.
#[derive(Clone, Debug)]
pub(crate) struct Rng(u64);

impl Rng {
    pub fn new(seed: u64) -> Self {
        Self(seed)
    }

    /// Uniform in `0.0..1.0`.
    pub fn unit(&mut self) -> f32 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        ((z ^ (z >> 31)) >> 40) as f32 / (1u32 << 24) as f32
    }

    /// A random point on the ground within `radius` of `center`.
    pub fn near(&mut self, center: Vec3, radius: f32) -> Vec3 {
        let angle = self.unit() * std::f32::consts::TAU;
        let r = radius * self.unit().sqrt();
        let (sin, cos) = libm::sincosf(angle);
        center + Vec3::new(cos * r, 0.0, sin * r)
    }
}
