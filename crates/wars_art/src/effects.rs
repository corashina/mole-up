//! Dust, dirt, splinters, blasts and haze in one fixed-size pool, drawn in one call.

use crate::mesh::Rng;
use crate::palette::{self, Rgb};
use crate::soil::Soil;
use crate::texture::hash;
use glam::Vec3;
use std::f32::consts::TAU;
use std::ops::Range;

/// Most sprites alive at once. New bursts replace the oldest sprites.
pub const MAX_SPRITES: usize = 512;
/// So many of them are for dust and chips. The rest are for blasts and haze, so that a falling house
/// cannot push them out of the picture.
const DUST_SPRITES: usize = 256;
/// Seconds between two flashes, however much goes off. More than three in a second can harm people.
const FLASH_GAP: f32 = 0.4;

/// One sprite as the shader reads it (32 bytes): `f32x4`, `u8x4` normalised,
/// `f32x3`.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Sprite {
    /// World position and half size.
    pub center: [f32; 4],
    /// sRGB colour and opacity.
    pub color: [u8; 4],
    /// Number of its [`Shape`], turn in radians, random seed.
    pub look: [f32; 3],
}

/// What a sprite looks like. The numbers are those in [`crate::shader::SPRITE_FRAGMENT`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(u8)]
pub enum Shape {
    /// A soft puff.
    #[default]
    Dust,
    /// A hard, ragged bit.
    Chip,
    Spark,
    /// Something tiny that shines.
    Light,
    /// A puff that shines and then breaks up.
    Fire,
    /// A round puff with a clear edge, lighter on top.
    Smoke,
    Bubble,
    Star,
    /// A shock ring that faces you.
    Ring,
    /// A dusty ring that lies flat.
    GroundRing,
    Drop,
    /// A jagged line from the middle outwards.
    Bolt,
    /// A long, straight piece, like the key of a piano.
    Slab,
    /// A bowling pin with two red stripes.
    Pin,
    Petal,
    /// Bright for a moment. See [`Burst::Flash`].
    Flash,
}

/// Some sprites of one shape: a part of a blast or of haze.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Spray {
    pub shape: Shape,
    pub count: u8,
    /// The sprites take turns.
    pub colors: &'static [Rgb],
    /// The colour that they all turn into.
    pub late: Option<Rgb>,
    /// Half the width at the start and at the end, in metres.
    pub size: [f32; 2],
    /// Metres per second away from the middle, and upwards.
    pub out: f32,
    pub up: f32,
    /// Flies out along the ground instead of in all directions.
    pub flat: bool,
    /// Metres per second squared. Below 0 it rises.
    pub falls: f32,
    /// Share of the speed that the air takes in each second.
    pub drag: f32,
    /// Seconds.
    pub life: f32,
    /// Seconds until the first one shows, and from each one to the next.
    pub after: f32,
    pub apart: f32,
    /// The most that it hides, from 0 to 1.
    pub cover: f32,
}

impl Spray {
    /// One that stays where it is. Change what is different.
    pub const STILL: Self = Self {
        shape: Shape::Dust,
        count: 1,
        colors: &[palette::DUST],
        late: None,
        size: [0.2, 0.5],
        out: 0.0,
        up: 0.0,
        flat: false,
        falls: 0.0,
        drag: 0.0,
        life: 1.0,
        after: 0.0,
        apart: 0.0,
        cover: 1.0,
    };
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Burst {
    /// Soil thrown out of a hole.
    Dig(Soil),
    /// Thin stream from a ceiling: the warning before a collapse.
    Trickle,
    /// A wall or floor hitting the ground. Size is 0 to 1.
    Crash(f32),
    /// Wood or brick chips from a crack.
    Splinters(Rgb),
    /// A cut power cable.
    Sparks,
    /// Something goes off, from its middle outwards.
    Blast(&'static [Spray]),
    /// A breath of something that hangs in the air, anywhere within this many metres.
    Haze(&'static [Spray], f32),
    /// Lights up for a moment, with half its width in metres. Players can switch flashes off, so
    /// nothing may depend on one.
    Flash(Rgb, f32),
}

#[derive(Clone, Copy, Debug, Default)]
struct Particle {
    pos: Vec3,
    vel: Vec3,
    color: Rgb,
    /// The colour at the end.
    late: Rgb,
    shape: Shape,
    size: f32,
    grow: f32,
    gravity: f32,
    drag: f32,
    /// Below 0 it has not started yet.
    age: f32,
    life: f32,
    spin: f32,
    seed: f32,
    cover: f32,
}

pub struct Effects {
    /// First [`DUST_SPRITES`] for dust, then the others.
    pool: Vec<Particle>,
    /// Which one to replace next in each of the two parts.
    next: [usize; 2],
    /// Seconds since the last flash.
    dark: f32,
    rng: Rng,
    sprites: Vec<Sprite>,
    /// What always floats in the air around the eye.
    motes: Vec<Sprite>,
}

/// Pollen by day or fireflies at night.
const MOTES: u32 = 44;

impl Default for Effects {
    fn default() -> Self {
        Self {
            pool: vec![Particle::default(); MAX_SPRITES],
            next: [0, DUST_SPRITES],
            dark: FLASH_GAP,
            rng: Rng::new(7),
            sprites: Vec::with_capacity(MAX_SPRITES),
            motes: Vec::with_capacity(MOTES as usize),
        }
    }
}

impl Effects {
    /// Starts a burst at `pos`, thrown roughly along `dir`.
    pub fn burst(&mut self, what: Burst, pos: Vec3, dir: Vec3) {
        let d = dir.normalize_or(Vec3::Y);
        match what {
            Burst::Dig(soil) => {
                let c = soil.color();
                self.puffs(2, pos, d * 0.6, c.mix(palette::DUST, 0.45), 0.16, 0.5, 0.7);
                self.chips(9, pos, d * 2.2, 1.5, c, 0.035);
            }
            Burst::Trickle => {
                self.puffs(1, pos, Vec3::NEG_Y * 0.8, palette::DUST, 0.10, 0.35, 0.9);
                self.chips(
                    4,
                    pos,
                    Vec3::NEG_Y * 0.5,
                    0.25,
                    palette::SOIL_TOPSOIL,
                    0.018,
                );
            }
            Burst::Crash(size) => {
                let k = 0.4 + size.clamp(0.0, 1.0);
                self.puffs(
                    (10.0 * k) as u32,
                    pos,
                    Vec3::Y * 0.8,
                    palette::DUST,
                    0.55 * k,
                    2.4 * k,
                    1.8,
                );
                self.chips(
                    (10.0 * k) as u32,
                    pos,
                    Vec3::Y * 4.0 * k,
                    3.0 * k,
                    palette::PLASTER,
                    0.07,
                );
            }
            Burst::Splinters(c) => {
                self.puffs(1, pos, d * 0.4, palette::DUST, 0.12, 0.4, 0.6);
                self.chips(7, pos, d * 2.0, 1.2, c, 0.045);
            }
            Burst::Sparks => {
                for _ in 0..10 {
                    let vel = d * 2.0 + self.rng.jitter(2.6);
                    let p = self.particle(Shape::Spark, pos, vel, palette::PIPE_GAS, 0.09, 0.45);
                    self.add(Particle { gravity: 6.0, ..p });
                }
            }
            Burst::Blast(sprays) => sprays.iter().for_each(|s| self.spray(s, pos, 0.0)),
            Burst::Haze(sprays, reach) => sprays.iter().for_each(|s| self.spray(s, pos, reach)),
            Burst::Flash(c, size) => {
                if self.dark >= FLASH_GAP {
                    self.dark = 0.0;
                    let p = self.particle(Shape::Flash, pos, Vec3::ZERO, c, size, 0.16);
                    self.add_blast(Particle { cover: 0.75, ..p });
                }
            }
        }
    }

    /// Moves everything on by `dt` seconds.
    pub fn update(&mut self, dt: f32) {
        self.dark += dt;
        for p in self.pool.iter_mut().filter(|p| p.age < p.life) {
            p.age += dt;
            if p.age < 0.0 {
                continue;
            }
            p.vel.y -= p.gravity * dt;
            p.vel *= (1.0 - p.drag * dt).max(0.0);
            p.pos += p.vel * dt;
            p.size += p.grow * dt * (1.0 - p.age / p.life).max(0.0);
        }
    }

    /// Puts pollen, or fireflies if `night` is 1, into the air around the eye. Without `any`, the
    /// air is empty. Their places follow from the time alone, so they cost no memory between frames.
    pub fn float(&mut self, eye: Vec3, night: f32, time: f32, any: bool) {
        /// Metres around the eye that hold them all. Whoever leaves on one side enters on the other.
        const BOX: Vec3 = Vec3::new(13.0, 4.5, 13.0);
        self.motes.clear();
        for i in 0..if any { MOTES } else { 0 } {
            let [a, b, c, d] = [1, 2, 3, 4].map(|k| hash(i, k, 77));
            let firefly = d < night;
            let (speed, sway) = if firefly { (0.25, 0.7) } else { (0.12, 0.25) };
            let turn = time * (0.4 + 0.5 * a) + b * 60.0;
            let at = Vec3::new(a, b, c) * BOX
                + Vec3::new(time * speed, turn.sin() * 0.3, time * speed * (c - 0.5))
                + Vec3::new((turn * 0.7).cos(), 0.0, (turn * 0.9).sin()) * sway;
            let from_eye = (at - eye + BOX * 0.5).rem_euclid(BOX) - BOX * 0.5;
            let p = eye + from_eye;
            // Fades in at the border and stays out of the face.
            let border = 1.0 - (from_eye.abs() / (BOX * 0.5)).max_element();
            let away = from_eye.length();
            let shown = (border * 5.0).min(1.0) * ((away - 0.5) * 1.5).clamp(0.0, 1.0);
            let (color, size, strength) = if firefly {
                let blink = (time * (1.2 + a) + c * 30.0).sin() * 0.5 + 0.5;
                ([214, 255, 110], 0.075, blink * blink)
            } else {
                ([255, 240, 200], 0.016 + 0.012 * d, 0.55)
            };
            let strength = shown * strength * (p.y * 4.0).clamp(0.0, 1.0);
            if strength > 0.02 {
                self.motes.push(Sprite {
                    center: [p.x, p.y, p.z, size],
                    color: [color[0], color[1], color[2], (strength * 255.0) as u8],
                    look: [3.0, 0.0, 0.0],
                });
            }
        }
    }

    /// Instance data for this frame, farthest first so that puffs blend well.
    pub fn sprites(&mut self, eye: Vec3) -> &[Sprite] {
        self.sprites.clear();
        for p in self.pool.iter().filter(|p| (0.0..p.life).contains(&p.age)) {
            let t = p.age / p.life;
            let shown =
                p.cover * fade(p.shape, t) * clear_of_eye(p.shape, p.pos.distance(eye), p.size);
            if shown < 0.01 {
                continue;
            }
            let color = match p.shape {
                // Straight to soot it would turn grey on the way.
                Shape::Fire if t < 0.45 => p.color.mix(palette::FIRE, t / 0.45),
                Shape::Fire => palette::FIRE.mix(p.late, (t - 0.45) / 0.45),
                _ => p.color.mix(p.late, t),
            };
            let turn = match p.shape {
                // These have a top.
                Shape::Bubble | Shape::Drop | Shape::Ring | Shape::GroundRing => 0.0,
                _ => p.spin * p.age + p.seed * TAU,
            };
            self.sprites.push(Sprite {
                center: [p.pos.x, p.pos.y, p.pos.z, p.size],
                color: [color.0, color.1, color.2, (shown * 255.0) as u8],
                look: [p.shape as u8 as f32, turn, p.seed],
            });
        }
        // Dust from a hit matters more.
        let room = MAX_SPRITES - self.sprites.len();
        self.sprites.extend(self.motes.iter().take(room));
        let far =
            |s: &Sprite| Vec3::new(s.center[0], s.center[1], s.center[2]).distance_squared(eye);
        self.sprites
            .sort_unstable_by(|a, b| far(b).total_cmp(&far(a)));
        &self.sprites
    }

    #[allow(clippy::too_many_arguments)]
    fn puffs(&mut self, n: u32, pos: Vec3, vel: Vec3, c: Rgb, size: f32, grow: f32, life: f32) {
        for _ in 0..n {
            let j = self.rng.jitter(1.0);
            let c = c.shade(self.rng.range(0.9, 1.1));
            let v = vel * self.rng.range(0.5, 1.2) + j * Vec3::new(grow, grow * 0.25, grow);
            let p = self.particle(Shape::Dust, pos + j * size * 0.6, v, c, size, life);
            self.add(Particle {
                grow,
                drag: 1.6,
                spin: j.x * 0.5,
                ..p
            });
        }
    }

    fn chips(&mut self, n: u32, pos: Vec3, vel: Vec3, spread: f32, c: Rgb, size: f32) {
        for _ in 0..n {
            let v = vel * self.rng.range(0.5, 1.2) + self.rng.jitter(spread);
            let c = c.shade(self.rng.range(0.75, 1.2));
            let size = size * self.rng.range(0.5, 1.4);
            let p = self.particle(Shape::Chip, pos, v, c, size, 0.9);
            let spin = self.rng.range(-9.0, 9.0);
            self.add(Particle {
                gravity: 9.8,
                spin,
                ..p
            });
        }
    }

    /// Without `around` it flies out of one point.
    fn spray(&mut self, s: &Spray, pos: Vec3, around: f32) {
        let first = (self.rng.unit() * s.colors.len() as f32) as usize;
        // Nothing starts below the lawn, unless all of it is in a hole.
        let ground = pos.y.min(0.15);
        for i in 0..usize::from(s.count) {
            // Evenly around, and a little at random.
            let turn = (i as f32 + 0.7 * self.rng.unit()) / f32::from(s.count);
            let way = if s.flat {
                let (sin, cos) = (turn * TAU).sin_cos();
                Vec3::new(cos, 0.06, sin)
            } else {
                self.rng.jitter(1.0).normalize_or(Vec3::Y)
            };
            let size = self.rng.range(0.8, 1.2);
            let from = if around > 0.0 {
                way * Vec3::new(1.0, 0.6, 1.0) * around * self.rng.unit().sqrt()
            } else if s.out > 0.0 {
                way * s.size[0]
            } else {
                Vec3::ZERO
            };
            let from = pos + from;
            let vel = way * s.out * self.rng.range(0.65, 1.15)
                + Vec3::Y * s.up * self.rng.range(0.6, 1.2);
            let color = s.colors[(first + i) % s.colors.len()];
            let start = from.with_y(from.y.max(ground));
            let p = self.particle(s.shape, start, vel, color, s.size[0] * size, s.life);
            let spin = match s.shape {
                Shape::Fire | Shape::Smoke => self.rng.range(-0.9, 0.9),
                Shape::Bolt | Shape::Spark => 0.0,
                _ => self.rng.range(-7.0, 7.0),
            };
            self.add_blast(Particle {
                late: s.late.unwrap_or(color),
                // Growth slows down to nothing, see `update`.
                grow: 2.0 * (s.size[1] - s.size[0]) * size / p.life,
                gravity: s.falls,
                drag: s.drag,
                age: -s.after - s.apart * i as f32,
                spin,
                seed: if s.shape == Shape::Bolt { turn } else { p.seed },
                cover: s.cover,
                ..p
            });
        }
    }

    fn particle(
        &mut self,
        shape: Shape,
        pos: Vec3,
        vel: Vec3,
        c: Rgb,
        size: f32,
        life: f32,
    ) -> Particle {
        let life = life * self.rng.range(0.7, 1.2);
        Particle {
            pos,
            vel,
            color: c,
            late: c,
            shape,
            size,
            life,
            seed: self.rng.unit(),
            cover: 1.0,
            ..Default::default()
        }
    }

    fn add(&mut self, p: Particle) {
        self.put(p, 0, 0..DUST_SPRITES);
    }

    fn add_blast(&mut self, p: Particle) {
        self.put(p, 1, DUST_SPRITES..MAX_SPRITES);
    }

    /// Takes a free place in this part of the pool, or else the one that has waited longest.
    fn put(&mut self, p: Particle, part: usize, places: Range<usize>) {
        let next = self.next[part];
        let free = |i: &usize| self.pool[*i].age >= self.pool[*i].life;
        let at = (next..places.end).chain(places.start..next).find(free);
        let at = at.unwrap_or(next);
        self.pool[at] = p;
        self.next[part] = if at + 1 == places.end {
            places.start
        } else {
            at + 1
        };
    }
}

/// How much of a sprite shows at this share of its life, from 0 to 1.
fn fade(shape: Shape, t: f32) -> f32 {
    match shape {
        Shape::Dust => 0.8 * (1.0 - t) * (t * 12.0).min(1.0),
        // The shader breaks it up instead of making it thin.
        Shape::Fire => 1.0 - ((t - 0.3) / 0.7).max(0.0),
        Shape::Smoke => (t * 7.0).min(1.0) * ((1.0 - t) * 1.6).min(1.0),
        Shape::Ring | Shape::GroundRing => 1.0 - t,
        Shape::Flash => (1.0 - t) * (1.0 - t),
        _ => ((1.0 - t) * 5.0).min(1.0),
    }
}

/// How much of a sprite to show, from 0 to 1. Large puffs at the eye would hide the whole picture.
fn clear_of_eye(shape: Shape, distance: f32, size: f32) -> f32 {
    match shape {
        Shape::Dust => {
            let near = 0.5 + size * 0.5;
            ((distance - near) / 1.3).clamp(0.0, 1.0)
        }
        // Nobody sees through these, so they need more room.
        Shape::Fire | Shape::Flash => ((distance / size.max(0.3) - 1.8) / 2.0).clamp(0.0, 1.0),
        // From where they show in full, they are no higher than about half of the picture.
        Shape::Smoke | Shape::Ring | Shape::GroundRing | Shape::Bolt => {
            ((distance / size.max(0.3) - 1.2) / 1.5).clamp(0.0, 1.0)
        }
        _ => (distance * 4.0 - 0.5).clamp(0.0, 1.0),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const BANG: &[Spray] = &[
        Spray {
            shape: Shape::Star,
            count: 12,
            out: 5.0,
            ..Spray::STILL
        },
        Spray {
            shape: Shape::Smoke,
            count: 4,
            size: [0.5, 1.5],
            ..Spray::STILL
        },
    ];

    fn count(fx: &mut Effects, shape: Shape) -> usize {
        let all = fx.sprites(Vec3::X * 20.0).iter();
        all.filter(|s| s.look[0] == f32::from(shape as u8)).count()
    }

    #[test]
    fn a_falling_house_does_not_hide_a_blast() {
        let mut fx = Effects::default();
        fx.burst(Burst::Blast(BANG), Vec3::ZERO, Vec3::Y);
        for _ in 0..80 {
            fx.burst(Burst::Crash(1.0), Vec3::ZERO, Vec3::Y);
        }
        fx.update(0.1);
        assert_eq!(count(&mut fx, Shape::Star), 12);
    }

    #[test]
    fn many_blasts_flash_at_most_three_times_a_second() {
        let mut fx = Effects::default();
        let (mut flashes, mut before) = (0, 0.0);
        for _ in 0..60 {
            fx.burst(Burst::Flash(palette::EYE_WHITE, 1.0), Vec3::ZERO, Vec3::Y);
            flashes += u32::from(fx.dark < before);
            before = fx.dark;
            fx.update(1.0 / 60.0);
            assert!(count(&mut fx, Shape::Flash) <= 1);
        }
        assert!(flashes <= 3, "{flashes}");
    }

    #[test]
    fn a_blast_never_fills_the_picture() {
        for step in 1..400 {
            let distance = step as f32 * 0.02;
            for size in [0.3, 1.0, 2.0, 4.0] {
                let shown = clear_of_eye(Shape::Smoke, distance, size);
                assert!(
                    shown < 0.55 || size / distance < 0.5,
                    "{size} m at {distance} m"
                );
            }
        }
    }

    #[test]
    fn dust_at_the_eye_stays_clear() {
        let mut fx = Effects::default();
        fx.burst(Burst::Crash(1.0), Vec3::ZERO, Vec3::Y);
        fx.update(0.3);
        let cover = |fx: &mut Effects, eye| -> u32 {
            let puffs = fx.sprites(eye).iter().filter(|s| s.look[0] == 0.0);
            puffs.map(|s| u32::from(s.color[3])).sum()
        };
        let (inside, outside) = (cover(&mut fx, Vec3::Y * 0.2), cover(&mut fx, Vec3::X * 6.0));
        assert!(inside * 4 < outside, "{inside} of {outside}");
    }

    #[test]
    fn pool_never_grows_and_empties_itself() {
        let mut fx = Effects::default();
        for _ in 0..80 {
            fx.burst(Burst::Crash(1.0), Vec3::ZERO, Vec3::Y);
            fx.burst(Burst::Blast(BANG), Vec3::ZERO, Vec3::Y);
        }
        fx.update(0.01);
        assert_eq!(fx.sprites(Vec3::X * 90.0).len(), MAX_SPRITES);
        for _ in 0..400 {
            fx.update(0.02);
        }
        assert!(fx.sprites(Vec3::ZERO).is_empty());
        assert_eq!(size_of::<Sprite>(), 32);
    }
}
