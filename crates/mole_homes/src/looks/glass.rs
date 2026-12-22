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
        (-6.0, 9.4),
        (-0.6, 9.4),
        (-6.0, 14.8),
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
