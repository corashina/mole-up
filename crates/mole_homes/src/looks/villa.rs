use super::*;

/// Lilac plaster, clipped hedges and a glasshouse full of plants on a spring morning.
pub fn garden_villa(house: &House) -> Home {
    let grounds = Grounds {
        lawn: (hex(0x5AA048), hex(0x8FCB5E)),
        plants: 1.5,
        fence: Fence::Hedge,
        trees: Trees::Clipped,
        clutter: false,
        ..Grounds::default()
    };
    let spring = light(
        v(0.55, 0.66, 0.55),
        (hex(0xFFF0CE), 1.5),
        (hex(0xB4C2F6), 0.7),
        (hex(0xA9B58C), 0.46),
        hex(0x74B4EC),
        hex(0xF6E6EE),
        0.007,
    );
    let mut s = Site::new(
        house,
        crook(house, (-0.018, 0.008), -0.008, 0.02, 0.3),
        grounds,
        spring,
    );
    s.coat(
        "villa",
        Coat {
            wall: (p::WALL_LILAC.mix(p::CLOUD, 0.12), PLAIN),
            roof: (p::ROOF_SLATE, TILES),
            chimney: (p::CLOUD, PLAIN),
            door: p::BLOSSOM,
            shutters: Some(p::HEDGE),
            flowers: true,
            lit: 0.0,
            ..Coat::default()
        },
    );
    s.coat(
        "conservatory",
        Coat {
            wall: (p::CLOUD, PLAIN),
            roof: (p::WINDOW_GLASS, Material::Shiny),
            trim: p::CLOUD,
            ..Coat::default()
        },
    );
    let (w, glass) = (s.wing("villa"), s.wing("conservatory"));
    let slate = tiles(p::ROOF_SLATE);
    let door = w.doors()[0];
    s.fit(w.eaves(0.6, slate, p::TRIM_CREAM));
    s.fit(w.corners(0.32, grit(p::TRIM_CREAM), true));
    let white = paint(p::CLOUD);
    let dormer = Style {
        wall: white,
        roof: slate,
        trim: p::TRIM_CREAM,
    };
    for c in [w.bay(0) + 0.2, w.bay(2), w.bay(4) - 0.2] {
        s.fit([w.dormer(1.0, c, 0.2, &dormer, false)]);
    }
    s.fit([
        w.dormer(-1.0, w.bay(1), 0.2, &dormer, false),
        w.dormer(-1.0, w.bay(3), 0.2, &dormer, false),
    ]);
    s.fit([w.porch(
        door,
        2.4,
        &Style {
            wall: paint(p::TRIM_CREAM),
            roof: slate,
            trim: p::TRIM_CREAM,
        },
    )]);
    s.fit(glass.parapet(0.3, 0.1, white));
    s.chimneys(grit(p::PATH_STONE), 3);
    // Climbing roses on the front.
    for (c, h) in [(w.bay(2) - 1.25, 3.4), (w.bay(2) + 1.25, 4.3)] {
        for i in 0..(h / 0.5) as i32 {
            let y = 0.3 + i as f32 * 0.5;
            let at = w.at(w.s + 0.05, y, c + 0.22 * (i as f32 * 1.7).sin());
            let mut leaf =
                Shape::new().blob(at, v(0.34, 0.33, 0.13), leaves(p::HEDGE.mix(p::GRASS, 0.3)));
            mole_art::house::kit::blossom(
                &mut leaf.0,
                at + v(0.1, 0.08, 0.14),
                Vec3::Z,
                0.13,
                cloth(p::DOOR_RED),
                paint(p::MONEY),
            );
            s.fit([fitting(leaf.done(), at - Vec3::Z * 0.12)]);
        }
    }
    s.rooms(
        "villa",
        &[
            (p::BLOSSOM.mix(p::CLOUD, 0.5), PLAIN),
            (p::WALL_BUTTER.mix(p::CLOUD, 0.3), PLAIN),
            (p::WALL_MINT, PLAIN),
            (p::WALL_SKY, PLAIN),
        ],
        vec![
            vec![
                counter(2.4, p::WALL_MINT),
                stove(),
                fridge(p::CLOUD),
                shelf(1.4, true),
                table(2.0),
                rug(3.2, 2.0, p::WALL_LILAC),
                clock(),
                washer(),
                pendant(p::BLOSSOM),
            ],
            vec![
                piano(),
                sofa(2.2, p::BLOSSOM),
                armchair(p::WALL_LILAC),
                shelf(1.6, false),
                lamp(p::WALL_BUTTER),
                plant(1.4),
                picture(p::HEDGE),
                rug(3.2, 2.0, p::BLOSSOM),
                rug(3.0, 2.0, p::WALL_MINT),
                table(1.3),
                pendant(p::MONEY),
            ],
            vec![
                bath(),
                toilet(),
                bed(1.4, p::WALL_BUTTER),
                wardrobe(p::CLOUD),
                shelf(1.2, false),
                lamp(p::BLOSSOM),
                rug(2.6, 1.8, p::BLOSSOM),
            ],
            vec![
                four_poster(p::WALL_LILAC),
                wardrobe(p::WALL_BUTTER),
                plant(1.2),
                picture(p::BLOSSOM),
                bunk(p::WALL_SKY, p::BLOSSOM),
                rug(2.8, 1.8, p::WALL_LILAC),
                pendant(p::BLOSSOM),
            ],
        ],
    );
    s.rooms(
        "conservatory",
        &[(p::CLOUD, PLAIN)],
        vec![vec![
            plant(1.8),
            plant(1.3),
            armchair(p::HEDGE),
            plant(1.6),
            plant(2.0),
            plant(1.2),
            table(1.2),
        ]],
    );
    s.put(hedge_snail(), -8.6, 11.8, -0.4);
    s.put(rose_arch(), 0.0, 17.0, 0.0);
    s.put(fountain(1.3), 6.4, 12.4, 0.0);
    s.put(bench(p::TRIM_CREAM), 10.0, 14.2, -2.6);
    // The pond that the guards walk around, and the long hedge.
    for (i, k) in [(1.0f32, 1.0f32), (1.0, -1.0), (-1.0, 1.0), (-1.0, -1.0)] {
        s.put(
            water([2.5, 2.0], [i, k], true),
            -13.5 + i * 1.25,
            11.0 + k,
            0.0,
        );
    }
    for i in 0..8 {
        s.put(
            box_hedge(2.0, 1.3, 1.0, 60 + i),
            15.5,
            -9.0 + 2.0 * i as f32,
            std::f32::consts::FRAC_PI_2,
        );
    }
    s.put(statue(), -16.4, 4.0, 1.2);
    s.home
}
