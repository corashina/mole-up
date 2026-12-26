//! How one house and its garden look. The renderer applies it; `wars_homes` fills it in for each
//! level.

use crate::garden::Grounds;
use crate::house::Crook;
use crate::mesh::{Material, Mesh};
use crate::palette::{self, Rgb};
use crate::shader::Mood;
use glam::Vec3;

/// Everything that makes a level look like itself. The default is a plain house in a plain garden.
#[derive(Clone, Debug, Default)]
pub struct Home {
    /// One for each wing. Pieces take the nearest.
    pub coats: Vec<Coat>,
    pub rooms: Vec<Room>,
    /// Bends the whole house a little.
    pub crook: Option<Crook>,
    pub fittings: Vec<Fitting>,
    pub grounds: Grounds,
    pub things: Vec<Thing>,
    pub light: Light,
    /// How old the outside looks: 0 is new, 1 has moss at its foot and streaks under its roof.
    pub age: f32,
    /// Gutters, the edges of tiles and other small shapes that only fast PCs draw. Nobody runs into
    /// them.
    pub fine: Vec<Fitting>,
}

impl Home {
    /// Everything that falls by itself. The order is the same for the simulation and the renderer.
    pub fn bodies(&self) -> impl Iterator<Item = &Body> {
        self.fittings.iter().filter_map(|f| f.body.as_ref())
    }

    /// Whether a point is in one of the rooms.
    pub fn holds(&self, p: Vec3) -> bool {
        self.rooms
            .iter()
            .any(|r| p.cmpge(r.min - 0.5).all() && p.cmple(r.max + 0.5).all())
    }
}

/// Paint and roof of one wing.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Coat {
    /// The wing's walls: x, then z.
    pub min: [f32; 2],
    pub max: [f32; 2],
    /// Outside, for walls that are not glass.
    pub wall: (Rgb, Material),
    pub roof: (Rgb, Material),
    pub chimney: (Rgb, Material),
    /// Frames, bars and the band between two floors.
    pub trim: Rgb,
    pub door: Rgb,
    pub floor: Rgb,
    pub shutters: Option<Rgb>,
    /// Flower boxes under the windows.
    pub flowers: bool,
    /// Share of the windows with a lamp behind them, 0 to 1.
    pub lit: f32,
    /// Boards over the windows that keep the rain off, unless the wall is of bricks.
    pub hoods: bool,
}

impl Default for Coat {
    fn default() -> Self {
        Self {
            min: [f32::NEG_INFINITY; 2],
            max: [f32::INFINITY; 2],
            wall: (palette::WALL_TEAL, Material::Boards),
            roof: (palette::ROOF_BRICK, Material::Tiles),
            chimney: (palette::BRICK, Material::Bricks),
            trim: palette::TRIM_CREAM,
            door: palette::DOOR_RED,
            floor: palette::WOOD_LIGHT.shade(0.9),
            shutters: None,
            flowers: false,
            lit: 0.0,
            hoods: true,
        }
    }
}

/// Wallpaper for the walls that face into a part of the house.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Room {
    pub min: Vec3,
    pub max: Vec3,
    pub paper: (Rgb, Material),
}

/// Something fixed to the house, in house space. It moves with the piece closest to `hold`.
#[derive(Clone, Debug)]
pub struct Fitting {
    pub mesh: Mesh,
    pub hold: Vec3,
    /// Inside the house, so nobody sees it or its shadow while the house stands.
    pub inside: bool,
    /// Furniture falls by itself. Then it moves with this body and not with a piece.
    pub body: Option<Body>,
    /// People run into it although it has no body on the floor, like a rail or a low lamp.
    pub blocks: bool,
}

/// A box that stands in for an object in the simulation, in house space.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Body {
    pub middle: Vec3,
    pub half: Vec3,
    /// Turn to the left, in radians.
    pub yaw: f32,
    /// Kilograms.
    pub mass: f32,
    /// What the game calls it, as in "Take the sofa".
    pub name: &'static str,
    /// The point in a wall or ceiling where it hangs. Other things stand on the floor.
    pub hangs: Option<Vec3>,
}

/// Something that stands on the lawn, with its foot at the origin of its mesh.
#[derive(Clone, Debug)]
pub struct Thing {
    pub mesh: Mesh,
    pub at: [f32; 2],
    pub yaw: f32,
}

/// Time of day.
#[derive(Clone, Copy, Debug)]
pub struct Light {
    pub mood: Mood,
    pub sky_top: Rgb,
    pub sky_horizon: Rgb,
}

impl Default for Light {
    fn default() -> Self {
        Self {
            mood: Mood::garden(),
            sky_top: palette::SKY_TOP,
            sky_horizon: palette::SKY_HORIZON,
        }
    }
}
