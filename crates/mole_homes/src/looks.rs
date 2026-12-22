//! The ten looks. Each function dresses one house of `mole_levels`; read it as a list of what
//! makes that place different from the others.

use glam::Vec3;
use mole_art::garden::{Fence, Grounds, Land, Trees};
use mole_art::home::{Coat, Home, Light, Thing};
use mole_art::house::Crook;
use mole_art::mesh::{Grain, Material, Mesh, Surface};
use mole_art::palette::{self as p, Rgb};
use mole_art::shader::Mood;
use mole_levels::House;

use crate::furniture::*;
use crate::shape::{Shape, cloth, glow, grit, paint, shiny, v, wood};
use crate::shell::{Wing, chimney_top, fitting};
use crate::things::*;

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
        "garden_shed" => garden_shed(house),
        "holiday_cabin" => holiday_cabin(house),
        "brick_cottage" => brick_cottage(house),
        "bungalow" => bungalow(house),
        "beach_house" => beach_house(house),
        "garden_villa" => garden_villa(house),
        "town_house" => town_house(house),
        "farmhouse" => farmhouse(house),
        "glass_villa" => glass_villa(house),
        "grand_mansion" => grand_mansion(house),
        _ => Home::default(),
    };
    let clear = &mut home.grounds.clear;
    clear.extend(house.blocked());
    let spots = house.viewpoints.iter().chain([&house.start]);
    clear.extend(spots.map(|[x, z]| [x - 0.4, z - 0.4, x + 0.4, z + 0.4]));
    for t in &home.things {
        let (lo, hi) = t.mesh.bounds().unwrap_or_default();
        let r = hi.max(-lo);
        let r = r.x.max(r.z) * 0.7;
        clear.push([t.at[0] - r, t.at[1] - r, t.at[0] + r, t.at[1] + r]);
    }
    home
}

/// Teal boards and a rusty roof on a fresh morning. Garden tools spill out of it.
fn garden_shed(house: &House) -> Home {
    let grounds = Grounds {
        lawn: (p::GRASS.shade(0.95), p::GRASS.mix(p::GRASS_TIP, 0.45)),
        ..Grounds::default()
    };
    let morning = light(
        v(0.62, 0.6, 0.5),
        (hex(0xFFEFC4), 1.55),
        (hex(0xA6C8F2), 0.66),
        (hex(0xA8B08A), 0.42),
        hex(0x4FA3E0),
        hex(0xE4F1DF),
        0.006,
    );
    let mut s = Site::new(
        house,
        crook(house, (0.075, 0.02), 0.03, 0.035, 0.16),
        grounds,
        morning,
    );
    s.coat(
        "shed",
        Coat {
            wall: (p::WALL_TEAL, BOARDS),
            roof: (p::ROOF_BRICK, BOARDS),
            shutters: Some(p::WALL_BUTTER),
            ..Coat::default()
        },
    );
    let w = s.wing("shed");
    let door = w.doors()[0];
    s.fit(w.eaves(0.42, boards(p::ROOF_BRICK), p::TRIM_CREAM));
    s.fit(w.corners(0.16, paint(p::TRIM_CREAM), false));
    s.fit([w.lantern(door, 0.8)]);
    // A weather cock, and a horseshoe-sized patch where a board was mended.
    s.fit([
        fitting(
            Shape::new()
                .stick(
                    w.at(0.0, w.top + 1.2, 1.9),
                    w.at(0.0, w.top + 2.1, 1.9),
                    0.05,
                    1.0,
                    shiny(p::METAL_DARK),
                )
                .with(&cockerel(), w.at(0.0, w.top + 2.05, 1.9), 0.5)
                .done(),
            w.at(0.0, w.top + 1.1, 1.9),
        ),
        fitting(
            Shape::new()
                .slab(
                    w.at(w.s + 0.04, 1.5, 2.3),
                    v(0.5, 0.2, 0.05),
                    wood(p::WOOD_LIGHT),
                )
                .slab(
                    w.at(w.s + 0.05, 1.22, 2.22),
                    v(0.62, 0.18, 0.05),
                    wood(p::ROOT),
                )
                .done(),
            w.at(w.s - 0.02, 1.4, 2.25),
        ),
    ]);
    s.rooms(
        "shed",
        &[(p::WOOD_LIGHT.shade(1.05), BOARDS)],
        vec![vec![
            workbench(1.7),
            shelf(1.3, true),
            mower(),
            crates(),
            barrel(),
            sacks(p::ROOT),
            pendant(p::DOOR_RED),
        ]],
    );
    s.put(vegetables(3.6, 2.4), 7.6, -3.4, 0.05);
    s.put(scarecrow(), 7.6, -5.4, 0.3);
    s.put(pots(), 1.6, 3.0, 0.2);
    s.put(logs(), -3.6, -3.4, 0.1);
    s.home
}

fn cockerel() -> Mesh {
    let tin = shiny(p::MONEY);
    Shape::new()
        .blob(v(0.0, 0.16, 0.0), v(0.2, 0.12, 0.05), tin)
        .stick(v(0.12, 0.2, 0.0), v(0.22, 0.42, 0.0), 0.1, 0.8, tin)
        .sheet(
            [
                v(-0.12, 0.14, 0.0),
                v(-0.1, 0.24, 0.0),
                v(-0.3, 0.52, 0.0),
                v(-0.42, 0.3, 0.0),
            ],
            tin,
        )
        .stick(
            v(0.26, 0.4, 0.0),
            v(0.36, 0.36, 0.0),
            0.05,
            0.3,
            paint(p::PIPE_COPPER),
        )
        .slab(v(0.21, 0.47, 0.0), v(0.12, 0.08, 0.03), paint(p::DOOR_RED))
        .done()
}

/// Honey logs under a mossy roof, among tall pines late in the afternoon.
fn holiday_cabin(house: &House) -> Home {
    let grounds = Grounds {
        lawn: (hex(0x639A47), hex(0x8FB956)),
        stripe: 1.9,
        plants: 1.2,
        fence: Fence::Rails(p::WOOD_DARK.mix(p::WOOD_LIGHT, 0.35)),
        trees: Trees::Pines,
        land: Land {
            near: hex(0x62964A),
            far: hex(0x2F6B55),
            hills: 1.75,
            neighbours: 0.0,
        },
        clutter: false,
        ..Grounds::default()
    };
    let gold = light(
        v(-0.6, 0.55, 0.62),
        (hex(0xFFCE85), 1.8),
        (hex(0x9DB0E8), 0.68),
        (hex(0xA8886E), 0.42),
        hex(0x6C9BD2),
        hex(0xFFDDA0),
        0.009,
    );
    let mut s = Site::new(
        house,
        crook(house, (-0.05, 0.015), -0.025, 0.02, 0.24),
        grounds,
        gold,
    );
    s.coat(
        "cabin",
        Coat {
            wall: (p::WALL_HONEY, BOARDS),
            roof: (p::ROOF_MOSS, TILES),
            trim: p::WOOD_DARK.mix(p::WOOD_LIGHT, 0.2),
            door: p::HEDGE,
            shutters: Some(p::HEDGE),
            flowers: true,
            lit: 0.5,
            ..Coat::default()
        },
    );
    let w = s.wing("cabin");
    let door = w.doors()[0];
    s.fit(w.eaves(0.62, tiles(p::ROOF_MOSS), p::WOOD_DARK));
    s.fit(w.gable_timbers(p::WOOD_DARK));
    s.fit([w.lantern(door, -0.85)]);
    // Log ends that stick out at the corners.
    for (i, k) in [(1.0f32, 1.0f32), (1.0, -1.0), (-1.0, 1.0), (-1.0, -1.0)] {
        let mut logs = Shape::new();
        for j in 0..6 {
            let y = w.base + 0.4 + j as f32 * 0.4;
            let (a, b) = if j % 2 == 0 {
                (
                    w.at(i * (w.s - 0.12), y, k * (w.c - 0.1)),
                    w.at(i * (w.s - 0.12), y, k * (w.c + 0.3)),
                )
            } else {
                (
                    w.at(i * (w.s - 0.1), y, k * (w.c - 0.12)),
                    w.at(i * (w.s + 0.3), y, k * (w.c - 0.12)),
                )
            };
            logs = logs.stick(a, b, 0.3, 1.0, wood(p::WALL_HONEY.shade(0.85)));
        }
        s.fit([fitting(
            logs.done(),
            w.at(i * (w.s - 0.05), w.base + 1.4, k * (w.c - 0.05)),
        )]);
    }
    // Antlers over the door: twigs, nobody was hurt for them.
    let twig = wood(p::ROOT);
    let mut antlers = Shape::new().slab(v(0.0, 0.0, 0.02), v(0.3, 0.36, 0.06), wood(p::WOOD_DARK));
    for x in [-1.0, 1.0] {
        antlers = antlers
            .stick(
                v(0.05 * x, 0.05, 0.05),
                v(0.42 * x, 0.3, 0.16),
                0.06,
                0.7,
                twig,
            )
            .stick(
                v(0.42 * x, 0.3, 0.16),
                v(0.46 * x, 0.62, 0.14),
                0.05,
                0.4,
                twig,
            )
            .stick(
                v(0.22 * x, 0.18, 0.1),
                v(0.22 * x, 0.46, 0.14),
                0.05,
                0.4,
                twig,
            );
    }
    s.fit([fitting(
        Shape::new()
            .with(
                &antlers.0,
                w.at(0.3, w.top + 0.62, w.c + 0.1),
                std::f32::consts::FRAC_PI_2,
            )
            .done(),
        w.at(0.3, w.top + 0.5, w.c - 0.05),
    )]);
    // Crossed paddles beside the door.
    let mut paddles = Shape::new();
    for x in [-1.0f32, 1.0] {
        let (low, high) = (v(-0.55 * x, -0.6, 0.06), v(0.5 * x, 0.6, 0.06 + 0.03 * x));
        paddles = paddles
            .stick(low, high, 0.07, 1.0, wood(p::WOOD_LIGHT))
            .stick(
                low.lerp(high, 0.02),
                low.lerp(high, 0.34),
                0.2,
                0.8,
                paint(p::DOOR_RED),
            );
    }
    let wall = w.at(w.s, w.base + 1.5, w.c * 0.62);
    s.fit([fitting(
        Shape::new().with(&paddles.0, wall, 0.0).done(),
        wall - Vec3::Z * 0.05,
    )]);
    s.rooms(
        "cabin",
        &[
            (p::WALL_HONEY.shade(1.12), BOARDS),
            (p::WALL_BUTTER.shade(0.95), BOARDS),
            (p::WALL_HONEY.shade(1.12), BOARDS),
        ],
        cabin_rooms(w.block.inner_walls.len() + 1),
    );
    s.put(
        steps(house_floor(&w), 1.5, p::WOOD_LIGHT),
        door.1,
        w.s + 0.05,
        0.0,
    );
    s.put(canoe(3.8, p::DOOR_RED), 8.6, -8.6, 0.5);
    s.put(campfire(), -9.4, 2.0, 0.4);
    s.put(logs(), 2.9, -3.5, std::f32::consts::PI);
    s.put(picnic_table(), 9.6, 1.4, 1.3);
    s.home
}

/// Height of the ground floor above the lawn.
fn house_floor(w: &Wing) -> f32 {
    w.base + 0.2
}

/// Furniture for a cabin with one, two or three rooms.
fn cabin_rooms(rooms: usize) -> Vec<Vec<Item>> {
    let night = vec![
        bunk(p::DOOR_RED, p::WALL_NAVY),
        bed(1.1, p::HEDGE),
        shelf(1.0, false),
    ];
    let day = vec![
        stove(),
        counter(1.5, p::HEDGE),
        barrel(),
        table(1.3),
        rug(2.4, 1.6, p::DOOR_RED),
        pendant(p::MONEY),
    ];
    let front = vec![
        armchair(p::DOOR_RED),
        picture(p::HEDGE),
        lamp(p::WALL_BUTTER),
        shelf(1.1, true),
    ];
    match rooms {
        1 => vec![[night, day, front].concat()],
        2 => vec![night, [day, front].concat()],
        _ => vec![night, day, front],
    }
}

/// Red brick, plum tiles, white shutters and flowers everywhere at midday.
fn brick_cottage(house: &House) -> Home {
    let grounds = Grounds {
        plants: 1.5,
        ..Grounds::default()
    };
    let mut s = Site::new(
        house,
        crook(house, (0.035, -0.012), 0.018, 0.025, 0.3),
        grounds,
        Light::default(),
    );
    s.coat(
        "cottage",
        Coat {
            wall: (p::BRICK, BRICKS),
            roof: (p::ROOF_PLUM, TILES),
            door: p::WALL_TEAL,
            shutters: Some(p::TRIM_CREAM),
            flowers: true,
            lit: 0.25,
            ..Coat::default()
        },
    );
    let w = s.wing("cottage");
    let door = w.doors()[0];
    let roof = tiles(p::ROOF_PLUM);
    s.fit(w.eaves(0.5, roof, p::TRIM_CREAM));
    s.fit(w.corners(0.3, grit(p::PATH_STONE), true));
    s.fit([
        w.lantern(door, 0.85),
        w.dormer(
            1.0,
            w.bay(0) + 0.3,
            0.22,
            paint(p::TRIM_CREAM),
            roof,
            p::WALL_TEAL,
            true,
        ),
        w.dormer(
            1.0,
            w.bay(2) + 0.5,
            0.22,
            paint(p::TRIM_CREAM),
            roof,
            p::WALL_TEAL,
            false,
        ),
        w.dormer(
            -1.0,
            0.0,
            0.22,
            paint(p::TRIM_CREAM),
            roof,
            p::WALL_TEAL,
            false,
        ),
    ]);
    s.chimneys(grit(p::PATH_STONE), 2);
    s.rooms(
        "cottage",
        &[(p::WALL_BUTTER.mix(p::PAPER, 0.35), PLAIN)],
        vec![vec![
            stove(),
            counter(2.0, p::WALL_TEAL),
            bed(1.5, p::BLOSSOM),
            wardrobe(p::WALL_SKY),
            shelf(1.3, true),
            sofa(1.8, p::WALL_CORAL),
            clock(),
            picture(p::WALL_TEAL),
            plant(1.0),
            table(1.5),
            rug(2.8, 1.8, p::WALL_CORAL),
            armchair(p::WALL_LILAC),
            pendant(p::WALL_CORAL),
            pendant(p::WALL_TEAL),
        ]],
    );
    s.put(well(), 9.6, 2.0, 0.4);
    s.put(rose_arch(), 0.0, 11.4, 0.0);
    s.put(beehives(), -10.6, -9.6, 0.5);
    s.put(vegetables(3.4, 2.6), 9.8, -4.6, 0.0);
    s.put(pots(), 2.2, 4.1, 0.0);
    s.home
}

/// Mint walls, a coral roof and a pink flamingo in the heat of noon.
fn bungalow(house: &House) -> Home {
    let grounds = Grounds {
        lawn: (hex(0x6FB24A), hex(0xA3CF5C)),
        path: p::CONCRETE,
        plants: 0.7,
        fence: Fence::Pickets(p::WALL_SKY.mix(p::CLOUD, 0.55)),
        trees: Trees::Palms,
        land: Land {
            near: hex(0x8DB554),
            far: hex(0x5E9A58),
            hills: 0.6,
            neighbours: 0.85,
        },
        clutter: false,
        ..Grounds::default()
    };
    let noon = light(
        v(0.45, 0.8, 0.62),
        (hex(0xFFF6DA), 1.7),
        (hex(0x9CC9F5), 0.72),
        (hex(0xC5B48C), 0.5),
        hex(0x2F93E0),
        hex(0xBFE8F2),
        0.005,
    );
    let mut s = Site::new(
        house,
        crook(house, (0.02, 0.0), 0.006, 0.03, 0.16),
        grounds,
        noon,
    );
    let coral = p::WALL_CORAL.shade(0.92);
    s.coat(
        "main",
        Coat {
            wall: (p::WALL_MINT, PLAIN),
            roof: (coral, TILES),
            trim: p::CLOUD,
            door: p::WALL_BUTTER,
            shutters: Some(p::WALL_CORAL),
            ..Coat::default()
        },
    );
    s.coat(
        "garage",
        Coat {
            wall: (p::CLOUD, BOARDS),
            roof: (p::METAL, PLAIN),
            trim: p::WALL_CORAL,
            door: p::WALL_BUTTER,
            ..Coat::default()
        },
    );
    let (w, garage) = (s.wing("main"), s.wing("garage"));
    let door = w.doors()[0];
    s.fit(w.eaves(0.7, tiles(coral), p::CLOUD));
    s.fit([w.lantern(door, 0.8)]);
    s.fit(garage.parapet(0.22, 0.12, paint(p::WALL_CORAL)));
    // A star on the garage and an aerial on the roof.
    let mut star = Shape::new();
    for i in 0..5 {
        let a = i as f32 * std::f32::consts::TAU / 5.0 + std::f32::consts::FRAC_PI_2;
        star = star.stick(
            Vec3::ZERO,
            v(a.cos() * 0.62, a.sin() * 0.62, 0.0),
            0.26,
            0.05,
            shiny(p::WALL_BUTTER),
        );
    }
    let front = garage.at(garage.s + 0.12, garage.top + 0.1, 0.0);
    s.fit([fitting(
        Shape::new()
            .with(&star.0, front + Vec3::Z * 0.1, 0.0)
            .done(),
        front - Vec3::Z * 0.3,
    )]);
    let foot = w.at(0.0, w.top + w.block.roof.height, -3.2);
    let tin = shiny(p::METAL_DARK);
    let mut aerial = Shape::new().stick(foot, foot + Vec3::Y * 1.5, 0.05, 1.0, tin);
    for (y, l) in [(0.9, 0.55), (1.15, 0.45), (1.4, 0.32)] {
        aerial = aerial.stick(foot + v(-l, y, 0.0), foot + v(l, y, 0.0), 0.04, 1.0, tin);
    }
    s.fit([fitting(aerial.done(), foot)]);
    s.rooms(
        "main",
        &[
            (p::WALL_BUTTER.mix(p::CLOUD, 0.3), PLAIN),
            (p::WALL_CORAL.mix(p::CLOUD, 0.45), PLAIN),
        ],
        vec![
            vec![
                bed(1.6, p::WALL_CORAL),
                wardrobe(p::CLOUD),
                bath(),
                toilet(),
                counter(1.8, p::WALL_CORAL),
                fridge(p::WALL_MINT),
                washer(),
                lamp(p::WALL_BUTTER),
                pendant(p::WALL_TEAL),
            ],
            vec![
                television(),
                sofa(2.2, p::WALL_BUTTER),
                plant(1.4),
                lamp(p::BLOSSOM),
                shelf(1.2, false),
                picture(p::WALL_TEAL),
                table(1.5),
                rug(2.8, 1.8, p::WALL_TEAL),
                armchair(p::WALL_TEAL),
                pendant(p::DOOR_RED),
            ],
        ],
    );
    s.rooms(
        "garage",
        &[(p::CONCRETE, PLAIN)],
        vec![vec![
            car(p::WALL_SKY),
            workbench(1.6),
            shelf(1.2, true),
            crates(),
        ]],
    );
    for (x, z, yaw) in [(-7.6, 9.6, 0.4), (-6.6, 10.4, -0.5), (-8.4, 10.8, 1.4)] {
        s.put(flamingo(), x, z, yaw);
    }
    s.put(paddling_pool(), -14.4, -1.0, 0.0);
    s.put(barbecue(), 14.6, -3.2, -0.8);
    s.put(parasol(p::WALL_CORAL), 14.6, 1.0, 0.0);
    s.put(deck_chair(p::WALL_TEAL), 14.3, 2.9, 0.3);
    s.put(bins(), 9.5, 0.6, 1.57);
    s.home
}

/// Sky blue on stilts with a sea-green roof. Sand all around, and the sea behind it at sunset.
fn beach_house(house: &House) -> Home {
    let sand = p::SOIL_SAND;
    let grounds = Grounds {
        lawn: (sand.shade(0.97), sand.mix(p::PAPER, 0.35)),
        stripe: 1.7,
        path: p::WOOD_LIGHT.mix(p::PAPER, 0.4),
        plants: 0.25,
        fence: Fence::Rope,
        trees: Trees::Palms,
        land: Land {
            near: p::PIPE_WATER.mix(p::ROOF_SEA, 0.55),
            far: p::PIPE_WATER.mix(p::WALL_LILAC, 0.45),
            hills: 0.0,
            neighbours: 0.0,
        },
        clutter: false,
        ..Grounds::default()
    };
    let sunset = light(
        v(-0.6, 0.52, 0.62),
        (hex(0xFFC596), 1.8),
        (hex(0xBCAAEC), 0.74),
        (hex(0xCF9F92), 0.5),
        hex(0x6C7FD0),
        hex(0xFFC0A0),
        0.006,
    );
    let mut s = Site::new(
        house,
        crook(house, (0.03, 0.02), 0.014, 0.02, 0.2),
        grounds,
        sunset,
    );
    let sea = boards(p::ROOF_SEA);
    s.coat(
        "house",
        Coat {
            wall: (p::WALL_SKY, BOARDS),
            roof: (p::ROOF_SEA, BOARDS),
            trim: p::CLOUD,
            door: p::WALL_CORAL,
            shutters: Some(p::CLOUD),
            lit: 0.3,
            ..Coat::default()
        },
    );
    let w = s.wing("house");
    let door = w.doors()[0];
    s.fit(w.eaves(0.75, sea, p::CLOUD));
    s.fit(w.corners(0.2, paint(p::CLOUD), false));
    s.fit(w.gable_timbers(p::CLOUD));
    s.fit([
        w.dormer(1.0, 2.6, 0.2, boards(p::CLOUD), sea, p::WALL_CORAL, true),
        w.dormer(1.0, -2.6, 0.2, boards(p::CLOUD), sea, p::WALL_CORAL, false),
    ]);
    // A balcony along the front, one length for each bay.
    let y = w.base + w.block.storey_height;
    for bay in 0..w.block.bays {
        let c = w.bay(bay);
        let half = w.c / w.block.bays as f32;
        let mut deck = Shape::new().slab(
            w.at(w.s + 0.6, y + 0.1, c),
            v(half * 2.0, 0.12, 1.2),
            wood(p::WOOD_LIGHT),
        );
        for h in [0.62, 1.0] {
            deck = deck.slab(
                w.at(w.s + 1.16, y + h, c),
                v(half * 2.0, 0.07, 0.07),
                paint(p::CLOUD),
            );
        }
        for x in [-0.98, -0.33, 0.33, 0.98] {
            deck = deck.slab(
                w.at(w.s + 1.16, y + 0.55, c + x * half),
                v(0.07, 0.9, 0.07),
                paint(p::CLOUD),
            );
        }
        deck = deck.stick(
            w.at(w.s, y - 0.7, c),
            w.at(w.s + 1.0, y + 0.02, c),
            0.1,
            1.0,
            paint(p::CLOUD),
        );
        if bay % 2 == 0 {
            // Towels hung out to dry.
            let tone = cloth([p::DOOR_RED, p::WALL_BUTTER, p::BLOSSOM][bay as usize / 2 % 3]);
            let q = [(-0.3, 0.42), (0.3, 0.42), (0.3, 1.04), (-0.3, 1.04)]
                .map(|(x, h)| w.at(w.s + 1.22, y + h, c + x));
            deck = deck.sheet(q, tone);
        }
        s.fit([fitting(deck.done(), w.at(w.s - 0.05, y + 0.1, c))]);
    }
    s.rooms(
        "house",
        &[
            (p::CLOUD, BOARDS),
            (p::WALL_SKY.mix(p::CLOUD, 0.5), BOARDS),
            (p::WALL_BUTTER.mix(p::CLOUD, 0.45), BOARDS),
        ],
        vec![
            vec![
                counter(2.2, p::ROOF_SEA),
                fridge(p::CLOUD),
                stove(),
                shelf(1.2, true),
                washer(),
            ],
            vec![
                table(1.8),
                rug(3.0, 1.9, p::ROOF_SEA),
                sofa(2.0, p::WALL_CORAL),
                hammock(p::DOOR_RED),
                picture(p::ROOF_SEA),
                plant(1.2),
            ],
            vec![
                sofa(1.8, p::WALL_SKY),
                lamp(p::WALL_CORAL),
                plant(1.1),
                television(),
            ],
            vec![bath(), toilet(), wardrobe(p::WALL_SKY), washer()],
            vec![
                bed(1.6, p::ROOF_SEA),
                bunk(p::WALL_CORAL, p::WALL_BUTTER),
                wardrobe(p::CLOUD),
                rug(2.6, 1.6, p::WALL_CORAL),
                pendant(p::WALL_BUTTER),
            ],
            vec![
                bed(1.2, p::WALL_CORAL),
                shelf(1.1, false),
                armchair(p::WALL_BUTTER),
                plant(1.0),
            ],
        ],
    );
    s.put(
        steps(house_floor(&w), 1.5, p::WOOD_LIGHT),
        door.1,
        w.s + 0.05,
        0.0,
    );
    s.put(boat(3.4, p::WALL_CORAL), 11.5, 11.5, 0.5);
    s.put(parasol(p::DOOR_RED), -11.4, 4.0, 0.0);
    s.put(deck_chair(p::ROOF_SEA), -12.4, 5.6, 0.2);
    s.put(deck_chair(p::WALL_BUTTER), -10.8, 5.6, -0.2);
    s.put(surfboard(p::WALL_BUTTER), 11.2, -4.6, -0.3);
    s.put(surfboard(p::WALL_CORAL), 12.0, -4.3, 0.2);
    s.put(surfboard(p::ROOF_SEA), 12.8, -4.7, 0.0);
    s.put(sandcastle(), -5.4, 11.6, 0.3);
    s.put(life_ring(), 6.0, 15.4, 0.0);
    s.put(campfire(), 13.0, 3.4, 0.9);
    s.put(fairy_lights(5.0), -12.0, 11.4, 0.3);
    s.home
}

/// Lilac plaster, clipped hedges and a glasshouse full of plants on a spring morning.
fn garden_villa(house: &House) -> Home {
    let grounds = Grounds {
        lawn: (hex(0x5AA048), hex(0x8FCB5E)),
        plants: 1.5,
        fence: Fence::Hedge,
        trees: Trees::Clipped,
        clutter: false,
        ..Grounds::default()
    };
    let spring = light(
        v(0.55, 0.66, 0.55),
        (hex(0xFFF0CE), 1.5),
        (hex(0xB4C2F6), 0.7),
        (hex(0xA9B58C), 0.46),
        hex(0x74B4EC),
        hex(0xF6E6EE),
        0.007,
    );
    let mut s = Site::new(
        house,
        crook(house, (-0.018, 0.008), -0.008, 0.02, 0.3),
        grounds,
        spring,
    );
    s.coat(
        "villa",
        Coat {
            wall: (p::WALL_LILAC.mix(p::CLOUD, 0.12), PLAIN),
            roof: (p::ROOF_SLATE, TILES),
            chimney: (p::CLOUD, PLAIN),
            door: p::BLOSSOM,
            shutters: Some(p::HEDGE),
            flowers: true,
            lit: 0.0,
            ..Coat::default()
        },
    );
    s.coat(
        "conservatory",
        Coat {
            wall: (p::CLOUD, PLAIN),
            roof: (p::WINDOW_GLASS, Material::Shiny),
            trim: p::CLOUD,
            ..Coat::default()
        },
    );
    let (w, glass) = (s.wing("villa"), s.wing("conservatory"));
    let slate = tiles(p::ROOF_SLATE);
    let door = w.doors()[0];
    s.fit(w.eaves(0.6, slate, p::TRIM_CREAM));
    s.fit(w.corners(0.32, grit(p::TRIM_CREAM), true));
    let white = paint(p::CLOUD);
    for c in [w.bay(0) + 0.2, w.bay(2), w.bay(4) - 0.2] {
        s.fit([w.dormer(1.0, c, 0.2, white, slate, p::TRIM_CREAM, false)]);
    }
    s.fit([
        w.dormer(-1.0, w.bay(1), 0.2, white, slate, p::TRIM_CREAM, false),
        w.dormer(-1.0, w.bay(3), 0.2, white, slate, p::TRIM_CREAM, false),
    ]);
    s.fit([w.porch(door, 2.4, slate, p::TRIM_CREAM)]);
    s.fit(glass.parapet(0.3, 0.1, white));
    s.chimneys(grit(p::PATH_STONE), 3);
    // Climbing roses on the front.
    for (c, h) in [(w.bay(2) - 1.25, 3.4), (w.bay(2) + 1.25, 4.3)] {
        for i in 0..(h / 0.5) as i32 {
            let y = 0.3 + i as f32 * 0.5;
            let at = w.at(w.s + 0.05, y, c + 0.22 * (i as f32 * 1.7).sin());
            let mut leaf =
                Shape::new().blob(at, v(0.34, 0.33, 0.13), cloth(p::HEDGE.mix(p::GRASS, 0.3)));
            mole_art::house::kit::blossom(
                &mut leaf.0,
                at + v(0.1, 0.08, 0.14),
                Vec3::Z,
                0.13,
                cloth(p::DOOR_RED),
                paint(p::MONEY),
            );
            s.fit([fitting(leaf.done(), at - Vec3::Z * 0.12)]);
        }
    }
    s.rooms(
        "villa",
        &[
            (p::BLOSSOM.mix(p::CLOUD, 0.5), PLAIN),
            (p::WALL_BUTTER.mix(p::CLOUD, 0.3), PLAIN),
            (p::WALL_MINT, PLAIN),
            (p::WALL_SKY, PLAIN),
        ],
        vec![
            vec![
                counter(2.4, p::WALL_MINT),
                stove(),
                fridge(p::CLOUD),
                shelf(1.4, true),
                table(2.0),
                rug(3.2, 2.0, p::WALL_LILAC),
                clock(),
                washer(),
                pendant(p::BLOSSOM),
            ],
            vec![
                piano(),
                sofa(2.2, p::BLOSSOM),
                armchair(p::WALL_LILAC),
                shelf(1.6, false),
                lamp(p::WALL_BUTTER),
                plant(1.4),
                picture(p::HEDGE),
                rug(3.2, 2.0, p::BLOSSOM),
                rug(3.0, 2.0, p::WALL_MINT),
                table(1.3),
                pendant(p::MONEY),
            ],
            vec![
                bath(),
                toilet(),
                bed(1.4, p::WALL_BUTTER),
                wardrobe(p::CLOUD),
                shelf(1.2, false),
                lamp(p::BLOSSOM),
                rug(2.6, 1.8, p::BLOSSOM),
            ],
            vec![
                four_poster(p::WALL_LILAC),
                wardrobe(p::WALL_BUTTER),
                plant(1.2),
                picture(p::BLOSSOM),
                bunk(p::WALL_SKY, p::BLOSSOM),
                rug(2.8, 1.8, p::WALL_LILAC),
                pendant(p::BLOSSOM),
            ],
        ],
    );
    s.rooms(
        "conservatory",
        &[(p::CLOUD, PLAIN)],
        vec![vec![
            plant(1.8),
            plant(1.3),
            armchair(p::HEDGE),
            plant(1.6),
            plant(2.0),
            plant(1.2),
            table(1.2),
        ]],
    );
    s.put(hedge_snail(), -8.6, 11.8, -0.4);
    s.put(rose_arch(), 0.0, 14.2, 0.0);
    s.put(fountain(1.3), 6.4, 12.4, 0.0);
    s.put(bench(p::TRIM_CREAM), 10.0, 14.2, -2.6);
    // The pond that the guards walk around, and the long hedge.
    for (i, k) in [(1.0f32, 1.0f32), (1.0, -1.0), (-1.0, 1.0), (-1.0, -1.0)] {
        s.put(
            water([2.5, 2.0], [i, k], true),
            -13.5 + i * 1.25,
            11.0 + k,
            0.0,
        );
    }
    for i in 0..8 {
        s.put(
            box_hedge(2.0, 1.3, 1.0, 60 + i),
            15.5,
            -9.0 + 2.0 * i as f32,
            std::f32::consts::FRAC_PI_2,
        );
    }
    s.put(statue(), -16.4, 4.0, 1.2);
    s.home
}

/// Tall navy brick with lit windows at dusk, on a street with other tall houses.
fn town_house(house: &House) -> Home {
    let grounds = Grounds {
        lawn: (hex(0x4E7F55), hex(0x6C9C62)),
        path: p::CONCRETE.shade(0.9),
        plants: 0.7,
        fence: Fence::Iron,
        trees: Trees::Clipped,
        land: Land {
            near: hex(0x7F8399),
            far: hex(0x4D5578),
            hills: 0.35,
            neighbours: 2.3,
        },
        clutter: false,
        ..Grounds::default()
    };
    let dusk = light(
        v(-0.62, 0.52, 0.6),
        (hex(0xFFB68C), 1.4),
        (hex(0x979CEE), 0.86),
        (hex(0x7F7296), 0.5),
        hex(0x3B4A92),
        hex(0xF2A48C),
        0.009,
    );
    let mut s = Site::new(
        house,
        crook(house, (0.022, 0.0), 0.007, 0.022, 0.2),
        grounds,
        dusk,
    );
    s.coat(
        "house",
        Coat {
            wall: (p::WALL_NAVY, BRICKS),
            roof: (p::ROOF_PLUM.shade(0.9), TILES),
            chimney: (p::BRICK, BRICKS),
            door: p::DOOR_RED,
            lit: 0.55,
            flowers: false,
            ..Coat::default()
        },
    );
    let w = s.wing("house");
    let door = w.doors()[0];
    let roof = tiles(p::ROOF_PLUM.shade(0.9));
    let cream = paint(p::TRIM_CREAM);
    s.fit(w.eaves(0.4, roof, p::TRIM_CREAM));
    s.fit(w.corners(0.34, grit(p::TRIM_CREAM.shade(0.92)), true));
    s.fit([
        w.porch(door, 2.2, roof, p::TRIM_CREAM),
        w.dormer(1.0, w.bay(0) + 0.3, 0.24, cream, roof, p::WALL_NAVY, true),
        w.dormer(1.0, w.bay(2), 0.24, cream, roof, p::WALL_NAVY, false),
        w.dormer(1.0, w.bay(4) - 0.3, 0.24, cream, roof, p::WALL_NAVY, true),
        w.dormer(-1.0, w.bay(1), 0.24, cream, roof, p::WALL_NAVY, true),
        w.dormer(-1.0, w.bay(3), 0.24, cream, roof, p::WALL_NAVY, false),
    ]);
    // Bay windows, one part for each floor.
    for storey in 0..w.block.storeys {
        let y = 0.2 + storey as f32 * w.block.storey_height;
        let c = w.bay(3);
        let pane = if storey == 1 {
            shiny(p::WINDOW_GLASS)
        } else {
            glow(p::WINDOW_GLOW)
        };
        let mut bay = Shape::new()
            .slab(w.at(w.s + 0.34, y + 0.35, c), v(1.8, 0.7, 0.7), cream)
            .slab(w.at(w.s + 0.36, y + 2.32, c), v(1.95, 0.3, 0.86), cream)
            .slab(w.at(w.s + 0.3, y + 1.45, c), v(1.62, 1.5, 0.62), pane);
        for x in [-0.84, -0.28, 0.28, 0.84] {
            bay = bay.slab(w.at(w.s + 0.62, y + 1.45, c + x), v(0.11, 1.5, 0.11), cream);
        }
        s.fit([fitting(bay.done(), w.at(w.s - 0.05, y + 0.4, c))]);
    }
    s.chimneys(grit(p::TRIM_CREAM), 4);
    s.rooms(
        "house",
        &[
            (p::HEDGE.mix(p::PAPER, 0.35), PLAIN),
            (p::WALL_BUTTER, PLAIN),
            (p::WALL_CORAL.mix(p::PAPER, 0.3), PLAIN),
            (p::WALL_SKY, PLAIN),
        ],
        vec![
            vec![
                counter(2.2, p::WALL_NAVY),
                stove(),
                fridge(p::CLOUD),
                shelf(1.3, true),
                table(1.4),
                pendant(p::DOOR_RED),
            ],
            vec![
                piano(),
                clock(),
                picture(p::DOOR_RED),
                shelf(1.4, false),
                rug(3.0, 1.8, p::DOOR_RED),
                pendant(p::MONEY),
            ],
            vec![
                sofa(2.0, p::HEDGE),
                lamp(p::WALL_BUTTER),
                armchair(p::DOOR_RED),
                plant(1.2),
                rug(2.6, 1.7, p::WALL_NAVY),
            ],
            vec![bath(), toilet(), washer(), shelf(1.0, false)],
            vec![
                shelf(1.6, false),
                shelf(1.6, false),
                armchair(p::HEDGE),
                lamp(p::HEDGE),
                picture(p::WALL_NAVY),
                rug(2.8, 1.7, p::WALL_BUTTER),
            ],
            vec![
                bed(1.6, p::WALL_NAVY),
                wardrobe(p::WALL_CORAL),
                plant(1.0),
                pendant(p::WALL_CORAL),
            ],
            vec![bunk(p::DOOR_RED, p::WALL_SKY), shelf(1.2, false), crates()],
            vec![crates(), picture(p::WALL_LILAC), crates(), clock()],
            vec![
                bed(1.3, p::BLOSSOM),
                wardrobe(p::CLOUD),
                lamp(p::BLOSSOM),
                rug(2.4, 1.6, p::BLOSSOM),
            ],
            vec![barrel(), barrel(), crates(), sacks(p::ROOT)],
            vec![shelf(1.6, true), shelf(1.6, true), crates()],
            vec![washer(), workbench(1.6), barrel()],
        ],
    );
    s.put(street_lamp(), -3.6, 15.4, 0.0);
    s.put(street_lamp(), 9.4, 15.4, 0.0);
    s.put(pillar_box(), 4.4, 15.8, 0.0);
    s.put(bench(p::HEDGE), 12.4, 3.4, -1.57);
    s.put(bins(), 5.5, -3.6, 1.57);
    s.put(bicycle(p::WALL_TEAL), -6.0, 3.0, 1.62);
    s.put(urn(), -3.9, 5.8, 0.0);
    s.put(urn(), 0.1, 5.8, 0.0);
    s.home
}

/// Cream stone and a red barn with hay, a tractor and pumpkins in autumn.
fn farmhouse(house: &House) -> Home {
    let grounds = Grounds {
        lawn: (hex(0x8F9A46), hex(0xBDB558)),
        stripe: 2.0,
        path: p::SOIL_TOPSOIL.mix(p::PATH_STONE, 0.6),
        plants: 0.8,
        fence: Fence::Rails(p::WOOD_LIGHT.shade(0.85)),
        trees: Trees::Autumn,
        land: Land {
            near: hex(0xC9A94C),
            far: hex(0xA9683A),
            hills: 0.9,
            neighbours: 0.0,
        },
        clutter: false,
        ..Grounds::default()
    };
    let autumn = light(
        v(-0.6, 0.5, 0.6),
        (hex(0xFFD08A), 1.6),
        (hex(0xA6AEE0), 0.6),
        (hex(0xB08C64), 0.46),
        hex(0x6FA0CF),
        hex(0xFFE6BC),
        0.008,
    );
    let mut s = Site::new(
        house,
        crook(house, (0.02, 0.012), 0.006, 0.014, 0.42),
        grounds,
        autumn,
    );
    let thatch = Surface::new(p::HAY.shade(0.78), Material::Soft);
    s.coat(
        "house",
        Coat {
            wall: (p::TRIM_CREAM.mix(p::PATH_STONE, 0.45), Material::Grit),
            roof: (thatch.color, thatch.material),
            chimney: (p::PATH_STONE.shade(0.9), Material::Grit),
            trim: p::WOOD_DARK,
            door: p::HEDGE,
            shutters: Some(p::ROOF_BRICK),
            flowers: true,
            lit: 0.2,
            ..Coat::default()
        },
    );
    s.coat(
        "barn",
        Coat {
            wall: (p::WALL_BARN, BOARDS),
            roof: (p::METAL.mix(p::ROOF_BRICK, 0.25), BOARDS),
            trim: p::TRIM_CREAM,
            door: p::WALL_BARN.shade(0.8),
            ..Coat::default()
        },
    );
    let (w, barn) = (s.wing("house"), s.wing("barn"));
    let door = w.doors()[0];
    let tin = boards(p::METAL.mix(p::ROOF_BRICK, 0.25));
    s.fit(w.eaves(0.8, thatch, p::WOOD_DARK));
    s.fit(w.gable_timbers(p::WOOD_DARK));
    let cream = grit(p::TRIM_CREAM);
    for (side, bay) in [(1.0, 0), (1.0, 2), (1.0, 4), (-1.0, 1), (-1.0, 4)] {
        s.fit([w.dormer(side, w.bay(bay), 0.2, cream, thatch, p::WOOD_DARK, bay == 2)]);
    }
    s.fit([w.porch(door, 2.4, thatch, p::WOOD_DARK)]);
    s.fit(barn.eaves(0.6, tin, p::TRIM_CREAM));
    s.fit(barn.corners(0.24, paint(p::TRIM_CREAM), false));
    // White crosses on the barn's sides, and an owl's window under the roof.
    let white = paint(p::TRIM_CREAM);
    for end in [1.0f32, -1.0] {
        let c = end * (barn.c + 0.1);
        for a in [-1.9f32, 1.9] {
            let at = |s: f32, y: f32| barn.at(a + s, y, c);
            let cross = Shape::new()
                .stick(at(-1.4, 0.4), at(1.4, 3.2), 0.2, 1.0, white)
                .stick(at(1.4, 0.4), at(-1.4, 3.2), 0.2, 1.0, white)
                .stick(at(-1.4, 0.35), at(1.4, 0.35), 0.2, 1.0, white)
                .stick(at(-1.4, 3.25), at(1.4, 3.25), 0.2, 1.0, white);
            s.fit([fitting(
                cross.done(),
                barn.at(a, 2.2, end * (barn.c - 0.05)),
            )]);
        }
        let hatch = barn.at(0.0, barn.top + 0.9, c);
        s.fit([fitting(
            Shape::new()
                .slab(hatch, v(1.1, 1.1, 0.08), white)
                .slab(
                    hatch + Vec3::Z * (end * 0.04),
                    v(0.82, 0.82, 0.08),
                    paint(p::INK),
                )
                .done(),
            barn.at(0.0, barn.top + 0.7, end * (barn.c - 0.05)),
        )]);
    }
    s.chimneys(grit(p::PATH_STONE.shade(0.8)), 2);
    s.rooms(
        "house",
        &[
            (p::WALL_BUTTER.mix(p::PAPER, 0.4), PLAIN),
            (p::WOOD_LIGHT, BOARDS),
            (p::WALL_MINT, PLAIN),
            (p::WALL_CORAL.mix(p::PAPER, 0.4), PLAIN),
        ],
        vec![
            vec![
                stove(),
                counter(2.4, p::HEDGE),
                shelf(1.6, true),
                sacks(p::ROOT),
                barrel(),
                barrel(),
                fridge(p::WALL_BUTTER),
            ],
            vec![
                table(2.2),
                table(2.2),
                clock(),
                shelf(1.6, true),
                picture(p::HEDGE),
                rug(4.0, 1.8, p::ROOF_BRICK),
                pendant(p::MONEY),
                pendant(p::MONEY),
            ],
            vec![
                sofa(2.2, p::ROOF_BRICK),
                armchair(p::HEDGE),
                television(),
                lamp(p::WALL_BUTTER),
                plant(1.0),
                shelf(1.3, false),
            ],
            vec![
                bath(),
                toilet(),
                washer(),
                wardrobe(p::WOOD_LIGHT),
                bed(1.2, p::HEDGE),
            ],
            vec![
                bunk(p::DOOR_RED, p::HEDGE),
                bunk(p::WALL_SKY, p::WALL_BUTTER),
                shelf(1.3, false),
                rug(3.4, 1.7, p::WALL_TEAL),
            ],
            vec![
                bed(1.7, p::ROOF_BRICK),
                wardrobe(p::HEDGE),
                clock(),
                lamp(p::BLOSSOM),
                rug(2.8, 1.8, p::WALL_BUTTER),
            ],
        ],
    );
    s.rooms(
        "barn",
        &[(p::WOOD_LIGHT.shade(0.9), BOARDS)],
        vec![vec![
            hay(),
            hay(),
            workbench(1.8),
            barrel(),
            sacks(p::HAY),
            crates(),
            hay(),
            pendant(p::DOOR_RED),
        ]],
    );
    s.put(tractor(p::HEDGE), 0.4, -12.4, 0.8);
    s.put(wind_pump(), -19.6, -13.6, 0.4);
    s.put(hay_stack(), 12.6, 12.6, 0.4);
    s.put(hay_stack(), 9.4, -11.6, 1.2);
    s.put(pumpkins(), -11.6, 11.8, 0.2);
    s.put(pumpkins(), -8.2, 12.6, 1.4);
    s.put(scarecrow(), -10.0, 14.2, 0.2);
    s.put(vegetables(5.0, 2.5), -6.5, -16.8, 0.0);
    s.put(milk_churns(), -3.6, 4.9, 0.0);
    s.put(well(), -20.6, 2.0, 0.6);
    s.home
}

/// White and glass around a long pool in the last violet light.
fn glass_villa(house: &House) -> Home {
    let grounds = Grounds {
        lawn: (hex(0x4F8F6B), hex(0x6BA878)),
        stripe: 2.4,
        path: p::PAPER,
        plants: 0.35,
        fence: Fence::Hedge,
        trees: Trees::Palms,
        land: Land {
            near: hex(0x5B7F86),
            far: hex(0x4C5C96),
            hills: 1.4,
            neighbours: 0.0,
        },
        clutter: false,
        ..Grounds::default()
    };
    let twilight = light(
        v(-0.7, 0.45, 0.6),
        (hex(0xF7B7C8), 1.05),
        (hex(0x9D97F2), 0.88),
        (hex(0x7C78AE), 0.56),
        hex(0x34388A),
        hex(0xE79AC0),
        0.008,
    );
    let mut s = Site::new(
        house,
        crook(house, (0.0, 0.03), 0.0, 0.03, 0.0),
        grounds,
        twilight,
    );
    s.coat(
        "villa",
        Coat {
            wall: (p::WALL_WHITE, PLAIN),
            roof: (p::METAL_DARK, PLAIN),
            trim: p::METAL_DARK,
            door: p::WALL_CORAL,
            floor: p::PAPER,
            lit: 0.7,
            ..Coat::default()
        },
    );
    s.coat(
        "pool_house",
        Coat {
            wall: (p::WALL_WHITE, PLAIN),
            roof: (p::METAL_DARK, PLAIN),
            trim: p::METAL_DARK,
            floor: p::PAPER,
            ..Coat::default()
        },
    );
    let (w, pool) = (s.wing("villa"), s.wing("pool_house"));
    let door = w.doors()[0];
    let white = paint(p::WALL_WHITE);
    s.fit(w.parapet(0.42, 0.55, white));
    s.fit(pool.parapet(0.26, 0.75, white));
    // A slab over the door, wood on the front, and boxes on the roof.
    let y = 3.05;
    s.fit([fitting(
        Shape::new()
            .slab(w.at(w.s + 1.0, y, door.1), v(3.6, 0.22, 2.1), white)
            .slab(
                w.at(w.s + 1.0, y - 0.13, door.1),
                v(0.5, 0.05, 0.5),
                glow(p::WINDOW_GLOW),
            )
            .done(),
        w.at(w.s - 0.05, y, door.1),
    )]);
    for bay in [0u32, 4] {
        for storey in 0..2 {
            let mut slats = Shape::new();
            let mid = w.at(w.s + 0.06, 1.7 + 3.0 * storey as f32, w.bay(bay));
            for i in 0..8 {
                slats = slats.slab(
                    mid + v(-0.98 + 0.28 * i as f32, 0.0, 0.0),
                    v(0.17, 2.6, 0.12),
                    Surface::wood(p::WOOD_LIGHT, Grain::Y),
                );
            }
            s.fit([fitting(slats.done(), mid - Vec3::Z * 0.15)]);
        }
    }
    let roof = w.top + w.block.roof.height;
    for (x, c) in [(1.5, -4.0), (-1.5, 2.0)] {
        let at = w.at(x, roof, c);
        s.fit([fitting(
            Shape::new()
                .on(at, v(1.5, 0.7, 1.1), shiny(p::METAL))
                .slab(
                    at + v(0.0, 0.42, 0.56),
                    v(1.2, 0.36, 0.05),
                    paint(p::METAL_DARK),
                )
                .done(),
            at - Vec3::Y * 0.1,
        )]);
    }
    for i in 0..4 {
        let at = w.at(-2.2, roof, -5.4 + i as f32 * 1.5);
        let q = [
            v(-0.65, 0.12, 0.5),
            v(0.65, 0.12, 0.5),
            v(0.65, 0.78, -0.45),
            v(-0.65, 0.78, -0.45),
        ]
        .map(|q| q + at);
        s.fit([fitting(
            Shape::new()
                .sheet(q, shiny(p::WALL_NAVY.shade(0.7)))
                .stick(
                    at + v(0.0, 0.0, -0.4),
                    at + v(0.0, 0.75, -0.4),
                    0.07,
                    1.0,
                    shiny(p::METAL),
                )
                .done(),
            at - Vec3::Y * 0.1,
        )]);
    }
    s.rooms(
        "villa",
        &[
            (p::WALL_WHITE, PLAIN),
            (p::WALL_CORAL, PLAIN),
            (p::WALL_WHITE, PLAIN),
            (p::WALL_TEAL, PLAIN),
        ],
        vec![
            vec![
                counter(3.0, p::METAL_DARK),
                fridge(p::METAL),
                counter(2.0, p::CLOUD),
                shelf(1.6, true),
                washer(),
                plant(1.4),
            ],
            vec![
                banquet(3.4),
                rug(4.4, 1.9, p::WALL_CORAL),
                picture(p::WALL_BUTTER),
                picture(p::WALL_TEAL),
                picture(p::DOOR_RED),
                pendant(p::WALL_CORAL),
                pendant(p::WALL_CORAL),
                pendant(p::WALL_CORAL),
            ],
            vec![
                sofa(2.6, p::WALL_TEAL),
                television(),
                plant(1.8),
                lamp(p::CLOUD),
                sofa(2.2, p::WALL_CORAL),
                rug(3.6, 1.7, p::WALL_BUTTER),
            ],
            vec![bath(), toilet(), wardrobe(p::CLOUD), washer(), plant(1.0)],
            vec![
                piano(),
                shelf(1.8, false),
                shelf(1.8, false),
                picture(p::BLOSSOM),
                rug(3.4, 1.8, p::WALL_LILAC),
                pendant(p::MONEY),
            ],
            vec![
                bed(1.8, p::WALL_NAVY),
                wardrobe(p::METAL_DARK),
                lamp(p::CLOUD),
                bed(1.8, p::WALL_CORAL),
                plant(1.5),
                rug(3.4, 1.7, p::WALL_TEAL),
            ],
        ],
    );
    s.rooms(
        "pool_house",
        &[(p::WALL_WHITE, PLAIN)],
        vec![vec![
            lounge(p::WALL_TEAL),
            rug(3.6, 2.6, p::WALL_BUTTER),
            plant(1.8),
            plant(1.5),
            lamp(p::WALL_CORAL),
            counter(1.6, p::WALL_WHITE),
            plant(1.6),
        ]],
    );
    // The pool fills the place that the guards walk around.
    for i in 0..4 {
        for k in [1.0f32, -1.0] {
            let x = if i == 0 {
                -1.0
            } else if i == 3 {
                1.0
            } else {
                0.0
            };
            s.put(
                water([2.5, 2.5], [x, k], false),
                3.25 + 2.5 * i as f32,
                11.5 + 1.25 * k,
                0.0,
            );
        }
    }
    for (x, c) in [
        (4.0, p::WALL_CORAL),
        (6.0, p::WALL_BUTTER),
        (8.0, p::WALL_CORAL),
    ] {
        s.put(lounger(c), x, 15.8, std::f32::consts::PI);
    }
    s.put(parasol(p::WALL_WHITE), 10.4, 16.0, 0.0);
    s.put(sculpture(), -8.4, 12.6, 0.5);
    for (x, z) in [
        (-4.4, 9.4),
        (-0.6, 9.4),
        (-4.4, 13.6),
        (-0.6, 13.6),
        (13.6, 10.0),
        (13.6, 13.4),
        (-17.0, 3.0),
        (-17.0, -5.0),
    ] {
        s.put(globe(), x, z, 0.0);
    }
    s.put(barbecue(), 18.4, 6.4, -0.8);
    s.home
}

/// Stone and rose brick with round towers, a fountain and clipped hedges by moonlight.
fn grand_mansion(house: &House) -> Home {
    let grounds = Grounds {
        lawn: (hex(0x3F7A5C), hex(0x5E9A6C)),
        stripe: 3.0,
        path: p::PATH_STONE.mix(p::CLOUD, 0.25),
        plants: 0.35,
        fence: Fence::Iron,
        trees: Trees::Clipped,
        land: Land {
            near: hex(0x47705F),
            far: hex(0x2F4A6E),
            hills: 1.2,
            neighbours: 0.0,
        },
        clutter: false,
        ..Grounds::default()
    };
    let moon = light(
        v(-0.5, 0.62, 0.62),
        (hex(0xC9D6FF), 1.05),
        (hex(0x7F8BE8), 0.82),
        (hex(0x5F6296), 0.56),
        hex(0x1E2A66),
        hex(0x7C86C8),
        0.006,
    );
    let mut s = Site::new(
        house,
        crook(house, (0.0, 0.012), 0.0, 0.012, 0.25),
        grounds,
        moon,
    );
    let (stone, rose) = (p::PATH_STONE.mix(p::CLOUD, 0.3), p::WALL_ROSE);
    let slate = tiles(p::ROOF_SLATE.shade(0.85));
    let wing = Coat {
        wall: (rose, BRICKS),
        roof: (slate.color, TILES),
        chimney: (rose.shade(0.85), BRICKS),
        trim: p::TRIM_CREAM,
        lit: 0.45,
        ..Coat::default()
    };
    s.coat(
        "hall",
        Coat {
            wall: (stone, Material::Grit),
            door: p::WALL_NAVY,
            ..wing
        },
    );
    s.coat("west", wing);
    s.coat("east", wing);
    let (hall, west, east) = (s.wing("hall"), s.wing("west"), s.wing("east"));
    let cream = paint(p::TRIM_CREAM);
    for w in [&hall, &west, &east] {
        s.fit(w.eaves(0.5, slate, p::TRIM_CREAM));
        s.fit(w.corners(0.4, grit(p::TRIM_CREAM.shade(0.94)), false));
    }
    // Towers on the four outer corners of the front and on the hall.
    let roof = Surface::new(p::ROOF_PLUM, Material::Tiles);
    s.fit(west.turret(
        west.s,
        -west.c,
        1.35,
        Surface::new(rose, BRICKS),
        roof,
        p::TRIM_CREAM,
        true,
    ));
    s.fit(east.turret(
        east.s,
        east.c,
        1.35,
        Surface::new(rose, BRICKS),
        roof,
        p::TRIM_CREAM,
        true,
    ));
    s.fit(hall.turret(
        hall.s,
        -hall.c + 0.2,
        1.1,
        grit(stone),
        roof,
        p::TRIM_CREAM,
        true,
    ));
    s.fit(hall.turret(
        hall.s,
        hall.c - 0.2,
        1.1,
        grit(stone),
        roof,
        p::TRIM_CREAM,
        true,
    ));
    for w in [&hall, &west, &east] {
        for (side, bay) in [(1.0, 1), (1.0, 2), (-1.0, 1), (-1.0, 2)] {
            s.fit([w.dormer(
                side,
                w.bay(bay),
                0.2,
                cream,
                slate,
                p::WALL_NAVY,
                (bay == 1) == (side > 0.0),
            )]);
        }
    }
    // The porch: four columns' worth of trim that hangs on the wall, with a balcony on top.
    let y = 2.95;
    for c in [-1.5, 1.5] {
        let mut part = Shape::new()
            .slab(hall.at(hall.s + 0.75, y, c), v(3.0, 0.32, 1.6), cream)
            .slab(
                hall.at(hall.s + 1.5, y + 0.95, c),
                v(3.0, 0.12, 0.14),
                cream,
            );
        for x in 0..5 {
            part = part.turned(
                hall.at(hall.s + 1.5, y + 0.15, c - 1.2 + 0.6 * x as f32),
                &[(0.09, 0.0), (0.12, 0.25), (0.05, 0.5), (0.09, 0.76)],
                6,
                cream,
            );
        }
        for x in [-1.3, 1.3] {
            part = part.stick(
                hall.at(hall.s, y - 1.0, c + x),
                hall.at(hall.s + 1.2, y - 0.1, c + x),
                0.2,
                1.2,
                cream,
            );
        }
        s.fit([fitting(part.done(), hall.at(hall.s - 0.1, y + 0.2, c))]);
    }
    // The coat of arms: a mole hill and a crossed-out spade.
    let arms = hall.at(hall.s + 0.06, 5.9, 1.5);
    s.fit([fitting(
        Shape::new()
            .slab(arms, v(1.5, 1.7, 0.12), shiny(p::MONEY))
            .slab(
                arms + Vec3::Z * 0.06,
                v(1.24, 1.42, 0.1),
                paint(p::WALL_NAVY),
            )
            .stick(
                arms + v(0.0, 0.55, 0.13),
                arms + v(0.0, -0.1, 0.13),
                0.08,
                1.0,
                wood(p::WOOD_LIGHT),
            )
            .slab(
                arms + v(0.0, -0.3, 0.13),
                v(0.36, 0.46, 0.05),
                shiny(p::METAL),
            )
            .stick(
                arms + v(-0.5, -0.55, 0.17),
                arms + v(0.5, 0.55, 0.17),
                0.12,
                1.0,
                paint(p::DOOR_RED),
            )
            .done(),
        hall.at(hall.s - 0.1, 5.9, 1.5),
    )]);
    s.chimneys(cream, 3);
    let (red, blue, green) = (p::DOOR_RED, p::WALL_NAVY, p::HEDGE);
    s.rooms(
        "hall",
        &[
            (p::WALL_BUTTER.shade(0.9), PLAIN),
            (red.mix(p::PAPER, 0.15), PLAIN),
            (green.mix(p::PAPER, 0.25), PLAIN),
            (p::WALL_LILAC, PLAIN),
        ],
        vec![
            vec![counter(3.0, p::CLOUD), stove(), stove(), shelf(1.8, true)],
            vec![
                banquet(5.0),
                rug(6.4, 2.0, red),
                clock(),
                armour(),
                armour(),
                chandelier(),
            ],
            vec![
                armour(),
                picture(blue),
                armour(),
                picture(green),
                rug(3.6, 2.4, red),
                chandelier(),
            ],
            vec![
                shelf(1.8, false),
                shelf(1.8, false),
                lamp(p::MONEY),
                armchair(green),
                rug(3.4, 2.0, green),
            ],
            vec![
                piano(),
                sofa(2.4, red),
                armchair(red),
                picture(p::MONEY),
                rug(4.0, 2.4, blue),
                chandelier(),
            ],
            vec![
                four_poster(blue),
                wardrobe(p::WALL_ROSE),
                lamp(p::MONEY),
                clock(),
            ],
            vec![crates(), wardrobe(p::WOOD_LIGHT)],
            vec![
                picture(red),
                picture(blue),
                armour(),
                rug(4.0, 2.0, p::WALL_LILAC),
            ],
            vec![four_poster(red), bath(), toilet(), plant(1.2)],
            vec![barrel(), barrel()],
            vec![shelf(1.8, true), crates()],
            vec![washer(), sacks(p::ROOT)],
        ],
    );
    let papers = [
        (p::BLOSSOM.mix(p::PAPER, 0.35), PLAIN),
        (p::WALL_TEAL, PLAIN),
        (p::WALL_BUTTER, PLAIN),
    ];
    for id in ["west", "east"] {
        s.rooms(
            id,
            &papers,
            vec![
                vec![
                    sofa(2.2, blue),
                    lamp(p::MONEY),
                    plant(1.2),
                    rug(3.2, 2.2, blue),
                ],
                vec![table(1.4), picture(green), clock(), rug(3.2, 2.2, red)],
                vec![bath(), toilet(), washer(), wardrobe(p::CLOUD)],
                vec![
                    bed(1.6, green),
                    wardrobe(p::WALL_BUTTER),
                    lamp(p::BLOSSOM),
                    rug(2.8, 1.8, p::BLOSSOM),
                ],
                vec![bunk(red, blue), crates()],
                vec![
                    bed(1.6, p::WALL_LILAC),
                    wardrobe(p::WALL_ROSE),
                    plant(1.1),
                    rug(3.0, 2.0, p::WALL_LILAC),
                ],
            ],
        );
    }
    // The fountain and the hedges fill the places that the guards walk around.
    s.put(fountain(2.35), 0.0, 15.5, 0.0);
    for (from, to) in [(-24.0, -10.0), (10.0, 20.0f32)] {
        let n = ((to - from) / 2.5) as i32;
        for i in 0..n {
            let x = from + (to - from) * (i as f32 + 0.5) / n as f32;
            s.put(box_hedge(2.5, 1.7, 1.9, 80 + i as u32), x, -19.0, 0.0);
        }
    }
    for x in [-1.0f32, 1.0] {
        s.put(statue(), x * 6.6, 16.0, -x * 0.5);
        s.put(street_lamp(), x * 4.2, 21.6, 0.0);
        s.put(street_lamp(), x * 5.4, 9.9, 0.0);
        s.put(urn(), x * 3.4, 6.75, 0.0);
        s.put(bench(p::TRIM_CREAM), x * 5.2, 19.2, -x * 2.5);
    }
    s.home
}
