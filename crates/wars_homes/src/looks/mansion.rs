use wars_levels::Side::{East, North, South, West};

use std::f32::consts::FRAC_PI_2;

use super::*;

/// Stone and rose brick with round towers, a fountain and clipped hedges by moonlight.
pub fn grand_mansion(house: &House) -> Home {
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
    let sides = Coat {
        wall: (rose, BRICKS),
        roof: (slate.color, TILES),
        chimney: (rose.shade(0.85), BRICKS),
        door: p::WALL_NAVY,
        lit: 0.45,
        ..Coat::default()
    };
    // Pale stone in the middle, where the hall is.
    s.patch(
        [-1.6, 1.6],
        Coat {
            wall: (stone, Material::Stone),
            ..sides
        },
    );
    s.coat("mansion", sides);
    s.home.age = 0.35;
    let w = s.wing("mansion");
    let cream = paint(p::TRIM_CREAM);
    s.fit(w.eaves(0.5, slate, p::TRIM_CREAM));
    // The towers stand at the corners.
    s.roof(
        &w,
        Cover {
            gutter: Some((paint(p::PIPE_COPPER.shade(0.8)), 4.14)),
            ..w.cover(0.5, slate, slate)
        },
    );
    for end in [1.0, -1.0] {
        s.fit(w.gable(end, Surface::new(rose, BRICKS)));
    }
    s.fit(seam(-1.65, p::TRIM_CREAM));
    s.fit(seam(1.65, p::TRIM_CREAM));
    let tower = Style {
        wall: Surface::new(rose, BRICKS),
        roof: tiles(p::ROOF_PLUM),
        trim: p::TRIM_CREAM,
    };
    for side in [-1.0, 1.0] {
        s.fit(w.turret(4.32, side * 5.32, 0.92, &tower, side > 0.0));
    }
    let dormer = Style {
        wall: cream,
        roof: slate,
        trim: p::WALL_NAVY,
    };
    s.fit([
        w.dormer(1.0, -3.0, 0.2, &dormer, true),
        w.dormer(1.0, 3.0, 0.2, &dormer, false),
    ]);
    s.fit([-0.85, 0.85].map(|x| w.lantern(w.doors()[0], x)));
    s.fit(balcony(cream));
    s.fit(pediment(Surface::new(stone, Material::Stone), cream));
    s.chimneys(cream, 3);
    s.fit(railing(house, p::MONEY.shade(0.85)));
    let wine = (p::DOOR_RED.mix(p::PAPER, 0.3), PLAIN);
    let gold = (p::WALL_BUTTER.mix(p::PAPER, 0.3), PLAIN);
    let moss = (p::HEDGE.mix(p::PAPER, 0.35), PLAIN);
    s.dens(
        0.3,
        vec![
            ("mansion.s0.dining", wine, |d| {
                d.stand(-3.42, 2.1, 0.0, table(1.5))
                    .stand(-3.4, 2.1, 0.0, rug(2.2, 2.4, p::WALL_NAVY))
                    .wall(North, -4.35, clock())
                    .ceiling(-3.42, 2.1, chandelier())
            }),
            ("mansion.s0.kitchen", gold, |d| {
                d.wall(West, -2.6, counter(1.5, p::CLOUD))
                    .wall(West, -1.15, stove())
                    .wall(South, -2.18, fridge(p::WALL_ROSE))
                    .wall(North, -3.2, sacks(p::ROOT))
                    .ceiling(-3.2, -2.0, pendant(p::DOOR_RED))
            }),
            ("mansion.s0.hall", gold, |d| {
                d.wall(West, 0.7, armour())
                    .wall(West, -0.8, clock())
                    .wall(East, 0.7, picture(p::WALL_NAVY))
                    .wall(East, -0.7, picture(p::HEDGE))
                    .stand(0.0, 2.7, 0.0, rug(1.7, 1.2, p::DOOR_RED))
                    .ceiling(0.0, 2.7, chandelier())
            }),
            ("mansion.s0.salon", moss, |d| {
                d.wall(North, 2.95, fireplace())
                    .wall(South, 3.3, sofa(1.8, p::DOOR_RED))
                    .wall(East, 1.85, armchair(p::MONEY))
                    .wall(North, 4.2, lamp(p::MONEY))
                    .stand(3.2, 2.0, 0.0, rug(2.2, 1.5, p::DOOR_RED))
                    .ceiling(3.2, 1.9, pendant(p::MONEY))
            }),
            ("mansion.s0.library", moss, |d| {
                d.wall(South, 2.6, shelf(1.4, false))
                    .wall(East, -2.3, shelf(1.4, false))
                    .wall(North, 3.3, armchair(p::DOOR_RED))
                    .wall(North, 4.4, lamp(p::HEDGE))
                    .stand(3.1, -1.9, 0.0, rug(1.9, 1.3, p::DOOR_RED))
                    .ceiling(3.1, -2.0, pendant(p::MONEY))
            }),
            (
                "mansion.s1.bedroom",
                (p::WALL_NAVY.mix(p::PAPER, 0.4), PLAIN),
                |d| {
                    d.wall(North, -3.4, four_poster(p::DOOR_RED).scale(0.9))
                        .wall(North, -2.05, nightstand(p::MONEY))
                        .wall(South, -2.1, clock())
                        .stand(-3.2, 2.95, 0.0, rug(1.8, 0.9, p::MONEY))
                        .wall(East, 0.85, picture(p::MONEY))
                        .ceiling(-2.4, 3.0, pendant(p::MONEY))
                },
            ),
            (
                "mansion.s1.bathroom",
                (p::WALL_ROSE.mix(p::PAPER, 0.65), TILES),
                |d| {
                    d.wall(North, -3.3, bath())
                        .wall(West, -1.9, toilet())
                        .wall(South, -3.9, washstand())
                        .wall(South, -2.4, washer())
                        .stand(-3.1, -2.1, 0.0, rug(1.4, 0.9, p::WALL_NAVY))
                        .ceiling(-3.1, -2.1, pendant(p::MONEY))
                },
            ),
            ("mansion.s1.landing", gold, |d| {
                d.wall(West, 0.0, picture(p::DOOR_RED))
                    .wall(East, 0.0, picture(p::MONEY))
                    .wall(East, -3.2, lamp(p::DOOR_RED))
                    .wall(West, 3.2, plant(0.7))
                    .ceiling(0.0, 2.7, pendant(p::DOOR_RED))
            }),
            ("mansion.s1.trophies", wine, |d| {
                d.wall(North, 2.6, trophies())
                    .wall(North, 4.0, picture(p::DOOR_RED))
                    .wall(South, 3.3, armchair(p::HEDGE))
                    .wall(West, 3.1, picture(p::WALL_BUTTER))
                    .stand(3.2, 1.9, 0.0, rug(2.0, 1.4, p::WALL_NAVY))
                    .ceiling(3.2, 1.9, pendant(p::MONEY))
            }),
            (
                "mansion.s1.study",
                (p::WALL_TEAL.mix(p::PAPER, 0.35), PLAIN),
                |d| {
                    d.wall(North, 3.3, desk(p::WALL_NAVY).scale(0.95))
                        .wall(South, 2.6, shelf(1.4, false))
                        .wall(South, 3.9, lamp(p::DOOR_RED))
                        .wall(East, -1.2, armchair(p::MONEY))
                        .stand(3.1, -1.5, 0.0, rug(1.8, 1.0, p::DOOR_RED))
                        .ceiling(3.1, -1.8, pendant(p::MONEY))
                },
            ),
        ],
    );
    s.finish(|room| {
        let (panels, windows) = match room {
            "mansion.s0.hall" => (None, Hanging::Nothing),
            "mansion.s0.dining" => (Some(p::WOOD_DARK), Hanging::Curtains(p::MONEY)),
            "mansion.s0.salon" => (None, Hanging::Curtains(p::DOOR_RED)),
            "mansion.s0.library" => (None, Hanging::Curtains(p::HEDGE)),
            "mansion.s0.kitchen" => (None, Hanging::Blind(p::DOOR_RED)),
            "mansion.s1.bedroom" => (None, Hanging::Curtains(p::DOOR_RED)),
            "mansion.s1.trophies" => (None, Hanging::Curtains(p::MONEY)),
            "mansion.s1.study" => (None, Hanging::Curtains(p::WALL_NAVY)),
            "mansion.s1.bathroom" => (None, Hanging::Blind(p::WALL_NAVY)),
            _ => (None, Hanging::Nothing),
        };
        Finish {
            panels,
            windows,
            ..Finish::default()
        }
    });
    s.put(fountain(1.6), 9.0, 4.4, 0.0);
    for x in [-1.0f32, 1.0] {
        s.put(street_lamp(), x * 6.7, 10.2, 0.0);
    }
    s.put(statue(), -8.8, 3.4, 0.5);
    for (i, z) in [-1.4f32, 0.65].into_iter().enumerate() {
        s.put(box_hedge(2.0, 1.3, 0.9, 80 + i as u32), -11.8, z, FRAC_PI_2);
    }
    s.put(bench(p::TRIM_CREAM), 11.4, 7.6, -2.0);
    s.home
}

/// A stone balcony on two columns over the front door.
fn balcony(cream: Surface) -> Vec<Fitting> {
    let y = 2.72;
    let part = |side: f32| {
        let x = |k: f32| side * k;
        let mut s = Shape::new()
            .slab(v(x(0.85), y, 4.62), v(1.7, 0.2, 1.3), cream)
            .slab(v(x(0.85), y + 0.92, 5.16), v(1.7, 0.12, 0.18), cream)
            .slab(v(x(1.62), y + 0.92, 4.62), v(0.16, 0.12, 1.1), cream)
            // The columns stand on the lawn.
            .turned(
                v(x(1.4), 0.0, 5.0),
                &[
                    (0.24, 0.0),
                    (0.24, 0.16),
                    (0.17, 0.24),
                    (0.14, 2.3),
                    (0.23, 2.5),
                    (0.23, 2.64),
                ],
                9,
                cream,
            );
        for (px, pz) in [
            (0.2, 5.16),
            (0.6, 5.16),
            (1.0, 5.16),
            (1.62, 5.16),
            (1.62, 4.75),
            (1.62, 4.34),
        ] {
            s = s.turned(
                v(x(px), y + 0.1, pz),
                &[(0.09, 0.0), (0.12, 0.25), (0.05, 0.5), (0.09, 0.78)],
                5,
                cream,
            );
        }
        fitting(s.done(), v(x(0.8), y, 3.9))
    };
    vec![part(-1.0), part(1.0)]
}

/// A small gable over the middle, with the arms of a family that does not like its neighbours.
fn pediment(stone: Surface, cream: Surface) -> Vec<Fitting> {
    let (w, low, tip, z) = (1.95, 5.28, 7.5, 4.3);
    let mut all = Vec::new();
    for side in [-1.0f32, 1.0] {
        let q = |x: f32, y: f32, z: f32| v(side * x, y, z);
        let order = |a: [Vec3; 4]| {
            if side > 0.0 {
                a
            } else {
                [a[1], a[0], a[3], a[2]]
            }
        };
        // The wall, and a cheek that runs back into the roof.
        let face = [
            q(0.0, low, z),
            q(w, low, z),
            q(w, low + 0.9, z),
            q(0.0, tip, z),
        ];
        let mut s = Shape::new()
            .panel(order(face), stone)
            .panel(
                order([
                    q(w, low, z),
                    q(w, low, 2.4),
                    q(w, low + 0.9, 2.4),
                    q(w, low + 0.9, z),
                ]),
                stone,
            )
            .slab(q(w * 0.5, low, z + 0.04), v(w + 0.1, 0.18, 0.36), cream);
        // Its roof.
        let slope = |x: f32, z: f32| q(x, tip + 0.1 - (tip - low - 0.9) * x / w, z);
        let far = |x: f32| 4.0 - ((slope(x, 0.0).y - 5.4) * 4.0 / 3.0).max(0.0) - 0.3;
        let top = order([
            slope(0.0, z + 0.22),
            slope(w + 0.2, z + 0.22),
            slope(w + 0.2, far(w + 0.2)),
            slope(0.0, far(0.0)),
        ]);
        wars_art::house::kit::slab(
            &mut s.0,
            top,
            top.map(|p| p - Vec3::Y * 0.14),
            tiles(p::ROOF_PLUM),
            cream,
            cream,
        );
        all.push(fitting(s.done(), q(0.8, 5.35, 3.9)));
    }
    all.push(arms(v(0.0, low + 1.05, z + 0.05)));
    let ball = Shape::new()
        .ball(v(0.0, tip + 0.3, z), 0.2, shiny(p::MONEY))
        .stick(
            v(0.0, tip, z),
            v(0.0, tip + 0.3, z),
            0.1,
            1.0,
            shiny(p::MONEY),
        );
    all.push(fitting(ball.done(), v(0.1, 5.35, 3.9)));
    all
}

/// The coat of arms: two houses, one red and one blue, under crossed plungers, and a duck between
/// the fronts.
fn arms(at: Vec3) -> Fitting {
    let gold = shiny(p::MONEY);
    let mut s = Shape::new();
    for side in [-1.0f32, 1.0] {
        let c = if side < 0.0 {
            p::DOOR_RED
        } else {
            p::WALL_NAVY
        };
        let q = |x: f32, y: f32, z: f32| v(side * x, y, z);
        let order = |a: [Vec3; 4]| {
            if side > 0.0 {
                a
            } else {
                [a[1], a[0], a[3], a[2]]
            }
        };
        // Half a shield: straight at the top, round and pointed below.
        for (k, z, look) in [(1.0, 0.0, gold), (0.87, 0.03, paint(c))] {
            let line = [(0.7, 0.75), (0.7, -0.05), (0.52, -0.5), (0.0, -0.85)]
                .map(|(x, y)| (x * k, y * k));
            for pair in line.windows(2) {
                let [(x0, y0), (x1, y1)] = [pair[0], pair[1]];
                s = s.panel(
                    order([q(0.0, y1, z), q(x1, y1, z), q(x0, y0, z), q(0.0, y0, z)]),
                    look,
                );
            }
        }
        // Its house.
        s = s
            .slab(
                q(0.3, -0.12, 0.06),
                v(0.3, 0.26, 0.06),
                paint(p::TRIM_CREAM),
            )
            .panel(
                order([
                    q(0.1, 0.01, 0.1),
                    q(0.5, 0.01, 0.1),
                    q(0.3, 0.22, 0.1),
                    q(0.3, 0.22, 0.1),
                ]),
                paint(p::PIPE_COPPER),
            )
            .slab(q(0.3, -0.17, 0.095), v(0.08, 0.15, 0.02), paint(p::INK))
            // A plunger from below on one side to above on the other.
            .stick(
                q(-0.42, -0.42, 0.14),
                q(0.42, 0.42, 0.14),
                0.07,
                1.0,
                wood(p::WOOD_LIGHT),
            )
            .stick(
                q(0.38, 0.38, 0.14),
                q(0.56, 0.56, 0.14),
                0.13,
                2.2,
                paint(p::CABLE_BLACK),
            );
    }
    let duck = at + v(0.0, 0.88, 0.05);
    let s = s
        .shift(at)
        .blob(duck, v(0.2, 0.13, 0.12), gold)
        .ball(duck + v(0.12, 0.18, 0.0), 0.1, gold)
        .slab(
            duck + v(0.25, 0.18, 0.0),
            v(0.1, 0.04, 0.07),
            paint(p::PIPE_COPPER),
        );
    fitting(s.done(), v(0.05, 5.35, 3.9))
}
