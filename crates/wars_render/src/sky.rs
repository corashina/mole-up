//! Paints the clouds of a sky into pictures, a part in each frame. [`wars_art::sky`] has the
//! shaders and tells why.
#![expect(unsafe_code, reason = "every WebGL call in glow is unsafe")]

use std::f32::consts::FRAC_PI_4;

use glam::Mat4;
use glow::HasContext;
use wars_art::sky::{self, Billows, NOISE, PICTURES, Sky};

use crate::gl::{Pending, Program};

/// Texture slots for the two pictures that the sky shows, and for what clouds are made of.
/// Nothing else uses them.
pub const BEFORE: u32 = 9;
pub const AFTER: u32 = 10;
const BILLOWS: u32 = 11;

/// The last pictures are painted in tiles of this size, one in each frame.
const TILE: (u32, u32) = (64, 8);
/// The first of them has larger ones, so that the sky is sharp after some ten seconds, and so has
/// the one of the first seconds.
const SOON_TILE: (u32, u32) = (128, 16);
const FIRST_TILE: (u32, u32) = (128, 32);
/// While one of the last pictures is painted, the clouds move on by at most so many seconds. On a slow
/// PC that takes longer, so there they drift more slowly. A picture that is older than this no
/// longer fits the next one.
const DRIFTS: f32 = 45.0;
/// How much of the time that is left goes into them on a PC that has little.
const UNHURRIED: f32 = 0.35;
/// Seconds in which a sharper picture takes over from the first ones.
const SHARPENS: f32 = 3.0;

/// The clouds as they were at one time.
struct Picture {
    size: u32,
    texture: glow::Texture,
    target: glow::Framebuffer,
    /// The place of the clouds in it, as [`Shown::wind`].
    when: f32,
}

impl Picture {
    fn new(gl: &glow::Context, size: u32) -> Result<Self, String> {
        // SAFETY: the context is alive.
        unsafe {
            use glow::*;
            let texture = gl.create_texture()?;
            gl.active_texture(TEXTURE0 + BEFORE);
            gl.bind_texture(TEXTURE_2D, Some(texture));
            gl.tex_storage_2d(TEXTURE_2D, 1, RGBA8, size as i32, size as i32);
            gl.tex_parameter_i32(TEXTURE_2D, TEXTURE_MIN_FILTER, LINEAR as i32);
            let target = gl.create_framebuffer()?;
            gl.bind_framebuffer(FRAMEBUFFER, Some(target));
            let color = Some(texture);
            gl.framebuffer_texture_2d(FRAMEBUFFER, COLOR_ATTACHMENT0, TEXTURE_2D, color, 0);
            gl.bind_framebuffer(FRAMEBUFFER, None);
            Ok(Self {
                size,
                texture,
                target,
                when: 0.0,
            })
        }
    }

    /// Where the sky begins and ends in a row of tiles.
    fn row(&self, y: u32, high: u32) -> (u32, u32) {
        // The sky is a disc, with a small rim for the filter.
        let middle = self.size as f32 / 2.0;
        let off = (middle - (y + high) as f32).max(y as f32 - middle).max(0.0);
        let half = ((middle + 2.0).powi(2) - off * off).max(1.0).sqrt();
        let first = (middle - half).max(0.0) as u32;
        (first, ((middle + half).ceil() as u32).min(self.size))
    }

    fn free(self, gl: &glow::Context) {
        // SAFETY: both came from this context.
        unsafe {
            gl.delete_framebuffer(self.target);
            gl.delete_texture(self.texture);
        }
    }
}

struct Programs {
    paint: Program,
    draw: Program,
}

/// The pictures of one sky.
struct Shown {
    sky: Sky,
    /// Seconds since the sky appeared, and those that the wind has carried the clouds.
    clock: f32,
    wind: f32,
    before: Picture,
    /// None as long as there is only one.
    after: Option<Picture>,
    /// The next one, and where its next tile begins.
    next: Picture,
    tile: (u32, u32),
    /// How far `after` has taken over, and what that waits for: the next picture, or some seconds.
    later: f32,
    hurries: bool,
}

pub struct Painter {
    programs: Option<Programs>,
    billows: Billows,
    noise: glow::Texture,
    /// Whether all of `noise` is there.
    mixed: bool,
    wanted: Option<Sky>,
    shown: Option<Shown>,
}

impl Painter {
    /// # Errors
    /// If the graphics card is out of memory.
    pub fn new(gl: &glow::Context) -> Result<Self, String> {
        let n = NOISE as i32;
        // SAFETY: the context is alive.
        let noise = unsafe {
            use glow::*;
            let noise = gl.create_texture()?;
            gl.active_texture(TEXTURE0 + BILLOWS);
            gl.bind_texture(TEXTURE_3D, Some(noise));
            gl.tex_storage_3d(TEXTURE_3D, n.ilog2() as i32 + 1, RG8, n, n, n);
            gl.tex_parameter_i32(TEXTURE_3D, TEXTURE_MIN_FILTER, LINEAR_MIPMAP_LINEAR as i32);
            noise
        };
        Ok(Self {
            programs: None,
            billows: Billows::default(),
            noise,
            mixed: false,
            wanted: None,
            shown: None,
        })
    }

    /// Starts to compile what [`Self::compiled`] needs, in that order.
    pub fn start(gl: &glow::Context) -> Result<[Pending; 2], String> {
        Ok([
            Program::start(gl, wars_art::finish::VERTEX, &sky::paint_fragment())?,
            Program::start(gl, wars_art::shader::SKY_VERTEX, &sky::sky_fragment())?,
        ])
    }

    pub fn compiled(&mut self, [paint, draw]: [Program; 2]) {
        self.programs = Some(Programs { paint, draw });
    }

    /// From now on this is the sky.
    pub fn choose(&mut self, gl: &glow::Context, sky: Sky) {
        if let Some(shown) = self.shown.take() {
            shown.before.free(gl);
            shown.next.free(gl);
            if let Some(after) = shown.after {
                after.free(gl);
            }
        }
        self.wanted = Some(sky);
    }

    /// Whether the sky has its clouds.
    pub fn ready(&self) -> bool {
        self.shown.is_some() || self.wanted.is_none()
    }

    /// Lets time pass and paints the next part. `share` is how much of a tile there is time for,
    /// from 0 to 1. Returns the number of draw calls.
    ///
    /// # Errors
    /// If the graphics card is out of memory.
    pub fn work(
        &mut self,
        gl: &glow::Context,
        empty: glow::VertexArray,
        seconds: f32,
        share: f32,
    ) -> Result<u32, String> {
        if !self.mixed {
            self.mixed = !self.mix(gl);
            return Ok(0);
        }
        let (Some(programs), Some(sky)) = (&self.programs, self.wanted) else {
            return Ok(0);
        };
        let paint = |picture: &Picture, [x, y, w, h]: [u32; 4]| {
            programs.paint.bind(gl, &[("u_noise", BILLOWS as i32)]);
            for (name, values) in sky.paint(picture.size, picture.when) {
                programs.paint.set(gl, name, &values);
            }
            // SAFETY: the target came from this context, and the vertex shader needs no buffers.
            unsafe {
                gl.bind_framebuffer(glow::FRAMEBUFFER, Some(picture.target));
                gl.viewport(0, 0, picture.size as i32, picture.size as i32);
                gl.disable(glow::DEPTH_TEST);
                gl.disable(glow::CULL_FACE);
                gl.disable(glow::BLEND);
                gl.enable(glow::SCISSOR_TEST);
                gl.scissor(x as i32, y as i32, w as i32, h as i32);
                gl.bind_vertex_array(Some(empty));
                gl.draw_arrays(glow::TRIANGLES, 0, 3);
                gl.disable(glow::SCISSOR_TEST);
                gl.bind_framebuffer(glow::FRAMEBUFFER, None);
            }
        };
        let Some(shown) = &mut self.shown else {
            let first = Picture::new(gl, PICTURES[0])?;
            paint(&first, [0, 0, first.size, first.size]);
            self.shown = Some(Shown {
                sky,
                clock: 0.0,
                wind: 0.0,
                before: first,
                after: None,
                next: Picture::new(gl, PICTURES[1])?,
                tile: (0, 0),
                later: 0.0,
                hurries: true,
            });
            return Ok(1);
        };
        shown.clock += seconds;
        let next = &shown.next;
        let last = next.size == PICTURES[2];
        // At a low level a tile gets narrower and never less high, so that the tiles stay in rows.
        let (wide, high) = if last {
            let first = shown.before.size == PICTURES[0];
            let ((wide, high), share) = match first {
                true => (SOON_TILE, share),
                false if share < 1.0 => (TILE, share * UNHURRIED),
                false => (TILE, share),
            };
            (((wide as f32 * share) as u32).max(8), high)
        } else {
            FIRST_TILE
        };
        let (x, y) = shown.tile;
        let (first, end) = next.row(y, high);
        let x = x.max(first);
        let wide = wide.min(end - x);
        paint(next, [x, y, wide, high]);
        let part = (wide * high) as f32 / (FRAC_PI_4 * (next.size * next.size) as f32);
        shown.wind += seconds.min(DRIFTS * part);
        shown.tile = if x + wide < end {
            (x + wide, y)
        } else {
            (0, y + high)
        };
        let done = (x + wide - first) as f32 / (end - first) as f32;
        shown.later = if shown.hurries {
            (shown.later + seconds / SHARPENS).min(1.0)
        } else {
            (y as f32 + done * high as f32) / next.size as f32
        };
        if shown.tile.1 >= next.size {
            shown.turn_over(gl)?;
        }
        Ok(1)
    }

    /// Makes a part of the noise. False once all of it is there.
    fn mix(&mut self, gl: &glow::Context) -> bool {
        let n = NOISE as i32;
        // SAFETY: the layers are inside the texture and have two bytes for each voxel.
        unsafe {
            gl.active_texture(glow::TEXTURE0 + BILLOWS);
            gl.bind_texture(glow::TEXTURE_3D, Some(self.noise));
            if let Some((first, texels)) = self.billows.more() {
                let layers = (texels.len() / (NOISE * NOISE * 2)) as i32;
                gl.tex_sub_image_3d(
                    glow::TEXTURE_3D,
                    0,
                    0,
                    0,
                    first as i32,
                    n,
                    n,
                    layers,
                    glow::RG,
                    glow::UNSIGNED_BYTE,
                    glow::PixelUnpackData::Slice(Some(&texels)),
                );
                true
            } else {
                gl.generate_mipmap(glow::TEXTURE_3D);
                false
            }
        }
    }

    /// Makes both pictures ready to be read, by the sky and by what reflects it.
    pub fn show(&self, gl: &glow::Context) {
        let Some(shown) = &self.shown else {
            return;
        };
        let after = shown.after.as_ref().unwrap_or(&shown.before);
        for (slot, picture) in [(BEFORE, &shown.before), (AFTER, after)] {
            // SAFETY: the texture came from this context.
            unsafe {
                gl.active_texture(glow::TEXTURE0 + slot);
                gl.bind_texture(glow::TEXTURE_2D, Some(picture.texture));
            }
        }
    }

    /// Binds the program of the sky after [`Self::show`]. False if there is none yet.
    /// `smoke` is its colour, and how much of the sky it hides.
    pub fn begin(&self, gl: &glow::Context, camera: &Mat4, smoke: [f32; 4]) -> bool {
        let (Some(programs), Some(shown)) = (&self.programs, &self.shown) else {
            return false;
        };
        let draw = &programs.draw;
        draw.bind(
            gl,
            &[
                ("u_before", BEFORE as i32),
                ("u_after", AFTER as i32),
                ("u_noise", BILLOWS as i32),
            ],
        );
        draw.set(gl, "u_inverse_view_proj", &camera.inverse().to_cols_array());
        draw.set(gl, "u_smoke", &smoke);
        let after = shown.after.as_ref().unwrap_or(&shown.before);
        let ages = [&shown.before, after].map(|picture| shown.wind - picture.when);
        for (name, values) in shown.sky.draw(ages, shown.later, shown.clock) {
            draw.set(gl, name, &values);
        }
        true
    }
}

impl Shown {
    /// The next picture is ready and takes over, and another one begins.
    fn turn_over(&mut self, gl: &glow::Context) -> Result<(), String> {
        let sharp = PICTURES[2];
        let spare = self
            .after
            .take()
            .map(|after| std::mem::replace(&mut self.before, after));
        let next = match spare {
            Some(spare) if spare.size == sharp => spare,
            spare => {
                if let Some(spare) = spare {
                    spare.free(gl);
                }
                Picture::new(gl, sharp)?
            }
        };
        self.after = Some(std::mem::replace(&mut self.next, next));
        self.next.when = self.wind;
        self.tile = (0, 0);
        self.later = 0.0;
        self.hurries = self.before.size != sharp;
        Ok(())
    }
}
