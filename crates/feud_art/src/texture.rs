//! A small tiling pattern for broad stains, wisps and dust, made at start-up. Close-up detail is in
//! [`crate::detail`].

/// Width and height in texels.
pub const SIZE: usize = 128;

/// RGBA8 pattern that tiles in both directions. Red: soft blotches. Green:
/// fine speckle. Blue: streaks running along V, for wood. Alpha: pebbles.
/// Upload with mipmaps, trilinear filtering and repeat wrapping, as linear data.
pub fn pattern() -> Vec<u8> {
    let mut out = Vec::with_capacity(SIZE * SIZE * 4);
    for y in 0..SIZE {
        for x in 0..SIZE {
            let (u, v) = (x as f32 / SIZE as f32, y as f32 / SIZE as f32);
            let blotch = 0.6 * noise(u, v, 4, 4, 1) + 0.4 * noise(u, v, 9, 9, 2);
            let speck = 0.35 * noise(u, v, 24, 24, 3) + 0.65 * noise(u, v, 64, 64, 4);
            let wave = u + 0.02 * (noise(u, v, 2, 3, 5) - 0.5);
            let streak =
                0.55 * noise(wave.rem_euclid(1.0), v, 16, 2, 6) + 0.45 * noise(u, v, 48, 3, 7);
            let texel = [blotch, speck, streak, pebbles(u, v, 9)];
            out.extend(texel.map(|c| (c.clamp(0.0, 1.0) * 255.0) as u8));
        }
    }
    out
}

pub(crate) fn hash(x: u32, y: u32, seed: u32) -> f32 {
    let mut h =
        x.wrapping_mul(0x8DA6_B343) ^ y.wrapping_mul(0xD816_3841) ^ seed.wrapping_mul(0xCB1A_B31F);
    h = (h ^ (h >> 13)).wrapping_mul(0x5BD1_E995);
    h = (h ^ (h >> 15)).wrapping_mul(0x27D4_EB2D);
    ((h ^ (h >> 14)) & 0xFFFF) as f32 / 65535.0
}

pub(crate) fn noise(u: f32, v: f32, nx: u32, ny: u32, seed: u32) -> f32 {
    let (x, y) = (u * nx as f32, v * ny as f32);
    let (xi, yi) = (x as u32, y as u32);
    let ease = |t: f32| t * t * (3.0 - 2.0 * t);
    let (fx, fy) = (ease(x.fract()), ease(y.fract()));
    let at = |dx, dy| hash((xi + dx) % nx, (yi + dy) % ny, seed);
    let (a, b) = (
        at(0, 0) + (at(1, 0) - at(0, 0)) * fx,
        at(0, 1) + (at(1, 1) - at(0, 1)) * fx,
    );
    a + (b - a) * fy
}

/// Rounded stones of mixed size, bright in the middle.
pub(crate) fn pebbles(u: f32, v: f32, n: u32) -> f32 {
    let (x, y) = (u * n as f32, v * n as f32);
    let mut best = 0.0f32;
    for dy in 0..3 {
        for dx in 0..3 {
            let (cx, cy) = (x.floor() + dx as f32 - 1.0, y.floor() + dy as f32 - 1.0);
            let wrap = |c: f32| c.rem_euclid(n as f32) as u32;
            let (wx, wy) = (wrap(cx), wrap(cy));
            let r = 0.12 + 0.34 * hash(wx, wy, 10).powi(2);
            let px = cx + 0.2 + 0.6 * hash(wx, wy, 8);
            let py = cy + 0.2 + 0.6 * hash(wx, wy, 9);
            let d = ((x - px).powi(2) + (y - py).powi(2)).sqrt() / r;
            best = best.max(((1.0 - d) * 4.0).clamp(0.0, 1.0));
        }
    }
    best
}

#[cfg(test)]
mod tests {
    #[test]
    fn uses_the_whole_range() {
        let t = super::pattern();
        assert_eq!(t.len(), super::SIZE * super::SIZE * 4);
        for c in 0..4 {
            let ch: Vec<u8> = t.iter().skip(c).step_by(4).copied().collect();
            assert!(
                ch.iter().max().unwrap() - ch.iter().min().unwrap() > 120,
                "channel {c}"
            );
        }
    }
}
