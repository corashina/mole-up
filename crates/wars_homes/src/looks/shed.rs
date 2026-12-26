use std::f32::consts::FRAC_PI_2;

use wars_levels::Side::{East, North, South, West};

use super::*;

/// Teal boards and a rusty roof on a fresh morning: a garden shed that grew into a house. Tools and
/// flower pots stand in every room.
pub fn garden_shed(house: &House) -> Home {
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
        crook(house, (0.035, 0.012), 0.014, 0.025, 0.2),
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
    s.home.age = 0.85;
    let w = s.wing("shed");
    let rust = boards(p::ROOF_BRICK);
    let style = Style {
        wall: boards(p::WALL_BUTTER),
        roof: rust,
        trim: p::TRIM_CREAM,
    };
    s.fit(w.eaves(0.42, rust, p::TRIM_CREAM));
    s.roof(&w, w.cover(0.42, rust, paint(p::PIPE_COPPER.shade(0.8))));
    s.fit(w.corners(0.14, paint(p::TRIM_CREAM), false));
    s.fit(w.gable_timbers(p::TRIM_CREAM));
    for door in w.doors() {
        s.fit([w.porch(door, 1.8, &style), w.lantern(door, 0.8)]);
    }
    s.fit([
        w.dormer(1.0, 0.0, 0.25, &style, true),
        w.dormer(-1.0, 3.1, 0.25, &style, false),
    ]);
    let ridge = w.top + w.block.roof.height;
    s.fit([fitting(
        Shape::new()
            .stick(
                w.at(0.0, ridge, 3.6),
                w.at(0.0, ridge + 0.9, 3.6),
                0.05,
                1.0,
                shiny(p::METAL_DARK),
            )
            .with(&cockerel(), w.at(0.0, ridge + 0.85, 3.6), 0.5)
            .done(),
        w.at(0.0, ridge - 0.1, 3.6),
    )]);
    // Boards that were mended, with whatever was at hand.
    for (across, y, color) in [
        (-1.75, 1.5, p::WOOD_LIGHT),
        (1.8, 4.3, p::ROOT),
        (4.3, 3.0, p::WALL_CORAL),
    ] {
        let at = |dy: f32, dx: f32| w.at(w.s + 0.04, y + dy, across + dx);
        s.fit([fitting(
            Shape::new()
                .slab(at(0.14, 0.0), v(0.7, 0.2, 0.05), wood(color))
                .slab(at(-0.14, 0.06), v(0.8, 0.18, 0.06), wood(color.shade(0.85)))
                .done(),
            w.at(w.s - 0.02, y, across),
        )]);
    }
    s.fit(railing(house, p::WOOD_LIGHT));
    let plank = (p::WOOD_LIGHT.shade(1.05), BOARDS);
    s.dens(
        0.1,
        vec![
            (
                "shed.s0.kitchen",
                (p::WALL_BUTTER.mix(p::PAPER, 0.3), BOARDS),
                |d| {
                    d.wall(West, 2.85, counter(1.8, p::WALL_CORAL))
                        .wall(West, 1.38, stove())
                        .wall(North, -4.3, fridge(p::WALL_MINT))
                        .wall(North, -2.7, shelf(1.4, true))
                        .stand(-2.75, 2.65, 0.0, table(1.1))
                        .ceiling(-2.75, 2.5, pendant(p::DOOR_RED))
                },
            ),
            ("shed.s0.potting", plank, |d| {
                d.wall(South, -3.7, workbench(1.7))
                    .wall(South, -2.1, shelf(1.2, true))
                    .wall(West, -3.35, plant(1.1))
                    .wall(East, -3.2, sacks(p::ROOT))
                    .wall(North, -3.3, barrel())
                    .ceiling(-3.0, -2.0, pendant(p::HEDGE))
            }),
            (
                "shed.s0.hall",
                (p::WALL_TEAL.mix(p::PAPER, 0.55), BOARDS),
                |d| {
                    d.wall(West, 3.45, lamp(p::DOOR_RED))
                        .wall(West, 0.0, picture(p::WALL_BUTTER))
                        .wall(East, -1.95, picture(p::DOOR_RED))
                        .stand(-0.45, 0.4, FRAC_PI_2, rug(3.6, 0.9, p::HEDGE))
                        .ceiling(-0.3, 2.7, pendant(p::DOOR_RED))
                },
            ),
            ("shed.s0.workshop", plank, |d| {
                d.wall(North, 1.95, shelf(1.1, true))
                    .wall(East, 2.6, workbench(1.8))
                    .wall(South, 1.95, crates())
                    .wall(North, 4.4, barrel())
                    .stand(2.7, 1.45, 0.4, mower())
                    .ceiling(3.0, 2.0, pendant(p::MONEY))
            }),
            ("shed.s0.store", plank, |d| {
                d.wall(West, -1.3, shelf(1.5, true))
                    .wall(East, -1.5, crates())
                    .wall(East, -3.0, sacks(p::ROOF_BRICK))
                    .wall(North, 2.0, barrel())
                    .wall(East, -0.5, barrel())
                    .ceiling(3.0, -2.0, pendant(p::CLOUD))
            }),
            (
                "shed.s1.den",
                (p::WALL_CORAL.mix(p::PAPER, 0.5), BOARDS),
                |d| {
                    d.wall(North, -3.2, sofa(1.8, p::WALL_BUTTER))
                        .wall(South, -4.25, television())
                        .wall(South, -1.8, plant(0.9))
                        .wall(North, -1.78, shelf(0.8, false))
                        .wall(North, -4.6, lamp(p::DOOR_RED))
                        .stand(-3.1, 2.0, 0.0, rug(2.0, 1.5, p::WALL_TEAL))
                        .stand(-3.2, 1.6, 0.0, coffee_table(p::WALL_MINT))
                        .ceiling(-3.1, 2.2, pendant(p::WALL_TEAL))
                },
            ),
            (
                "shed.s1.washroom",
                (p::WALL_MINT.mix(p::CLOUD, 0.3), BOARDS),
                |d| {
                    d.wall(West, -1.6, bath())
                        .wall(West, -3.3, toilet())
                        .wall(South, -2.4, washer())
                        .wall(East, -3.2, washstand())
                        .stand(-3.0, -2.0, 0.0, rug(1.4, 0.9, p::WALL_CORAL))
                },
            ),
            (
                "shed.s1.landing",
                (p::WALL_TEAL.mix(p::PAPER, 0.55), BOARDS),
                |d| {
                    d.wall(West, 0.0, picture(p::HEDGE))
                        .wall(West, -3.3, clock())
                        .wall(West, 2.9, plant(0.8))
                },
            ),
            (
                "shed.s1.bedroom",
                (p::WALL_SKY.mix(p::PAPER, 0.3), BOARDS),
                |d| {
                    d.wall(North, 3.3, bed(1.5, p::DOOR_RED))
                        .wall(West, 1.2, dresser(p::WALL_BUTTER))
                        .wall(North, 4.5, nightstand(p::WALL_BUTTER))
                        .wall(South, 4.3, plant(0.9))
                        .stand(3.0, 2.9, 0.0, rug(2.0, 1.2, p::WALL_BUTTER))
                },
            ),
            ("shed.s1.attic", plank, |d| {
                d.wall(East, -1.2, crates())
                    .wall(East, -3.0, armchair(p::ROOT))
                    .wall(South, 3.0, shelf(1.3, true))
                    .wall(West, -1.2, sacks(p::ROOT))
                    .wall(North, 2.0, barrel())
                    .ceiling(3.0, -2.0, pendant(p::DOOR_RED))
            }),
        ],
    );
    s.finish(|room| {
        let plain = Finish {
            trim: p::WOOD_DARK,
            moulding: false,
            ..Finish::default()
        };
        let with = |windows| Finish {
            windows,
            ..Finish::default()
        };
        match room {
            "shed.s0.kitchen" => with(Hanging::Blind(p::WALL_TEAL)),
            "shed.s0.hall" => with(Hanging::Nothing),
            "shed.s1.den" => with(Hanging::Curtains(p::WALL_TEAL)),
            "shed.s1.washroom" => with(Hanging::Blind(p::WALL_CORAL)),
            "shed.s1.landing" => with(Hanging::Curtains(p::WALL_BUTTER)),
            "shed.s1.bedroom" => with(Hanging::Curtains(p::DOOR_RED)),
            _ => plain,
        }
    });
    s.put(vegetables(3.6, 2.4), 9.2, 0.6, 1.52);
    s.put(scarecrow(), 9.2, 3.4, 0.3);
    s.put(pots(), 3.3, 4.6, 0.2);
    s.put(logs(), -6.3, -2.4, 1.57);
    s.put(barrel_of_rain(), -5.6, 3.2, 0.0);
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

fn barrel_of_rain() -> Mesh {
    let mut m = barrel().mesh;
    m.append(
        &Shape::new()
            .drum(v(0.0, 0.8, 0.0), 0.27, 0.05, 8, shiny(p::WINDOW_GLASS))
            .done(),
    );
    m
}
