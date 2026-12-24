//! Close-up detail for each material: relief, shade and a mask, made at start-up.
//!
//! The layers of one texture array, in the order of [`Material`]. They replace triangles: a brick
//! wall gets its joints and rough stones from here, whatever way the wall breaks.

use crate::mesh::Material;
use crate::texture::{Noise, Pebbles, hash};

/// Width and height of a layer in texels.
pub const SIZE: usize = 256;
/// One for each [`Material`].
pub const LAYERS: usize = Material::ALL.len();
/// The steepest slope that a texel holds, as height over width.
pub const STEEPEST: f32 = 2.0;

/// A level texel without detail.
pub const PLAIN: [u8; 4] = [128, 128, 128, 0];

/// Metres that a layer covers before it repeats, across and up.
pub const fn metres(material: Material) -> [f32; 2] {
    match material {
        Material::Bricks => [1.2, 0.88],
        Material::Tiles => [1.68, 1.56],
        Material::Boards => [4.6, 1.68],
        Material::Stone => [1.9, 1.9],
        Material::Wood | Material::Leaves | Material::Fur => [0.8, 0.8],
        Material::Paper => [0.66, 0.66],
        Material::Cloth => [0.4, 0.4],
        Material::Plaster => [1.7, 1.7],
        Material::Grit | Material::Grass => [1.1, 1.1],
        Material::Paint | Material::Soft | Material::Shiny | Material::Glow => [1.0, 1.0],
    }
}

/// Bricks, tiles or boards in one layer, across and up. The shader tints each one differently.
pub const fn rows(material: Material) -> Option<[u32; 2]> {
    match material {
        Material::Bricks => Some([4, 8]),
        Material::Tiles => Some([4, 6]),
        Material::Boards => Some([2, 8]),
        _ => None,
    }
}

/// How far a row is moved along, in bricks. The shader has the same rule.
fn shift(row: u32) -> f32 {
    (row as f32 * 0.37 + 0.13).fract()
}

/// One point of a surface.
#[derive(Clone, Copy)]
struct Point {
    /// Metres.
    height: f32,
    /// Multiplies the colour; 1 leaves it.
    shade: f32,
    /// Where the second colour shows, 0 to 1.
    mask: f32,
}

/// RGBA8 texels of one layer. Red and green: the slope across and up, 0.5 is level. Blue: half the
/// shade. Alpha: the mask. Upload with mipmaps and repeat wrapping, as linear data.
pub fn layer(material: Material) -> Vec<u8> {
    let points = match material {
        Material::Leaves => blades(&Blades {
            count: 260,
            size: [0.085, 0.036],
            spread: 2.6,
            height: 0.034,
        }),
        Material::Grass => blades(&Blades {
            count: 1500,
            size: [0.075, 0.0085],
            spread: 3.1,
            height: 0.030,
        }),
        Material::Fur => blades(&Blades {
            count: 900,
            size: [0.085, 0.013],
            spread: 0.55,
            height: 0.022,
        }),
        Material::Paint => each(paint()),
        Material::Wood => each(wood()),
        Material::Grit => each(grit()),
        Material::Soft => each(soft()),
        Material::Boards => each(boards()),
        Material::Bricks => each(bricks()),
        Material::Tiles => each(tiles()),
        Material::Paper => each(paper()),
        Material::Plaster => each(plaster()),
        Material::Cloth => each(cloth()),
        Material::Stone => each(stone()),
        Material::Shiny | Material::Glow => return PLAIN.repeat(SIZE * SIZE),
    };
    let step = metres(material).map(|m| 2.0 * m / SIZE as f32);
    let height = |x: usize, y: usize| points[y % SIZE * SIZE + x % SIZE].height;
    let byte = |v: f32| (v.clamp(0.0, 1.0) * 255.0 + 0.5) as u8;
    let mut out = Vec::with_capacity(SIZE * SIZE * 4);
    for (i, p) in points.iter().enumerate() {
        let (x, y) = (i % SIZE, i / SIZE);
        let across = (height(x + 1, y) - height(x + SIZE - 1, y)) / step[0];
        let up = (height(x, y + 1) - height(x, y + SIZE - 1)) / step[1];
        let slope = |s: f32| byte(s / STEEPEST * 0.5 + 0.5);
        out.extend([slope(across), slope(up), byte(p.shade * 0.5), byte(p.mask)]);
    }
    out
}

/// Asks `point` for each texel, with places from 0 to 1 across and up.
fn each(point: impl Fn(f32, f32) -> Point) -> Vec<Point> {
    let at = |t: usize| (t as f32 + 0.5) / SIZE as f32;
    (0..SIZE * SIZE)
        .map(|i| point(at(i % SIZE), at(i / SIZE)))
        .collect()
}

/// 0 below `a`, 1 above `b`, smooth between.
fn ease(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Brush marks that run up and down.
fn paint() -> impl Fn(f32, f32) -> Point {
    let strokes = Noise::new(60, 4, 21);
    let tone = Noise::new(7, 7, 22);
    move |u, v| {
        let marks = strokes.at(u, v) - 0.5;
        Point {
            height: 0.0012 * marks,
            shade: 1.0 + 0.05 * marks + 0.06 * (tone.at(u, v) - 0.5),
            mask: 0.0,
        }
    }
}

/// Grain along V that bends around knots.
fn wood() -> impl Fn(f32, f32) -> Point {
    let bends = Noise::new(3, 2, 31);
    let fibres = Noise::new(90, 5, 32);
    move |u, v| {
        let mut bend = 0.10 * (bends.at(u, v) - 0.5);
        let mut knot = 0.0f32;
        for (x, y) in [(0.27, 0.31), (0.74, 0.78)] {
            let (dx, dy) = (u - x, (v - y) * 0.45);
            let near = (-(dx * dx + dy * dy) * 420.0).exp();
            bend += dx * near * 1.1;
            knot = knot.max(near);
        }
        let lines = ((u + bend) * 11.0 * std::f32::consts::TAU).sin() * 0.5 + 0.5;
        let fibre = fibres.at(u, v);
        let dark = ease(0.62, 1.0, lines) * 0.65 + 0.35 * fibre;
        Point {
            height: -0.0022 * dark - 0.002 * knot,
            shade: 1.14 - 0.34 * dark - 0.35 * knot * knot,
            mask: 0.0,
        }
    }
}

fn grit() -> impl Fn(f32, f32) -> Point {
    let broad = Noise::new(9, 9, 41);
    let small = Noise::new(23, 23, 42);
    let grains = Noise::new(96, 96, 43);
    let pebbles = Pebbles::new(10);
    move |u, v| {
        let stones = pebbles.at(u, v);
        let lumps = 0.5 * broad.at(u, v) + 0.3 * small.at(u, v);
        let fine = grains.at(u, v);
        Point {
            height: 0.020 * lumps + 0.012 * stones + 0.0035 * fine,
            shade: 0.72 + 0.42 * lumps + 0.24 * fine,
            mask: stones,
        }
    }
}

fn soft() -> impl Fn(f32, f32) -> Point {
    let coarse = Noise::new(40, 40, 51);
    let close = Noise::new(90, 90, 52);
    move |u, v| {
        let fuzz = 0.6 * coarse.at(u, v) + 0.4 * close.at(u, v);
        Point {
            height: 0.006 * fuzz,
            shade: 0.84 + 0.32 * fuzz,
            mask: 0.0,
        }
    }
}

/// Which brick a point is in and how far it is from the nearest joint, in metres.
struct Course {
    /// Place inside the brick, 0 to 1.
    x: f32,
    y: f32,
    gap: f32,
    /// A different number for each brick.
    own: f32,
}

fn course(material: Material, u: f32, v: f32) -> Course {
    let [across, up] = rows(material).unwrap_or([1, 1]);
    let [wide, high] = metres(material);
    let (size_x, size_y) = (wide / across as f32, high / up as f32);
    let y = v * up as f32;
    let row = y as u32 % up;
    let x = u * across as f32 + shift(row);
    let own = hash(x as u32 % across, row, 61);
    let (x, y) = (x.fract(), y.fract());
    let gap = (x.min(1.0 - x) * size_x).min(y.min(1.0 - y) * size_y);
    Course { x, y, gap, own }
}

/// Worn bricks with sunken mortar.
fn bricks() -> impl Fn(f32, f32) -> Point {
    let clay = Noise::new(60, 44, 62);
    let dents = Noise::new(26, 20, 63);
    let holes = Noise::new(48, 36, 64);
    move |u, v| {
        let c = course(Material::Bricks, u, v);
        let rough = clay.at(u, v);
        let chips = dents.at(u, v);
        let face = ease(0.004, 0.013, c.gap - 0.006 * ease(0.55, 0.9, chips));
        let pits = ease(0.74, 0.95, holes.at(u, v));
        Point {
            height: face * (0.011 + 0.004 * c.own - 0.004 * pits) + 0.0022 * rough,
            shade: 0.86 + 0.22 * rough
                - 0.22 * pits * face
                - 0.12 * (1.0 - ease(0.01, 0.03, c.gap)),
            mask: 1.0 - face,
        }
    }
}

/// Clay tiles that overlap the row below, with a round back and a round lower edge.
fn tiles() -> impl Fn(f32, f32) -> Point {
    let clay = Noise::new(44, 40, 72);
    move |u, v| {
        let c = course(Material::Tiles, u, v);
        let side = c.x * 2.0 - 1.0;
        // The lower edge hangs lower in the middle.
        let lip = c.y - 0.16 * side * side * side * side - 0.02;
        let on = ease(0.0, 0.05, lip);
        let rough = clay.at(u, v);
        let seam = 1.0 - ease(0.004, 0.014, c.x.min(1.0 - c.x) * 0.42);
        // Under the edge of the row above it is dark.
        let shadow = ease(0.80, 1.0, c.y);
        Point {
            height: on * (0.030 * (1.0 - c.y) + 0.016 * (1.0 - side * side)) - 0.008 * seam
                + 0.0022 * rough,
            shade: 0.88 + 0.18 * rough + 0.14 * (1.0 - ease(0.03, 0.16, lip)) * on
                - 0.30 * shadow
                - 0.45 * (1.0 - on),
            mask: seam.max(1.0 - on) * 0.75,
        }
    }
}

/// Planks along U with round edges, grain and nails.
fn boards() -> impl Fn(f32, f32) -> Point {
    let broad = Noise::new(10, 110, 81);
    let close = Noise::new(26, 180, 82);
    move |u, v| {
        let c = course(Material::Boards, u, v);
        let face = ease(0.002, 0.012, c.gap);
        let grain = 0.6 * broad.at(u, v) + 0.4 * close.at(u, v);
        let end = c.x.min(1.0 - c.x) * 2.3 - 0.06;
        let nail = (c.y - 0.25).abs().min((c.y - 0.75).abs()) * 0.21;
        let nail = 1.0 - ease(0.006, 0.012, end.hypot(nail));
        Point {
            height: 0.009 * face + 0.0022 * grain + 0.003 * c.own * face + 0.002 * nail,
            shade: 0.80 + 0.40 * grain - 0.30 * nail,
            mask: 1.0 - face,
        }
    }
}

/// Wallpaper: broad stripes with a small flower on every other one.
fn paper() -> impl Fn(f32, f32) -> Point {
    let threads = Noise::new(128, 128, 92);
    move |u, v| {
        let stripe = (u * 4.0).fract();
        let line = 1.0 - ease(0.02, 0.045, (stripe - 0.5).abs() - 0.41);
        let wide = (u * 4.0) as u32 % 2;
        let mut motif = 0.0f32;
        if wide == 0 {
            // Two flowers in each stripe; the next stripe has them half a step higher.
            let y = (v * 3.0 + 0.5 * ((u * 4.0) as u32 / 2) as f32).fract() - 0.5;
            let x = (stripe - 0.5) * 0.75;
            let (r, a) = (x.hypot(y), y.atan2(x));
            let petals = 0.13 + 0.055 * (a * 5.0 + 1.57).cos();
            motif = 1.0 - ease(petals - 0.02, petals + 0.02, r);
            motif -= 0.7 * (1.0 - ease(0.030, 0.055, r));
            // A stem with two leaves.
            let stem = 1.0 - ease(0.010, 0.028, (x - 0.03 * (y * 14.0).sin()).abs());
            motif = motif.max(0.6 * stem * ease(0.12, 0.2, -y));
            let leaf = |lx: f32| {
                (((x - lx) * 1.0 + (y + 0.30) * lx.signum() * -0.6) / 0.07).hypot((y + 0.30) / 0.05)
            };
            motif = motif.max(0.7 * (1.0 - ease(0.8, 1.1, leaf(0.08).min(leaf(-0.08)))));
        }
        let weave = threads.at(u, v) - 0.5;
        Point {
            height: 0.0007 * motif + 0.0005 * weave,
            shade: if wide == 0 { 1.0 } else { 0.92 } + 0.05 * weave - 0.08 * line,
            mask: motif.max(0.0),
        }
    }
}

/// Strokes of a trowel.
fn plaster() -> impl Fn(f32, f32) -> Point {
    let bends = Noise::new(4, 4, 101);
    let marks = Noise::new(9, 26, 102);
    let grains = Noise::new(80, 80, 103);
    let bumps = Noise::new(13, 13, 104);
    move |u, v| {
        let bend = 0.10 * (bends.at(u, v) - 0.5);
        let strokes = marks.at((u + bend).rem_euclid(1.0), v);
        let fine = grains.at(u, v);
        let lumps = bumps.at(u, v);
        Point {
            height: 0.009 * strokes + 0.007 * lumps + 0.0015 * fine,
            shade: 0.93 + 0.08 * strokes + 0.05 * fine,
            mask: 0.0,
        }
    }
}

/// Threads that go over and under each other.
fn cloth() -> impl Fn(f32, f32) -> Point {
    const THREADS: f32 = 40.0;
    let wear = Noise::new(30, 30, 111);
    move |u, v| {
        let (x, y) = (u * THREADS, v * THREADS);
        let round = |t: f32| (t.fract() * std::f32::consts::PI).sin();
        let over = (x as u32 + y as u32).is_multiple_of(2);
        let thread = if over {
            round(x) * (0.55 + 0.45 * round(y))
        } else {
            round(y) * (0.55 + 0.45 * round(x))
        };
        let worn = wear.at(u, v);
        Point {
            height: 0.0030 * thread,
            shade: 0.70 + 0.34 * thread + 0.12 * worn,
            mask: 0.0,
        }
    }
}

/// Leaves, blades of grass or tufts of hair: pointed ovals that lie over each other.
struct Blades {
    count: u32,
    /// Half the length and half the width, as a part of the layer.
    size: [f32; 2],
    /// The most that one leans away from V, in radians.
    spread: f32,
    /// Metres from the lowest to the highest.
    height: f32,
}

/// Draws the blades one by one, because asking each texel for its blades takes ten times as long.
fn blades(b: &Blades) -> Vec<Point> {
    let bottom = Point {
        height: 0.0,
        shade: 0.60,
        mask: 0.0,
    };
    let mut points = vec![bottom; SIZE * SIZE];
    let texels = SIZE as f32;
    let reach = (b.size[0] * texels).ceil() as i32;
    for i in 0..b.count {
        let own = |seed| hash(i, 7, seed);
        let (lift, tint, mask) = (0.55 * own(134), 0.12 * (own(135) - 0.5), own(136));
        let (s, c) = ((own(131) * 2.0 - 1.0) * b.spread).sin_cos();
        let (mx, my) = (own(132) * texels, own(133) * texels);
        let grow = 0.7 + 0.5 * own(137);
        let (long, wide) = (b.size[0] * texels * grow, b.size[1] * texels * grow);
        for dy in -reach..=reach {
            let fy = dy as f32 - my.fract();
            // Only a short part of each row can lie in the blade.
            let [side, end] = [(c, fy * s, wide), (s, -fy * c, long)].map(between);
            let from = (side[0].max(end[0]) + mx.fract())
                .floor()
                .max(-reach as f32);
            let to = (side[1].min(end[1]) + mx.fract()).ceil().min(reach as f32);
            for dx in from as i32..=to as i32 {
                let fx = dx as f32 - mx.fract();
                // 1 at the root, which is up, and -1 at the tip.
                let along = (fy * c + fx * s) / long;
                let across = (fx * c - fy * s).abs() / wide;
                let inside = 1.0 - along * along - across;
                if inside <= 0.0 {
                    continue;
                }
                // The tip lies on top, and the edges bend down.
                let lie = lift + 0.30 * (0.5 - 0.5 * along) + 0.15 * ease(0.0, 0.7, inside);
                let wrap = |m: f32, d: i32| (m as i32 + d).rem_euclid(SIZE as i32) as usize;
                let point = &mut points[wrap(my, dy) * SIZE + wrap(mx, dx)];
                if lie * b.height > point.height {
                    let rib = 1.0 - ease(0.0, 0.18, across);
                    *point = Point {
                        height: lie * b.height,
                        shade: 0.68 + 0.58 * lie - 0.08 * rib + tint,
                        mask,
                    };
                }
            }
        }
    }
    points
}

/// Where `slope` times a number is at most `reach` from `middle`: the lowest and the highest.
fn between((slope, middle, reach): (f32, f32, f32)) -> [f32; 2] {
    if slope.abs() < 1e-3 {
        return [-1e3, 1e3];
    }
    let (a, b) = ((middle - reach) / slope, (middle + reach) / slope);
    [a.min(b), a.max(b)]
}

/// Cells of the stone wall, across and up, with a stone in each.
const STONES: usize = 7;

/// The middle of each stone inside its cell, and a number of its own.
fn middles() -> [[f32; 3]; STONES * STONES] {
    std::array::from_fn(|i| {
        let own = |seed| hash((i % STONES) as u32, (i / STONES) as u32, seed);
        [0.2 + 0.6 * own(142), 0.2 + 0.6 * own(143), own(144)]
    })
}

/// Round field stones in mortar.
fn stone() -> impl Fn(f32, f32) -> Point {
    const N: usize = STONES;
    let bends = Noise::new(12, 12, 141);
    let coarse = Noise::new(30, 30, 145);
    let close = Noise::new(80, 80, 146);
    let middles = middles();
    move |u, v| {
        let warp = 0.05 * (bends.at(u, v) - 0.5);
        let (x, y) = (
            (u + warp).rem_euclid(1.0) * N as f32,
            (v - warp).rem_euclid(1.0) * N as f32,
        );
        // Squares of the distances to the two nearest stones.
        let (mut first, mut second, mut own) = (81.0f32, 81.0f32, 0.0);
        for cell in 0..9 {
            let (right, up) = (cell % 3, cell / 3);
            let cx = x.floor() + right as f32 - 1.0;
            let cy = y.floor() + up as f32 - 1.0;
            // One more turn keeps the numbers positive.
            let wrap = |c: usize| (c + N - 1) % N;
            let [mx, my, number] = middles[wrap(y as usize + up) * N + wrap(x as usize + right)];
            let d = (x - cx - mx).powi(2) + (y - cy - my).powi(2);
            if d < first {
                (second, first) = (first, d);
                own = number;
            } else {
                second = second.min(d);
            }
        }
        let gap = second.sqrt() - first.sqrt();
        let face = ease(0.05, 0.20, gap);
        let rough = 0.6 * coarse.at(u, v) + 0.4 * close.at(u, v);
        Point {
            height: face * (0.020 + 0.022 * ease(0.0, 0.8, gap)) + 0.006 * rough,
            shade: 0.70 + 0.30 * own + 0.26 * rough,
            mask: 1.0 - face,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn layers_tile_and_stay_in_range() {
        for material in Material::ALL {
            let texels = layer(material);
            assert_eq!(texels.len(), SIZE * SIZE * 4);
            // The colour of a wall must not change much, or the palette is wrong from afar.
            let shade: f32 = texels
                .iter()
                .skip(2)
                .step_by(4)
                .map(|b| f32::from(*b))
                .sum();
            let mean = shade / (SIZE * SIZE) as f32 / 127.5;
            assert!((0.72..1.12).contains(&mean), "{material:?}: {mean}");
            // A jump in height at the border shows as a line of steepest slopes there.
            let steep = |i: usize| {
                let lean = |b: u8| (f32::from(b) - 127.5).abs();
                lean(texels[i * 4]) + lean(texels[i * 4 + 1])
            };
            let mean = |of: &dyn Fn(usize) -> usize| {
                (0..SIZE).map(|t| steep(of(t))).sum::<f32>() / SIZE as f32
            };
            let border = mean(&|t| t * SIZE).max(mean(&|t| t));
            let most = (1..SIZE)
                .map(|line| mean(&|t| t * SIZE + line).max(mean(&|t| line * SIZE + t)))
                .fold(0.0, f32::max);
            assert!(
                border <= most + 4.0,
                "{material:?}: {border} against {most}"
            );
        }
    }

    #[test]
    fn numbers_are_layers() {
        for (i, material) in Material::ALL.into_iter().enumerate() {
            assert_eq!(material as usize, i);
        }
    }
}
