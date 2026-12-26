//! Paints the clouds of a sky into pictures, a part in each frame. [`wars_art::sky`] has the
//! shaders and tells why.
#![expect(unsafe_code, reason = "every WebGL call in glow is unsafe")]

use glam::Mat4;
use glow::HasContext;
use wars_art::sky::{self, Billows, NOISE, PICTURES, Sky};

use crate::gl::{Pending, Program};

/// Texture slots for the two pictures that the sky shows, and for what clouds are made of.
/// Nothing else uses them.
pub const BEFORE: u32 = 8;
pub const AFTER: u32 = 9;
const BILLOWS: u32 = 10;

/// The last pictures are painted in tiles of this size, one in each frame.
const TILE: (u32, u32) = (64, 8);
/// The one of the first seconds has larger tiles, so that it is there soon.
const FIRST_TILE: (u32, u32) = (128, 32);
/// Seconds in which a sharper picture takes over from the first ones.
const SHARPENS: f32 = 3.0;

/// The clouds as they were at one time.
struct Picture {
    size: (u32, u32),
    texture: glow::Texture,
    target: glow::Framebuffer,
    /// Seconds since the sky appeared.
    when: f32,
}

impl Picture {
    fn new(gl: &glow::Context, size: (u32, u32)) -> Result<Self, String> {
        // SAFETY: the context is alive.
        unsafe {
            use glow::*;
            let texture = gl.create_texture()?;
            gl.active_texture(TEXTURE0 + BEFORE);
            gl.bind_texture(TEXTURE_2D, Some(texture));
            gl.tex_storage_2d(TEXTURE_2D, 1, RGBA8, size.0 as i32, size.1 as i32);
            // It goes on around the player, but not overhead.
            for (key, value) in [
                (TEXTURE_MIN_FILTER, LINEAR),
                (TEXTURE_WRAP_S, REPEAT),
                (TEXTURE_WRAP_T, CLAMP_TO_EDGE),
            ] {
                gl.tex_parameter_i32(TEXTURE_2D, key, value as i32);
            }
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
    clock: f32,
    before: Picture,
    /// None as long as there is only one.
    after: Option<Picture>,
    /// The next one, and the tiles of it that are ready.
    next: Picture,
    tiles: u32,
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

    /// From now on this is the sky. None leaves it to the plain one.
    pub fn choose(&mut self, gl: &glow::Context, sky: Option<Sky>) {
        if let Some(shown) = self.shown.take() {
            shown.before.free(gl);
            shown.next.free(gl);
            if let Some(after) = shown.after {
                after.free(gl);
            }
        }
        self.wanted = sky;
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
                gl.viewport(0, 0, picture.size.0 as i32, picture.size.1 as i32);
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
            paint(&first, [0, 0, first.size.0, first.size.1]);
            self.shown = Some(Shown {
                sky,
                clock: 0.0,
                before: first,
                after: None,
                next: Picture::new(gl, PICTURES[1])?,
                tiles: 0,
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
            (((TILE.0 as f32 * share) as u32).max(8), TILE.1)
        } else {
            FIRST_TILE
        };
        // `tiles` counts texels along the rows, so that the width may change on the way.
        let (x, y) = (shown.tiles % next.size.0, shown.tiles / next.size.0 * high);
        let wide = wide.min(next.size.0 - x);
        paint(next, [x, y, wide, high]);
        shown.tiles += wide;
        let all = next.size.0 * next.size.1 / high;
        shown.later = if shown.hurries {
            (shown.later + seconds / SHARPENS).min(1.0)
        } else {
            shown.tiles as f32 / all as f32
        };
        if shown.tiles >= all {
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
            if let Some((first, texels)) = self.billows.next() {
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

    /// Makes both pictures ready to be read, by the sky and by what reflects it. Returns whether
    /// there are any.
    pub fn show(&self, gl: &glow::Context) -> bool {
        let Some(shown) = &self.shown else {
            return false;
        };
        let after = shown.after.as_ref().unwrap_or(&shown.before);
        for (slot, picture) in [(BEFORE, &shown.before), (AFTER, after)] {
            // SAFETY: the texture came from this context.
            unsafe {
                gl.active_texture(glow::TEXTURE0 + slot);
                gl.bind_texture(glow::TEXTURE_2D, Some(picture.texture));
            }
        }
        true
    }

    /// Binds the program of the sky after [`Self::show`]. False if there is none yet.
    pub fn begin(&self, gl: &glow::Context, camera: &Mat4) -> bool {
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
        let after = shown.after.as_ref().unwrap_or(&shown.before);
        let ages = [&shown.before, after].map(|picture| shown.clock - picture.when);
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
        self.next.when = self.clock;
        self.tiles = 0;
        self.later = 0.0;
        self.hurries = self.before.size != sharp;
        Ok(())
    }
}
