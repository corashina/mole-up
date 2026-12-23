//! The little maths the neighbour needs, so the crate stays free of any engine.

use std::ops::{Add, Mul, Sub};

/// A point or direction in metres. `y` is up and the lawn is at `y = 0`.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Vec3 {
    pub x: f32,
    pub y: f32,
    pub z: f32,
}

impl Vec3 {
    pub const ZERO: Self = Self::new(0.0, 0.0, 0.0);

    pub const fn new(x: f32, y: f32, z: f32) -> Self {
        Self { x, y, z }
    }

    pub fn length(self) -> f32 {
        (self.x * self.x + self.y * self.y + self.z * self.z).sqrt()
    }

    pub fn distance(self, other: Self) -> f32 {
        (self - other).length()
    }

    /// The same point moved onto the lawn.
    pub fn on_ground(self) -> Self {
        Self::new(self.x, 0.0, self.z)
    }

    /// Distance seen from above, ignoring depth.
    pub fn ground_distance(self, other: Self) -> f32 {
        self.on_ground().distance(other.on_ground())
    }

    /// Metres below the lawn, or 0 above it.
    pub fn depth(self) -> f32 {
        (-self.y).max(0.0)
    }

    /// Unit direction, or zero when the vector is too short to have one.
    pub fn normalized(self) -> Self {
        let length = self.length();
        if length < 1e-5 {
            Self::ZERO
        } else {
            self * (1.0 / length)
        }
    }

    pub fn dot(self, other: Self) -> f32 {
        self.x * other.x + self.y * other.y + self.z * other.z
    }

    pub fn is_finite(self) -> bool {
        self.x.is_finite() && self.y.is_finite() && self.z.is_finite()
    }

    pub fn lerp(self, other: Self, t: f32) -> Self {
        self + (other - self) * t
    }
}

impl Add for Vec3 {
    type Output = Self;
    fn add(self, o: Self) -> Self {
        Self::new(self.x + o.x, self.y + o.y, self.z + o.z)
    }
}

impl Sub for Vec3 {
    type Output = Self;
    fn sub(self, o: Self) -> Self {
        Self::new(self.x - o.x, self.y - o.y, self.z - o.z)
    }
}

impl Mul<f32> for Vec3 {
    type Output = Self;
    fn mul(self, s: f32) -> Self {
        Self::new(self.x * s, self.y * s, self.z * s)
    }
}

impl From<[f32; 3]> for Vec3 {
    fn from([x, y, z]: [f32; 3]) -> Self {
        Self::new(x, y, z)
    }
}

impl From<Vec3> for [f32; 3] {
    fn from(v: Vec3) -> Self {
        [v.x, v.y, v.z]
    }
}

/// Small seeded generator (SplitMix64), so a run can be replayed exactly.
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
        center + Vec3::new(angle.cos() * r, 0.0, angle.sin() * r)
    }
}
