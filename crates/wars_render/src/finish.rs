//! Finishes a picture with light in the air and a glow, on PCs that have time to spare. See
//! [`wars_art::finish`].
#![expect(unsafe_code, reason = "every WebGL call in glow is unsafe")]

use glam::{Mat4, Vec3};
use glow::HasContext;
use wars_art::finish::{self, SMALL};
use wars_art::shader::Mood;

use crate::gl::{Pending, Program};

/// Texture slot for the picture that a step reads, and then for the small copy.
const SCENE: u32 = 5;
const SOFT: u32 = 6;
/// For the depth of the picture, and then for the dark corners. The solid shaders read something
/// else there, and bind it again.
const DEPTH_SLOT: u32 = 4;

/// Where the light in the air comes from, for one picture.
pub struct Air<'a> {
    pub camera: &'a Mat4,
    pub shadow_view: &'a Mat4,
    pub eye: Vec3,
    pub mood: &'a Mood,
    /// Where one sees the sun.
    pub sun_at: Vec3,
    /// Whether the eye is in a house. Shafts from a window show from each side.
    pub inside: bool,
    /// 0 in daylight, 1 deep in the soil.
    pub under: f32,
    /// Width and height of the picture one metre from the eye, and the nearest and farthest
    /// distance that it holds.
    pub lens: [f32; 4],
}

pub struct Finish {
    air: Program,
    corners: Program,
    smooth: Program,
    blur: Program,
    join: Program,
    /// Made for the first picture that needs it, and again after a change of size.
    canvas: Option<Canvas>,
}

impl Finish {
    /// Starts to compile what [`Self::new`] needs, in that order.
    pub fn start(gl: &glow::Context) -> Result<[Pending; 5], String> {
        let start = |fragment: &str| Program::start(gl, finish::VERTEX, fragment);
        Ok([
            start(&finish::air_fragment())?,
            start(finish::CORNERS_FRAGMENT)?,
            start(finish::SMOOTH_FRAGMENT)?,
            start(finish::BLUR_FRAGMENT)?,
            start(finish::JOIN_FRAGMENT)?,
        ])
    }

    pub fn new([air, corners, smooth, blur, join]: [Program; 5]) -> Self {
        Self {
            air,
            corners,
            smooth,
            blur,
            join,
            canvas: None,
        }
    }

    /// The next picture goes to a place of its own until [`Self::end`].
    ///
    /// # Errors
    /// If the graphics card is out of memory.
    pub fn begin(&mut self, gl: &glow::Context, size: (u32, u32)) -> Result<(), String> {
        if self.canvas.as_ref().is_none_or(|c| c.size != size) {
            self.free(gl);
            self.canvas = Some(Canvas::new(gl, size)?);
        }
        if let Some(canvas) = &self.canvas {
            // SAFETY: the framebuffer came from this context.
            unsafe { gl.bind_framebuffer(glow::FRAMEBUFFER, Some(canvas.sharp)) };
        }
        Ok(())
    }

    /// Gives the memory back, for a PC that turned out too slow.
    pub fn free(&mut self, gl: &glow::Context) {
        if let Some(canvas) = self.canvas.take() {
            canvas.free(gl);
        }
    }

    /// Puts the finished picture on the screen. `empty` is a vertex array without buffers. Returns
    /// the number of draw calls.
    pub fn end(&self, gl: &glow::Context, empty: glow::VertexArray, air: &Air) -> u32 {
        let Some(canvas) = &self.canvas else { return 0 };
        let (w, h) = canvas.size;
        let (small, half) = (part(canvas.size, SMALL), part(canvas.size, 2));
        let sun = Vec3::from(air.mood.sun);
        let day = 1.0 - air.under;
        // The light in the air has the colour of the sun and never more than its strength.
        let beam = sun / sun.max_element().max(1e-3) * sun.max_element().min(1.6) / 1.6;
        let read = |slot: u32, texture| {
            // SAFETY: the texture came from this context.
            unsafe {
                gl.active_texture(glow::TEXTURE0 + slot);
                gl.bind_texture(glow::TEXTURE_2D, Some(texture));
            }
        };
        let draw = |target, size: (u32, u32)| {
            // SAFETY: the vertex shader needs no buffers, and the target came from this context.
            unsafe {
                gl.bind_framebuffer(glow::FRAMEBUFFER, target);
                gl.viewport(0, 0, size.0 as i32, size.1 as i32);
                gl.draw_arrays(glow::TRIANGLES, 0, 3);
            }
        };
        // SAFETY: both framebuffers have this size and the same colour format.
        unsafe {
            gl.bind_framebuffer(glow::READ_FRAMEBUFFER, Some(canvas.sharp));
            gl.bind_framebuffer(glow::DRAW_FRAMEBUFFER, Some(canvas.scene.target));
            let (iw, ih) = (w as i32, h as i32);
            let (bits, filter) = (glow::COLOR_BUFFER_BIT, glow::NEAREST);
            gl.blit_framebuffer(0, 0, iw, ih, 0, 0, iw, ih, bits, filter);
            gl.blit_framebuffer(0, 0, iw, ih, 0, 0, iw, ih, glow::DEPTH_BUFFER_BIT, filter);
            // Nobody reads these again, and some graphics cards would write them to memory.
            let done = [glow::COLOR_ATTACHMENT0, glow::DEPTH_ATTACHMENT];
            gl.invalidate_framebuffer(glow::READ_FRAMEBUFFER, &done);
            gl.disable(glow::BLEND);
            gl.disable(glow::DEPTH_TEST);
            gl.disable(glow::CULL_FACE);
            gl.bind_vertex_array(Some(empty));
        }

        self.air.bind(gl, &[("u_scene", 5), ("u_shadow", 1)]);
        self.air.set(
            gl,
            "u_inverse_view_proj",
            &air.camera.inverse().to_cols_array(),
        );
        self.air
            .set(gl, "u_shadow_proj", &air.shadow_view.to_cols_array());
        // In a room, short shafts have to show, and the garden behind the window has to stay clear.
        let (around, far) = if air.inside { (1.7, 5.0) } else { (0.05, 24.0) };
        self.air.set(gl, "u_eye", &air.eye.extend(far).to_array());
        self.air.set(gl, "u_sun_dir", &air.sun_at.to_array());
        let numbers = [0.45 * day, around * day, 1.0 / w as f32, 1.0 / h as f32];
        self.air.set(gl, "u_air", &numbers);
        self.air.set(
            gl,
            "u_sun_at",
            &sun_at(air, w as f32 / h as f32, 0.95 * day),
        );
        read(SCENE, canvas.scene.texture);
        draw(Some(canvas.soft[0].target), small);

        self.blur.bind(gl, &[("u_scene", 5)]);
        for (from, to, step) in [
            (0, 1, [1.0 / small.0 as f32, 0.0]),
            (1, 0, [0.0, 1.0 / small.1 as f32]),
        ] {
            self.blur.set(gl, "u_step", &[step[0], step[1], 0.0, 0.0]);
            read(SCENE, canvas.soft[from].texture);
            draw(Some(canvas.soft[to].target), small);
        }

        self.corners.bind(gl, &[("u_depth", DEPTH_SLOT as i32)]);
        self.corners.set(gl, "u_lens", &air.lens);
        read(DEPTH_SLOT, canvas.depth);
        draw(Some(canvas.corners[0].target), half);
        self.smooth.bind(gl, &[("u_scene", SCENE as i32)]);
        read(SCENE, canvas.corners[0].texture);
        draw(Some(canvas.corners[1].target), half);

        let slots = [
            ("u_scene", 5),
            ("u_small", 6),
            ("u_corners", DEPTH_SLOT as i32),
        ];
        self.join.bind(gl, &slots);
        read(DEPTH_SLOT, canvas.corners[1].texture);
        self.join.set(gl, "u_beam", &[beam.x, beam.y, beam.z, 0.55]);
        read(SOFT, canvas.soft[0].texture);
        read(SCENE, canvas.scene.texture);
        draw(None, canvas.size);
        6
    }
}

/// Where the sun is in the picture, from 0 to 1, how much of it to use, and the shape of the
/// picture. A sun beside or behind the eye fades out.
fn sun_at(air: &Air, shape: f32, strength: f32) -> [f32; 4] {
    let p = *air.camera * air.sun_at.extend(0.0);
    if p.w <= 0.05 {
        return [0.5, 0.5, 0.0, shape];
    }
    let (x, y) = (p.x / p.w, p.y / p.w);
    let outside = (x.abs().max(y.abs()) - 1.0).max(0.0);
    let share = (1.0 - outside / 0.8).max(0.0) * strength;
    [x * 0.5 + 0.5, y * 0.5 + 0.5, share, shape]
}

/// A size divided by a whole number.
fn part((w, h): (u32, u32), by: u32) -> (u32, u32) {
    (w.div_ceil(by).max(1), h.div_ceil(by).max(1))
}

/// A texture that can be drawn into.
struct Sheet {
    texture: glow::Texture,
    target: glow::Framebuffer,
}

impl Sheet {
    fn new(gl: &glow::Context, (w, h): (u32, u32)) -> Result<Self, String> {
        // SAFETY: the context is alive.
        unsafe {
            use glow::*;
            let texture = gl.create_texture()?;
            gl.active_texture(TEXTURE0 + SCENE);
            gl.bind_texture(TEXTURE_2D, Some(texture));
            gl.tex_storage_2d(TEXTURE_2D, 1, RGBA8, w as i32, h as i32);
            for (key, value) in [
                (TEXTURE_MIN_FILTER, LINEAR),
                (TEXTURE_MAG_FILTER, LINEAR),
                (TEXTURE_WRAP_S, CLAMP_TO_EDGE),
                (TEXTURE_WRAP_T, CLAMP_TO_EDGE),
            ] {
                gl.tex_parameter_i32(TEXTURE_2D, key, value as i32);
            }
            let target = gl.create_framebuffer()?;
            gl.bind_framebuffer(FRAMEBUFFER, Some(target));
            let color = Some(texture);
            gl.framebuffer_texture_2d(FRAMEBUFFER, COLOR_ATTACHMENT0, TEXTURE_2D, color, 0);
            gl.bind_framebuffer(FRAMEBUFFER, None);
            Ok(Self { texture, target })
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

struct Canvas {
    size: (u32, u32),
    /// With several samples for each pixel, for smooth edges.
    sharp: glow::Framebuffer,
    buffers: [glow::Renderbuffer; 2],
    scene: Sheet,
    /// Belongs to the target of `scene`.
    depth: glow::Texture,
    corners: [Sheet; 2],
    soft: [Sheet; 2],
}

impl Canvas {
    fn new(gl: &glow::Context, size: (u32, u32)) -> Result<Self, String> {
        // SAFETY: the context is alive.
        let (sharp, buffers) = unsafe {
            use glow::*;
            let samples = gl.get_parameter_i32(MAX_SAMPLES).min(4);
            let sharp = gl.create_framebuffer()?;
            gl.bind_framebuffer(FRAMEBUFFER, Some(sharp));
            let buffer = |format, place| -> Result<Renderbuffer, String> {
                let buffer = gl.create_renderbuffer()?;
                gl.bind_renderbuffer(RENDERBUFFER, Some(buffer));
                let (w, h) = (size.0 as i32, size.1 as i32);
                gl.renderbuffer_storage_multisample(RENDERBUFFER, samples, format, w, h);
                gl.framebuffer_renderbuffer(FRAMEBUFFER, place, RENDERBUFFER, Some(buffer));
                Ok(buffer)
            };
            let buffers = [
                buffer(RGBA8, COLOR_ATTACHMENT0)?,
                buffer(DEPTH_COMPONENT24, DEPTH_ATTACHMENT)?,
            ];
            (sharp, buffers)
        };
        let scene = Sheet::new(gl, size)?;
        // SAFETY: the target came from this context.
        let depth = unsafe {
            use glow::*;
            let depth = gl.create_texture()?;
            gl.active_texture(TEXTURE0 + DEPTH_SLOT);
            gl.bind_texture(TEXTURE_2D, Some(depth));
            let (w, h) = (size.0 as i32, size.1 as i32);
            // The same format as that of the picture, or the copy is refused.
            gl.tex_storage_2d(TEXTURE_2D, 1, DEPTH_COMPONENT24, w, h);
            for key in [TEXTURE_MIN_FILTER, TEXTURE_MAG_FILTER] {
                gl.tex_parameter_i32(TEXTURE_2D, key, NEAREST as i32);
            }
            for key in [TEXTURE_WRAP_S, TEXTURE_WRAP_T] {
                gl.tex_parameter_i32(TEXTURE_2D, key, CLAMP_TO_EDGE as i32);
            }
            gl.bind_framebuffer(FRAMEBUFFER, Some(scene.target));
            let own = Some(depth);
            gl.framebuffer_texture_2d(FRAMEBUFFER, DEPTH_ATTACHMENT, TEXTURE_2D, own, 0);
            gl.bind_framebuffer(FRAMEBUFFER, None);
            depth
        };
        let (small, half) = (part(size, SMALL), part(size, 2));
        Ok(Self {
            size,
            sharp,
            buffers,
            scene,
            depth,
            corners: [Sheet::new(gl, half)?, Sheet::new(gl, half)?],
            soft: [Sheet::new(gl, small)?, Sheet::new(gl, small)?],
        })
    }

    fn free(self, gl: &glow::Context) {
        // SAFETY: all of them came from this context.
        unsafe {
            gl.delete_framebuffer(self.sharp);
            for buffer in self.buffers {
                gl.delete_renderbuffer(buffer);
            }
            gl.delete_texture(self.depth);
        }
        self.scene.free(gl);
        let sheets = self.soft.into_iter().chain(self.corners);
        sheets.for_each(|s| s.free(gl));
    }
}
