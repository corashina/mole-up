use wars_levels::Side::{East, North, South, West};

use std::f32::consts::FRAC_PI_2;

use super::*;

/// Tall navy brick with lit windows at dusk, on a street with other tall houses.
pub fn town_house(house: &House) -> Home {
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
    s.home.age = 0.5;
    let w = s.wing("house");
    let roof = tiles(p::ROOF_PLUM.shade(0.9));
    let cream = paint(p::TRIM_CREAM);
    s.fit(w.eaves(0.3, roof, p::TRIM_CREAM));
    s.roof(&w, w.cover(0.3, roof, paint(p::METAL_DARK)));
    s.fit(w.corners(0.32, grit(p::TRIM_CREAM.shade(0.92)), true));
    let navy = Surface::new(p::WALL_NAVY, BRICKS);
    for end in [1.0, -1.0] {
        s.fit(w.gable(end, navy));
        s.fit([w.gable_window(end, 1.35, (0.95, 1.15), p::TRIM_CREAM, true)]);
    }
    s.fit(stepped_gable(&w));
    let style = Style {
        wall: cream,
        roof,
        trim: p::TRIM_CREAM,
    };
    for door in w.doors() {
        s.fit([w.porch(door, 1.9, &style), w.lantern(door, 0.78)]);
    }
    for (x, storey, lit) in [
        (-0.6, 0, true),
        (3.2, 0, false),
        (-0.6, 1, false),
        (3.2, 1, true),
    ] {
        s.fit([bay_window(x, storey, lit)]);
    }
    s.chimneys(grit(p::TRIM_CREAM), 4);
    s.fit(railing(house, p::TRIM_CREAM));
    let green = (p::HEDGE.mix(p::PAPER, 0.35), PLAIN);
    let rose = (p::WALL_CORAL.mix(p::PAPER, 0.35), PLAIN);
    let sand = (p::WALL_BUTTER.mix(p::PAPER, 0.4), PLAIN);
    s.dens(
        0.2,
        vec![
            ("house.s0.hall", sand, |d| {
                d.wall(East, 1.2, clock())
                    .wall(East, -0.6, picture(p::DOOR_RED))
                    .stand(-3.3, 0.1, FRAC_PI_2, rug(3.6, 0.9, p::DOOR_RED))
                    .ceiling(-3.4, 2.8, pendant(p::MONEY))
            }),
            ("house.s0.parlour", green, |d| {
                d.wall(North, -0.6, fireplace())
                    .wall(South, -0.6, sofa(1.8, p::HEDGE))
                    .wall(North, 0.77, armchair(p::DOOR_RED))
                    .wall(North, -2.1, lamp(p::WALL_BUTTER))
                    .wall(South, 0.8, plant(0.9))
                    .stand(-0.6, 1.95, 0.0, rug(2.4, 1.6, p::WALL_NAVY))
                    .ceiling(-0.6, 2.0, pendant(p::DOOR_RED))
            }),
            ("house.s0.dining", rose, |d| {
                d.stand(-0.6, -2.05, 0.0, table(1.5))
                    .wall(South, -0.6, picture(p::WALL_NAVY))
                    .wall(South, -2.1, lamp(p::MONEY))
                    .wall(South, 0.8, plant(1.1))
                    .ceiling(-0.6, -2.05, pendant(p::DOOR_RED))
            }),
            ("house.s0.library", green, |d| {
                d.wall(West, 0.8, shelf(1.2, false))
                    .wall(West, 3.13, shelf(1.2, false))
                    .wall(North, 4.26, shelf(0.9, false))
                    .wall(East, 1.9, armchair(p::DOOR_RED))
                    .wall(South, 4.5, lamp(p::HEDGE))
                    .stand(3.2, 1.9, FRAC_PI_2, rug(1.9, 1.3, p::WALL_BUTTER))
                    .ceiling(3.2, 1.9, pendant(p::HEDGE))
            }),
            ("house.s0.kitchen", sand, |d| {
                d.wall(East, -1.9, stove())
                    .wall(East, -3.1, counter(1.3, p::WALL_NAVY))
                    .wall(South, 4.32, fridge(p::DOOR_RED))
                    .wall(West, -0.75, shelf(0.9, true))
                    .stand(2.85, -2.35, 0.0, table(1.1).scale(0.95))
                    .ceiling(3.0, -2.2, pendant(p::DOOR_RED))
            }),
            ("house.s1.landing", sand, |d| {
                d.wall(East, 0.0, picture(p::HEDGE))
                    .wall(East, -3.3, lamp(p::DOOR_RED))
                    .wall(East, 3.3, plant(0.7))
                    .ceiling(-3.3, 2.7, pendant(p::DOOR_RED))
            }),
            (
                "house.s1.bedroom",
                (p::WALL_SKY.mix(p::PAPER, 0.35), PLAIN),
                |d| {
                    d.wall(North, -0.95, bed(1.6, p::WALL_NAVY))
                        .wall(North, 0.66, wardrobe(p::WALL_CORAL))
                        .wall(North, -2.1, nightstand(p::WALL_CORAL))
                        .wall(South, -0.6, armchair(p::WALL_NAVY))
                        .stand(-0.6, 2.7, 0.0, rug(2.2, 0.9, p::WALL_CORAL))
                        .ceiling(-0.6, 2.7, pendant(p::WALL_CORAL))
                },
            ),
            ("house.s1.study", rose, |d| {
                d.wall(North, -0.6, desk(p::WALL_NAVY).scale(0.95))
                    .wall(South, -1.75, shelf(1.3, false))
                    .wall(South, -0.35, shelf(1.1, false))
                    .wall(South, 0.8, armchair(p::HEDGE))
                    .wall(North, 1.0, lamp(p::WALL_BUTTER))
                    .ceiling(-0.6, -1.8, pendant(p::HEDGE))
            }),
            (
                "house.s1.nursery",
                (p::BLOSSOM.mix(p::PAPER, 0.5), PLAIN),
                |d| {
                    d.stand(3.2, 1.7, 0.5, cradle(p::WALL_SKY))
                        .wall(North, 2.2, dresser(p::CLOUD))
                        .wall(North, 3.6, wardrobe(p::WALL_SKY))
                        .wall(South, 3.0, toys())
                        .wall(East, 1.9, armchair(p::BLOSSOM))
                        .stand(3.1, 1.9, 0.0, rug(1.9, 1.3, p::BLOSSOM))
                        .ceiling(3.0, 2.2, pendant(p::MONEY))
                },
            ),
            (
                "house.s1.bathroom",
                (p::WALL_TEAL.mix(p::PAPER, 0.65), TILES),
                |d| {
                    d.wall(North, 3.2, bath())
                        .wall(South, 2.2, toilet())
                        .wall(South, 3.5, washstand())
                        .wall(East, -1.8, washer())
                        .stand(3.1, -2.0, 0.0, rug(1.4, 0.9, p::DOOR_RED))
                        .ceiling(3.1, -2.0, pendant(p::CLOUD))
                },
            ),
        ],
    );
    s.finish(|room| {
        let (panels, windows) = match room {
            "house.s0.hall" => (Some(p::WOOD_DARK), Hanging::Nothing),
            "house.s0.library" => (Some(p::WOOD_DARK), Hanging::Curtains(p::DOOR_RED)),
            "house.s0.parlour" => (None, Hanging::Curtains(p::MONEY)),
            "house.s0.dining" => (None, Hanging::Curtains(p::WALL_NAVY)),
            "house.s0.kitchen" => (None, Hanging::Blind(p::DOOR_RED)),
            "house.s1.bedroom" => (None, Hanging::Curtains(p::WALL_NAVY)),
            "house.s1.study" => (None, Hanging::Curtains(p::HEDGE)),
            "house.s1.nursery" => (None, Hanging::Blind(p::WALL_SKY)),
            "house.s1.bathroom" => (None, Hanging::Blind(p::DOOR_RED)),
            _ => (None, Hanging::Nothing),
        };
        Finish {
            panels,
            windows,
            ..Finish::default()
        }
    });
    s.put(street_lamp(), -7.4, 10.4, 0.0);
    s.put(street_lamp(), 6.8, 10.4, 0.0);
    s.put(pillar_box(), 9.0, 10.6, 0.0);
    s.put(bench(p::HEDGE), 9.8, 3.4, -FRAC_PI_2);
    s.put(bicycle(p::WALL_TEAL), 5.7, 2.2, 1.62);
    s.put(urn(), -2.15, 4.7, 0.0);
    s.put(urn(), 5.2, 4.9, 0.0);
    s.put(bench(p::DOOR_RED), -9.8, 2.0, FRAC_PI_2);
    s.home
}

/// A window that stands out from the front like a lantern. It is only made to be seen from outside,
/// so that the view from the room stays free.
fn bay_window(x: f32, storey: u32, lit: bool) -> Fitting {
    let cream = paint(p::TRIM_CREAM);
    let y = 0.2 + 2.7 * storey as f32;
    let (z, out, half, side) = (3.99, 0.62, 0.72, 1.12);
    let pane = if lit {
        glow(p::WINDOW_GLOW)
    } else {
        shiny(p::WINDOW_GLASS)
    };
    // Its ground plan, from the west to the east.
    let plan = [(-side, 0.0), (-half, out), (half, out), (side, 0.0)];
    let at =
        |(a, b): (f32, f32), y: f32, grow: f32| v(x + a * (1.0 + grow), y, z + b * (1.0 + grow));
    let mut s = Shape::new();
    let low = if storey == 0 { y - 0.2 } else { y + 0.1 };
    for q in plan.windows(2) {
        let wall = |y0: f32, y1: f32, g0: f32, g1: f32| {
            [
                at(q[0], y0, g0),
                at(q[1], y0, g0),
                at(q[1], y1, g1),
                at(q[0], y1, g1),
            ]
        };
        s = s
            .panel(
                wall(low, y + 0.72, if storey == 0 { 0.0 } else { -0.25 }, 0.0),
                cream,
            )
            .panel(wall(y + 0.72, y + 0.72, 0.0, 0.06), cream)
            .panel(wall(y + 0.72, y + 0.84, 0.06, 0.06), cream)
            .panel(wall(y + 0.84, y + 2.1, 0.0, 0.0), pane)
            .panel(wall(y + 2.1, y + 2.1, 0.12, 0.0), cream)
            .panel(wall(y + 2.1, y + 2.32, 0.12, 0.12), cream)
            .panel(
                wall(y + 2.32, y + 2.55, 0.12, -0.35),
                tiles(p::ROOF_PLUM.shade(0.9)),
            )
            .panel(wall(y + 0.84, y + 0.84, 0.06, 0.0), cream);
        // Bars, one-sided too.
        let (a, b) = (at(q[0], y + 0.84, 0.0), at(q[1], y + 0.84, 0.0));
        let n = (b - a).cross(Vec3::Y).normalize() * 0.02;
        for (t0, t1, y0, y1) in [
            (0.0, 0.09, 0.0, 1.26),
            (0.91, 1.0, 0.0, 1.26),
            (0.47, 0.53, 0.0, 1.26),
            (0.0, 1.0, 0.8, 0.87),
        ] {
            let c = |t: f32, y: f32| a.lerp(b, t) + n + Vec3::Y * y;
            s = s.panel([c(t0, y0), c(t1, y0), c(t1, y1), c(t0, y1)], cream);
        }
    }
    fitting(s.done(), v(x + 0.95, y + 0.4, 3.95))
}

/// Steps of cream stone up both slopes of the front.
fn stepped_gable(w: &Wing) -> Vec<Fitting> {
    let stone = grit(p::TRIM_CREAM.shade(0.95));
    let n = 5;
    let mut all = Vec::new();
    for side in [-1.0f32, 1.0] {
        for i in 0..n {
            let along = side * (w.s + 0.1) * (1.0 - (i as f32 + 0.5) / n as f32);
            let wide = w.s / n as f32;
            // The lower edge follows the wall, the upper one is level.
            let high = w.top + w.block.roof.height * (i + 1) as f32 / n as f32 + 0.32;
            let tall = w.block.roof.height / n as f32 + 0.45;
            let at = w.at(along, high - tall * 0.5, 4.2);
            let step = Shape::new().slab(at, v(wide, tall, 0.3), stone).slab(
                at + Vec3::Y * (tall * 0.5 + 0.04),
                v(wide + 0.12, 0.1, 0.42),
                paint(p::TRIM_CREAM),
            );
            all.push(fitting(step.done(), v(at.x * 0.96, high - tall * 0.7, 3.8)));
        }
    }
    let top = v(0.0, w.top + w.block.roof.height + 0.45, 4.2);
    let crown = Shape::new()
        .slab(top, v(0.9, 0.9, 0.34), stone)
        .slab(
            top + Vec3::Y * 0.5,
            v(1.06, 0.12, 0.46),
            paint(p::TRIM_CREAM),
        )
        .ball(top + Vec3::Y * 0.72, 0.2, shiny(p::MONEY));
    all.push(fitting(crown.done(), top - v(-0.1, 0.5, 0.4)));
    all
}
