use wars_levels::Side::{East, North, South, West};

use std::f32::consts::FRAC_PI_2;

use super::*;

/// Sky blue boards behind a deck and a balcony on posts. Sand all around, and the sea at sunset.
pub fn beach_house(house: &House) -> Home {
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
    s.home.age = 0.45;
    let w = s.wing("house");
    s.fit(w.eaves(0.8, sea, p::CLOUD));
    s.roof(&w, w.cover(0.8, sea, paint(p::CLOUD.shade(0.9))));
    s.fit(w.corners(0.2, paint(p::CLOUD), false));
    for end in [1.0, -1.0] {
        s.fit(w.gable(end, boards(p::CLOUD)));
    }
    s.fit(w.gable_timbers(p::WALL_CORAL));
    let dormer = Style {
        wall: boards(p::CLOUD),
        roof: sea,
        trim: p::WALL_CORAL,
    };
    s.fit([
        w.dormer(1.0, 2.6, 0.2, &dormer, true),
        w.dormer(1.0, -2.6, 0.2, &dormer, false),
        w.porch(w.doors()[1], 1.8, &dormer),
    ]);
    for door in w.doors() {
        s.fit([w.lantern(door, 0.85)]);
    }
    s.fit(balcony());
    s.fit(railing(house, p::CLOUD));
    let white = (p::CLOUD, BOARDS);
    let sky = (p::WALL_SKY.mix(p::CLOUD, 0.45), BOARDS);
    let sun = (p::WALL_BUTTER.mix(p::CLOUD, 0.45), BOARDS);
    s.dens(
        0.1,
        vec![
            ("house.s0.games", sun, |d| {
                d.stand(-1.95, 1.8, 0.0, ping_pong(p::ROOF_SEA))
                    .wall(North, -1.75, arcade(p::WALL_CORAL))
                    .wall(East, 0.55, armchair(p::WALL_CORAL))
                    .wall(East, 3.2, shelf(0.9, false))
                    .ceiling(-1.95, 1.8, pendant(p::WALL_CORAL))
            }),
            ("house.s0.galley", sky, |d| {
                d.wall(South, -4.25, counter(1.2, p::ROOF_SEA))
                    .wall(North, -2.17, fridge(p::CLOUD))
                    .wall(West, -3.41, stove())
                    .wall(East, -1.2, picture(p::WALL_CORAL))
                    .stand(-3.2, -2.6, 0.0, table(1.0).scale(0.88))
                    .ceiling(-3.2, -2.4, pendant(p::WALL_BUTTER))
            }),
            ("house.s0.lobby", white, |d| {
                d.wall(East, -3.4, plant(0.9))
                    .wall(West, -3.35, picture(p::ROOF_SEA))
                    .wall(West, -1.2, lamp(p::WALL_CORAL))
                    .stand(-0.5, -2.3, 0.0, rug(1.7, 1.2, p::ROOF_SEA))
                    .ceiling(-0.5, -2.3, pendant(p::WALL_CORAL))
            }),
            ("house.s0.surf", white, |d| {
                d.wall(North, 1.75, surf_rack())
                    .wall(North, 3.85, workbench(1.7))
                    .wall(South, 2.85, sofa(1.8, p::WALL_CORAL))
                    .wall(East, 1.65, crates())
                    .wall(South, 4.4, plant(1.1))
                    .stand(2.7, 1.6, 0.0, rug(2.2, 1.4, p::WALL_BUTTER))
                    .ceiling(2.8, 1.6, pendant(p::ROOF_SEA))
            }),
            ("house.s0.washroom", sky, |d| {
                d.wall(North, 2.85, bath())
                    .wall(East, -2.2, toilet())
                    .wall(South, 2.0, washstand())
                    .wall(South, 3.3, washer())
                    .stand(2.8, -2.2, 0.0, rug(1.4, 0.9, p::WALL_CORAL))
                    .ceiling(2.8, -2.2, pendant(p::CLOUD))
            }),
            ("house.s1.lounge", white, |d| {
                d.wall(South, -1.4, sofa(2.0, p::ROOF_SEA))
                    .wall(North, -1.7, television())
                    .wall(East, 0.6, armchair(p::WALL_BUTTER))
                    .wall(East, 3.3, plant(0.7))
                    .stand(-1.5, 1.7, 0.0, rug(2.4, 1.7, p::WALL_CORAL))
                    .stand(-1.5, 2.1, 0.0, coffee_table(p::WALL_BUTTER))
                    .ceiling(-1.5, 1.7, pendant(p::ROOF_SEA))
            }),
            ("house.s1.bathroom", sky, |d| {
                d.wall(North, -3.35, bath())
                    .wall(West, -1.6, toilet())
                    .wall(East, -2.2, washstand())
                    .stand(-3.2, -2.1, 0.0, rug(1.4, 0.9, p::ROOF_SEA))
                    .ceiling(-3.2, -2.1, pendant(p::CLOUD))
            }),
            ("house.s1.snug", sun, |d| {
                d.wall(West, -2.3, shelf(1.4, false))
                    .wall(North, -0.4, armchair(p::WALL_CORAL))
                    .wall(West, -1.05, lamp(p::ROOF_SEA))
                    .stand(-0.4, -2.0, FRAC_PI_2, rug(1.6, 1.2, p::WALL_NAVY))
                    .ceiling(-0.5, -2.2, pendant(p::WALL_BUTTER))
            }),
            ("house.s1.bedroom", sky, |d| {
                d.wall(North, 3.2, bed(1.6, p::ROOF_SEA))
                    .wall(North, 1.42, wardrobe(p::CLOUD))
                    .wall(North, 4.45, nightstand(p::WALL_CORAL))
                    .wall(West, 3.2, dresser(p::WALL_CORAL))
                    .stand(2.9, 2.4, 0.0, rug(2.0, 1.2, p::WALL_CORAL))
                    .ceiling(2.8, 2.2, pendant(p::WALL_CORAL))
            }),
            ("house.s1.guest", sun, |d| {
                d.wall(South, 4.0, bed(1.2, p::WALL_CORAL).scale(0.94))
                    .wall(South, 3.05, nightstand(p::ROOF_SEA))
                    .wall(South, 1.7, wardrobe(p::WALL_SKY))
                    .wall(North, 2.6, armchair(p::ROOF_SEA))
                    .stand(2.6, -2.2, 0.0, rug(1.6, 1.1, p::ROOF_SEA))
                    .ceiling(2.6, -2.3, pendant(p::WALL_BUTTER))
            }),
        ],
    );
    s.finish(|room| {
        let windows = match room {
            "house.s0.games" => Hanging::Blind(p::WALL_CORAL),
            "house.s0.galley" => Hanging::Blind(p::WALL_BUTTER),
            "house.s0.washroom" | "house.s1.bathroom" => Hanging::Blind(p::ROOF_SEA),
            "house.s1.lounge" | "house.s1.bedroom" => Hanging::Curtains(p::WALL_CORAL),
            "house.s1.guest" | "house.s1.snug" => Hanging::Curtains(p::ROOF_SEA),
            _ => Hanging::Nothing,
        };
        Finish {
            trim: p::CLOUD,
            windows,
            ..Finish::default()
        }
    });
    s.put(deck(8.7, 1.5), 0.85, 4.85, 0.0);
    s.put(boat(3.2, p::WALL_CORAL), 9.2, 7.4, 0.6);
    s.put(parasol(p::DOOR_RED), -8.8, 3.6, 0.0);
    s.put(deck_chair(p::ROOF_SEA), -9.8, 5.7, 0.2);
    s.put(deck_chair(p::WALL_BUTTER), -8.0, 5.7, -0.2);
    s.put(surfboard(p::WALL_BUTTER), 7.0, 2.9, -0.3);
    s.put(surfboard(p::WALL_CORAL), 7.9, 3.2, 0.2);
    s.put(surfboard(p::ROOF_SEA), 8.8, 2.9, 0.0);
    s.put(sandcastle(), -8.4, 9.4, 0.3);
    s.put(life_ring(), 5.6, 10.6, 0.0);
    s.home
}

/// A balcony along the whole front, on posts like a pier. Towels hang over its rail.
fn balcony() -> Vec<Fitting> {
    let (white, plank) = (paint(p::CLOUD), wood(p::WOOD_LIGHT));
    let (y, far) = (2.7, 5.25);
    let edges = [-5.2, -3.1, -1.25, 0.6, 1.75, 3.9, 5.2];
    let part = |i: usize| {
        let (a, b) = (edges[i], edges[i + 1]);
        let (x, w) = ((a + b) * 0.5, b - a);
        let mut s = Shape::new()
            .slab(
                v(x, y + 0.02, (4.0 + far) * 0.5),
                v(w, 0.12, far - 3.96),
                plank,
            )
            .slab(
                v(x, y + 0.92, far - 0.05),
                v(w, 0.09, 0.1),
                wood(p::WOOD_DARK),
            )
            .slab(v(x, y + 0.24, far - 0.05), v(w, 0.06, 0.06), white);
        let n = (w / 0.42).round();
        for k in 0..n as i32 {
            let x = a + w * (k as f32 + 0.5) / n;
            s = s.slab(v(x, y + 0.57, far - 0.05), v(0.05, 0.66, 0.04), white);
        }
        // The posts end in the sand. In front of the windows there is none.
        if i != 3 {
            let x = if i == 0 { a + 0.15 } else { a };
            s = s
                .stick(
                    v(x, 0.0, far - 0.1),
                    v(x, y, far - 0.1),
                    0.19,
                    0.85,
                    wood(p::WOOD_DARK),
                )
                .stick(
                    v(x, y - 0.7, far - 0.1),
                    v(x + 0.6, y, far - 0.1),
                    0.1,
                    1.0,
                    white,
                );
        }
        if i % 2 == 1 {
            let tone = cloth([p::DOOR_RED, p::WALL_BUTTER, p::BLOSSOM][i / 2]);
            let z = far + 0.03;
            for (x, w) in [(x - 0.1, 0.34), (x - 0.1, 0.12)] {
                let look = if w > 0.2 { tone } else { cloth(p::EYE_WHITE) };
                let z = if w > 0.2 { z } else { z + 0.01 };
                s = s.sheet(
                    [
                        v(x - w, y + 0.3, z),
                        v(x + w, y + 0.26, z),
                        v(x + w, y + 0.99, z),
                        v(x - w, y + 0.99, z),
                    ],
                    look,
                );
            }
        }
        fitting(s.done(), v(x, y - 0.1, 3.95))
    };
    (0..6).map(part).collect()
}
