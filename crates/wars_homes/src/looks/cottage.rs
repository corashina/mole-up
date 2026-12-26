use wars_levels::Side::{East, North, South, West};

use std::f32::consts::FRAC_PI_2;

use super::*;

/// Red brick, plum tiles, white shutters and flowers everywhere at midday. Your own house.
pub fn brick_cottage(house: &House) -> Home {
    let grounds = Grounds {
        plants: 1.5,
        ..Grounds::default()
    };
    let mut s = Site::new(
        house,
        crook(house, (0.02, -0.008), 0.01, 0.02, 0.25),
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
    s.home.age = 0.55;
    let w = s.wing("cottage");
    let roof = tiles(p::ROOF_PLUM);
    let dormer = Style {
        wall: paint(p::TRIM_CREAM),
        roof,
        trim: p::WALL_TEAL,
    };
    s.fit(w.eaves(0.5, roof, p::TRIM_CREAM));
    s.roof(
        &w,
        w.cover(0.5, roof, paint(p::METAL_DARK.mix(p::METAL, 0.35))),
    );
    s.fit(w.corners(0.17, Surface::new(p::PATH_STONE, Material::Plaster), true));
    for door in w.doors() {
        s.fit([w.porch(door, 2.0, &dormer), w.lantern(door, 0.85)]);
    }
    s.fit([
        w.dormer(1.0, -3.1, 0.25, &dormer, true),
        w.dormer(1.0, 3.1, 0.25, &dormer, false),
        w.dormer(-1.0, 0.0, 0.25, &dormer, false),
    ]);
    s.chimneys(grit(p::PATH_STONE), 2);
    s.fit(railing(house, p::TRIM_CREAM));
    s.dens(
        0.2,
        vec![
            (
                "cottage.s0.living",
                (p::WALL_BUTTER.mix(p::PAPER, 0.35), PLAIN),
                |d| {
                    d.wall(West, 1.72, sofa(1.8, p::WALL_CORAL))
                        .wall(East, 1.15, fireplace())
                        .wall(South, -2.0, television())
                        .wall(South, -4.3, plant(1.0))
                        .wall(North, -4.35, clock())
                        .stand(-2.9, 1.4, 0.0, rug(2.2, 1.7, p::WALL_CORAL))
                        .stand(-3.25, 1.72, FRAC_PI_2, coffee_table(p::WALL_TEAL))
                        .ceiling(-3.0, 2.0, pendant(p::WALL_CORAL))
                },
            ),
            (
                "cottage.s0.dining",
                (p::HEDGE.mix(p::PAPER, 0.45), PLAIN),
                |d| {
                    d.stand(-3.3, -2.35, 0.0, table(1.5))
                        .wall(East, -1.2, shelf(1.3, true))
                        .wall(West, -0.75, plant(1.1))
                        .wall(South, -1.95, picture(p::DOOR_RED))
                        .ceiling(-3.3, -2.35, pendant(p::MONEY))
                },
            ),
            (
                "cottage.s0.hall",
                (p::WALL_SKY.mix(p::PAPER, 0.5), PLAIN),
                |d| {
                    d.wall(East, 3.45, clock())
                        .wall(East, 0.0, picture(p::WALL_CORAL))
                        .wall(West, -1.7, picture(p::WALL_TEAL))
                        .stand(0.45, 0.4, FRAC_PI_2, rug(3.6, 0.9, p::DOOR_RED))
                        .ceiling(0.3, 2.7, pendant(p::WALL_TEAL))
                },
            ),
            (
                "cottage.s0.kitchen",
                (p::WALL_MINT.mix(p::PAPER, 0.3), PLAIN),
                |d| {
                    d.wall(East, 2.8, counter(1.8, p::WALL_TEAL))
                        .wall(East, 1.38, stove())
                        .wall(North, 4.35, fridge(p::CLOUD))
                        .wall(North, 2.7, shelf(1.4, true))
                        .stand(2.75, 2.65, 0.0, table(1.1))
                        .ceiling(2.75, 2.5, pendant(p::WALL_BUTTER))
                },
            ),
            (
                "cottage.s0.pantry",
                (p::PAPER.mix(p::WALL_BUTTER, 0.2), PLAIN),
                |d| {
                    d.wall(South, 2.1, washer())
                        .wall(South, 3.05, shelf(0.95, true))
                        .wall(East, -3.3, barrel())
                        .wall(West, -3.1, crates())
                        .wall(East, -0.95, sacks(p::ROOT))
                        .ceiling(3.0, -2.0, pendant(p::CLOUD))
                },
            ),
            (
                "cottage.s1.bedroom",
                (p::BLOSSOM.mix(p::PAPER, 0.45), PLAIN),
                |d| {
                    d.wall(North, -3.1, bed(1.6, p::BLOSSOM))
                        .wall(East, 1.27, wardrobe(p::WALL_SKY))
                        .wall(North, -4.35, nightstand(p::WALL_SKY))
                        .wall(North, -1.88, nightstand(p::WALL_SKY))
                        .stand(-3.0, 2.8, 0.0, rug(2.2, 1.2, p::WALL_LILAC))
                        .ceiling(-3.1, 2.4, pendant(p::BLOSSOM))
                },
            ),
            (
                "cottage.s1.bathroom",
                (p::WALL_SKY.mix(p::CLOUD, 0.3), TILES),
                |d| {
                    d.wall(South, -3.8, bath())
                        .wall(West, -3.2, toilet())
                        .wall(East, -1.2, washstand())
                        .wall(South, -2.3, washer())
                        .stand(-3.3, -1.7, 0.0, rug(1.4, 0.9, p::WALL_TEAL))
                },
            ),
            (
                "cottage.s1.landing",
                (p::WALL_SKY.mix(p::PAPER, 0.5), PLAIN),
                |d| {
                    d.wall(East, 0.0, picture(p::HEDGE))
                        .wall(East, -3.3, lamp(p::WALL_CORAL))
                        .wall(East, 2.85, plant(0.8))
                },
            ),
            (
                "cottage.s1.children",
                (p::WALL_MINT.mix(p::PAPER, 0.2), PLAIN),
                |d| {
                    d.wall(East, 1.6, bunk(p::WALL_CORAL, p::WALL_TEAL))
                        .wall(North, 3.35, shelf(1.2, false))
                        .wall(South, 3.1, toys())
                        .wall(North, 1.98, wardrobe(p::WALL_BUTTER))
                        .stand(2.6, 2.2, 0.0, rug(1.7, 1.4, p::MONEY))
                        .ceiling(2.7, 2.2, pendant(p::WALL_CORAL))
                },
            ),
            (
                "cottage.s1.study",
                (p::WALL_LILAC.mix(p::PAPER, 0.4), PLAIN),
                |d| {
                    d.wall(South, 2.2, shelf(1.4, false))
                        .wall(South, 3.7, desk(p::WALL_NAVY))
                        .wall(East, -3.2, lamp(p::HEDGE))
                        .wall(West, -3.1, armchair(p::HEDGE))
                        .stand(3.2, -2.2, 0.0, rug(2.0, 1.5, p::WALL_NAVY))
                        .ceiling(3.1, -2.0, pendant(p::HEDGE))
                },
            ),
        ],
    );
    s.finish(|room| {
        let (panels, windows) = match room {
            "cottage.s0.living" => (None, Hanging::Curtains(p::WALL_CORAL)),
            "cottage.s0.dining" => (Some(p::WOOD_LIGHT), Hanging::Curtains(p::MONEY)),
            "cottage.s0.hall" => (Some(p::TRIM_CREAM), Hanging::Nothing),
            "cottage.s0.kitchen" => (None, Hanging::Blind(p::WALL_CORAL)),
            "cottage.s0.pantry" => (None, Hanging::Blind(p::CLOUD)),
            "cottage.s1.bedroom" => (None, Hanging::Curtains(p::WALL_LILAC)),
            "cottage.s1.bathroom" => (None, Hanging::Blind(p::WALL_TEAL)),
            "cottage.s1.landing" => (None, Hanging::Blind(p::WALL_CORAL)),
            "cottage.s1.children" => (None, Hanging::Blind(p::MONEY)),
            _ => (None, Hanging::Curtains(p::WALL_NAVY)),
        };
        Finish {
            panels,
            windows,
            ..Finish::default()
        }
    });
    s.put(well(), 9.4, -4.6, 0.4);
    s.put(beehives(), -9.6, -5.6, 0.5);
    s.put(vegetables(3.4, 2.6), -9.0, 1.4, 1.57);
    s.put(pots(), 3.1, 4.6, 0.0);
    s.put(bench(p::WALL_TEAL), -2.9, 4.6, 0.0);
    s.home
}
