//! Skies with clouds that have depth.
//!
//! Walking through a cloud for each pixel of each frame would cost far too much. So the renderer
//! paints the clouds into a picture of the whole sky, a small part in each frame, and the sky shader
//! only reads it. What has to stay sharp, such as the sun and the stars, is drawn in each frame.
//!
//! A [`Sky`] also holds the light that it gives to the garden.

mod noise;
mod skies;

use glam::Vec3;

pub use noise::{Billows, SIZE as NOISE};
pub use skies::{BEACH, MANSION, SHED};

use crate::palette::Rgb;
use crate::shader::{GRADE, Mood};

/// The clouds of the first moment, of the first seconds, and all later ones: width and height,
/// which are the same. They show the sky as a disc, see [`PLACE`].
pub const PICTURES: [u32; 3] = [160, 640, 1280];

/// A colour and its strength.
pub type Light = (Rgb, f32);

/// Colours without clouds.
#[derive(Clone, Copy, Debug)]
pub struct Air {
    pub top: Rgb,
    pub middle: Rgb,
    /// Low down, away from the sun and towards it.
    pub away: Rgb,
    pub toward: Rgb,
    /// How high the middle begins, and from where on the top mixes in. 1 is straight up.
    pub heights: [f32; 2],
    /// Light around the sun, and how tight it is.
    pub glow: (Rgb, f32, f32),
}

/// The sun or the moon.
#[derive(Clone, Copy, Debug)]
pub struct Disc {
    /// Degrees to the right of the line to the neighbour's house, and above the ground.
    pub at: [f32; 2],
    pub color: Light,
    /// Half its size, in degrees.
    pub radius: f32,
    pub moon: bool,
}

/// The light that a sky gives to houses and gardens.
#[derive(Clone, Copy, Debug)]
pub struct Daylight {
    /// Where it comes from, as [`Disc::at`]. A low sun would throw shadows over the whole plot, so
    /// it may stand higher than the disc.
    pub from: [f32; 2],
    pub sun: Light,
    pub sky: Light,
    pub ground: Light,
    /// Thickness of the haze per metre.
    pub haze: f32,
    /// 1 at night. Then there are fireflies and not pollen.
    pub dark: f32,
}

/// A large cloud of its own, or a gap.
#[derive(Clone, Copy, Debug)]
pub struct Heap {
    /// Degrees to the right of the line to the neighbour's house, and kilometres from the player.
    pub at: [f32; 2],
    /// Kilometres.
    pub radius: f32,
    /// In thicknesses of the layer. Below 0 it is a gap.
    pub height: f32,
}

/// The layer of thick clouds. Lengths are in kilometres.
#[derive(Clone, Copy, Debug)]
pub struct Clouds {
    /// Where their light comes from, as [`Disc::at`]. Below 0 it lights their bellies.
    pub from: [f32; 2],
    pub light: Light,
    /// How much of it shines through their edges.
    pub silver: f32,
    /// Light from the sky on their tops and on their bellies.
    pub tops: Light,
    pub bellies: Light,
    /// Height of the bellies, and thickness of the layer.
    pub base: f32,
    pub thickness: f32,
    /// How much of the sky they cover, from 0 to 1, and the size of one of them.
    pub cover: f32,
    pub size: f32,
    /// Depth of their large and small billows, in thicknesses.
    pub billows: [f32; 2],
    pub density: f32,
    /// After so many kilometres they melt into the haze.
    pub clear: f32,
    pub heaps: [Heap; 4],
    /// Metres per second, along x and z.
    pub wind: [f32; 2],
}

/// Thin streaks high above the clouds.
#[derive(Clone, Copy, Debug)]
pub struct Veil {
    /// From 0 to 1.
    pub much: f32,
    /// Height and length of the streaks in kilometres.
    pub height: f32,
    pub length: f32,
    /// Radians.
    pub turn: f32,
}

#[derive(Clone, Copy, Debug)]
pub struct Sky {
    pub air: Air,
    pub disc: Disc,
    pub daylight: Daylight,
    pub clouds: Clouds,
    pub veil: Veil,
    /// Stars and the Milky Way, from 0 to 1.
    pub stars: f32,
    pub milky_way: f32,
}

/// Names and values for [`crate::sky`]'s shaders, for `Program::set`.
pub type Uniforms = Vec<(&'static str, Vec<f32>)>;

/// The direction that is so many degrees to the right of the line to the neighbour and above the
/// ground.
fn direction([right, up]: [f32; 2]) -> Vec3 {
    let ((s, c), (high, wide)) = (right.to_radians().sin_cos(), up.to_radians().sin_cos());
    Vec3::new(s * wide, high, -c * wide)
}

fn four([r, g, b]: [f32; 3], w: f32) -> [f32; 4] {
    [r, g, b, w]
}

fn strong((color, strength): Light) -> [f32; 3] {
    color.linear().map(|c| c * strength)
}

impl Sky {
    /// The light for everything on the ground.
    #[must_use]
    pub fn mood(&self) -> Mood {
        let d = &self.daylight;
        let haze = (self.air.away.mix(self.air.middle, 0.12), d.haze);
        Mood::of(direction(d.from), d.sun, d.sky, d.ground, haze)
    }

    /// Where one sees the sun or the moon.
    #[must_use]
    pub fn sun_at(&self) -> Vec3 {
        direction(self.disc.at)
    }

    /// What both shaders need.
    fn common(&self) -> Uniforms {
        let a = &self.air;
        let (glow, strength, tight) = a.glow;
        let tints = [
            four(a.top.linear(), a.heights[1]),
            four(a.middle.linear(), a.heights[0]),
            four(a.away.linear(), 0.0),
            four(a.toward.linear(), 0.0),
        ];
        vec![
            ("u_tints", tints.concat()),
            ("u_glow", four(strong((glow, strength)), tight).into()),
            ("u_sun_at", self.sun_at().to_array().into()),
        ]
    }

    /// For [`paint_fragment`]: a picture of this size with the clouds as they are after some
    /// seconds.
    #[must_use]
    pub fn paint(&self, size: u32, seconds: f32) -> Uniforms {
        let (c, v) = (&self.clouds, &self.veil);
        let carried = c.wind.map(|w| w * seconds / 1000.0);
        let heaps = c.heaps.map(|heap| {
            let at = direction([heap.at[0], 0.0]) * heap.at[1];
            [at.x, at.z, heap.radius, heap.height]
        });
        let mut all = self.common();
        all.extend([
            (
                "u_frame",
                vec![1.0 / size as f32, 1.0 / size as f32, carried[0], carried[1]],
            ),
            ("u_grown", vec![seconds * GROWS / 1000.0, 0.0, 0.0, 0.0]),
            ("u_light", four(strong(c.light), c.silver).into()),
            ("u_from", direction(c.from).to_array().into()),
            ("u_top", four(strong(c.tops), 0.0).into()),
            ("u_belly", four(strong(c.bellies), 0.0).into()),
            ("u_deck", vec![c.base, c.thickness, c.cover, c.size]),
            (
                "u_form",
                vec![c.billows[0], c.billows[1], c.density, c.clear],
            ),
            ("u_heaps", heaps.concat()),
            ("u_veil", vec![v.much, v.height, v.length, v.turn]),
        ]);
        all
    }

    /// For [`sky_fragment`]. The two pictures are so many seconds old, and `later` tells how far
    /// the second one has taken over.
    #[must_use]
    pub fn draw(&self, ages: [f32; 2], later: f32, clock: f32) -> Uniforms {
        let c = &self.clouds;
        // The wind has carried the middle of the layer so far, against its height.
        let height = (c.base + 0.5 * c.thickness) * 1000.0;
        let drift = ages.map(|age| c.wind.map(|w| w * age / height));
        let disc = &self.disc;
        let round = disc.radius.to_radians().cos();
        let (falls, star, way) = if self.stars > 0.5 {
            shooting_star(clock)
        } else {
            (0.0, Vec3::X, Vec3::Y)
        };
        let mut all = self.common();
        all.extend([
            ("u_drift", drift.concat()),
            ("u_now", vec![later, clock, self.stars, self.milky_way]),
            ("u_disc", four(strong(disc.color), round).into()),
            ("u_moon", vec![f32::from(disc.moon), falls, 0.0, 0.0]),
            ("u_star", star.to_array().into()),
            ("u_falls", way.to_array().into()),
        ]);
        all
    }

    /// Haze towards the sun, and the direction of the sun along the ground: `u_toward` and
    /// `u_sunside` of the solid shader.
    #[must_use]
    pub fn haze(&self) -> [[f32; 4]; 2] {
        let toward = self.air.toward.mix(self.air.middle, 0.12).linear();
        let side = self.sun_at().with_y(0.0).normalize_or(Vec3::X);
        [four(toward, 1.0), [side.x, side.z, 0.0, 0.0]]
    }
}

/// Seconds from one shooting star to the next, and how long one can see it.
const WAITS: f32 = 41.0;
const FALLS: f32 = 1.1;

/// How far a shooting star has come, where it began and the way that it goes. Each begins somewhere
/// else, high above the neighbour's house or beside it.
fn shooting_star(clock: f32) -> (f32, Vec3, Vec3) {
    let number = (clock / WAITS).floor();
    let own = |k: f32| (number * k + 0.3).fract();
    let star = direction([-60.0 + 75.0 * own(0.618), 38.0 + 22.0 * own(0.414)]);
    let to = direction([-60.0 + 75.0 * own(0.618) - 40.0, 14.0]);
    let falls = (clock - number * WAITS - 0.6 * WAITS) / FALLS;
    (falls.clamp(0.0, 1.0), star, (to - star).normalize())
}

/// Clouds change their shape as if new air rose through them at this speed, in metres per second.
const GROWS: f32 = 2.5;

/// Finds the place of a direction in the picture of the sky.
pub const PLACE: &str = include_str!("place.glsl");

fn with_common(source: &str) -> String {
    source
        .replace("//COMMON", include_str!("common.glsl"))
        .replace("//PLACE", PLACE)
        .replace("//GRADE", GRADE)
}

/// Paints clouds. The vertex shader is [`crate::finish::VERTEX`].
#[must_use]
pub fn paint_fragment() -> String {
    with_common(include_str!("clouds.glsl"))
}

/// Draws the sky. The vertex shader is [`crate::shader::SKY_VERTEX`].
#[must_use]
pub fn sky_fragment() -> String {
    with_common(include_str!("sky.glsl"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_light_comes_from_the_side_of_the_sun() {
        for sky in [&SHED, &BEACH, &MANSION] {
            let (light, sun) = (sky.mood().sun_dir, sky.sun_at());
            let flat = |v: Vec3| v.with_y(0.0).normalize();
            assert!(flat(light).dot(flat(sun)) > 0.99, "{sky:?}");
            let up = light.y.asin().to_degrees();
            assert!((24.9..60.0).contains(&up), "{up}");
        }
    }
}
