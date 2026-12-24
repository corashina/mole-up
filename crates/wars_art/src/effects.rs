//! Dust, dirt, splinters and sparks in one fixed-size pool, drawn in one call.

use crate::mesh::Rng;
use crate::palette::{self, Rgb};
use crate::soil::Soil;
use crate::texture::hash;
use glam::Vec3;

/// Most sprites alive at once. New bursts replace the oldest sprites.
pub const MAX_SPRITES: usize = 256;

/// One sprite as the shader reads it (32 bytes): `f32x4`, `u8x4` normalised,
/// `f32x3`.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Sprite {
    /// World position and half size.
    pub center: [f32; 4],
    /// sRGB colour and opacity.
    pub color: [u8; 4],
    /// Shape (0 soft puff, 1 hard chip, 2 spark, 3 tiny light), spin, random seed.
    pub look: [f32; 3],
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
    /// A burning fuse. Call it about 20 times a second.
    Fuse,
    /// Water from a hose or a broken pipe.
    Splash,
}

#[derive(Clone, Copy, Debug, Default)]
struct Particle {
    pos: Vec3,
    vel: Vec3,
    color: Rgb8,
    kind: u8,
    size: f32,
    grow: f32,
    gravity: f32,
    drag: f32,
    age: f32,
    life: f32,
    spin: f32,
    seed: f32,
}

type Rgb8 = [u8; 3];

pub struct Effects {
    pool: Vec<Particle>,
    next: usize,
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
            next: 0,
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
                    let p = self.particle(2, pos, vel, palette::PIPE_GAS, 0.09, 0.45);
                    self.add(Particle { gravity: 6.0, ..p });
                }
            }
            Burst::Fuse => {
                let vel = d * 0.9 + self.rng.jitter(1.1);
                let p = self.particle(2, pos, vel, palette::PIPE_GAS, 0.035, 0.35);
                self.add(Particle { gravity: 3.0, ..p });
                if self.rng.unit() < 0.25 {
                    self.puffs(1, pos, Vec3::Y * 0.4, palette::DUST, 0.03, 0.10, 0.6);
                }
            }
            Burst::Splash => {
                for _ in 0..8 {
                    let vel = d * 3.2 + self.rng.jitter(0.8);
                    let c = palette::PIPE_WATER.mix(palette::EYE_WHITE, self.rng.range(0.1, 0.7));
                    let p = self.particle(0, pos, vel, c, 0.06, 0.8);
                    self.add(Particle {
                        gravity: 8.0,
                        grow: 0.12,
                        ..p
                    });
                }
            }
        }
    }

    /// Moves everything on by `dt` seconds.
    pub fn update(&mut self, dt: f32) {
        for p in self.pool.iter_mut().filter(|p| p.age < p.life) {
            p.age += dt;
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
        for p in self.pool.iter().filter(|p| p.age < p.life) {
            let t = p.age / p.life;
            let fade = if p.kind == 0 {
                0.8 * (1.0 - t) * (t * 12.0).min(1.0)
            } else {
                ((1.0 - t) * 5.0).min(1.0)
            };
            let fade = fade * clear_of_eye(p.kind, p.pos.distance(eye), p.size);
            if fade < 0.01 {
                continue;
            }
            self.sprites.push(Sprite {
                center: [p.pos.x, p.pos.y, p.pos.z, p.size],
                color: [p.color[0], p.color[1], p.color[2], (fade * 255.0) as u8],
                look: [p.kind as f32, p.spin * p.age + p.seed * 6.0, p.seed],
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
            let p = self.particle(0, pos + j * size * 0.6, v, c, size, life);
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
            let p = self.particle(1, pos, v, c, size, 0.9);
            let spin = self.rng.range(-9.0, 9.0);
            self.add(Particle {
                gravity: 9.8,
                spin,
                ..p
            });
        }
    }

    fn particle(
        &mut self,
        kind: u8,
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
            color: [c.0, c.1, c.2],
            kind,
            size,
            life,
            seed: self.rng.unit(),
            ..Default::default()
        }
    }

    fn add(&mut self, p: Particle) {
        self.pool[self.next] = p;
        self.next = (self.next + 1) % MAX_SPRITES;
    }
}

/// How much of a sprite to show, from 0 to 1. Large puffs at the eye would hide the whole picture.
fn clear_of_eye(kind: u8, distance: f32, size: f32) -> f32 {
    if kind == 0 {
        let near = 0.5 + size * 0.5;
        ((distance - near) / 1.3).clamp(0.0, 1.0)
    } else {
        (distance * 4.0 - 0.5).clamp(0.0, 1.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
