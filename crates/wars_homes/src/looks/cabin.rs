use wars_levels::Side::{East, North, South, West};

use std::f32::consts::{FRAC_PI_2, PI};

use super::*;

/// Honey logs under a mossy roof, among tall pines late in the afternoon.
pub fn holiday_cabin(house: &House) -> Home {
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
        crook(house, (-0.035, 0.012), -0.014, 0.02, 0.24),
        grounds,
        gold,
    );
    let log = p::WALL_HONEY.shade(0.85);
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
    s.home.age = 0.6;
    let w = s.wing("cabin");
    let moss = tiles(p::ROOF_MOSS);
    let style = Style {
        wall: wood(log),
        roof: moss,
        trim: p::WOOD_DARK,
    };
    s.fit(w.eaves(0.75, moss, p::WOOD_DARK));
    s.roof(
        &w,
        Cover {
            gutter: Some((paint(p::PIPE_COPPER.shade(0.85)), w.c - 0.45)),
            ..w.cover(0.75, moss, moss)
        },
    );
    for end in [1.0, -1.0] {
        s.fit(w.gable(end, boards(p::WALL_HONEY.shade(0.92))));
    }
    s.fit(w.gable_timbers(p::WOOD_DARK));
    for door in w.doors() {
        s.fit([w.porch(door, 1.9, &style), w.lantern(door, -0.85)]);
    }
    // Log ends that cross at the corners.
    for (i, k) in [(1.0f32, 1.0f32), (1.0, -1.0), (-1.0, 1.0), (-1.0, -1.0)] {
        for storey in 0..2 {
            let low = 0.38 + 2.7 * storey as f32;
            let mut logs = Shape::new();
            for j in 0..6 {
                let y = low + j as f32 * 0.42;
                let (x, z) = (i * 5.0, k * 4.0);
                let (a, b) = if j % 2 == 0 {
                    (
                        v(x - i * 0.08, y, z - k * 0.1),
                        v(x - i * 0.08, y, z + k * 0.34),
                    )
                } else {
                    (
                        v(x - i * 0.1, y, z - k * 0.08),
                        v(x + i * 0.34, y, z - k * 0.08),
                    )
                };
                logs = logs.stick(
                    a,
                    b,
                    0.32,
                    1.0,
                    wood(log.shade(0.94 + 0.04 * (j % 4) as f32)),
                );
            }
            s.fit([fitting(logs.done(), v(i * 4.95, low + 1.0, k * 3.95))]);
        }
    }
    s.fit([antlers(), paddles(v(1.0, 1.55, 4.0)), stovepipe(&w)]);
    s.fit(railing(house, p::WOOD_LIGHT));
    let honey = (p::WALL_HONEY.shade(1.12), BOARDS);
    let butter = (p::WALL_BUTTER.mix(p::PAPER, 0.35), BOARDS);
    s.dens(
        0.1,
        vec![
            ("cabin.s0.living", honey, |d| {
                d.wall(North, -1.55, fireplace())
                    .wall(West, 1.95, sofa(1.8, p::DOOR_RED))
                    .wall(South, -3.15, armchair(p::HEDGE))
                    .wall(North, -4.25, lamp(p::WALL_BUTTER))
                    .stand(-2.6, 2.1, 0.0, rug(2.4, 1.6, p::DOOR_RED))
                    .stand(-3.1, 2.1, FRAC_PI_2, coffee_table(p::WALL_NAVY))
                    .ceiling(-2.2, 2.0, pendant(p::MONEY))
            }),
            ("cabin.s0.kitchen", butter, |d| {
                d.wall(South, -1.78, counter(1.2, p::HEDGE))
                    .wall(North, -1.6, stove())
                    .wall(North, -4.4, fridge(p::DOOR_RED))
                    .wall(South, -4.32, shelf(0.9, true))
                    .stand(-3.6, -2.15, 0.0, table(1.1).scale(0.95))
                    .ceiling(-3.3, -2.1, pendant(p::DOOR_RED))
            }),
            ("cabin.s0.lobby", honey, |d| {
                d.wall(North, 1.03, clock())
                    .wall(West, -0.78, picture(p::HEDGE))
                    .wall(East, -0.62, plant(0.9))
                    .stand(0.2, -2.0, FRAC_PI_2, rug(2.2, 1.1, p::HEDGE))
                    .ceiling(0.2, -2.0, pendant(p::MONEY))
            }),
            ("cabin.s0.tackle", honey, |d| {
                d.wall(West, 2.4, workbench(1.7))
                    .wall(North, 2.05, rods())
                    .wall(East, 2.0, crates())
                    .wall(South, 4.45, barrel())
                    .stand(3.2, 2.0, FRAC_PI_2, rug(1.9, 1.2, p::WALL_NAVY))
                    .ceiling(3.1, 2.0, pendant(p::WALL_TEAL))
            }),
            (
                "cabin.s0.washroom",
                (p::WALL_MINT.mix(p::PAPER, 0.3), BOARDS),
                |d| {
                    d.wall(North, 3.2, bath())
                        .wall(East, -2.3, toilet())
                        .wall(West, -3.3, washer())
                        .wall(West, -0.75, washstand())
                        .stand(3.1, -1.9, 0.0, rug(1.4, 0.9, p::WALL_CORAL))
                        .ceiling(3.1, -2.0, pendant(p::CLOUD))
                },
            ),
            ("cabin.s1.loft", butter, |d| {
                d.wall(North, -3.1, hammock(p::DOOR_RED))
                    .wall(West, 1.95, armchair(p::WALL_NAVY))
                    .wall(South, -4.35, shelf(0.9, false))
                    .wall(South, -1.6, plant(0.9))
                    .stand(-2.9, 2.1, 0.0, rug(2.0, 1.4, p::HEDGE))
                    .ceiling(-3.0, 2.0, pendant(p::DOOR_RED))
            }),
            (
                "cabin.s1.bathroom",
                (p::WALL_SKY.mix(p::PAPER, 0.35), BOARDS),
                |d| {
                    d.wall(South, -3.6, bath())
                        .wall(West, -2.2, toilet())
                        .wall(North, -1.62, washstand())
                        .stand(-3.0, -2.0, 0.0, rug(1.4, 0.9, p::HEDGE))
                        .ceiling(-3.0, -2.0, pendant(p::CLOUD))
                },
            ),
            ("cabin.s1.landing", honey, |d| {
                d.wall(West, 0.3, picture(p::DOOR_RED))
                    .wall(West, -3.3, lamp(p::HEDGE))
                    .wall(East, -0.95, nightstand(p::HEDGE))
                    .wall(West, 3.35, plant(0.7))
                    .ceiling(-0.2, -1.9, pendant(p::MONEY))
            }),
            ("cabin.s1.bunks", butter, |d| {
                d.wall(East, 1.7, bunk(p::DOOR_RED, p::WALL_NAVY))
                    .wall(West, 1.0, dresser(p::HEDGE))
                    .wall(South, 3.2, toys())
                    .wall(West, 2.6, shelf(1.1, false))
                    .stand(2.7, 2.2, FRAC_PI_2, rug(1.8, 1.2, p::WALL_BUTTER))
                    .ceiling(2.6, 2.0, pendant(p::WALL_NAVY))
            }),
            ("cabin.s1.bedroom", honey, |d| {
                d.wall(North, 3.3, bed(1.5, p::HEDGE).scale(0.94))
                    .wall(West, -0.67, wardrobe(p::HEDGE))
                    .wall(North, 2.1, nightstand(p::DOOR_RED))
                    .wall(North, 4.42, nightstand(p::DOOR_RED))
                    .wall(South, 4.32, plant(0.8))
                    .stand(3.1, -1.1, 0.0, rug(2.0, 1.1, p::DOOR_RED))
                    .ceiling(3.1, -1.9, pendant(p::WALL_BUTTER))
            }),
        ],
    );
    s.finish(|room| {
        let windows = match room {
            "cabin.s0.living" | "cabin.s1.bedroom" => Hanging::Curtains(p::DOOR_RED),
            "cabin.s0.kitchen" => Hanging::Curtains(p::HEDGE),
            "cabin.s1.bunks" => Hanging::Curtains(p::WALL_NAVY),
            "cabin.s0.washroom" | "cabin.s1.bathroom" => Hanging::Blind(p::WALL_CORAL),
            "cabin.s1.loft" => Hanging::Blind(p::HEDGE),
            _ => Hanging::Nothing,
        };
        Finish {
            trim: p::WOOD_DARK,
            windows,
            ..Finish::default()
        }
    });
    s.put(canoe(3.4, p::DOOR_RED), 9.0, 0.6, 1.4);
    s.put(campfire(), 8.2, 4.6, 0.4);
    s.put(logs(), 6.3, -2.2, FRAC_PI_2);
    s.put(picnic_table(), -8.4, 2.2, 1.3);
    s.put(logs(), -6.4, -2.0, -FRAC_PI_2 + PI);
    s.home
}

/// Antlers in the gable: twigs, nobody was hurt for them.
fn antlers() -> Fitting {
    let twig = wood(p::ROOT);
    let at = v(0.55, 6.15, 4.08);
    let mut s = Shape::new().slab(at, v(0.36, 0.42, 0.08), wood(p::WOOD_DARK));
    for x in [-1.0, 1.0] {
        let q = |a: f32, b: f32, c: f32| at + v(a * x, b, c);
        s = s
            .stick(q(0.05, 0.05, 0.05), q(0.5, 0.3, 0.18), 0.08, 0.7, twig)
            .stick(q(0.5, 0.3, 0.18), q(0.56, 0.75, 0.16), 0.06, 0.4, twig)
            .stick(q(0.26, 0.18, 0.1), q(0.26, 0.55, 0.16), 0.06, 0.4, twig);
    }
    fitting(s.done(), at - Vec3::Z * 0.13)
}

/// Crossed paddles on the wall.
fn paddles(at: Vec3) -> Fitting {
    let mut s = Shape::new();
    for x in [-1.0f32, 1.0] {
        let (low, high) = (v(-0.5 * x, -0.75, 0.07), v(0.46 * x, 0.75, 0.07 + 0.03 * x));
        s = s.stick(low, high, 0.075, 1.0, wood(p::WOOD_LIGHT)).stick(
            low.lerp(high, 0.02),
            low.lerp(high, 0.34),
            0.22,
            0.8,
            paint(p::DOOR_RED),
        );
    }
    fitting(s.shift(at).done(), at - Vec3::Z * 0.05)
}

/// A crooked tin pipe on the roof, for the stove in the kitchen.
fn stovepipe(w: &Wing) -> Fitting {
    let tin = shiny(p::METAL_DARK);
    let foot = w.at(-2.0, w.top + 1.7, -2.2);
    let s = Shape::new()
        .turned(foot, &[(0.24, 0.0), (0.2, 0.3), (0.17, 0.32)], 8, tin)
        .pipe(
            &[
                (foot, 0.17),
                (foot + v(0.0, 1.0, 0.0), 0.17),
                (foot + v(0.12, 1.3, 0.0), 0.17),
                (foot + v(0.1, 1.9, 0.0), 0.17),
            ],
            8,
            tin,
        )
        .turned(
            foot + v(0.1, 1.95, 0.0),
            &[(0.17, -0.05), (0.32, 0.0), (0.05, 0.24), (0.0, 0.24)],
            8,
            tin,
        );
    fitting(s.done(), foot + v(0.0, 0.2, 0.0))
}
