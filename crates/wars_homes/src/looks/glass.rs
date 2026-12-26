use wars_levels::Side::{East, North, South, West};

use std::f32::consts::{FRAC_PI_2, PI};

use super::*;

/// White and glass around a long pool in the last violet light.
pub fn glass_villa(house: &House) -> Home {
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
            hoods: false,
            ..Coat::default()
        },
    );
    // Spotless.
    s.home.age = 0.05;
    let w = s.wing("villa");
    let white = paint(p::WALL_WHITE);
    s.fit(w.parapet(0.42, 0.7, white));
    s.fit(slabs(white));
    s.fit(slats());
    s.fit(roof_boxes(w.top + w.block.roof.height));
    s.fit(railing(house, p::METAL_DARK));
    let snow = (p::WALL_WHITE, Material::Plaster);
    let teal = (p::WALL_TEAL.mix(p::CLOUD, 0.35), Material::Plaster);
    let coral = (p::WALL_CORAL.mix(p::CLOUD, 0.35), Material::Plaster);
    s.dens(
        0.2,
        vec![
            ("villa.s0.gym", teal, |d| {
                d.wall(North, -3.75, weights(p::WALL_CORAL))
                    .ceiling(-4.2, 2.55, punchbag(p::DOOR_RED))
                    .wall(West, 1.6, picture(p::WALL_BUTTER))
                    .stand(-3.7, 2.1, FRAC_PI_2, rug(1.3, 1.0, p::WALL_BUTTER))
                    .ceiling(-3.3, 1.7, pendant(p::CLOUD))
            }),
            (
                "villa.s0.spa",
                (p::WALL_MINT.mix(p::CLOUD, 0.7), TILES),
                |d| {
                    d.stand(-3.85, -1.0, 0.0, hot_tub(p::WALL_CORAL).scale(0.95))
                        .wall(West, -3.1, plant(0.7))
                        .wall(East, -1.2, picture(p::WALL_TEAL))
                        .stand(-3.4, -2.7, 0.0, rug(1.0, 0.7, p::WALL_CORAL))
                        .ceiling(-3.7, -1.9, pendant(p::WALL_TEAL))
                },
            ),
            ("villa.s0.hall", snow, |d| {
                d.wall(East, -1.35, picture(p::WALL_CORAL))
                    .wall(East, 0.35, picture(p::WALL_NAVY))
                    .wall(East, -0.5, lamp(p::CLOUD))
                    .stand(-0.95, 0.0, FRAC_PI_2, rug(3.4, 0.8, p::WALL_CORAL))
                    .ceiling(-1.3, 2.7, pendant(p::WALL_CORAL))
            }),
            ("villa.s0.living", snow, |d| {
                d.stand(4.1, 1.6, -FRAC_PI_2, lounge(p::WALL_TEAL))
                    .wall(North, 0.95, television())
                    .wall(North, 4.15, plant(1.7))
                    .wall(South, 0.55, plant(1.4))
                    .stand(2.5, 1.35, FRAC_PI_2, rug(2.6, 2.0, p::WALL_BUTTER))
                    .ceiling(1.6, 1.35, pendant(p::WALL_CORAL))
                    .ceiling(3.0, 1.35, pendant(p::WALL_CORAL))
            }),
            ("villa.s0.kitchen", coral, |d| {
                d.wall(South, 0.9, counter(1.5, p::METAL_DARK))
                    .wall(South, 3.85, counter(1.5, p::CLOUD))
                    .wall(North, 0.45, fridge(p::METAL))
                    .wall(North, 4.0, stove())
                    .stand(3.0, -2.7, 0.0, table(1.1).scale(0.9))
                    .ceiling(2.35, -2.6, pendant(p::CLOUD))
            }),
            ("villa.s1.dressing", coral, |d| {
                d.wall(North, -3.72, clothes_rail())
                    .wall(West, 1.6, wardrobe(p::METAL_DARK))
                    .wall(South, -4.52, lamp(p::CLOUD))
                    .wall(South, -3.5, crates().scale(0.75))
                    .stand(-3.4, 1.9, FRAC_PI_2, rug(1.7, 1.1, p::WALL_TEAL))
                    .ceiling(-3.6, 1.9, pendant(p::WALL_CORAL))
            }),
            (
                "villa.s1.bathroom",
                (p::WALL_TEAL.mix(p::CLOUD, 0.5), TILES),
                |d| {
                    d.wall(West, -2.4, bath())
                        .wall(South, -4.25, washstand())
                        .wall(South, -3.2, toilet())
                        .stand(-3.3, -2.0, FRAC_PI_2, rug(1.2, 0.8, p::CLOUD))
                        .ceiling(-3.5, -2.0, pendant(p::CLOUD))
                },
            ),
            ("villa.s1.landing", snow, |d| {
                d.wall(East, 0.0, picture(p::WALL_BUTTER))
                    .wall(East, -3.3, lamp(p::WALL_CORAL))
                    .wall(East, 3.3, plant(0.7))
                    .ceiling(-0.9, 2.6, pendant(p::METAL_DARK))
            }),
            ("villa.s1.bedroom", snow, |d| {
                d.wall(North, 2.7, bed(1.8, p::WALL_NAVY))
                    .wall(West, 0.8, wardrobe(p::METAL_DARK))
                    .wall(North, 1.45, nightstand(p::CLOUD))
                    .wall(North, 3.95, nightstand(p::CLOUD))
                    .wall(East, 2.9, armchair(p::WALL_CORAL))
                    .wall(South, 0.6, plant(1.3))
                    .stand(2.7, 2.7, 0.0, rug(2.6, 1.3, p::WALL_CORAL))
                    .ceiling(2.6, 2.4, pendant(p::WALL_CORAL))
            }),
            ("villa.s1.studio", teal, |d| {
                d.stand(3.9, -2.95, -0.5, easel(p::WALL_CORAL))
                    .wall(South, 1.1, shelf(1.4, false))
                    .wall(South, 3.1, desk(p::CLOUD))
                    .wall(North, 0.5, lamp(p::WALL_BUTTER))
                    .wall(South, 4.3, plant(0.7))
                    .wall(North, 2.4, crates())
                    .ceiling(2.4, -2.2, pendant(p::MONEY))
            }),
        ],
    );
    s.finish(|room| {
        let windows = match room {
            "villa.s0.gym" | "villa.s0.kitchen" => Hanging::Blind(p::CLOUD),
            "villa.s0.spa" | "villa.s1.bathroom" => Hanging::Blind(p::WALL_CORAL),
            "villa.s1.studio" | "villa.s1.dressing" => Hanging::Blind(p::WALL_BUTTER),
            _ => Hanging::Nothing,
        };
        Finish {
            trim: p::METAL_DARK,
            moulding: false,
            windows,
            ..Finish::default()
        }
    });
    // A long pool beside the house, with loungers along it.
    for i in 0..3 {
        for k in [-1.0f32, 1.0] {
            s.put(
                water([2.0, 2.6], [k, i as f32 - 1.0], false),
                8.6 + k,
                0.4 + 2.6 * i as f32,
                0.0,
            );
        }
    }
    s.put(lounger(p::WALL_CORAL), 7.6, 8.6, PI);
    s.put(lounger(p::WALL_BUTTER), 8.8, 8.6, PI);
    s.put(parasol(p::WALL_CORAL), 10.1, 9.4, 0.0);
    s.put(sculpture(), -8.2, 3.6, 0.5);
    for (x, z) in [
        (-2.6, 5.2),
        (0.6, 5.2),
        (-7.2, 8.6),
        (6.6, 10.8),
        (-10.6, 0.4),
    ] {
        s.put(globe(), x, z, 0.0);
    }
    s.home
}

/// Flat slabs that stick out: over the door, and between the two floors of glass.
fn slabs(white: Surface) -> Vec<Fitting> {
    let y = 2.72;
    let mut all = Vec::new();
    for (a, b, far) in [(-3.0, -0.2, 1.7), (-0.2, 2.5, 1.0), (2.5, 5.9, 1.0)] {
        let (x, w) = ((a + b) * 0.5, b - a);
        let mut s = Shape::new().slab(v(x, y, 3.98 + far * 0.5), v(w, 0.2, far), white);
        if a < -1.0 {
            s = s
                .slab(
                    v(-1.0, y - 0.12, 4.9),
                    v(0.5, 0.05, 0.5),
                    glow(p::WINDOW_GLOW),
                )
                .slab(
                    v(-2.85, y * 0.5, 5.4),
                    v(0.12, y, 0.5),
                    paint(p::METAL_DARK),
                );
        }
        all.push(fitting(s.done(), v(x, y, 3.95)));
    }
    for z in [1.9, -0.45] {
        let s = Shape::new().slab(v(5.44, y, z + 0.17), v(0.92, 0.2, 2.36), white);
        all.push(fitting(s.done(), v(4.95, y, z)));
    }
    all
}

/// Upright wooden slats on both sides of the windows in the west.
fn slats() -> Vec<Fitting> {
    let mut all = Vec::new();
    for storey in 0..2 {
        for (from, to) in [(-4.98, -4.52), (-3.08, -2.62), (-0.7, -0.24)] {
            // The front door has no room for them.
            if storey == 0 && from > -1.0 {
                continue;
            }
            let mut s = Shape::new();
            let y = 1.45 + 2.7 * storey as f32;
            for i in 0..3 {
                let x: f32 = from + (to - from) * (i as f32 + 0.5) / 3.0;
                s = s.slab(
                    v(x, y, 4.06),
                    v(0.1, 2.36, 0.12),
                    Surface::wood(p::WOOD_LIGHT, Grain::Y),
                );
            }
            all.push(fitting(s.done(), v((from + to) * 0.5, y, 3.9)));
        }
    }
    all
}

/// Solar panels and the box for the cold air.
fn roof_boxes(y: f32) -> Vec<Fitting> {
    let mut all = Vec::new();
    let at = v(2.8, y, -1.4);
    let cooler = Shape::new()
        .on(at, v(1.5, 0.75, 1.1), shiny(p::METAL))
        .slab(
            at + v(0.0, 0.42, 0.56),
            v(1.2, 0.36, 0.05),
            paint(p::METAL_DARK),
        );
    all.push(fitting(cooler.done(), at - Vec3::Y * 0.1));
    for i in 0..4 {
        let at = v(-3.9 + 1.45 * i as f32, y, 1.6);
        let q = [
            (-0.65, 0.25, 0.6),
            (0.65, 0.25, 0.6),
            (0.65, 1.15, -0.5),
            (-0.65, 1.15, -0.5),
        ]
        .map(|(a, b, c)| at + v(a, b, c));
        let s = Shape::new().sheet(q, shiny(p::WALL_NAVY.shade(0.7))).stick(
            at + v(0.0, 0.0, -0.45),
            at + v(0.0, 1.12, -0.45),
            0.08,
            1.0,
            shiny(p::METAL),
        );
        all.push(fitting(s.done(), at - Vec3::Y * 0.1));
    }
    all
}
