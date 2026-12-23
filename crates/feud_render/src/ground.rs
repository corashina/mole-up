//! All soil in one pair of buffers, so that neighbouring chunks draw in one call.
#![expect(unsafe_code, reason = "every WebGL call in glow is unsafe")]

use feud_art::mesh::{Mesh, Vertex};
use glam::{Mat4, Vec3};
use glow::HasContext;
use std::ops::Range;

use crate::gl::{ball, ball_seen, bytes, describe_vertices};

/// Soil deeper than this below the lawn shows only where someone has dug, in metres.
const HOLE: f32 = 0.1;

/// Part of a buffer, counted in elements.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Block {
    start: usize,
    size: usize,
}

impl Block {
    fn end(self) -> usize {
        self.start + self.size
    }
}

/// Hands out parts of a buffer that can grow.
#[derive(Debug, Default)]
struct Shelf {
    end: usize,
    free: Vec<Block>,
}

impl Shelf {
    fn take(&mut self, size: usize) -> Block {
        if let Some(i) = self.free.iter().position(|b| b.size >= size) {
            return self.free.swap_remove(i);
        }
        let block = Block {
            start: self.end,
            size,
        };
        self.end = block.end();
        block
    }
}

struct Chunk {
    vertices: Block,
    indices: Block,
    /// Without the padding.
    triangles: u32,
    ball: (Vec3, f32),
    /// Someone has dug here.
    dug: bool,
}

pub struct Ground {
    array: glow::VertexArray,
    /// Vertices and indices, with the number of elements that fit in each.
    buffers: [(glow::Buffer, usize); 2],
    shelves: [Shelf; 2],
    chunks: Vec<Option<Chunk>>,
    /// Kept to save memory work.
    padded: Vec<u32>,
}

impl Ground {
    pub fn new(gl: &glow::Context) -> Result<Self, String> {
        // SAFETY: the context is alive.
        let (array, vertices, indices) = unsafe {
            (
                gl.create_vertex_array()?,
                gl.create_buffer()?,
                gl.create_buffer()?,
            )
        };
        Ok(Self {
            array,
            buffers: [(vertices, 0), (indices, 0)],
            shelves: Default::default(),
            chunks: Vec::new(),
            padded: Vec::new(),
        })
    }

    pub fn clear(&mut self) {
        self.chunks.clear();
        self.shelves = Default::default();
    }

    /// Sets or replaces a chunk. An empty mesh removes it.
    pub fn set(&mut self, gl: &glow::Context, number: usize, mesh: &Mesh) -> Result<(), String> {
        if number >= self.chunks.len() {
            self.chunks.resize_with(number + 1, || None);
        }
        let old = self.chunks[number].take();
        if mesh.indices.is_empty() {
            self.give_back(old);
            return Ok(());
        }
        let need = [mesh.vertices.len(), mesh.indices.len()];
        let [vertices, indices] = match old {
            Some(c) if c.vertices.size >= need[0] && c.indices.size >= need[1] => {
                [c.vertices, c.indices]
            }
            old => {
                // A chunk that outgrew its place gets room for more digging.
                let room = if old.is_some() {
                    need.map(|n| n * 2)
                } else {
                    need
                };
                self.give_back(old);
                let room = [room[0], room[1].next_multiple_of(3)];
                [self.shelves[0].take(room[0]), self.shelves[1].take(room[1])]
            }
        };
        self.fit(gl)?;
        // Unused indices repeat one corner. Such triangles have no area and cost next to nothing.
        let first = vertices.start as u32;
        self.padded.clear();
        self.padded.extend(mesh.indices.iter().map(|i| i + first));
        self.padded.resize(indices.size, first);
        // SAFETY: `fit` made both buffers large enough for the two blocks.
        unsafe {
            gl.bind_vertex_array(Some(self.array));
            gl.bind_buffer(glow::ARRAY_BUFFER, Some(self.buffers[0].0));
            gl.buffer_sub_data_u8_slice(
                glow::ARRAY_BUFFER,
                (vertices.start * size_of::<Vertex>()) as i32,
                bytes(&mesh.vertices),
            );
            gl.buffer_sub_data_u8_slice(
                glow::ELEMENT_ARRAY_BUFFER,
                (indices.start * size_of::<u32>()) as i32,
                bytes(&self.padded),
            );
            gl.bind_vertex_array(None);
        }
        self.chunks[number] = Some(Chunk {
            vertices,
            indices,
            triangles: need[1] as u32 / 3,
            ball: ball(mesh),
            dug: mesh.vertices.iter().any(|v| v.pos[1] < -HOLE),
        });
        Ok(())
    }

    fn give_back(&mut self, chunk: Option<Chunk>) {
        if let Some(chunk) = chunk {
            self.shelves[0].free.push(chunk.vertices);
            self.shelves[1].free.push(chunk.indices);
        }
    }

    /// Moves the soil to larger buffers if the shelves outgrew them.
    fn fit(&mut self, gl: &glow::Context) -> Result<(), String> {
        let sizes = [size_of::<Vertex>(), size_of::<u32>()];
        let targets = [glow::ARRAY_BUFFER, glow::ELEMENT_ARRAY_BUFFER];
        for i in 0..2 {
            let (old, room) = self.buffers[i];
            let end = self.shelves[i].end;
            if end <= room {
                continue;
            }
            let more = (end * 2).max(1 << 15);
            // SAFETY: the copy stays inside both buffers, and the vertex array gets the new ones.
            unsafe {
                let new = gl.create_buffer()?;
                gl.bind_vertex_array(Some(self.array));
                gl.bind_buffer(targets[i], Some(new));
                gl.buffer_data_size(targets[i], (more * sizes[i]) as i32, glow::DYNAMIC_DRAW);
                if room > 0 {
                    gl.bind_buffer(glow::COPY_READ_BUFFER, Some(old));
                    let length = (room * sizes[i]) as i32;
                    gl.copy_buffer_sub_data(glow::COPY_READ_BUFFER, targets[i], 0, 0, length);
                    gl.bind_buffer(glow::COPY_READ_BUFFER, None);
                }
                if i == 0 {
                    describe_vertices(gl);
                }
                gl.bind_vertex_array(None);
                gl.delete_buffer(old);
                self.buffers[i] = (new, more);
            }
        }
        Ok(())
    }

    /// Draws the chunks that can show up in a view. Returns draw calls and triangles.
    pub fn draw(&self, gl: &glow::Context, view_proj: &Mat4) -> (u32, u32) {
        self.draw_some(gl, view_proj, |_| true)
    }

    /// Draws only what throws a shadow, in two halves. A lawn without holes throws none.
    pub fn draw_shadow(&self, gl: &glow::Context, view_proj: &Mat4, second: bool) -> (u32, u32) {
        let half = self.shelves[1].end / 2;
        let dug: Vec<_> = self.chunks.iter().flatten().filter(|c| c.dug).collect();
        self.draw_some(gl, view_proj, |c| {
            // The lawn next to a hole keeps the sun out of it.
            let near = |d: &&Chunk| d.ball.0.distance(c.ball.0) < d.ball.1 + c.ball.1;
            (c.indices.start >= half) == second && dug.iter().any(near)
        })
    }

    fn draw_some(
        &self,
        gl: &glow::Context,
        view_proj: &Mat4,
        wanted: impl Fn(&Chunk) -> bool,
    ) -> (u32, u32) {
        let mut triangles = 0;
        let seen = self.chunks.iter().flatten().filter(|c| {
            let seen = ball_seen(view_proj, c.ball.0, c.ball.1) && wanted(c);
            triangles += if seen { c.triangles } else { 0 };
            seen
        });
        let runs = runs(seen.map(|c| c.indices));
        // SAFETY: every run holds indices that `set` wrote.
        unsafe {
            gl.bind_vertex_array(Some(self.array));
            for run in &runs {
                gl.draw_elements(
                    glow::TRIANGLES,
                    run.len() as i32,
                    glow::UNSIGNED_INT,
                    (run.start * size_of::<u32>()) as i32,
                );
            }
        }
        (runs.len() as u32, triangles)
    }
}

/// Joins blocks that touch.
fn runs(blocks: impl Iterator<Item = Block>) -> Vec<Range<usize>> {
    let mut blocks: Vec<Block> = blocks.collect();
    blocks.sort_unstable_by_key(|b| b.start);
    let mut runs: Vec<Range<usize>> = Vec::new();
    for block in blocks {
        match runs.last_mut() {
            Some(run) if run.end == block.start => run.end = block.end(),
            _ => runs.push(block.start..block.end()),
        }
    }
    runs
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn touching_blocks_draw_together() {
        let block = |start, size| Block { start, size };
        let found = runs([block(30, 6), block(0, 12), block(12, 9)].into_iter());
        assert_eq!(found, [0..21, 30..36]);
    }

    #[test]
    fn a_shelf_uses_free_places_again() {
        let mut shelf = Shelf::default();
        let (a, b) = (shelf.take(10), shelf.take(20));
        shelf.free.push(a);
        assert_eq!(shelf.take(15).start, b.end());
        assert_eq!(shelf.take(8), a);
        assert_eq!(shelf.end, 45);
    }
}
