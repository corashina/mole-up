use wars_levels::Side::{East, North, South, West};

use std::f32::consts::FRAC_PI_2;

use super::*;

/// Cream stone under thatch, joined to a red barn under tin. Hay, a tractor and pumpkins in autumn.
pub fn farmhouse(house: &House) -> Home {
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
    let tin = tiles(p::METAL.mix(p::ROOF_BRICK, 0.25));
    s.patch(
        [2.65, 5.0],
        Coat {
            wall: (p::WALL_BARN, BOARDS),
            roof: (tin.color, tin.material),
            trim: p::TRIM_CREAM,
            door: p::WALL_BARN.shade(0.8),
            ..Coat::default()
        },
    );
    let thatch = Surface::new(p::HAY.shade(0.78), Material::Fur);
    s.coat(
        "house",
        Coat {
            wall: (p::TRIM_CREAM.mix(p::PATH_STONE, 0.45), Material::Stone),
            roof: (thatch.color, thatch.material),
            chimney: (p::PATH_STONE.shade(0.9), Material::Stone),
            trim: p::WOOD_DARK,
            door: p::HEDGE,
            shutters: Some(p::ROOF_BRICK),
            flowers: true,
            lit: 0.2,
            ..Coat::default()
        },
    );
    s.home.age = 0.7;
    let w = s.wing("house");
    let cream = grit(p::TRIM_CREAM);
    s.fit(w.eaves_part((-5.0, 2.4), 0.8, thatch, p::WOOD_DARK));
    s.fit(w.eaves_part((2.4, 5.0), 0.55, tin, p::TRIM_CREAM));
    let metal = paint(p::METAL.mix(p::ROOF_BRICK, 0.4));
    for cover in [
        Cover {
            to: 2.4,
            gutter: None,
            ..w.cover(0.8, thatch, metal)
        },
        Cover {
            from: 2.4,
            gutter: Some((metal, 4.9)),
            ..w.cover(0.55, tin, metal)
        },
    ] {
        s.roof(&w, cover);
    }
    s.fit(w.gable(
        -1.0,
        Surface::new(p::TRIM_CREAM.mix(p::PATH_STONE, 0.45), Material::Stone),
    ));
    s.fit(w.gable(1.0, boards(p::WALL_BARN)));
    s.fit(seam(2.4, p::TRIM_CREAM));
    let style = Style {
        wall: cream,
        roof: thatch,
        trim: p::WOOD_DARK,
    };
    s.fit([
        w.dormer(1.0, -3.7, 0.2, &style, true),
        w.dormer(1.0, -1.0, 0.2, &style, false),
        w.dormer(-1.0, -2.4, 0.2, &style, false),
    ]);
    for door in w.doors().into_iter().take(2) {
        s.fit([w.porch(door, 2.0, &style), w.lantern(door, -0.85)]);
    }
    s.fit(barn_front());
    s.fit([hay_hatch()]);
    s.chimneys(grit(p::PATH_STONE.shade(0.8)), 2);
    s.fit(railing(house, p::WOOD_LIGHT));
    let white = (p::PAPER, Material::Plaster);
    let plank = (p::WOOD_LIGHT.shade(1.05), BOARDS);
    let butter = (p::WALL_BUTTER.mix(p::PAPER, 0.45), PLAIN);
    s.dens(
        0.3,
        vec![
            ("house.s0.kitchen", butter, |d| {
                d.wall(West, 0.0, fireplace())
                    .wall(North, -1.3, stove())
                    .wall(West, 2.65, counter(1.5, p::HEDGE))
                    .wall(South, -2.5, barrel())
                    .stand(-2.5, 1.78, 0.0, table(1.5))
                    .ceiling(-2.5, 1.78, pendant(p::DOOR_RED))
            }),
            ("house.s0.scullery", white, |d| {
                d.wall(South, -1.05, counter(1.5, p::ROOF_BRICK))
                    .wall(South, -3.95, shelf(1.2, true))
                    .wall(North, -1.6, washer())
                    .wall(North, -3.2, sacks(p::ROOT))
                    .ceiling(-2.4, -2.4, pendant(p::CLOUD))
            }),
            ("house.s0.hall", white, |d| {
                d.wall(West, 0.95, clock())
                    .wall(West, -0.5, picture(p::HEDGE))
                    .stand(0.68, 0.0, FRAC_PI_2, rug(3.2, 0.75, p::ROOF_BRICK))
                    .ceiling(1.2, 2.7, pendant(p::MONEY))
            }),
            ("house.s0.stable", plank, |d| {
                d.wall(North, 3.65, manger())
                    .wall(South, 3.7, bales())
                    .wall(West, 1.55, picture(p::WALL_BUTTER))
                    .ceiling(3.6, 2.2, pendant(p::DOOR_RED))
            }),
            ("house.s0.store", plank, |d| {
                d.wall(South, 3.62, shelf(1.6, true))
                    .wall(East, -1.75, sacks(p::HAY).scale(0.85))
                    .wall(North, 3.95, barrel())
                    .ceiling(3.6, -2.2, pendant(p::MONEY))
            }),
            (
                "house.s1.bedroom",
                (p::WALL_CORAL.mix(p::PAPER, 0.5), PLAIN),
                |d| {
                    d.wall(North, -2.9, bed(1.7, p::ROOF_BRICK))
                        .wall(North, -0.88, wardrobe(p::HEDGE))
                        .wall(North, -1.72, nightstand(p::WOOD_LIGHT))
                        .wall(South, -2.5, armchair(p::HEDGE))
                        .stand(-2.4, 2.55, 0.0, rug(2.4, 0.9, p::WALL_BUTTER))
                        .ceiling(-2.4, 2.5, pendant(p::WALL_BUTTER))
                },
            ),
            (
                "house.s1.children",
                (p::WALL_MINT.mix(p::PAPER, 0.3), PLAIN),
                |d| {
                    d.wall(South, -3.1, bunk(p::DOOR_RED, p::WALL_SKY))
                        .wall(North, -2.5, toys())
                        .wall(South, -1.0, dresser(p::WALL_BUTTER))
                        .wall(West, -3.1, crates().scale(0.8))
                        .stand(-2.3, -2.4, 0.0, rug(2.2, 1.2, p::WALL_TEAL))
                        .ceiling(-2.3, -2.4, pendant(p::DOOR_RED))
                },
            ),
            ("house.s1.landing", white, |d| {
                d.wall(West, 0.0, picture(p::ROOF_BRICK))
                    .wall(West, -3.2, lamp(p::HEDGE))
                    .wall(West, 3.2, plant(0.7))
                    .ceiling(0.7, 2.5, pendant(p::MONEY))
            }),
            (
                "house.s1.bathroom",
                (p::WALL_SKY.mix(p::PAPER, 0.6), TILES),
                |d| {
                    d.wall(North, 3.6, bath())
                        .wall(East, 1.75, toilet())
                        .wall(East, 2.9, washstand())
                        .stand(3.4, 1.9, FRAC_PI_2, rug(1.3, 0.9, p::ROOF_BRICK))
                        .ceiling(3.5, 1.9, pendant(p::CLOUD))
                },
            ),
            ("house.s1.spinning", butter, |d| {
                d.stand(3.45, -1.95, -0.4, spinning_wheel())
                    .stand(3.5, -2.2, 0.0, rug(1.8, 1.4, p::HEDGE))
                    .wall(South, 4.1, armchair(p::ROOF_BRICK))
                    .wall(South, 3.05, shelf(0.8, false))
                    .ceiling(3.5, -1.8, pendant(p::ROOF_BRICK))
            }),
        ],
    );
    s.finish(|room| {
        let (trim, windows) = match room {
            "house.s0.kitchen" => (p::WOOD_DARK, Hanging::Curtains(p::DOOR_RED)),
            "house.s0.scullery" => (p::WOOD_DARK, Hanging::Blind(p::WALL_BUTTER)),
            "house.s1.bedroom" => (p::WOOD_DARK, Hanging::Curtains(p::HEDGE)),
            "house.s1.children" => (p::WOOD_DARK, Hanging::Curtains(p::WALL_BUTTER)),
            "house.s1.bathroom" => (p::WOOD_DARK, Hanging::Blind(p::ROOF_BRICK)),
            "house.s1.spinning" => (p::WOOD_DARK, Hanging::Curtains(p::ROOF_BRICK)),
            _ => (p::WOOD_DARK, Hanging::Nothing),
        };
        Finish {
            trim,
            windows,
            moulding: false,
            ..Finish::default()
        }
    });
    s.put(tractor(p::HEDGE), 8.8, 4.0, 0.5);
    s.put(hay_bale(), 7.0, -1.6, 0.4);
    s.put(hay_bale(), 7.4, -3.4, 1.3);
    s.put(wind_pump(), -10.4, -5.4, 0.4);
    s.put(pumpkins(), -7.6, 8.2, 0.2);
    s.put(pumpkins(), -9.4, 7.4, 1.4);
    s.put(scarecrow(), -8.8, 9.6, 0.2);
    s.put(milk_churns(), 2.45, 4.6, 0.0);
    s.home
}

/// Bales for a low place.
fn bales() -> Item {
    hay().scale(0.7)
}

/// Crossed white boards like on barn doors: beside the window, and beside the door in the east.
fn barn_front() -> Vec<Fitting> {
    let white = paint(p::TRIM_CREAM);
    // Middle, half width and half height of a leaf, and the way that it looks.
    let leaf = |at: Vec3, w: f32, h: f32, out: Vec3| {
        let along = out.cross(Vec3::Y).abs();
        let q = |x: f32, y: f32| at + along * (x * w) + Vec3::Y * (y * h) + out * 0.05;
        let mut s = Shape::new();
        for (a, b) in [
            (q(-1.0, -1.0), q(1.0, 1.0)),
            (q(1.0, -1.0), q(-1.0, 1.0)),
            (q(-1.05, -1.0), q(1.05, -1.0)),
            (q(-1.05, 1.0), q(1.05, 1.0)),
            (q(-1.0, -1.0), q(-1.0, 1.0)),
            (q(1.0, -1.0), q(1.0, 1.0)),
        ] {
            s = s.stick(a, b, 0.13, 1.0, white);
        }
        fitting(s.done(), at - out * 0.05)
    };
    let mut all = vec![
        leaf(v(5.0, 1.3, -1.9), 1.2, 1.0, Vec3::X),
        leaf(v(5.0, 1.3, 0.35), 0.8, 1.0, Vec3::X),
    ];
    for y in [1.6, 4.23] {
        for x in [2.76, 4.64] {
            all.push(leaf(v(x, y, 4.0), 0.2, 0.62, Vec3::Z));
        }
    }
    all
}

/// The hatch in the gable of the barn, with a beam, a rope and hay that wants out.
fn hay_hatch() -> Fitting {
    let white = paint(p::TRIM_CREAM);
    let at = v(5.0, 6.35, 0.0);
    let hay = cloth(p::HAY);
    let s = Shape::new()
        .slab(at, v(0.12, 1.35, 1.3), white)
        .slab(at + v(0.03, 0.0, 0.0), v(0.12, 1.1, 1.05), paint(p::INK))
        .stick(
            at + v(-0.2, 1.0, 0.0),
            at + v(1.0, 1.05, 0.0),
            0.16,
            1.0,
            wood(p::WOOD_DARK),
        )
        .stick(
            at + v(0.85, 1.0, 0.0),
            at + v(0.85, -0.2, 0.0),
            0.04,
            1.0,
            cloth(p::ROOT),
        )
        .blob(at + v(0.1, -0.35, 0.05), v(0.24, 0.24, 0.45), hay)
        .on(at + v(0.85, -0.65, 0.0), v(0.5, 0.42, 0.7), hay)
        .on(
            at + v(0.85, -0.66, 0.0),
            v(0.51, 0.44, 0.06),
            cloth(p::DOOR_RED),
        );
    fitting(s.done(), v(4.85, 6.9, 0.1))
}
