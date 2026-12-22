use super::*;

/// Red brick, plum tiles, white shutters and flowers everywhere at midday.
pub fn brick_cottage(house: &House) -> Home {
    let grounds = Grounds {
        plants: 1.5,
        ..Grounds::default()
    };
    let mut s = Site::new(
        house,
        crook(house, (0.035, -0.012), 0.018, 0.025, 0.3),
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
    let w = s.wing("cottage");
    let door = w.doors()[0];
    let roof = tiles(p::ROOF_PLUM);
    s.fit(w.eaves(0.5, roof, p::TRIM_CREAM));
    s.fit(w.corners(0.3, grit(p::PATH_STONE), true));
    let dormer = Style {
        wall: paint(p::TRIM_CREAM),
        roof,
        trim: p::WALL_TEAL,
    };
    s.fit([
        w.lantern(door, 0.85),
        w.dormer(1.0, w.bay(0) + 0.3, 0.22, &dormer, true),
        w.dormer(1.0, w.bay(2) + 0.5, 0.22, &dormer, false),
        w.dormer(-1.0, 0.0, 0.22, &dormer, false),
    ]);
    s.chimneys(grit(p::PATH_STONE), 2);
    s.rooms(
        "cottage",
        &[(p::WALL_BUTTER.mix(p::PAPER, 0.35), PLAIN)],
        vec![vec![
            stove(),
            counter(2.0, p::WALL_TEAL),
            bed(1.5, p::BLOSSOM),
            wardrobe(p::WALL_SKY),
            shelf(1.3, true),
            sofa(1.8, p::WALL_CORAL),
            clock(),
            picture(p::WALL_TEAL),
            plant(1.0),
            table(1.5),
            rug(2.8, 1.8, p::WALL_CORAL),
            armchair(p::WALL_LILAC),
            pendant(p::WALL_CORAL),
            pendant(p::WALL_TEAL),
        ]],
    );
    s.put(well(), 9.6, 2.0, 0.4);
    s.put(rose_arch(), 4.6, 11.2, 0.0);
    s.put(beehives(), -10.6, -9.6, 0.5);
    s.put(vegetables(3.4, 2.6), 9.8, -4.6, 0.0);
    s.put(pots(), 2.2, 4.1, 0.0);
    s.home
}
