//! Close-up detail for each material: relief, shade and a mask, made at start-up.
//!
//! The layers of one texture array, in the order of [`Material`]. They replace triangles: a brick
//! wall gets its joints and rough stones from here, whatever way the wall breaks.

use crate::mesh::Material;
use crate::texture::{Dots, Noise, Pebbles, hash};

/// Width and height of a layer in texels.
pub const SIZE: usize = 512;
/// One for each [`Material`].
pub const LAYERS: usize = Material::ALL.len();
/// The steepest slope that a texel holds, as height over width.
pub const STEEPEST: f32 = 2.0;

/// A level texel without detail.
pub const PLAIN: [u8; 4] = [128, 128, 128, 0];

/// Metres that a layer covers before it repeats, across and up. A texel is at most 5 mm of a wall,
/// floor or roof, and 2 mm of what stands closer to the eye. What a layer draws should be at least
/// three texels wide, or it sparkles.
pub const fn metres(material: Material) -> [f32; 2] {
    match material {
        Material::Bricks => [1.2, 0.88],
        Material::Tiles => [1.68, 1.56],
        Material::Boards => [2.3, 1.68],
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
        Material::Boards => Some([1, 8]),
        _ => None,
    }
}

/// How far a row is moved along, in bricks. The shader has the same rule.
pub fn shift(row: u32) -> f32 {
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
            count: 620,
            size: [0.068, 0.028],
            spread: 2.6,
            height: 0.030,
            veins: 0.10,
        }),
        Material::Grass => blades(&Blades {
            count: 3000,
            size: [0.066, 0.0062],
            spread: 3.1,
            height: 0.030,
            veins: 0.0,
        }),
        Material::Fur => blades(&Blades {
            count: 1700,
            size: [0.085, 0.0085],
            spread: 0.50,
            height: 0.020,
            veins: 0.0,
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

/// Brush marks that run up and down, each with the lines of its bristles.
fn paint() -> impl Fn(f32, f32) -> Point {
    let strokes = Noise::new(34, 3, 21);
    let bristles = Noise::new(150, 5, 23);
    let tone = Noise::new(7, 7, 22);
    move |u, v| {
        let marks = 0.55 * strokes.at(u, v) + 0.45 * bristles.at(u, v) - 0.5;
        Point {
            height: 0.0016 * marks,
            shade: 1.0 + 0.09 * marks + 0.06 * (tone.at(u, v) - 0.5),
            mask: 0.0,
        }
    }
}

/// Grain along V that bends around knots, with fibres and dark pores.
fn wood() -> impl Fn(f32, f32) -> Point {
    let bends = Noise::new(3, 2, 31);
    let fibres = Noise::new(120, 6, 32);
    let pores = Dots::new(64, 12, 0.7, 33);
    let tone = Noise::new(8, 3, 34);
    move |u, v| {
        let mut bend = 0.13 * (bends.at(u, v) - 0.5);
        let mut knot = 0.0f32;
        for (x, y) in [(0.27, 0.31), (0.74, 0.78)] {
            let (dx, dy) = (u - x, (v - y) * 0.45);
            let near = (-(dx * dx + dy * dy) * 420.0).exp();
            bend += dx * near * 1.1;
            knot = knot.max(near);
        }
        // Each ring gets darker slowly and then ends at once.
        let ring = ((u + bend) * 14.0).rem_euclid(1.0);
        let late = ease(0.25, 0.86, ring) * (1.0 - ease(0.90, 1.0, ring));
        let fibre = fibres.at(u, v);
        let pore = pores.at(u, v, fibre - 0.5) * (1.0 - 0.6 * late);
        let dark = 0.62 * late + 0.38 * fibre;
        // Rings of their own around the heart of a knot.
        let heart = knot * knot * (0.75 + 0.25 * (knot * 24.0).sin());
        Point {
            height: -0.0016 * dark - 0.0010 * pore - 0.002 * knot,
            shade: 1.135 - 0.30 * dark - 0.12 * pore - 0.36 * heart + 0.10 * (tone.at(u, v) - 0.5),
            mask: 0.0,
        }
    }
}

/// Lumps, sand and buried pebbles of two sizes.
fn grit() -> impl Fn(f32, f32) -> Point {
    let broad = Noise::new(9, 9, 41);
    let small = Noise::new(23, 23, 42);
    let grains = Noise::new(130, 130, 43);
    let clods = Noise::new(58, 58, 44);
    let (pebbles, chips) = (Pebbles::new(8), Dots::new(30, 30, 0.4, 45));
    move |u, v| {
        let lumps = 0.42 * broad.at(u, v) + 0.24 * small.at(u, v) + 0.14 * clods.at(u, v);
        let fine = grains.at(u, v);
        let (large, tiny) = (pebbles.at(u, v), chips.at(u, v, fine - 0.5));
        let stones = large.max(0.8 * tiny);
        // A stone keeps the light out of the soil around it.
        let rim = 4.0 * large * (1.0 - large);
        Point {
            height: 0.020 * lumps + 0.011 * large + 0.005 * tiny + 0.0024 * fine,
            shade: 0.73 + 0.42 * lumps + 0.24 * fine * (1.0 - 0.6 * stones) - 0.12 * rim,
            mask: stones,
        }
    }
}

fn soft() -> impl Fn(f32, f32) -> Point {
    let coarse = Noise::new(40, 40, 51);
    let close = Noise::new(140, 140, 52);
    move |u, v| {
        let fuzz = 0.55 * coarse.at(u, v) + 0.45 * close.at(u, v);
        Point {
            height: 0.005 * fuzz,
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

/// Worn bricks with sunken mortar: broken edges, holes, dark places from the kiln, and here and
/// there a crack right through.
fn bricks() -> impl Fn(f32, f32) -> Point {
    let clay = Noise::new(60, 44, 62);
    let sand = Noise::new(150, 110, 65);
    let dents = Noise::new(26, 20, 63);
    let nicks = Noise::new(80, 60, 66);
    let holes = Dots::new(34, 25, 0.36, 64);
    let burnt = Noise::new(11, 13, 67);
    move |u, v| {
        let c = course(Material::Bricks, u, v);
        let (rough, fine) = (clay.at(u, v), sand.at(u, v));
        let (chips, nick) = (dents.at(u, v), nicks.at(u, v));
        // The edge is never straight, and a corner may be gone.
        let bite = 0.007 * ease(0.55, 0.9, chips) + 0.004 * (nick - 0.35);
        let face = ease(0.0035, 0.0085, c.gap - bite);
        let round = ease(0.004, 0.020, c.gap - bite);
        let pits = holes.at(u, v, nick - 0.5);
        let split = if c.own > 0.80 {
            let x = c.x - 0.35 - 0.3 * hash((c.own * 999.0) as u32, 3, 68);
            1.0 - ease(
                0.006,
                0.020,
                (x + 0.10 * (rough - 0.5) + 0.05 * (nick - 0.5)).abs(),
            )
        } else {
            0.0
        };
        let dark = ease(0.55, 0.95, burnt.at(u, v));
        Point {
            height: face * (0.007 + 0.004 * round + 0.004 * c.own - 0.004 * pits - 0.003 * split)
                + 0.0018 * rough
                + 0.0012 * fine,
            shade: 0.73 + 0.18 * rough + 0.15 * fine
                - face * (0.24 * pits + 0.34 * split + 0.20 * dark)
                + 0.10 * round
                // The upper edge of the mortar lies in shade.
                - 0.16 * (1.0 - face) * (1.0 - ease(0.0, 0.10, c.y)),
            mask: 1.0 - face,
        }
    }
}

/// Clay tiles that overlap the row below, with a round back and a round lower edge that is chipped.
fn tiles() -> impl Fn(f32, f32) -> Point {
    let clay = Noise::new(44, 40, 72);
    let sand = Noise::new(140, 130, 73);
    let runs = Noise::new(70, 14, 74);
    let chips = Noise::new(48, 16, 75);
    move |u, v| {
        let c = course(Material::Tiles, u, v);
        let side = c.x * 2.0 - 1.0;
        // The lower edge hangs lower in the middle.
        let bite = 0.05 * ease(0.62, 0.9, chips.at(u, v));
        let lip = c.y - 0.16 * side * side * side * side - 0.02 - bite;
        let on = ease(0.0, 0.035, lip);
        let (rough, fine) = (clay.at(u, v), sand.at(u, v));
        let seam = 1.0 - ease(0.003, 0.010, c.x.min(1.0 - c.x) * 0.42);
        // Under the edge of the row above it is dark.
        let shadow = ease(0.80, 1.0, c.y);
        // Rain draws lines down each tile.
        let run = runs.at(u, v) - 0.5;
        Point {
            height: on * (0.030 * (1.0 - c.y) + 0.016 * (1.0 - side * side)) - 0.008 * seam
                + 0.0018 * rough
                + 0.0010 * fine,
            shade: 0.86
                + 0.14 * rough
                + 0.09 * fine
                + 0.12 * run
                + 0.16 * (1.0 - ease(0.02, 0.10, lip)) * on
                - 0.30 * shadow
                - 0.45 * (1.0 - on),
            mask: seam.max(1.0 - on) * 0.75,
        }
    }
}

/// Planks along U with worn edges, rings, fibres, nails and split ends.
fn boards() -> impl Fn(f32, f32) -> Point {
    let bends = Noise::new(4, 24, 81);
    let broad = Noise::new(6, 90, 83);
    let close = Noise::new(26, 170, 82);
    let nicks = Noise::new(60, 60, 84);
    move |u, v| {
        let c = course(Material::Boards, u, v);
        let nick = nicks.at(u, v);
        let gap = c.gap - 0.004 * ease(0.6, 1.0, nick);
        let face = ease(0.0015, 0.0075, gap);
        // The rings of the tree make long tongues in the middle of a board.
        let heart = (c.y - 0.3 - 0.4 * c.own).abs() + 0.5 * (bends.at(u, v) - 0.5);
        let ring = (heart * 6.0).rem_euclid(1.0);
        let late = ease(0.2, 0.85, ring) * (1.0 - ease(0.90, 1.0, ring));
        let grain = 0.34 * late + 0.30 * broad.at(u, v) + 0.36 * close.at(u, v);
        let from_end = c.x.min(1.0 - c.x) * 2.3;
        let to_nail = (c.y - 0.25).abs().min((c.y - 0.75).abs()) * 0.21;
        let nail = (from_end - 0.06).hypot(to_nail);
        let (head, rust) = (
            1.0 - ease(0.005, 0.010, nail),
            1.0 - ease(0.008, 0.030, nail),
        );
        // Some ends are split along the grain.
        let split = if c.own > 0.45 {
            let y = c.y - 0.5 + 0.10 * (nick - 0.5) - 0.3 * (c.own - 0.7);
            (1.0 - ease(0.010, 0.030, y.abs())) * (1.0 - ease(0.06, 0.26, from_end))
        } else {
            0.0
        };
        Point {
            height: 0.008 * face - 0.0026 * grain + 0.003 * c.own * face + 0.002 * head
                - 0.004 * split,
            shade: 1.13 - 0.34 * grain - 0.22 * head - 0.16 * rust - 0.45 * split
                + 0.09 * (1.0 - ease(0.006, 0.022, gap)) * face,
            mask: 1.0 - face,
        }
    }
}

/// Wallpaper: broad stripes with a small flower on every other one.
fn paper() -> impl Fn(f32, f32) -> Point {
    let threads = Noise::new(160, 160, 92);
    let fibres = Noise::new(150, 34, 93);
    let stains = Noise::new(5, 6, 94);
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
        let weave = 0.6 * threads.at(u, v) + 0.4 * fibres.at(u, v) - 0.5;
        // Two strips of paper meet at the edge of the layer.
        let seam = 1.0 - ease(0.002, 0.006, u.min(1.0 - u));
        Point {
            height: 0.0008 * motif + 0.0006 * weave - 0.0006 * seam,
            shade: if wide == 0 { 1.0 } else { 0.92 } + 0.10 * weave - 0.08 * line
                + 0.10 * (stains.at(u, v) - 0.5)
                - 0.14 * seam,
            mask: motif.max(0.0),
        }
    }
}

/// Strokes of a trowel, small holes, and hair-thin cracks.
fn plaster() -> impl Fn(f32, f32) -> Point {
    let bends = Noise::new(4, 4, 101);
    let marks = Noise::new(9, 26, 102);
    let edges = Noise::new(16, 90, 105);
    let grains = Noise::new(140, 140, 103);
    let bumps = Noise::new(13, 13, 104);
    let holes = Dots::new(30, 30, 0.18, 106);
    let hairs = [Noise::new(6, 6, 107), Noise::new(26, 26, 108)];
    move |u, v| {
        let bend = 0.10 * (bends.at(u, v) - 0.5);
        let across = (u + bend).rem_euclid(1.0);
        let strokes = marks.at(across, v);
        let ridges = edges.at(across, v);
        let fine = grains.at(u, v);
        let lumps = bumps.at(u, v);
        let hole = holes.at(u, v, fine - 0.5);
        // A line where the noise crosses its middle, but only in some places.
        let hair = 0.75 * hairs[0].at(u, v) + 0.25 * hairs[1].at(u, v) - 0.5;
        let hair = (1.0 - ease(0.004, 0.014, hair.abs())) * ease(0.62, 0.85, lumps);
        Point {
            height: 0.008 * strokes + 0.007 * lumps + 0.0020 * ridges + 0.0012 * fine
                - 0.003 * hole
                - 0.002 * hair,
            shade: 0.925 + 0.07 * strokes + 0.05 * ridges + 0.06 * fine - 0.18 * hole - 0.20 * hair,
            mask: 0.0,
        }
    }
}

/// Threads that go over and under each other, each twisted from finer ones.
fn cloth() -> impl Fn(f32, f32) -> Point {
    const THREADS: f32 = 84.0;
    let wear = Noise::new(30, 30, 111);
    let lint = Noise::new(120, 120, 112);
    move |u, v| {
        let (x, y) = (u * THREADS, v * THREADS);
        let round = |t: f32| (t.fract() * std::f32::consts::PI).sin();
        let over = (x as u32 + y as u32).is_multiple_of(2);
        let (across, along) = if over { (x, y) } else { (y, x) };
        let twist = ((along * 2.0 + across) * std::f32::consts::TAU).sin();
        let thread = round(across) * (0.55 + 0.45 * round(along)) + 0.05 * twist;
        let (worn, loose) = (wear.at(u, v), lint.at(u, v));
        Point {
            height: 0.0022 * thread + 0.0004 * loose,
            shade: 0.67 + 0.34 * thread + 0.10 * worn + 0.08 * loose,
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
    /// How dark the veins of a leaf are.
    veins: f32,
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
                    let vein = (along * 4.0 - across * 1.6).rem_euclid(1.0);
                    let vein = b.veins * (1.0 - ease(0.0, 0.22, vein.min(1.0 - vein)));
                    *point = Point {
                        height: lie * b.height,
                        shade: 0.68 + 0.58 * lie - 0.08 * rib - vein + tint,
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
    let close = Noise::new(130, 130, 146);
    let flakes = Noise::new(20, 44, 147);
    let veins = Noise::new(9, 9, 148);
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
        let rough = 0.55 * coarse.at(u, v) + 0.45 * close.at(u, v);
        let face = ease(0.05, 0.14, gap - 0.10 * (rough - 0.5));
        // Rough places where a chisel struck, and a pale vein through some stones.
        let flake = flakes.at(u, v);
        let vein = (1.0 - ease(0.015, 0.05, (veins.at(u, v) - 0.5).abs())) * ease(0.5, 0.7, own);
        Point {
            height: face * (0.018 + 0.022 * ease(0.0, 0.8, gap) + 0.008 * flake) + 0.005 * rough,
            shade: 0.66 + 0.30 * own + 0.26 * rough + face * (0.09 * flake + 0.14 * vein),
            mask: 1.0 - face,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A layer must not make its colour lighter or darker, and it must not show where it repeats.
    #[test]
    fn layers_keep_the_colour_and_fit_together() {
        for material in Material::ALL {
            let texels = layer(material);
            let at = |x: usize, y: usize| &texels[(y * SIZE + x) * 4..][..4];
            let mean = texels.iter().skip(2).step_by(4);
            let mean = mean.map(|b| f32::from(*b)).sum::<f32>() / (SIZE * SIZE) as f32 / 127.5;
            assert!((0.80..1.08).contains(&mean), "{material:?}: {mean}");
            // The step across the border is like any other.
            let step = |a: &[u8], b: &[u8]| -> f32 {
                let one = |i: usize| (f32::from(a[i]) - f32::from(b[i])).abs();
                one(0) + one(1) + one(2) + one(3)
            };
            let steps = |x: usize, y: usize| -> [f32; 2] {
                let across = (0..SIZE).map(|i| step(at(x, i), at((x + 1) % SIZE, i)));
                let up = (0..SIZE).map(|i| step(at(i, y), at(i, (y + 1) % SIZE)));
                [across.sum(), up.sum()]
            };
            let border = steps(SIZE - 1, SIZE - 1);
            let most = (0..SIZE - 1)
                .map(|i| steps(i, i))
                .fold([1.0f32; 2], |m, s| [m[0].max(s[0]), m[1].max(s[1])]);
            for side in 0..2 {
                // Nobody sees a difference of one in 255, which rounding makes.
                let most = most[side] * 1.05 + SIZE as f32;
                assert!(border[side] <= most, "{material:?} {side}");
            }
        }
    }
}
