//! Thin helpers over WebGL2: programs, meshes and textures.
#![expect(unsafe_code, reason = "every WebGL call in glow is unsafe")]

use std::ops::Range;

use glam::{IVec3, Mat4, Vec3, Vec4};
use glow::HasContext;
use wars_art::daylight::Region;
use wars_art::effects::{MAX_SPRITES, Sprite};
use wars_art::mesh::{Material, Mesh, Vertex};
use wars_art::shader::{POSE_WIDTH, SHADOW_SIZE};
use wars_art::{detail, texture, yard};

/// Texture slot for the shade of the lawn.
pub const YARD: u32 = 4;
/// Texture slot for the colour and height of the grass.
pub const TURF: u32 = 9;
/// The part of the depth that belongs to the hands. The world only gets there closer than 7 cm.
const HANDS: f32 = 0.1;
/// Texture slot for clouds and cracks. Nothing else uses it, so it stays bound.
pub const SHEET: u32 = 7;

pub struct Program {
    pub id: glow::Program,
    at: Vec<(String, glow::UniformLocation)>,
}

/// A program that the driver may still be compiling.
pub struct Pending {
    id: glow::Program,
    shaders: [glow::Shader; 2],
}

impl Program {
    /// Starts compiling. Drivers do this beside other work until [`Pending::finish`].
    pub fn start(gl: &glow::Context, vertex: &str, fragment: &str) -> Result<Pending, String> {
        // SAFETY: the context is alive and used only on this thread.
        unsafe {
            let id = gl.create_program()?;
            let compile = |kind, source: &str| -> Result<glow::Shader, String> {
                let shader = gl.create_shader(kind)?;
                gl.shader_source(shader, source);
                gl.compile_shader(shader);
                gl.attach_shader(id, shader);
                Ok(shader)
            };
            let shaders = [
                compile(glow::VERTEX_SHADER, vertex)?,
                compile(glow::FRAGMENT_SHADER, fragment)?,
            ];
            gl.link_program(id);
            Ok(Pending { id, shaders })
        }
    }

    fn find(&self, name: &str) -> Option<&glow::UniformLocation> {
        self.at.iter().find(|(n, _)| n == name).map(|(_, l)| l)
    }

    /// Makes this the current program and tells it which texture slot each sampler reads.
    pub fn bind(&self, gl: &glow::Context, samplers: &[(&str, i32)]) {
        // SAFETY: the program belongs to this context.
        unsafe {
            gl.use_program(Some(self.id));
            for (name, slot) in samplers {
                gl.uniform_1_i32(self.find(name), *slot);
            }
        }
    }

    /// Sets a vec3, a vec4 or matrices, by length. The program must be bound.
    pub fn set(&self, gl: &glow::Context, name: &str, v: &[f32]) {
        let at = self.find(name);
        // SAFETY: the shaders declare these uniforms with the same sizes.
        unsafe {
            match v.len() {
                3 => gl.uniform_3_f32_slice(at, v),
                4 => gl.uniform_4_f32_slice(at, v),
                _ => gl.uniform_matrix_4_f32_slice(at, false, v),
            }
        }
    }
}

impl Pending {
    /// Waits for the driver if it has to.
    pub fn finish(self, gl: &glow::Context) -> Result<Program, String> {
        // SAFETY: the program and shaders came from this context.
        unsafe {
            if !gl.get_program_link_status(self.id) {
                let logs = self.shaders.map(|s| gl.get_shader_info_log(s)).join("\n");
                return Err(format!("{}\n{logs}", gl.get_program_info_log(self.id)));
            }
            for shader in self.shaders {
                gl.delete_shader(shader);
            }
            let mut at = Vec::new();
            for i in 0..gl.get_active_uniforms(self.id) {
                if let Some(uniform) = gl.get_active_uniform(self.id, i)
                    && let Some(place) = gl.get_uniform_location(self.id, &uniform.name)
                {
                    at.push((uniform.name.trim_end_matches("[0]").to_owned(), place));
                }
            }
            Ok(Program { id: self.id, at })
        }
    }
}

/// A mesh on the graphics card.
pub struct Model {
    array: glow::VertexArray,
    buffers: [glow::Buffer; 2],
    count: i32,
}

impl Model {
    pub fn new(gl: &glow::Context, mesh: &Mesh) -> Result<Self, String> {
        // SAFETY: the attribute layout matches `Vertex`.
        unsafe {
            let array = gl.create_vertex_array()?;
            let buffers = [gl.create_buffer()?, gl.create_buffer()?];
            gl.bind_vertex_array(Some(array));
            gl.bind_buffer(glow::ARRAY_BUFFER, Some(buffers[0]));
            gl.bind_buffer(glow::ELEMENT_ARRAY_BUFFER, Some(buffers[1]));
            describe_vertices(gl);
            let mut model = Self {
                array,
                buffers,
                count: 0,
            };
            model.replace(gl, mesh);
            Ok(model)
        }
    }

    /// Puts another mesh in the same buffers.
    pub fn replace(&mut self, gl: &glow::Context, mesh: &Mesh) {
        // SAFETY: the array and buffers came from this context.
        unsafe {
            gl.bind_vertex_array(Some(self.array));
            gl.bind_buffer(glow::ARRAY_BUFFER, Some(self.buffers[0]));
            gl.buffer_data_u8_slice(glow::ARRAY_BUFFER, bytes(&mesh.vertices), glow::STATIC_DRAW);
            gl.buffer_data_u8_slice(
                glow::ELEMENT_ARRAY_BUFFER,
                bytes(&mesh.indices),
                glow::STATIC_DRAW,
            );
            gl.bind_vertex_array(None);
        }
        self.count = mesh.indices.len() as i32;
    }

    /// Draws other triangles between the same corners from now on.
    pub fn set_indices(&mut self, gl: &glow::Context, indices: &[u32]) {
        // SAFETY: the array and the buffer came from this context.
        unsafe {
            gl.bind_vertex_array(Some(self.array));
            let to = glow::ELEMENT_ARRAY_BUFFER;
            gl.buffer_data_u8_slice(to, bytes(indices), glow::DYNAMIC_DRAW);
            gl.bind_vertex_array(None);
        }
        self.count = indices.len() as i32;
    }

    pub fn triangles(&self) -> u32 {
        self.count as u32 / 3
    }

    pub fn draw(&self, gl: &glow::Context) {
        self.draw_first(gl, self.triangles());
    }

    pub fn draw_first(&self, gl: &glow::Context, triangles: u32) {
        self.draw_range(gl, 0..triangles);
    }

    pub fn draw_range(&self, gl: &glow::Context, triangles: Range<u32>) {
        let from = self.count.min(triangles.start as i32 * 3);
        let count = self.count.min(triangles.end as i32 * 3) - from;
        // SAFETY: the bound buffer holds at least `from + count` indices of four bytes.
        unsafe {
            gl.bind_vertex_array(Some(self.array));
            gl.draw_elements(glow::TRIANGLES, count, glow::UNSIGNED_INT, from * 4);
        }
    }

    /// Draws a rigid model several times, each at its own matrix in `u_joints`.
    pub fn draw_copies(&self, gl: &glow::Context, copies: usize) {
        self.draw_first_copies(gl, self.triangles(), copies);
    }

    /// The same with only the first triangles.
    pub fn draw_first_copies(&self, gl: &glow::Context, triangles: u32, copies: usize) {
        let count = self.count.min(triangles as i32 * 3);
        // SAFETY: the bound buffer holds `count` indices of four bytes.
        unsafe {
            gl.bind_vertex_array(Some(self.array));
            let kind = glow::UNSIGNED_INT;
            gl.draw_elements_instanced(glow::TRIANGLES, count, kind, 0, copies as i32);
        }
    }

    pub fn free(self, gl: &glow::Context) {
        // SAFETY: the array and buffers came from this context.
        unsafe {
            gl.delete_vertex_array(self.array);
            for buffer in self.buffers {
                gl.delete_buffer(buffer);
            }
        }
    }
}

/// Position and quaternion of every house piece, read by the vertex shader.
pub struct Poses {
    texture: glow::Texture,
    rows: i32,
}

impl Poses {
    pub fn new(gl: &glow::Context, pieces: usize) -> Result<Self, String> {
        let rows = (pieces * 2).div_ceil(POSE_WIDTH as usize).max(1) as i32;
        // SAFETY: the context is alive; the storage has the size that `write` fills.
        unsafe {
            let texture = gl.create_texture()?;
            gl.active_texture(glow::TEXTURE2);
            gl.bind_texture(glow::TEXTURE_2D, Some(texture));
            gl.tex_storage_2d(glow::TEXTURE_2D, 1, glow::RGBA32F, POSE_WIDTH as i32, rows);
            for side in [glow::TEXTURE_MIN_FILTER, glow::TEXTURE_MAG_FILTER] {
                gl.tex_parameter_i32(glow::TEXTURE_2D, side, glow::NEAREST as i32);
            }
            Ok(Self { texture, rows })
        }
    }

    /// Floats that [`Self::write`] needs.
    pub fn len(&self) -> usize {
        self.rows as usize * POSE_WIDTH as usize * 4
    }

    /// The next model with poses uses these.
    pub fn bind(&self, gl: &glow::Context) {
        // SAFETY: the texture came from this context.
        unsafe {
            gl.active_texture(glow::TEXTURE2);
            gl.bind_texture(glow::TEXTURE_2D, Some(self.texture));
        }
    }

    pub fn write(&self, gl: &glow::Context, texels: &[f32]) {
        assert_eq!(texels.len(), self.len());
        self.bind(gl);
        // SAFETY: the length was just checked against the texture's size.
        unsafe {
            gl.tex_sub_image_2d(
                glow::TEXTURE_2D,
                0,
                0,
                0,
                POSE_WIDTH as i32,
                self.rows,
                glow::RGBA,
                glow::FLOAT,
                glow::PixelUnpackData::Slice(Some(bytes(texels))),
            );
        }
    }

    pub fn free(self, gl: &glow::Context) {
        // SAFETY: the texture came from this context.
        unsafe { gl.delete_texture(self.texture) }
    }
}

struct ShadowMap {
    texture: glow::Texture,
    target: glow::Framebuffer,
}

impl ShadowMap {
    /// Empty, which means full sun. Leaves its texture bound.
    fn new(gl: &glow::Context) -> Result<Self, String> {
        // SAFETY: the context is alive.
        unsafe {
            use glow::*;
            let texture = gl.create_texture()?;
            gl.bind_texture(TEXTURE_2D, Some(texture));
            let n = SHADOW_SIZE as i32;
            gl.tex_storage_2d(TEXTURE_2D, 1, DEPTH_COMPONENT24, n, n);
            for (key, value) in [
                (TEXTURE_MIN_FILTER, LINEAR),
                (TEXTURE_MAG_FILTER, LINEAR),
                (TEXTURE_WRAP_S, CLAMP_TO_EDGE),
                (TEXTURE_WRAP_T, CLAMP_TO_EDGE),
                (TEXTURE_COMPARE_MODE, COMPARE_REF_TO_TEXTURE),
                (TEXTURE_COMPARE_FUNC, LEQUAL),
            ] {
                gl.tex_parameter_i32(TEXTURE_2D, key, value as i32);
            }
            let target = gl.create_framebuffer()?;
            gl.bind_framebuffer(FRAMEBUFFER, Some(target));
            let depth = Some(texture);
            gl.framebuffer_texture_2d(FRAMEBUFFER, DEPTH_ATTACHMENT, TEXTURE_2D, depth, 0);
            gl.clear(DEPTH_BUFFER_BIT);
            gl.bind_framebuffer(FRAMEBUFFER, None);
            Ok(Self { texture, target })
        }
    }
}

/// The surface pattern and the shadow maps, with everything else that never changes.
pub struct Fixed {
    pub pattern: glow::Texture,
    /// The shade that things and houses lay on the lawn.
    yard: glow::Texture,
    pub detail: Detail,
    pub sheet: Sheet,
    /// What the picture reads.
    shadows: ShadowMap,
    /// Only what stands still. Copying it is far cheaper than drawing it again.
    still_shadows: ShadowMap,
    pub empty: glow::VertexArray,
    pub sprites: (glow::VertexArray, glow::Buffer),
}

impl Fixed {
    pub fn new(gl: &glow::Context) -> Result<Self, String> {
        // SAFETY: the context is alive, and the sizes match the data.
        unsafe {
            use glow::*;
            let pattern = gl.create_texture()?;
            gl.active_texture(TEXTURE0);
            gl.bind_texture(TEXTURE_2D, Some(pattern));
            let n = texture::SIZE as i32;
            let texels = texture::pattern();
            gl.tex_image_2d(
                TEXTURE_2D,
                0,
                RGBA8 as i32,
                n,
                n,
                0,
                RGBA,
                UNSIGNED_BYTE,
                PixelUnpackData::Slice(Some(&texels)),
            );
            gl.generate_mipmap(TEXTURE_2D);
            gl.tex_parameter_i32(TEXTURE_2D, TEXTURE_MIN_FILTER, LINEAR_MIPMAP_LINEAR as i32);

            let detail = Detail::new(gl)?;
            let sheet = Sheet::new(gl)?;

            let yard = gl.create_texture()?;
            gl.active_texture(TEXTURE0 + YARD);
            gl.bind_texture(TEXTURE_2D, Some(yard));
            gl.tex_storage_2d(TEXTURE_2D, 1, RG8, yard::SIZE.0 as i32, yard::SIZE.1 as i32);
            for (key, value) in [
                (TEXTURE_MIN_FILTER, LINEAR),
                (TEXTURE_WRAP_S, CLAMP_TO_EDGE),
                (TEXTURE_WRAP_T, CLAMP_TO_EDGE),
            ] {
                gl.tex_parameter_i32(TEXTURE_2D, key, value as i32);
            }

            gl.active_texture(TEXTURE1);
            let shadows = ShadowMap::new(gl)?;
            let still_shadows = ShadowMap::new(gl)?;

            let sprites = (gl.create_vertex_array()?, gl.create_buffer()?);
            gl.bind_vertex_array(Some(sprites.0));
            gl.bind_buffer(ARRAY_BUFFER, Some(sprites.1));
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
                pattern,
                yard,
                detail,
                sheet,
                shadows,
                still_shadows,
                empty: gl.create_vertex_array()?,
                sprites,
            })
        }
    }

    /// Takes the shade of a new lawn from [`yard::bake`].
    pub fn set_yard(&self, gl: &glow::Context, texels: &[u8]) {
        let (w, h) = yard::SIZE;
        assert_eq!(texels.len(), w * h * 2);
        // SAFETY: the length was just checked against the texture's size.
        unsafe {
            gl.active_texture(glow::TEXTURE0 + YARD);
            gl.bind_texture(glow::TEXTURE_2D, Some(self.yard));
            gl.tex_sub_image_2d(
                glow::TEXTURE_2D,
                0,
                0,
                0,
                w as i32,
                h as i32,
                glow::RG,
                glow::UNSIGNED_BYTE,
                glow::PixelUnpackData::Slice(Some(texels)),
            );
        }
    }

    /// Clears the map of still things and draws into it until [`Self::end_shadows`].
    pub fn begin_still_shadows(&self, gl: &glow::Context, empty: bool) {
        self.begin_shadows(gl, &self.still_shadows);
        if empty {
            // SAFETY: a plain call on a live context.
            unsafe { gl.clear(glow::DEPTH_BUFFER_BIT) };
        }
    }

    /// Starts the picture's map from the still things. More can be drawn on top until
    /// [`Self::end_shadows`].
    pub fn begin_moving_shadows(&self, gl: &glow::Context) {
        self.begin_shadows(gl, &self.shadows);
        let n = SHADOW_SIZE as i32;
        // SAFETY: both maps have this size and the same format.
        unsafe {
            gl.bind_framebuffer(glow::READ_FRAMEBUFFER, Some(self.still_shadows.target));
            let (bits, filter) = (glow::DEPTH_BUFFER_BIT, glow::NEAREST);
            gl.blit_framebuffer(0, 0, n, n, 0, 0, n, n, bits, filter);
            gl.bind_framebuffer(glow::READ_FRAMEBUFFER, Some(self.shadows.target));
        }
    }

    fn begin_shadows(&self, gl: &glow::Context, map: &ShadowMap) {
        // SAFETY: the framebuffer came from this context.
        unsafe {
            gl.bind_framebuffer(glow::FRAMEBUFFER, Some(map.target));
            gl.viewport(0, 0, SHADOW_SIZE as i32, SHADOW_SIZE as i32);
            gl.enable(glow::DEPTH_TEST);
            gl.depth_mask(true);
            gl.disable(glow::BLEND);
            // The lawn has no underside, so both faces must block the sun.
            gl.disable(glow::CULL_FACE);
            gl.enable(glow::POLYGON_OFFSET_FILL);
            gl.polygon_offset(2.0, 4.0);
        }
    }

    pub fn end_shadows(&self, gl: &glow::Context) {
        // SAFETY: plain state changes on a live context.
        unsafe {
            gl.disable(glow::POLYGON_OFFSET_FILL);
            gl.bind_framebuffer(glow::FRAMEBUFFER, None);
        }
    }

    /// Clears the picture and sets the state for solid models.
    pub fn begin_picture(&self, gl: &glow::Context, size: (u32, u32), clear: [f32; 3]) {
        // SAFETY: plain state changes on a live context; the textures came from it.
        unsafe {
            gl.viewport(0, 0, size.0 as i32, size.1 as i32);
            gl.depth_mask(true);
            gl.clear_color(clear[0], clear[1], clear[2], 1.0);
            gl.clear(glow::COLOR_BUFFER_BIT | glow::DEPTH_BUFFER_BIT);
            gl.enable(glow::DEPTH_TEST);
            gl.depth_func(glow::LEQUAL);
            gl.enable(glow::CULL_FACE);
            gl.disable(glow::BLEND);
            self.detail.bind(gl);
            gl.active_texture(glow::TEXTURE0 + YARD);
            gl.bind_texture(glow::TEXTURE_2D, Some(self.yard));
            gl.active_texture(glow::TEXTURE1);
            gl.bind_texture(glow::TEXTURE_2D, Some(self.shadows.texture));
            gl.active_texture(glow::TEXTURE0);
            gl.bind_texture(glow::TEXTURE_2D, Some(self.pattern));
        }
    }

    /// Whether thin things such as leaves also show from behind.
    pub fn both_sides(&self, gl: &glow::Context, on: bool) {
        // SAFETY: a plain state change on a live context.
        unsafe {
            if on {
                gl.disable(glow::CULL_FACE);
            } else {
                gl.enable(glow::CULL_FACE);
            }
        }
    }

    /// Fills what is still empty with the bound sky program.
    pub fn draw_sky(&self, gl: &glow::Context) {
        // SAFETY: the sky's vertex shader needs no buffers.
        unsafe {
            gl.bind_vertex_array(Some(self.empty));
            gl.draw_arrays(glow::TRIANGLES, 0, 3);
        }
    }

    /// From here on, one sees through the models.
    pub fn begin_glass(&self, gl: &glow::Context, strength: f32) {
        // SAFETY: plain state changes on a live context.
        unsafe {
            gl.enable(glow::BLEND);
            gl.blend_color(0.0, 0.0, 0.0, strength);
            gl.blend_func_separate(
                glow::CONSTANT_ALPHA,
                glow::ONE_MINUS_CONSTANT_ALPHA,
                glow::ZERO,
                glow::ONE,
            );
            gl.depth_mask(false);
        }
    }

    pub fn end_glass(&self, gl: &glow::Context) {
        // SAFETY: plain state changes on a live context.
        unsafe {
            gl.disable(glow::BLEND);
            gl.depth_mask(true);
        }
    }

    /// From here on, models cover everything that was drawn before.
    pub fn begin_hands(&self, gl: &glow::Context) {
        // SAFETY: plain state changes on a live context.
        unsafe {
            // In front of everything, but the rest of the depth stays for the dark corners.
            gl.depth_range_f32(0.0, HANDS);
            gl.enable(glow::CULL_FACE);
            gl.disable(glow::BLEND);
        }
    }

    pub fn end_hands(&self, gl: &glow::Context) {
        // SAFETY: a plain state change on a live context.
        unsafe { gl.depth_range_f32(0.0, 1.0) };
    }

    /// Draws sprites with the bound sprite program, over the finished picture.
    pub fn draw_sprites(&self, gl: &glow::Context, sprites: &[Sprite]) {
        let sprites = &sprites[..sprites.len().min(MAX_SPRITES)];
        // SAFETY: the buffer holds MAX_SPRITES.
        unsafe {
            gl.enable(glow::BLEND);
            // The alpha of the picture is a distance and stays.
            gl.blend_func_separate(
                glow::SRC_ALPHA,
                glow::ONE_MINUS_SRC_ALPHA,
                glow::ZERO,
                glow::ONE,
            );
            gl.depth_mask(false);
            gl.disable(glow::CULL_FACE);
            gl.bind_vertex_array(Some(self.sprites.0));
            gl.bind_buffer(glow::ARRAY_BUFFER, Some(self.sprites.1));
            gl.buffer_sub_data_u8_slice(glow::ARRAY_BUFFER, 0, bytes(sprites));
            gl.draw_arrays_instanced(glow::TRIANGLE_STRIP, 0, 4, sprites.len() as i32);
            gl.depth_mask(true);
        }
    }
}

/// The clouds and cracks of [`texture::Sheet`], made in parts because all of it at once takes a
/// tenth of a second.
pub struct Sheet {
    source: texture::Sheet,
    texture: glow::Texture,
    rows: usize,
}

impl Sheet {
    fn new(gl: &glow::Context) -> Result<Self, String> {
        let n = texture::SHEET as i32;
        // SAFETY: the context is alive.
        let texture = unsafe {
            use glow::*;
            let texture = gl.create_texture()?;
            gl.active_texture(TEXTURE0 + SHEET);
            gl.bind_texture(TEXTURE_2D, Some(texture));
            gl.tex_storage_2d(TEXTURE_2D, n.ilog2() as i32 + 1, RG8, n, n);
            gl.tex_parameter_i32(TEXTURE_2D, TEXTURE_MIN_FILTER, LINEAR_MIPMAP_LINEAR as i32);
            texture
        };
        Ok(Self {
            source: texture::Sheet::default(),
            texture,
            rows: 0,
        })
    }

    /// Makes the next `count` rows. True once all are there.
    pub fn make(&mut self, gl: &glow::Context, count: usize) -> bool {
        let n = texture::SHEET;
        if self.rows < n {
            let end = (self.rows + count).min(n);
            let texels = self.source.rows(self.rows..end);
            // SAFETY: the rows are inside the texture, and `texels` has two bytes for each texel.
            unsafe {
                gl.active_texture(glow::TEXTURE0 + SHEET);
                gl.bind_texture(glow::TEXTURE_2D, Some(self.texture));
                gl.tex_sub_image_2d(
                    glow::TEXTURE_2D,
                    0,
                    0,
                    self.rows as i32,
                    n as i32,
                    (end - self.rows) as i32,
                    glow::RG,
                    glow::UNSIGNED_BYTE,
                    glow::PixelUnpackData::Slice(Some(&texels)),
                );
                if end == n {
                    gl.generate_mipmap(glow::TEXTURE_2D);
                }
            }
            self.rows = end;
        }
        self.rows == n
    }
}

/// The light of [`wars_art::daylight`] for each half metre of the plot.
pub struct Volume {
    texture: glow::Texture,
}

impl Volume {
    /// Texture slot that the shaders read it from.
    pub const SLOT: u32 = 8;

    /// Four bytes for each of the `size` blocks.
    pub fn new(gl: &glow::Context, size: IVec3, texels: &[u8]) -> Result<Self, String> {
        // SAFETY: the context is alive.
        let volume = unsafe {
            use glow::*;
            let texture = gl.create_texture()?;
            gl.active_texture(TEXTURE0 + Self::SLOT);
            gl.bind_texture(TEXTURE_3D, Some(texture));
            gl.tex_storage_3d(TEXTURE_3D, 1, RGBA8, size.x, size.y, size.z);
            for (key, value) in [
                (TEXTURE_MIN_FILTER, LINEAR),
                (TEXTURE_MAG_FILTER, LINEAR),
                (TEXTURE_WRAP_S, CLAMP_TO_EDGE),
                (TEXTURE_WRAP_T, CLAMP_TO_EDGE),
                (TEXTURE_WRAP_R, CLAMP_TO_EDGE),
            ] {
                gl.tex_parameter_i32(TEXTURE_3D, key, value as i32);
            }
            Self { texture }
        };
        let all = Region {
            low: IVec3::ZERO,
            high: size,
        };
        volume.write(gl, all, texels);
        Ok(volume)
    }

    /// Changes a part of it. `texels` hold only that part.
    pub fn write(&self, gl: &glow::Context, part: Region, texels: &[u8]) {
        let (low, size) = (part.low, part.size());
        assert_eq!(texels.len() as i32, 4 * size.element_product());
        // SAFETY: the length was just checked, and WebGL checks the place.
        unsafe {
            gl.active_texture(glow::TEXTURE0 + Self::SLOT);
            gl.bind_texture(glow::TEXTURE_3D, Some(self.texture));
            gl.tex_sub_image_3d(
                glow::TEXTURE_3D,
                0,
                low.x,
                low.y,
                low.z,
                size.x,
                size.y,
                size.z,
                glow::RGBA,
                glow::UNSIGNED_BYTE,
                glow::PixelUnpackData::Slice(Some(texels)),
            );
        }
    }

    pub fn free(self, gl: &glow::Context) {
        // SAFETY: the texture came from this context.
        unsafe { gl.delete_texture(self.texture) }
    }
}

/// The layers of [`detail`]. They start plain and are made one by one, because all of them at once
/// take a tenth of a second.
pub struct Detail {
    texture: glow::Texture,
    made: usize,
    /// Whether the graphics card can keep surfaces sharp that are seen at a slant.
    slants: bool,
    /// It does so now.
    sharp: bool,
}

impl Detail {
    /// Texture slot that the shaders read it from.
    pub const SLOT: u32 = 3;

    /// # Errors
    /// If the graphics card is out of memory.
    pub fn new(gl: &glow::Context) -> Result<Self, String> {
        let n = detail::SIZE as i32;
        let levels = detail::SIZE.ilog2() as i32 + 1;
        // SAFETY: the context is alive and used only on this thread.
        let (texture, slants) = unsafe {
            use glow::*;
            let texture = gl.create_texture()?;
            gl.active_texture(TEXTURE0 + Self::SLOT);
            gl.bind_texture(TEXTURE_2D_ARRAY, Some(texture));
            gl.tex_storage_3d(TEXTURE_2D_ARRAY, levels, RGBA8, n, n, detail::LAYERS as i32);
            let set = |name, value| gl.tex_parameter_i32(TEXTURE_2D_ARRAY, name, value);
            set(TEXTURE_MIN_FILTER, LINEAR_MIPMAP_LINEAR as i32);
            let slants = gl
                .supported_extensions()
                .contains("EXT_texture_filter_anisotropic");
            (texture, slants)
        };
        let new = Self {
            texture,
            made: 0,
            slants,
            sharp: false,
        };
        let plain = detail::PLAIN.repeat(detail::SIZE * detail::SIZE);
        for layer in 0..detail::LAYERS {
            new.set(gl, layer, &plain);
        }
        new.shrink(gl);
        Ok(new)
    }

    fn set(&self, gl: &glow::Context, layer: usize, texels: &[u8]) {
        let n = detail::SIZE as i32;
        // SAFETY: a layer has this size.
        unsafe {
            use glow::*;
            gl.active_texture(TEXTURE0 + Self::SLOT);
            gl.bind_texture(TEXTURE_2D_ARRAY, Some(self.texture));
            gl.tex_sub_image_3d(
                TEXTURE_2D_ARRAY,
                0,
                0,
                0,
                layer as i32,
                n,
                n,
                1,
                RGBA,
                UNSIGNED_BYTE,
                PixelUnpackData::Slice(Some(texels)),
            );
        }
    }

    /// Makes the smaller copies for surfaces far away.
    fn shrink(&self, gl: &glow::Context) {
        // SAFETY: the texture came from this context.
        unsafe {
            gl.active_texture(glow::TEXTURE0 + Self::SLOT);
            gl.bind_texture(glow::TEXTURE_2D_ARRAY, Some(self.texture));
            gl.generate_mipmap(glow::TEXTURE_2D_ARRAY);
        }
    }

    /// Makes the next `count` layers. True once all are there.
    pub fn make(&mut self, gl: &glow::Context, count: usize) -> bool {
        let end = (self.made + count).min(detail::LAYERS);
        for layer in self.made..end {
            self.set(gl, layer, &detail::layer(Material::ALL[layer]));
        }
        if self.made < end && end == detail::LAYERS {
            self.shrink(gl);
        }
        self.made = end;
        end == detail::LAYERS
    }

    /// Floors and walls stay sharp when seen at a slant. This is a sixth of the drawing time on a
    /// PC without a graphics card, so such a PC does without most of it.
    pub fn sharpen(&mut self, gl: &glow::Context, sharp: bool) {
        if self.slants && self.sharp != sharp {
            self.sharp = sharp;
            let reads = if sharp { 8 } else { 2 };
            // SAFETY: the texture came from this context, which has the extension.
            unsafe {
                gl.active_texture(glow::TEXTURE0 + Self::SLOT);
                gl.bind_texture(glow::TEXTURE_2D_ARRAY, Some(self.texture));
                let name = glow::TEXTURE_MAX_ANISOTROPY_EXT;
                gl.tex_parameter_i32(glow::TEXTURE_2D_ARRAY, name, reads);
            }
        }
    }

    pub fn bind(&self, gl: &glow::Context) {
        // SAFETY: the texture came from this context.
        unsafe {
            gl.active_texture(glow::TEXTURE0 + Self::SLOT);
            gl.bind_texture(glow::TEXTURE_2D_ARRAY, Some(self.texture));
        }
    }
}

/// Tells the bound vertex array how a [`Vertex`] in the bound buffer is laid out.
pub fn describe_vertices(gl: &glow::Context) {
    let step = Vertex::STRIDE as i32;
    // SAFETY: offsets and types match `Vertex`.
    unsafe {
        gl.vertex_attrib_pointer_f32(0, 3, glow::FLOAT, false, step, 0);
        gl.vertex_attrib_pointer_f32(1, 4, glow::BYTE, true, step, 12);
        gl.vertex_attrib_pointer_f32(2, 4, glow::UNSIGNED_BYTE, true, step, 16);
        gl.vertex_attrib_pointer_f32(3, 4, glow::UNSIGNED_BYTE, false, step, 20);
        for i in 0..4 {
            gl.enable_vertex_attrib_array(i);
        }
    }
}

/// Middle and radius of a ball around a mesh.
pub fn ball(mesh: &Mesh) -> (Vec3, f32) {
    let (lo, hi) = mesh.bounds().unwrap_or_default();
    ((lo + hi) * 0.5, (hi - lo).length() * 0.5)
}

pub fn ball_seen(view_proj: &Mat4, middle: Vec3, radius: f32) -> bool {
    let w = view_proj.row(3);
    (0..3).map(|i| view_proj.row(i)).all(|side| {
        [w + side, w - side].iter().all(|plane: &Vec4| {
            plane.dot(middle.extend(1.0)) >= -radius * plane.truncate().length()
        })
    })
}

/// Plain data that may be read as bytes: no padding and no pointers.
pub trait Plain: Copy {}
impl Plain for Vertex {}
impl Plain for Sprite {}
impl Plain for u32 {}
impl Plain for f32 {}

pub fn bytes<T: Plain>(v: &[T]) -> &[u8] {
    // SAFETY: `Plain` types have no padding, and the length is the size of the slice.
    unsafe { std::slice::from_raw_parts(v.as_ptr().cast(), size_of_val(v)) }
}

/// Matrices as the numbers that WebGL takes.
pub fn floats(m: &[Mat4]) -> &[f32] {
    // SAFETY: Mat4 is sixteen f32 in column order.
    unsafe { std::slice::from_raw_parts(m.as_ptr().cast(), m.len() * 16) }
}
