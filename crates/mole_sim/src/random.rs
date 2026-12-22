/// A repeatable number from 0 to 1 for a point on a grid. The same input gives the same
/// number on every PC, so a house always breaks along the same lines.
pub fn random(x: i32, y: i32, z: i32) -> f32 {
    let mut h = x.cast_unsigned().wrapping_mul(0x8da6_b343)
        ^ y.cast_unsigned().wrapping_mul(0xd816_3841)
        ^ z.cast_unsigned().wrapping_mul(0xcb1a_b31f);
    h = (h ^ (h >> 13)).wrapping_mul(0x5bd1_e995);
    ((h ^ (h >> 15)) & 0xffff) as f32 / 65535.0
}
