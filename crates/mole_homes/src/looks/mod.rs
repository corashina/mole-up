//! The ten looks. Each file dresses one house of `mole_levels`; read it as a list of what makes
//! that place different from the others.

mod beach;
mod bungalow;
mod cabin;
mod cottage;
mod farm;
mod glass;
mod mansion;
mod shed;
mod town;
mod villa;

use glam::Vec3;
use mole_art::garden::{Fence, Grounds, Land, Trees};
use mole_art::home::{Coat, Home, Light, Thing};
use mole_art::house::Crook;
use mole_art::mesh::{Grain, Material, Mesh, Surface};
use mole_art::palette::{self as p, Rgb};
use mole_art::shader::Mood;
use mole_levels::House;

use crate::furniture::*;
use crate::rooms::{Den, railing};
use crate::shape::{Shape, cloth, glow, grit, leaves, paint, shiny, v, wood};
use crate::shell::{Style, Wing, chimney_top, fitting};
use crate::things::*;
use crate::trimmings::{Finish, Hanging, trimmings};

/// A house on its way to getting its look.
struct Site<'a> {
    house: &'a House,
    home: Home,
}

impl<'a> Site<'a> {
    fn new(house: &'a House, crook: Crook, grounds: Grounds, light: Light) -> Self {
        let home = Home {
            crook: Some(crook),
            grounds,
            light,
            ..Home::default()
        };
        Self { house, home }
    }

    fn wing(&self, id: &str) -> Wing<'a> {
        Wing::new(self.house, id)
    }

    /// Paint for one wing.
    fn coat(&mut self, id: &str, coat: Coat) {
        let b = self.wing(id).block;
        let edge = |k: f32| [b.at[0] + k * b.size[0], b.at[1] + k * b.size[1]];
        self.home.coats.push(Coat {
            min: edge(-0.5),
            max: edge(0.5),
            ..coat
        });
    }

    fn fit(&mut self, all: impl IntoIterator<Item = mole_art::home::Fitting>) {
        self.home.fittings.extend(all);
    }

    /// Wallpaper and furniture for a wing, room by room.
    fn rooms(&mut self, id: &str, papers: &[(Rgb, Material)], furniture: Vec<Vec<Item>>) {
        let wing = self.wing(id);
        self.home.rooms.extend(wing.papers(papers));
        for (room, items) in wing.rooms().iter().zip(furniture) {
            let all = wing.furnish(room, items);
            self.fit(all);
        }
    }

    /// Wallpaper and furniture for the rooms of a house with a room plan.
    fn dens(&mut self, thick: f32, all: Vec<(&str, (Rgb, Material), Fill)>) {
        for (id, (color, material), fill) in all {
            let den = fill(Den::new(self.house, id, thick));
            self.home.rooms.push(den.paper(color, material));
            self.home.fittings.extend(den.fittings);
        }
    }

    /// Skirting, door frames, curtains and more for these rooms. `finish` gets the id of a room.
    fn finish(&mut self, finish: impl Fn(&str) -> Finish) {
        let rules = mole_levels::rules().expect("the rules load");
        let parts = self.house.parts(&rules);
        self.fit(trimmings(&parts, &self.house.rooms(), finish));
    }

    fn put(&mut self, mesh: Mesh, x: f32, z: f32, yaw: f32) {
        self.home.things.push(Thing {
            mesh,
            at: [x, z],
            yaw,
        });
    }

    fn chimneys(&mut self, rim: Surface, pots: u32) {
        for c in &self.house.chimneys {
            self.home.fittings.push(chimney_top(c, rim, pots));
        }
    }
}

type Fill = fn(Den) -> Den;

/// A light bend that suits a small house more than a large one.
fn crook(house: &House, lean: (f32, f32), twist: f32, flare: f32, sag: f32) -> Crook {
    let half = |i: usize| {
        let edges = house.blocks.iter().map(|b| b.at[i].abs() + b.size[i] * 0.5);
        edges.fold(0.0, f32::max)
    };
    let top = house
        .blocks
        .iter()
        .map(|b| Wing::new(house, &b.id).top)
        .fold(0.0, f32::max);
    Crook {
        half: (half(0), half(1)),
        lean,
        twist,
        flare,
        sag,
        sag_from: top - 0.6,
        sag_to: top + 1.2,
        sag_along_x: true,
    }
}

fn tiles(c: Rgb) -> Surface {
    Surface::new(c, Material::Tiles)
}
fn boards(c: Rgb) -> Surface {
    Surface::new(c, Material::Boards)
}
const fn hex(c: u32) -> Rgb {
    Rgb::hex(c)
}

/// Sun colour and strength, sky, ground light and haze with density, then the two sky colours.
fn light(
    dir: Vec3,
    sun: (Rgb, f32),
    sky: (Rgb, f32),
    ground: (Rgb, f32),
    top: Rgb,
    horizon: Rgb,
    haze: f32,
) -> Light {
    Light {
        mood: Mood::of(dir, sun, sky, ground, (horizon.mix(top, 0.12), haze)),
        sky_top: top,
        sky_horizon: horizon,
    }
}

const BOARDS: Material = Material::Boards;
const PLAIN: Material = Material::Paint;
const BRICKS: Material = Material::Bricks;
const TILES: Material = Material::Tiles;

/// The look of a level. A house without a look of its own gets the plain one.
#[must_use]
pub fn home(house: &House) -> Home {
    let mut home = match house.id.as_str() {
        "garden_shed" => shed::garden_shed(house),
        "holiday_cabin" => cabin::holiday_cabin(house),
        "brick_cottage" => cottage::brick_cottage(house),
        "bungalow" => bungalow::bungalow(house),
        "beach_house" => beach::beach_house(house),
        "garden_villa" => villa::garden_villa(house),
        "town_house" => town::town_house(house),
        "farmhouse" => farm::farmhouse(house),
        "glass_villa" => glass::glass_villa(house),
        "grand_mansion" => mansion::grand_mansion(house),
        _ => Home::default(),
    };
    let clear = &mut home.grounds.clear;
    clear.extend(house.footprints());
    for t in &home.things {
        let (lo, hi) = t.mesh.bounds().unwrap_or_default();
        let r = hi.max(-lo);
        let r = r.x.max(r.z) * 0.7;
        clear.push([t.at[0] - r, t.at[1] - r, t.at[0] + r, t.at[1] + r]);
    }
    home
}
