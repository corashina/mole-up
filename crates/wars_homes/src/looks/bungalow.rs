use wars_levels::Side::{East, North, South, West};

use std::f32::consts::{FRAC_PI_2, TAU};

use super::*;

/// Mint walls, a coral roof and a pink flamingo in the heat of noon.
pub fn bungalow(house: &House) -> Home {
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
    // White boards around the garage. The wall beside it keeps the mint of the hall.
    s.patch(
        [1.9, 5.0],
        Coat {
            wall: (p::CLOUD, BOARDS),
            roof: (coral, TILES),
            trim: p::WALL_CORAL,
            door: p::WALL_BUTTER,
            ..Coat::default()
        },
    );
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
    s.home.age = 0.3;
    let w = s.wing("main");
    s.fit(w.eaves(0.9, tiles(coral), p::CLOUD));
    s.roof(&w, w.cover(0.9, tiles(coral), paint(p::CLOUD.shade(0.92))));
    s.fit(w.gable(1.0, boards(p::CLOUD)));
    s.fit(w.gable(-1.0, paint(p::WALL_MINT)));
    s.fit(seam(1.6, p::WALL_CORAL));
    s.fit(canopy());
    s.fit(garage_gate());
    s.fit([star(v(3.3, 3.02, 4.16)), aerial(&w)]);
    let back = w.doors()[1];
    s.fit([w.lantern(w.doors()[0], -0.85), w.lantern(back, 0.8)]);
    s.fit([w.porch(
        back,
        1.8,
        &Style {
            wall: paint(p::CLOUD),
            roof: paint(p::WALL_CORAL),
            trim: p::CLOUD,
        },
    )]);
    s.fit(railing(house, p::CLOUD));
    let garage = (p::CONCRETE.mix(p::CLOUD, 0.45), Material::Bricks);
    s.dens(
        0.2,
        vec![
            (
                "main.s0.lounge",
                (p::WALL_CORAL.mix(p::CLOUD, 0.5), PLAIN),
                |d| {
                    d.wall(North, -1.62, television())
                        .wall(South, -2.76, sofa(1.8, p::WALL_BUTTER))
                        .wall(West, 1.35, armchair(p::WALL_TEAL))
                        .wall(North, -4.4, lamp(p::BLOSSOM))
                        .stand(-2.8, 1.8, 0.0, rug(2.2, 1.7, p::WALL_TEAL))
                        .stand(-2.8, 2.05, 0.0, coffee_table(p::CLOUD))
                        .ceiling(-2.8, 1.8, pendant(p::WALL_TEAL))
                },
            ),
            (
                "main.s0.kitchen",
                (p::WALL_BUTTER.mix(p::CLOUD, 0.35), PLAIN),
                |d| {
                    d.wall(South, -1.7, counter(1.4, p::WALL_CORAL))
                        .wall(South, -4.2, stove())
                        .wall(North, -4.35, fridge(p::WALL_MINT))
                        .wall(North, -1.5, shelf(0.9, true))
                        .stand(-3.6, -2.0, 0.0, table(1.1).scale(0.95))
                        .ceiling(-3.4, -2.2, pendant(p::DOOR_RED))
                },
            ),
            (
                "main.s0.hall",
                (p::WALL_MINT.mix(p::CLOUD, 0.4), PLAIN),
                |d| {
                    d.wall(West, 1.5, clock())
                        .wall(West, -0.3, picture(p::WALL_CORAL))
                        .stand(-0.1, 0.1, FRAC_PI_2, rug(3.4, 0.9, p::WALL_CORAL))
                        .ceiling(0.3, 2.7, pendant(p::WALL_BUTTER))
                },
            ),
            ("main.s0.garage", garage, |d| {
                d.stand(3.6, 0.75, 0.0, car(p::WALL_SKY))
                    .wall(West, 0.2, workbench(1.6))
                    .wall(North, 4.05, shelf(1.2, true))
                    .wall(South, 4.38, barrel())
                    .ceiling(3.2, 2.0, pendant(p::MONEY))
            }),
            ("main.s0.laundry", garage, |d| {
                d.wall(North, 2.95, washer().scale(0.95))
                    .wall(North, 3.68, washer().scale(0.95))
                    .wall(East, -3.05, shelf(1.2, true))
                    .wall(South, 2.75, clothes_rail())
                    .wall(South, 4.25, barrel())
                    .ceiling(3.1, -2.5, pendant(p::CLOUD))
            }),
            (
                "main.s1.bedroom",
                (p::BLOSSOM.mix(p::CLOUD, 0.5), PLAIN),
                |d| {
                    d.wall(North, -3.55, bed(1.6, p::WALL_CORAL))
                        .wall(North, -1.55, wardrobe(p::CLOUD))
                        .wall(North, -2.4, nightstand(p::WALL_TEAL))
                        .wall(South, -2.85, armchair(p::BLOSSOM))
                        .wall(East, 1.0, dresser(p::WALL_TEAL))
                        .stand(-3.0, 2.2, 0.0, rug(2.2, 1.3, p::WALL_BUTTER))
                        .ceiling(-2.9, 1.9, pendant(p::WALL_CORAL))
                },
            ),
            (
                "main.s1.bathroom",
                (p::WALL_MINT.mix(p::CLOUD, 0.55), TILES),
                |d| {
                    d.wall(North, -2.9, bath())
                        .wall(West, -1.9, toilet())
                        .wall(South, -2.4, washstand())
                        .stand(-2.9, -2.3, 0.0, rug(1.4, 0.8, p::BLOSSOM))
                        .ceiling(-2.9, -2.3, pendant(p::CLOUD))
                },
            ),
            (
                "main.s1.landing",
                (p::WALL_MINT.mix(p::CLOUD, 0.4), PLAIN),
                |d| {
                    d.wall(West, 0.1, picture(p::WALL_TEAL))
                        .wall(West, -1.0, lamp(p::WALL_CORAL))
                        .wall(West, 3.35, plant(0.7))
                        .ceiling(0.0, 2.6, pendant(p::WALL_CORAL))
                },
            ),
            (
                "main.s1.children",
                (p::WALL_SKY.mix(p::CLOUD, 0.35), PLAIN),
                |d| {
                    d.wall(North, 3.0, bunk(p::WALL_CORAL, p::WALL_BUTTER))
                        .wall(East, 3.22, dresser(p::WALL_MINT))
                        .wall(South, 3.3, toys())
                        .stand(3.1, 2.4, 0.0, rug(1.8, 1.2, p::WALL_CORAL))
                        .ceiling(3.1, 2.4, pendant(p::MONEY))
                },
            ),
            (
                "main.s1.hobby",
                (p::WALL_BUTTER.mix(p::CLOUD, 0.35), PLAIN),
                |d| {
                    d.stand(3.3, -2.2, 0.0, railway())
                        .stand(3.3, -2.2, 0.0, rug(2.4, 1.8, p::WALL_NAVY))
                        .wall(South, 2.5, shelf(1.4, false))
                        .wall(South, 4.0, crates())
                        .wall(West, -1.0, picture(p::WALL_SKY))
                        .ceiling(3.3, -2.2, pendant(p::WALL_NAVY))
                },
            ),
        ],
    );
    s.finish(|room| {
        let (trim, windows) = match room {
            "main.s0.lounge" => (p::CLOUD, Hanging::Curtains(p::WALL_TEAL)),
            "main.s1.bedroom" => (p::CLOUD, Hanging::Curtains(p::WALL_CORAL)),
            "main.s0.kitchen" => (p::CLOUD, Hanging::Blind(p::WALL_TEAL)),
            "main.s1.bathroom" => (p::CLOUD, Hanging::Blind(p::BLOSSOM)),
            "main.s1.children" | "main.s1.hobby" => (p::CLOUD, Hanging::Blind(p::MONEY)),
            "main.s0.garage" | "main.s0.laundry" => (p::METAL_DARK, Hanging::Nothing),
            _ => (p::CLOUD, Hanging::Nothing),
        };
        Finish {
            trim,
            windows,
            moulding: trim == p::CLOUD,
            ..Finish::default()
        }
    });
    for (x, z, yaw) in [(-8.4, 8.0, 0.4), (-7.3, 9.0, -0.5), (-9.2, 9.3, 1.4)] {
        s.put(flamingo(), x, z, yaw);
    }
    s.put(paddling_pool(), -8.8, 3.4, 0.0);
    s.put(barbecue(), 9.6, 3.6, -0.8);
    s.put(parasol(p::WALL_CORAL), 8.6, 7.2, 0.0);
    s.put(deck_chair(p::WALL_TEAL), 9.4, 9.4, 0.3);
    s.put(deck_chair(p::WALL_BUTTER), 7.8, 9.5, -0.3);
    s.put(driveway(2.9, 1.7), 3.3, 5.05, 0.0);
    s.home
}

/// A thin roof on slanted posts along the front, as low houses at the sea have it.
fn canopy() -> Vec<Fitting> {
    let (coral, white) = (paint(p::WALL_CORAL), paint(p::CLOUD));
    let edges = [-5.3, -3.0, -0.75, 1.5];
    let part = |i: usize| {
        let (a, b) = (edges[i], edges[i + 1]);
        let (x, w) = ((a + b) * 0.5, b - a);
        let mut s = Shape::new()
            .slab(v(x, 2.62, 4.62), v(w, 0.08, 1.3), white)
            .slab(v(x, 2.64, 5.29), v(w, 0.2, 0.08), coral);
        for (foot, top) in [(a + 0.25, a + 0.1), (a + 0.25, a + 0.75)] {
            s = s.stick(
                v(foot, 0.0, 5.1),
                v(top, 2.6, 5.1),
                0.09,
                0.8,
                shiny(p::METAL_DARK),
            );
        }
        fitting(s.done(), v(x + 0.3, 2.6, 3.95))
    };
    (0..3).map(part).collect()
}

/// Ribbed leaves on both sides of the small door, so that all of it reads as one garage gate.
fn garage_gate() -> Vec<Fitting> {
    let mut all = Vec::new();
    for (x, w) in [(2.27, 0.8), (4.33, 0.8)] {
        let mut s = Shape::new();
        for i in 0..6 {
            let tone = p::WALL_BUTTER.shade(if i % 2 == 0 { 1.0 } else { 0.9 });
            let out = if i % 2 == 0 { 0.08 } else { 0.05 };
            s = s.slab(
                v(x, 0.4 + 0.36 * i as f32, 4.0),
                v(w, 0.35, out * 2.0),
                paint(tone),
            );
        }
        all.push(fitting(s.done(), v(x, 1.3, 3.95)));
    }
    let coral = paint(p::WALL_CORAL);
    let frame = Shape::new()
        .slab(v(3.3, 2.46, 4.04), v(3.1, 0.2, 0.2), coral)
        .slab(v(1.8, 1.3, 4.04), v(0.14, 2.2, 0.18), coral)
        .slab(v(4.8, 1.3, 4.04), v(0.14, 2.2, 0.18), coral);
    all.push(fitting(frame.done(), v(3.3, 2.5, 3.95)));
    all
}

/// Five points of brass on the wall over the garage.
fn star(at: Vec3) -> Fitting {
    let mut s = Shape::new();
    for i in 0..5 {
        let a = i as f32 * TAU / 5.0 + FRAC_PI_2;
        let tip = v(a.cos() * 0.6, a.sin() * 0.6, 0.0);
        s = s.stick(Vec3::ZERO, tip, 0.26, 0.05, shiny(p::MONEY));
    }
    fitting(s.shift(at).done(), at - Vec3::Z * 0.2)
}

fn aerial(w: &Wing) -> Fitting {
    let foot = w.at(0.0, w.top + w.block.roof.height, -2.6);
    let tin = shiny(p::METAL_DARK);
    let mut s = Shape::new().stick(foot, foot + v(0.1, 1.7, 0.0), 0.06, 1.0, tin);
    for (y, l) in [(1.0, 0.6), (1.3, 0.5), (1.6, 0.35)] {
        s = s.stick(
            foot + v(-l, y, 0.0),
            foot + v(l, y + 0.05, 0.0),
            0.05,
            1.0,
            tin,
        );
    }
    fitting(s.done(), foot)
}
