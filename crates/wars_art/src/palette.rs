//! Every colour in the game, by role. Models must not invent their own.
//!
//! Warm light, cool shadows: base colours stay saturated and mid-value, and the
//! shader supplies the light and dark ends.

/// An sRGB colour.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Rgb(pub u8, pub u8, pub u8);

impl Rgb {
    /// Builds a colour from `0xRRGGBB`.
    pub const fn hex(v: u32) -> Self {
        Self((v >> 16) as u8, (v >> 8) as u8, v as u8)
    }

    /// Blends towards `other`; `t` is 0 to 1.
    pub fn mix(self, other: Self, t: f32) -> Self {
        let m = |a: u8, b: u8| (a as f32 + (b as f32 - a as f32) * t.clamp(0.0, 1.0)).round() as u8;
        Self(m(self.0, other.0), m(self.1, other.1), m(self.2, other.2))
    }

    /// Scales brightness, for small variation between planks, tiles and stones.
    pub fn shade(self, k: f32) -> Self {
        let m = |a: u8| (a as f32 * k).clamp(0.0, 255.0).round() as u8;
        Self(m(self.0), m(self.1), m(self.2))
    }

    /// Linear RGB for shader uniforms.
    pub fn linear(self) -> [f32; 3] {
        [self.0, self.1, self.2].map(|c| (c as f32 / 255.0).powf(2.2))
    }

    /// Perceived brightness, 0 to 1. Used to check that shapes read without colour.
    pub fn luma(self) -> f32 {
        (0.2126 * self.0 as f32 + 0.7152 * self.1 as f32 + 0.0722 * self.2 as f32) / 255.0
    }
}

macro_rules! colours {
    ($($(#[$doc:meta])* $name:ident = $hex:literal;)*) => {
        $($(#[$doc])* pub const $name: Rgb = Rgb::hex($hex);)*
        /// Every named colour, for swatch sheets and tests.
        pub const ALL: &[(&str, Rgb)] = &[$((stringify!($name), $name)),*];
    };
}

colours! {
    /// House walls: one leading colour per house.
    WALL_TEAL = 0x3FA39A;
    WALL_BUTTER = 0xF2C25B;
    WALL_CORAL = 0xE8775A;
    WALL_LILAC = 0x9C86C9;
    WALL_HONEY = 0xD58F45;
    WALL_MINT = 0x9AD3B4;
    WALL_SKY = 0x86C3E4;
    WALL_WHITE = 0xF3ECDD;
    WALL_NAVY = 0x40558C;
    WALL_BARN = 0xB23A35;
    WALL_ROSE = 0xC9819A;
    /// Trim, window frames, fascia.
    TRIM_CREAM = 0xFBEFD5;
    ROOF_PLUM = 0x7A3B5D;
    ROOF_BRICK = 0xB4482F;
    ROOF_MOSS = 0x63803F;
    ROOF_SLATE = 0x505C7E;
    ROOF_SEA = 0x2E8C93;
    /// Doors are the strongest accent on a facade.
    DOOR_RED = 0xD9432F;
    WINDOW_GLOW = 0xFFD98A;
    WINDOW_GLASS = 0x79C3D6;
    WOOD_LIGHT = 0xC98B4E;
    WOOD_DARK = 0x7B4A2C;
    BRICK = 0xB9593F;
    MORTAR = 0xD9C3A5;
    CONCRETE = 0xA7A39B;
    INTERIOR_PAPER = 0xE9C9A0;
    PLASTER = 0xF1DFC2;

    GRASS = 0x6DB544;
    GRASS_TIP = 0xA6D457;
    HEDGE = 0x2F7D4F;
    BLOSSOM = 0xF27FA5;
    PATH_STONE = 0xCDB994;
    HAY = 0xE6C15C;

    /// Soil types must differ in value as well as hue.
    SOIL_TOPSOIL = 0x8A5734;
    SOIL_CLAY = 0xC46A3D;
    SOIL_SAND = 0xE3BC73;
    SOIL_MUD = 0x57392F;
    SOIL_GRAVEL = 0xA89F92;
    ROOT = 0xD6A877;
    BONE = 0xF3E6C8;
    WORM = 0xEE8E93;

    /// Pipes and cables: things worth breaking are cool or bright underground.
    PIPE_WATER = 0x2F9FE0;
    PIPE_GAS = 0xF4C21F;
    PIPE_COPPER = 0xDB7F45;
    CABLE_RED = 0xE23B3B;
    CABLE_BLACK = 0x34303F;
    METAL = 0x9AA6B2;
    METAL_DARK = 0x565E70;

    SKIN_PEACH = 0xF3B58C;
    SKIN_BROWN = 0x9A6040;
    SKIN_TAN = 0xD9976A;
    BLUSH = 0xE9775F;
    HAIR_GINGER = 0xC9572B;
    HAIR_GREY = 0xCBC6CF;
    HAIR_DARK = 0x3B2A33;
    EYE_WHITE = 0xFFFDF4;
    EYE_DARK = 0x2A2030;
    BOOT = 0x4A3340;

    MOLE_FUR = 0x4B3F63;
    MOLE_FUR_LIGHT = 0x7A6A96;
    MOLE_PINK = 0xF29A9B;
    CLAW = 0xFFF0CF;

    /// Danger: only warnings and alerts may use this as a main colour.
    HAZARD = 0xFF9F1C;
    ALERT = 0xFF4B3A;
    /// Sonar and equipment glow.
    SONAR = 0x4CF0D2;

    /// Interface: text and outlines, panels, and money.
    INK = 0x2A2030;
    PAPER = 0xFBEFD5;
    MONEY = 0xFFCB3D;

    SKY_TOP = 0x2C86DC;
    SKY_HORIZON = 0xFFDCA6;
    CLOUD = 0xFFF3E0;
    DUST = 0xE2C9A3;

    /// What weapons leave in the air. A fireball goes from the first of these to the third.
    FIRE_HOT = 0xFFE68C;
    FIRE = 0xFF8A26;
    SOOT = 0x4A4048;
    GAS = 0x8DB72E;
    ACID = 0x7BF02E;
    LIGHTNING = 0xB79BFF;
    WATER_LIGHT = 0xA9E0FA;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn soils_differ_without_colour() {
        let mut l = [SOIL_MUD, SOIL_TOPSOIL, SOIL_CLAY, SOIL_SAND].map(Rgb::luma);
        l.sort_by(f32::total_cmp);
        assert!(l.windows(2).all(|w| w[1] - w[0] > 0.08), "{l:?}");
    }
}
