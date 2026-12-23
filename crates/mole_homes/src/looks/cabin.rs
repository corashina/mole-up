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
        crook(house, (-0.05, 0.015), -0.025, 0.02, 0.24),
        grounds,
        gold,
    );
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
    let w = s.wing("cabin");
    let door = w.doors()[0];
    s.fit(w.eaves(0.62, tiles(p::ROOF_MOSS), p::WOOD_DARK));
    s.fit(w.gable_timbers(p::WOOD_DARK));
    s.fit([w.lantern(door, -0.85)]);
    // Log ends that stick out at the corners.
    for (i, k) in [(1.0f32, 1.0f32), (1.0, -1.0), (-1.0, 1.0), (-1.0, -1.0)] {
        let mut logs = Shape::new();
        for j in 0..6 {
            let y = w.base + 0.4 + j as f32 * 0.4;
            let (a, b) = if j % 2 == 0 {
                (
                    w.at(i * (w.s - 0.12), y, k * (w.c - 0.1)),
                    w.at(i * (w.s - 0.12), y, k * (w.c + 0.3)),
                )
            } else {
                (
                    w.at(i * (w.s - 0.1), y, k * (w.c - 0.12)),
                    w.at(i * (w.s + 0.3), y, k * (w.c - 0.12)),
                )
            };
            logs = logs.stick(a, b, 0.3, 1.0, wood(p::WALL_HONEY.shade(0.85)));
        }
        s.fit([fitting(
            logs.done(),
            w.at(i * (w.s - 0.05), w.base + 1.4, k * (w.c - 0.05)),
        )]);
    }
    // Antlers over the door: twigs, nobody was hurt for them.
    let twig = wood(p::ROOT);
    let mut antlers = Shape::new().slab(v(0.0, 0.0, 0.02), v(0.3, 0.36, 0.06), wood(p::WOOD_DARK));
    for x in [-1.0, 1.0] {
        antlers = antlers
            .stick(
                v(0.05 * x, 0.05, 0.05),
                v(0.42 * x, 0.3, 0.16),
                0.06,
                0.7,
                twig,
            )
            .stick(
                v(0.42 * x, 0.3, 0.16),
                v(0.46 * x, 0.62, 0.14),
                0.05,
                0.4,
                twig,
            )
            .stick(
                v(0.22 * x, 0.18, 0.1),
                v(0.22 * x, 0.46, 0.14),
                0.05,
                0.4,
                twig,
            );
    }
    s.fit([fitting(
        Shape::new()
            .with(
                &antlers.0,
                w.at(0.3, w.top + 0.62, w.c + 0.1),
                std::f32::consts::FRAC_PI_2,
            )
            .done(),
        w.at(0.3, w.top + 0.5, w.c - 0.05),
    )]);
    // Crossed paddles beside the door.
    let mut paddles = Shape::new();
    for x in [-1.0f32, 1.0] {
        let (low, high) = (v(-0.55 * x, -0.6, 0.06), v(0.5 * x, 0.6, 0.06 + 0.03 * x));
        paddles = paddles
            .stick(low, high, 0.07, 1.0, wood(p::WOOD_LIGHT))
            .stick(
                low.lerp(high, 0.02),
                low.lerp(high, 0.34),
                0.2,
                0.8,
                paint(p::DOOR_RED),
            );
    }
    let wall = w.at(w.s, w.base + 1.5, w.bay(2));
    s.fit([fitting(
        Shape::new().with(&paddles.0, wall, 0.0).done(),
        wall - Vec3::Z * 0.05,
    )]);
    s.rooms(
        "cabin",
        &[
            (p::WALL_HONEY.shade(1.12), BOARDS),
            (p::WALL_BUTTER.shade(0.95), BOARDS),
            (p::WALL_HONEY.shade(1.12), BOARDS),
        ],
        cabin_rooms(w.block.inner_walls.len() + 1),
    );
    s.put(
        steps(w.floor(), 1.5, p::WOOD_LIGHT),
        door.1,
        w.s + 0.05,
        0.0,
    );
    s.put(canoe(3.8, p::DOOR_RED), 8.6, -8.6, 0.5);
    s.put(campfire(), -9.4, 2.0, 0.4);
    s.put(logs(), 2.9, -3.5, std::f32::consts::PI);
    s.put(picnic_table(), 9.6, 1.4, 1.3);
    s.home
}

/// Furniture for a cabin with one, two or three rooms.
fn cabin_rooms(rooms: usize) -> Vec<Vec<Item>> {
    let night = vec![
        bunk(p::DOOR_RED, p::WALL_NAVY),
        bed(1.1, p::HEDGE),
        shelf(1.0, false),
    ];
    let day = vec![
        stove(),
        counter(1.5, p::HEDGE),
        barrel(),
        table(1.3),
        rug(2.4, 1.6, p::DOOR_RED),
        pendant(p::MONEY),
    ];
    let front = vec![
        armchair(p::DOOR_RED),
        picture(p::HEDGE),
        lamp(p::WALL_BUTTER),
        shelf(1.1, true),
    ];
    match rooms {
        1 => vec![[night, day, front].concat()],
        2 => vec![night, [day, front].concat()],
        _ => vec![night, day, front],
    }
}
