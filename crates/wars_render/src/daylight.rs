//! Keeps the light that [`wars_art::daylight`] works out up to date while houses break. It does a
//! little in each frame, and new light fades in.

use glam::{IVec3, Mat3, Quat, Vec2, Vec3};
use wars_art::daylight::{Daylight, Region};
use wars_art::mesh::Mesh;
use wars_art::palette::Rgb;

use crate::dress::{Piece, PieceMaterial};
use crate::gl::Volume;

/// Work for a second of a fight, in cells that rays pass. At 60 frames that is less than a
/// millisecond in each, and half of it on a PC that is short of time. Longer frames do more, or the
/// light would be late.
const SECOND: f32 = 12_000_000.0;
const SLOW_SECOND: f32 = SECOND * 0.5;
/// The longest frame that counts, in seconds.
const LONG: f32 = 0.06;
/// The same while a fight loads.
const LOAD: usize = 1_500_000;
/// Triangles of a house that go into the copy in a second.
const TRIANGLES: f32 = 72_000.0;
/// Seconds from the first move of a piece to the first look, so that something has changed by then.
const WAIT: f32 = 0.25;
/// Seconds in which new light fades in.
const FADE: f32 = 0.5;
/// Pieces that moved by less than this let no light through, in metres.
pub const MOVED: f32 = 0.12;
/// Rubble and shade reach so far around a house, in metres.
const AROUND: f32 = 2.5;
/// What the lawn throws back.
const LAWN: Rgb = Rgb::hex(0x669544);

/// The pieces of a house as rays see them.
pub struct Solid {
    /// Three corners for each triangle, around the middle of their piece.
    corners: Vec<Vec3>,
    /// Where each piece ends in the corners, and its colour.
    pieces: Vec<(usize, Vec3)>,
}

impl Solid {
    pub fn new(pieces: &[Piece]) -> Self {
        let mut corners = Vec::new();
        let ends = pieces.iter().map(|piece| {
            // Glass lets rays through.
            if piece.material != PieceMaterial::Glass {
                corners.extend(piece.vertices.iter().map(|v| Vec3::from(v.position)));
            }
            (corners.len(), color(piece.material))
        });
        let pieces = ends.collect();
        Self { corners, pieces }
    }
}

/// What a piece throws back, inside and outside taken together.
fn color(material: PieceMaterial) -> Vec3 {
    match material {
        PieceMaterial::Wood => Vec3::new(0.50, 0.32, 0.18),
        PieceMaterial::Brick => Vec3::new(0.50, 0.28, 0.20),
        PieceMaterial::RoofTile => Vec3::new(0.40, 0.16, 0.12),
        _ => Vec3::splat(0.4),
    }
}

/// A house that rays can meet.
pub trait Stands {
    fn solid(&self) -> &Solid;
    /// Middle and turn of a piece on the plot.
    fn place(&self, piece: usize) -> (Vec3, Quat);
}

#[derive(Default)]
enum Stage {
    /// Waits for the garden and both houses, and then for something to break.
    #[default]
    Rest,
    /// The next piece of the next house. While a fight loads, one build covers both.
    Build {
        house: usize,
        last: usize,
        piece: usize,
    },
    Trace,
    /// How far the new light has come, from 0 to 1.
    Fade(f32),
}

pub struct Days {
    light: Daylight,
    /// Around each house.
    regions: [Region; 2],
    /// The first look at both houses is done.
    begun: bool,
    planted: bool,
    /// Seconds until each house needs a new look.
    due: [Option<f32>; 2],
    /// The parts of the plot that still wait for their first look. The houses go first.
    unseen: Vec<Region>,
    region: Region,
    stage: Stage,
    /// The light of the region before this look.
    before: Vec<u8>,
    between: Vec<u8>,
}

impl Days {
    /// `half` is half the size of the plot. Each house has its middle on z, its width and depth.
    pub fn new(half: Vec2, sun: Vec3, houses: [(f32, (f32, f32)); 2]) -> Self {
        let light = Daylight::new(half, sun, LAWN);
        let regions = houses.map(|(middle, (width, depth))| {
            let half = Vec3::new(width * 0.5 + AROUND, 0.0, depth * 0.5 + AROUND);
            let middle = Vec3::Z * middle;
            light.around(middle - half, middle + half + Vec3::Y * 100.0)
        });
        Self {
            region: light.everything(),
            light,
            regions,
            begun: false,
            planted: false,
            due: [None; 2],
            unseen: Vec::new(),
            stage: Stage::Rest,
            before: Vec::new(),
            between: Vec::new(),
        }
    }

    pub fn plant(&mut self, garden: &Mesh) {
        self.light.plant(garden);
        self.planted = true;
    }

    /// The first look is on the screen.
    pub fn ready(&self) -> bool {
        self.begun
    }

    /// The lowest corner on the plot, and what turns metres into a place in the texture. Until the
    /// first look is done, every place sees the whole sky.
    pub fn frame(&self) -> (Vec3, Vec3) {
        let (low, scale) = self.light.frame();
        (low, if self.begun { scale } else { Vec3::ZERO })
    }

    /// Call it when pieces of a house, by number, are no longer where the last look saw them.
    pub fn broke(&mut self, house: usize) {
        let _ = self.due[house].get_or_insert(WAIT);
    }

    /// Does the next part of the first look, which replaces the volume. Returns whether there was
    /// anything to do.
    ///
    /// # Errors
    /// If the graphics card is out of memory.
    pub fn load(
        &mut self,
        gl: &glow::Context,
        volume: &mut Volume,
        houses: &[impl Stands],
    ) -> Result<bool, String> {
        if self.begun || !self.planted || houses.len() < 2 {
            return Ok(false);
        }
        match self.stage {
            Stage::Rest => {
                let all = self.light.everything();
                self.light.clear(all);
                let [yours, theirs] = self.regions;
                let garden = all.without(yours).into_iter();
                self.unseen = garden.flat_map(|part| part.without(theirs)).collect();
                self.region = theirs;
                self.stage = Stage::Build {
                    house: 0,
                    last: 1,
                    piece: 0,
                };
            }
            Stage::Build { .. } => self.build(houses, usize::MAX),
            _ if self.light.trace(LOAD) => {}
            _ if self.region == self.regions[1] => {
                self.region = self.regions[0];
                self.light.look(self.region);
            }
            _ => {
                let new = Volume::new(gl, self.light.blocks(), self.light.texels())?;
                std::mem::replace(volume, new).free(gl);
                self.stage = Stage::Rest;
                self.begun = true;
            }
        }
        Ok(true)
    }

    /// Does the part of this frame. `quick` is for a PC with time to spare.
    pub fn follow(
        &mut self,
        gl: &glow::Context,
        volume: &Volume,
        houses: &[impl Stands],
        dt: f32,
        quick: bool,
    ) {
        if !self.begun {
            return;
        }
        for due in self.due.iter_mut().flatten() {
            *due -= dt;
        }
        let second = if quick { SECOND } else { SLOW_SECOND };
        match self.stage {
            Stage::Rest => {
                let waits = |i: &usize| self.due[*i].is_some_and(|due| due <= 0.0);
                // The one that waits longer goes first, so that both have their turn.
                let next = (0..houses.len())
                    .filter(waits)
                    .min_by(|a, b| self.due[*a].partial_cmp(&self.due[*b]).expect("no NaN"));
                if let Some(house) = next {
                    self.due[house] = None;
                    self.region = self.regions[house];
                    self.light.clear(self.region);
                    self.stage = Stage::Build {
                        house,
                        last: house,
                        piece: 0,
                    };
                } else if let Some(part) = self.unseen.pop() {
                    self.region = part;
                    self.look();
                }
            }
            Stage::Build { .. } => self.build(houses, (TRIANGLES * dt.min(LONG)) as usize),
            Stage::Trace => {
                if !self.light.trace((second * dt.min(LONG)) as usize) {
                    self.stage = Stage::Fade(0.0);
                }
            }
            Stage::Fade(share) => {
                let share = (share + dt / FADE).min(1.0);
                let after = cut(self.light.texels(), self.light.blocks(), self.region);
                let mix = |(a, b): (&u8, &u8)| {
                    (f32::from(*a) + (f32::from(*b) - f32::from(*a)) * share + 0.5) as u8
                };
                self.between.clear();
                self.between.extend(self.before.iter().zip(&after).map(mix));
                volume.write(gl, self.region, &self.between);
                self.stage = if share < 1.0 {
                    Stage::Fade(share)
                } else {
                    Stage::Rest
                };
            }
        }
    }

    /// Puts about so many triangles of the houses into the copy.
    fn build(&mut self, houses: &[impl Stands], mut triangles: usize) {
        let Stage::Build {
            mut house,
            last,
            mut piece,
        } = self.stage
        else {
            return;
        };
        while house <= last {
            let solid = houses[house].solid();
            while let Some(&(end, color)) = solid.pieces.get(piece) {
                if triangles == 0 {
                    self.stage = Stage::Build { house, last, piece };
                    return;
                }
                let start = piece.checked_sub(1).map_or(0, |i| solid.pieces[i].0);
                let (at, turn) = houses[house].place(piece);
                let turn = Mat3::from_quat(turn);
                for t in solid.corners[start..end].chunks_exact(3) {
                    self.light.build([0, 1, 2].map(|i| at + turn * t[i]), color);
                }
                triangles = triangles.saturating_sub((end - start) / 3);
                piece += 1;
            }
            (house, piece) = (house + 1, 0);
        }
        self.look();
    }

    fn look(&mut self) {
        self.before = cut(self.light.texels(), self.light.blocks(), self.region);
        self.light.look(self.region);
        self.stage = Stage::Trace;
    }
}

/// The texels of a part of the plot.
fn cut(texels: &[u8], blocks: IVec3, region: Region) -> Vec<u8> {
    let (low, high) = (region.low, region.high);
    let mut out = Vec::with_capacity(4 * region.size().element_product() as usize);
    for z in low.z..high.z {
        for y in low.y..high.y {
            let row = 4 * (low.x + blocks.x * (y + blocks.y * z)) as usize;
            out.extend_from_slice(&texels[row..row + 4 * (high.x - low.x) as usize]);
        }
    }
    out
}
