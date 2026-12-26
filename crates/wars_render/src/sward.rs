//! Draws the blades of grass near the eye, see [`wars_art::sward`].
#![expect(unsafe_code, reason = "every WebGL call in glow is unsafe")]

use glam::{Mat4, Quat, Vec2, Vec3};
use glow::HasContext;
use wars_art::garden::Turf;
use wars_art::mesh::Mesh;
use wars_art::shader::MAX_JOINTS;
use wars_art::sward::{self, REACH, SIZE, SQUARE, Sward};

use crate::dress::SoilVertex;
use crate::gl::{Model, Program, TURF, ball_seen, floats};

/// Squares whose middle is closer than this have all their blades, in metres.
const NEAR: f32 = 3.6;

pub struct Meadow {
    square: Option<Model>,
    texture: glow::Texture,
    sward: Option<Sward>,
    half: Vec2,
    /// The corners of the soil that came before there was a map, by chunk.
    early: Vec<Vec<Vec3>>,
}

impl Meadow {
    pub fn new(gl: &glow::Context) -> Result<Self, String> {
        // SAFETY: the context is alive.
        let texture = unsafe {
            use glow::*;
            let texture = gl.create_texture()?;
            gl.active_texture(TEXTURE0 + TURF);
            gl.bind_texture(TEXTURE_2D, Some(texture));
            gl.tex_storage_2d(TEXTURE_2D, 1, RGBA8, SIZE.0 as i32, SIZE.1 as i32);
            for (key, value) in [
                (TEXTURE_MIN_FILTER, LINEAR),
                (TEXTURE_WRAP_S, CLAMP_TO_EDGE),
                (TEXTURE_WRAP_T, CLAMP_TO_EDGE),
            ] {
                gl.tex_parameter_i32(TEXTURE_2D, key, value as i32);
            }
            texture
        };
        Ok(Self {
            square: None,
            texture,
            sward: None,
            half: Vec2::ONE,
            early: Vec::new(),
        })
    }

    /// Another level: nothing grows until [`Self::plant`].
    pub fn clear(&mut self) {
        self.sward = None;
        self.early.clear();
    }

    /// The same level again. All its soil comes again too.
    pub fn restart(&mut self) {
        self.early.clear();
    }

    /// Takes the same as [`Sward::new`].
    pub fn plant(&mut self, half: Vec2, turf: &Turf, garden: &Mesh, houses: &[(f32, Vec2)]) {
        let mut sward = Sward::new(half, turf, garden, houses);
        for corners in self.early.drain(..) {
            sward.soil(corners.into_iter());
        }
        (self.sward, self.half) = (Some(sward), half);
    }

    /// Call it when a chunk of soil changes.
    pub fn soil(&mut self, chunk: usize, vertices: &[SoilVertex]) {
        let corners = vertices.iter().map(|v| Vec3::from(v.position));
        if let Some(sward) = &mut self.sward {
            sward.soil(corners);
        } else {
            if chunk >= self.early.len() {
                self.early.resize_with(chunk + 1, Vec::new);
            }
            self.early[chunk] = corners.collect();
        }
    }

    /// Draws the squares around `eye` with the program of models with joints, which is bound.
    /// `grown` is how much of the blades shows. Returns draw calls and triangles.
    pub fn draw(
        &mut self,
        gl: &glow::Context,
        program: &Program,
        camera: &Mat4,
        eye: Vec3,
        grown: f32,
    ) -> (u32, u32) {
        let Some(sward) = &mut self.sward else {
            return (0, 0);
        };
        if grown <= 0.0 || eye.y > REACH[1] || eye.y < -0.3 {
            return (0, 0);
        }
        let square = match &mut self.square {
            Some(square) => square,
            none => match Model::new(gl, &sward::square()) {
                Ok(square) => none.insert(square),
                Err(_) => return (0, 0),
            },
        };
        // SAFETY: the rows are inside the texture, with four bytes for each texel.
        unsafe {
            gl.active_texture(glow::TEXTURE0 + TURF);
            gl.bind_texture(glow::TEXTURE_2D, Some(self.texture));
            if let Some((rows, texels)) = sward.changes() {
                gl.tex_sub_image_2d(
                    glow::TEXTURE_2D,
                    0,
                    0,
                    rows.start as i32,
                    SIZE.0 as i32,
                    rows.len() as i32,
                    glow::RGBA,
                    glow::UNSIGNED_BYTE,
                    glow::PixelUnpackData::Slice(Some(texels)),
                );
            }
        }
        let mut squares = around(self.half, eye, camera);
        squares.sort_by(|a, b| a.0.total_cmp(&b.0));
        squares.truncate(MAX_JOINTS);
        let near = squares.partition_point(|(away, _)| *away < NEAR);
        program.set(gl, "u_grow", &[REACH[0], REACH[1], grown, 1.0]);
        let mut cost = (0, 0);
        // SAFETY: plain state changes on a live context.
        unsafe { gl.disable(glow::CULL_FACE) };
        for (squares, near) in [(&squares[..near], true), (&squares[near..], false)] {
            if squares.is_empty() {
                continue;
            }
            let mut places = [Mat4::IDENTITY; MAX_JOINTS];
            for (to, (_, place)) in places.iter_mut().zip(squares) {
                *to = *place;
            }
            program.set(gl, "u_joints", floats(&places));
            let triangles = sward::triangles(near);
            square.draw_first_copies(gl, triangles, squares.len());
            cost.0 += 1;
            cost.1 += triangles * squares.len() as u32;
        }
        // SAFETY: as above.
        unsafe { gl.enable(glow::CULL_FACE) };
        program.set(gl, "u_grow", &[0.0; 4]);
        program.set(gl, "u_joints", floats(&[Mat4::IDENTITY; MAX_JOINTS]));
        cost
    }
}

/// The squares of grass that one can see: how far each is from the eye, and its place. Each is
/// turned another way, so that nobody sees the same one twice.
fn around(half: Vec2, eye: Vec3, camera: &Mat4) -> Vec<(f32, Mat4)> {
    let at = Vec2::new(eye.x, eye.z);
    let reach = (REACH[1] / SQUARE).ceil() as i32;
    let middle = (at / SQUARE).floor().as_ivec2();
    let mut found = Vec::new();
    for i in 0..(2 * reach + 1).pow(2) {
        let side = 2 * reach + 1;
        let cell = middle + glam::IVec2::new(i % side - reach, i / side - reach);
        let p = (cell.as_vec2() + 0.5) * SQUARE;
        let gap = ((p - at).abs() - SQUARE * 0.5).max(Vec2::ZERO).length();
        let out = (p.abs() - SQUARE * 0.5).cmpgt(half).any();
        let spot = Vec3::new(p.x, 0.0, p.y);
        if gap > REACH[1] || out || !ball_seen(camera, spot, SQUARE * 0.72) {
            continue;
        }
        let turns = (cell.x * 7 + cell.y * 13).rem_euclid(4);
        let turn = Quat::from_rotation_y(turns as f32 * std::f32::consts::FRAC_PI_2);
        found.push((p.distance(at), Mat4::from_rotation_translation(turn, spot)));
    }
    found
}
