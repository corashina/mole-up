//! Smallest WebGL2 renderer that shows `mole_art` as intended.
#![expect(unsafe_code, reason = "WebGL calls and byte views of vertex data")]

use glam::camera::rh::{proj::opengl, view};
use glam::{Mat4, Vec3};
use glow::HasContext;
use mole_art::effects::{MAX_SPRITES, Sprite};
use mole_art::mesh::{Mesh, Vertex};
use mole_art::shader::{self as sh, MAX_JOINTS, Mood, Placing};
use mole_art::{palette, texture};
use mole_render::Detail;
use std::collections::HashMap;

type Gl = glow::Context;

pub struct Program {
    id: glow::Program,
    at: HashMap<String, glow::UniformLocation>,
}

impl Program {
    fn new(gl: &Gl, vs: &str, fs: &str) -> Result<Self, String> {
        // SAFETY: plain WebGL calls on a live context.
        unsafe {
            let id = gl.create_program()?;
            for (kind, src) in [(glow::VERTEX_SHADER, vs), (glow::FRAGMENT_SHADER, fs)] {
                let s = gl.create_shader(kind)?;
                gl.shader_source(s, src);
                gl.compile_shader(s);
                if !gl.get_shader_compile_status(s) {
                    return Err(gl.get_shader_info_log(s));
                }
                gl.attach_shader(id, s);
            }
            gl.link_program(id);
            if !gl.get_program_link_status(id) {
                return Err(gl.get_program_info_log(id));
            }
            let mut at = HashMap::new();
            for i in 0..gl.get_active_uniforms(id) {
                if let Some(u) = gl.get_active_uniform(id, i)
                    && let Some(l) = gl.get_uniform_location(id, &u.name)
                {
                    at.insert(u.name.trim_end_matches("[0]").to_owned(), l);
                }
            }
            Ok(Self { id, at })
        }
    }

    fn set(&self, gl: &Gl, name: &str, v: &[f32]) {
        let l = self.at.get(name);
        // SAFETY: the program is bound by the caller and the sizes match.
        unsafe {
            match v.len() {
                3 => gl.uniform_3_f32_slice(l, v),
                4 => gl.uniform_4_f32_slice(l, v),
                _ => gl.uniform_matrix_4_f32_slice(l, false, v),
            }
        }
    }
}

pub struct Model {
    vao: glow::VertexArray,
    buffers: [glow::Buffer; 2],
    count: i32,
}

pub struct Draw<'a> {
    pub model: &'a Model,
    pub joints: [Mat4; MAX_JOINTS],
    /// Drawn on top of the world: the player's own paws.
    pub near: bool,
}

pub struct Renderer {
    gl: Gl,
    solid: Program,
    shadow: Program,
    sky: Program,
    sprite: Program,
    pattern: glow::Texture,
    detail: Detail,
    shadow_map: glow::Texture,
    shadow_target: glow::Framebuffer,
    empty: glow::VertexArray,
    sprite_vao: glow::VertexArray,
    sprite_buffer: glow::Buffer,
    pub draws: u32,
    pub triangles: u32,
}

pub struct Camera {
    pub eye: Vec3,
    pub forward: Vec3,
    pub fov: f32,
}

fn bytes<T: Copy>(v: &[T]) -> &[u8] {
    // SAFETY: only used with Vertex, Sprite and u32, which have no padding.
    unsafe { std::slice::from_raw_parts(v.as_ptr().cast(), size_of_val(v)) }
}

fn floats(m: &[Mat4]) -> &[f32] {
    // SAFETY: Mat4 is sixteen f32 in column order.
    unsafe { std::slice::from_raw_parts(m.as_ptr().cast(), m.len() * 16) }
}

impl Renderer {
    pub fn new(gl: Gl) -> Result<Self, String> {
        let solid = Program::new(
            &gl,
            &sh::solid_vertex(Placing::Joints),
            &sh::solid_fragment(),
        )?;
        let shadow = Program::new(
            &gl,
            &sh::shadow_vertex(Placing::Joints),
            sh::SHADOW_FRAGMENT,
        )?;
        let sky = Program::new(&gl, sh::SKY_VERTEX, sh::SKY_FRAGMENT)?;
        let sprite = Program::new(&gl, sh::SPRITE_VERTEX, sh::SPRITE_FRAGMENT)?;
        // SAFETY: plain WebGL calls on a live context.
        unsafe {
            use glow::*;
            let pattern = gl.create_texture()?;
            gl.bind_texture(TEXTURE_2D, Some(pattern));
            let n = texture::SIZE as i32;
            let data = texture::pattern();
            gl.tex_image_2d(
                TEXTURE_2D,
                0,
                RGBA8 as i32,
                n,
                n,
                0,
                RGBA,
                UNSIGNED_BYTE,
                PixelUnpackData::Slice(Some(&data)),
            );
            gl.generate_mipmap(TEXTURE_2D);
            gl.tex_parameter_i32(TEXTURE_2D, TEXTURE_MIN_FILTER, LINEAR_MIPMAP_LINEAR as i32);

            let mut detail = Detail::new(&gl)?;
            detail.make(&gl, usize::MAX);
            gl.active_texture(TEXTURE0);

            let shadow_map = gl.create_texture()?;
            gl.bind_texture(TEXTURE_2D, Some(shadow_map));
            let n = sh::SHADOW_SIZE as i32;
            gl.tex_image_2d(
                TEXTURE_2D,
                0,
                DEPTH_COMPONENT24 as i32,
                n,
                n,
                0,
                DEPTH_COMPONENT,
                UNSIGNED_INT,
                PixelUnpackData::Slice(None),
            );
            for (k, v) in [
                (TEXTURE_MIN_FILTER, LINEAR),
                (TEXTURE_MAG_FILTER, LINEAR),
                (TEXTURE_WRAP_S, CLAMP_TO_EDGE),
                (TEXTURE_WRAP_T, CLAMP_TO_EDGE),
                (TEXTURE_COMPARE_MODE, COMPARE_REF_TO_TEXTURE),
                (TEXTURE_COMPARE_FUNC, LEQUAL),
            ] {
                gl.tex_parameter_i32(TEXTURE_2D, k, v as i32);
            }
            let shadow_target = gl.create_framebuffer()?;
            gl.bind_framebuffer(FRAMEBUFFER, Some(shadow_target));
            gl.framebuffer_texture_2d(
                FRAMEBUFFER,
                DEPTH_ATTACHMENT,
                TEXTURE_2D,
                Some(shadow_map),
                0,
            );
            gl.bind_framebuffer(FRAMEBUFFER, None);

            let empty = gl.create_vertex_array()?;
            let sprite_vao = gl.create_vertex_array()?;
            let sprite_buffer = gl.create_buffer()?;
            gl.bind_vertex_array(Some(sprite_vao));
            gl.bind_buffer(ARRAY_BUFFER, Some(sprite_buffer));
            let step = size_of::<Sprite>() as i32;
            gl.buffer_data_size(ARRAY_BUFFER, step * MAX_SPRITES as i32, DYNAMIC_DRAW);
            gl.vertex_attrib_pointer_f32(0, 4, FLOAT, false, step, 0);
            gl.vertex_attrib_pointer_f32(1, 4, UNSIGNED_BYTE, true, step, 16);
            gl.vertex_attrib_pointer_f32(2, 3, FLOAT, false, step, 20);
            for i in 0..3 {
                gl.enable_vertex_attrib_array(i);
                gl.vertex_attrib_divisor(i, 1);
            }
            gl.bind_vertex_array(None);
            Ok(Self {
                gl,
                solid,
                shadow,
                sky,
                sprite,
                pattern,
                detail,
                shadow_map,
                shadow_target,
                empty,
                sprite_vao,
                sprite_buffer,
                draws: 0,
                triangles: 0,
            })
        }
    }

    pub fn upload(&self, mesh: &Mesh) -> Result<Model, String> {
        let gl = &self.gl;
        // SAFETY: attribute layout matches `Vertex`.
        unsafe {
            use glow::*;
            let vao = gl.create_vertex_array()?;
            gl.bind_vertex_array(Some(vao));
            let buffers = [gl.create_buffer()?, gl.create_buffer()?];
            gl.bind_buffer(ARRAY_BUFFER, Some(buffers[0]));
            gl.buffer_data_u8_slice(ARRAY_BUFFER, bytes(&mesh.vertices), STATIC_DRAW);
            gl.bind_buffer(ELEMENT_ARRAY_BUFFER, Some(buffers[1]));
            gl.buffer_data_u8_slice(ELEMENT_ARRAY_BUFFER, bytes(&mesh.indices), STATIC_DRAW);
            let step = Vertex::STRIDE as i32;
            gl.vertex_attrib_pointer_f32(0, 3, FLOAT, false, step, 0);
            gl.vertex_attrib_pointer_f32(1, 4, BYTE, true, step, 12);
            gl.vertex_attrib_pointer_f32(2, 4, UNSIGNED_BYTE, true, step, 16);
            gl.vertex_attrib_pointer_f32(3, 4, UNSIGNED_BYTE, false, step, 20);
            for i in 0..4 {
                gl.enable_vertex_attrib_array(i);
            }
            gl.bind_vertex_array(None);
            Ok(Model {
                vao,
                buffers,
                count: mesh.indices.len() as i32,
            })
        }
    }

    pub fn free(&self, m: &Model) {
        // SAFETY: the model came from this context.
        unsafe {
            self.gl.delete_vertex_array(m.vao);
            for b in m.buffers {
                self.gl.delete_buffer(b);
            }
        }
    }

    fn submit(&mut self, d: &Draw) {
        // SAFETY: vertex array and index count belong together.
        unsafe {
            self.gl.bind_vertex_array(Some(d.model.vao));
            self.gl
                .draw_elements(glow::TRIANGLES, d.model.count, glow::UNSIGNED_INT, 0);
        }
        self.draws += 1;
        self.triangles += d.model.count as u32 / 3;
    }

    /// Redraws the shadow map to cover `radius` metres around `center`.
    /// Returns the matrix that [`Self::draw`] needs.
    pub fn shadows(&mut self, mood: &Mood, center: Vec3, radius: f32, items: &[Draw]) -> Mat4 {
        let up = if mood.sun_dir.y > 0.99 {
            Vec3::Z
        } else {
            Vec3::Y
        };
        let view = view::look_at_mat4(center + mood.sun_dir * radius * 2.0, center, up);
        let m = opengl::orthographic(-radius, radius, -radius, radius, 0.1, radius * 4.0) * view;
        // SAFETY: plain WebGL calls on a live context.
        unsafe {
            use glow::*;
            let gl = &self.gl;
            gl.bind_framebuffer(FRAMEBUFFER, Some(self.shadow_target));
            gl.viewport(0, 0, sh::SHADOW_SIZE as i32, sh::SHADOW_SIZE as i32);
            gl.enable(DEPTH_TEST);
            gl.depth_mask(true);
            gl.clear(DEPTH_BUFFER_BIT);
            gl.enable(POLYGON_OFFSET_FILL);
            gl.polygon_offset(2.0, 4.0);
            gl.use_program(Some(self.shadow.id));
        }
        self.shadow
            .set(&self.gl, "u_shadow_proj", &m.to_cols_array());
        for d in items.iter().filter(|d| !d.near) {
            self.shadow.set(&self.gl, "u_joints", floats(&d.joints));
            self.submit(d);
        }
        // SAFETY: as above.
        unsafe {
            self.gl.disable(glow::POLYGON_OFFSET_FILL);
            self.gl.bind_framebuffer(glow::FRAMEBUFFER, None);
        }
        m
    }

    #[allow(clippy::too_many_arguments)]
    pub fn draw(
        &mut self,
        size: (i32, i32),
        cam: &Camera,
        mood: &Mood,
        shadow: Mat4,
        sonar: [f32; 4],
        sonar_color: [f32; 3],
        sky: bool,
        items: &[Draw],
        sprites: &[Sprite],
    ) {
        let aspect = size.0 as f32 / size.1.max(1) as f32;
        let view = view::look_to_mat4(cam.eye, cam.forward, Vec3::Y);
        let vp = opengl::perspective(cam.fov, aspect, 0.08, 120.0) * view;
        // SAFETY: plain WebGL calls on a live context.
        unsafe {
            use glow::*;
            let gl = &self.gl;
            gl.viewport(0, 0, size.0, size.1);
            let f = mood.fog.map(f32::sqrt);
            gl.clear_color(f[0], f[1], f[2], 1.0);
            gl.clear(COLOR_BUFFER_BIT | DEPTH_BUFFER_BIT);
            gl.enable(DEPTH_TEST);
            gl.enable(CULL_FACE);
            gl.disable(BLEND);
            self.detail.bind(gl);
            gl.active_texture(TEXTURE1);
            gl.bind_texture(TEXTURE_2D, Some(self.shadow_map));
            gl.active_texture(TEXTURE0);
            gl.bind_texture(TEXTURE_2D, Some(self.pattern));
            gl.use_program(Some(self.solid.id));
            gl.uniform_1_i32(self.solid.at.get("u_pattern"), 0);
            gl.uniform_1_i32(self.solid.at.get("u_shadow"), 1);
            gl.uniform_1_i32(self.solid.at.get("u_detail"), 3);
        }
        let lamp_dir = cam.forward;
        for (name, v) in [
            ("u_view_proj", &vp.to_cols_array()[..]),
            ("u_shadow_proj", &shadow.to_cols_array()),
            ("u_eye", &cam.eye.to_array()),
            ("u_sun_dir", &mood.sun_dir.to_array()),
            ("u_sun", &mood.sun),
            ("u_sky", &mood.sky),
            ("u_ground", &mood.ground),
            ("u_fog", &mood.fog),
            ("u_lamp_dir", &lamp_dir.to_array()),
            ("u_lamp", &mood.lamp),
            ("u_sonar", &sonar),
            ("u_sonar_color", &sonar_color),
        ] {
            self.solid.set(&self.gl, name, v);
        }
        let mut near = false;
        for d in items {
            if d.near && !near {
                near = true;
                // SAFETY: as above.
                unsafe { self.gl.clear(glow::DEPTH_BUFFER_BIT) };
            }
            self.solid.set(&self.gl, "u_joints", floats(&d.joints));
            self.submit(d);
        }
        // SAFETY: as above; the sprite buffer holds MAX_SPRITES.
        unsafe {
            use glow::*;
            if sky {
                self.gl.use_program(Some(self.sky.id));
                self.gl.depth_func(LEQUAL);
                self.sky.set(
                    &self.gl,
                    "u_inverse_view_proj",
                    &vp.inverse().to_cols_array(),
                );
                self.sky
                    .set(&self.gl, "u_sun_dir", &mood.sun_dir.to_array());
                self.sky.set(&self.gl, "u_top", &palette::SKY_TOP.linear());
                self.sky
                    .set(&self.gl, "u_horizon", &palette::SKY_HORIZON.linear());
                self.sky.set(&self.gl, "u_sun", &mood.sun);
                self.gl.bind_vertex_array(Some(self.empty));
                self.gl.draw_arrays(TRIANGLES, 0, 3);
                self.draws += 1;
            }
            if !sprites.is_empty() {
                let gl = &self.gl;
                gl.use_program(Some(self.sprite.id));
                gl.enable(BLEND);
                gl.blend_func(SRC_ALPHA, ONE_MINUS_SRC_ALPHA);
                gl.depth_mask(false);
                gl.disable(CULL_FACE);
                gl.uniform_1_i32(self.sprite.at.get("u_pattern"), 0);
                let right = view.row(0).truncate();
                let up = view.row(1).truncate();
                let light: Vec3 = Vec3::from(mood.sun) * 0.7
                    + Vec3::from(mood.sky)
                    + Vec3::new(mood.lamp[0], mood.lamp[1], mood.lamp[2]) * 0.25;
                self.sprite.set(gl, "u_view_proj", &vp.to_cols_array());
                self.sprite.set(gl, "u_right", &right.to_array());
                self.sprite.set(gl, "u_up", &up.to_array());
                self.sprite.set(gl, "u_light", &light.to_array());
                gl.bind_vertex_array(Some(self.sprite_vao));
                gl.bind_buffer(ARRAY_BUFFER, Some(self.sprite_buffer));
                gl.buffer_sub_data_u8_slice(ARRAY_BUFFER, 0, bytes(sprites));
                gl.draw_arrays_instanced(TRIANGLE_STRIP, 0, 4, sprites.len() as i32);
                gl.depth_mask(true);
                self.draws += 1;
            }
            self.gl.bind_vertex_array(None);
        }
    }
}
