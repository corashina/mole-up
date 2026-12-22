use super::*;

/// Teal boards and a rusty roof on a fresh morning. Garden tools spill out of it.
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
        crook(house, (0.075, 0.02), 0.03, 0.035, 0.16),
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
    let w = s.wing("shed");
    let door = w.doors()[0];
    s.fit(w.eaves(0.42, boards(p::ROOF_BRICK), p::TRIM_CREAM));
    s.fit(w.corners(0.16, paint(p::TRIM_CREAM), false));
    s.fit([w.lantern(door, 0.8)]);
    // A weather cock, and a horseshoe-sized patch where a board was mended.
    s.fit([
        fitting(
            Shape::new()
                .stick(
                    w.at(0.0, w.top + 1.2, 1.9),
                    w.at(0.0, w.top + 2.1, 1.9),
                    0.05,
                    1.0,
                    shiny(p::METAL_DARK),
                )
                .with(&cockerel(), w.at(0.0, w.top + 2.05, 1.9), 0.5)
                .done(),
            w.at(0.0, w.top + 1.1, 1.9),
        ),
        fitting(
            Shape::new()
                .slab(
                    w.at(w.s + 0.04, 1.5, 2.3),
                    v(0.5, 0.2, 0.05),
                    wood(p::WOOD_LIGHT),
                )
                .slab(
                    w.at(w.s + 0.05, 1.22, 2.22),
                    v(0.62, 0.18, 0.05),
                    wood(p::ROOT),
                )
                .done(),
            w.at(w.s - 0.02, 1.4, 2.25),
        ),
    ]);
    s.rooms(
        "shed",
        &[(p::WOOD_LIGHT.shade(1.05), BOARDS)],
        vec![vec![
            workbench(1.7),
            shelf(1.3, true),
            mower(),
            crates(),
            barrel(),
            sacks(p::ROOT),
            pendant(p::DOOR_RED),
        ]],
    );
    s.put(vegetables(3.6, 2.4), 7.6, -3.4, 0.05);
    s.put(scarecrow(), 7.6, -5.4, 0.3);
    s.put(pots(), 1.6, 3.0, 0.2);
    s.put(logs(), -3.6, -3.4, 0.1);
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
