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
    let wing = Coat {
        wall: (rose, BRICKS),
        roof: (slate.color, TILES),
        chimney: (rose.shade(0.85), BRICKS),
        trim: p::TRIM_CREAM,
        lit: 0.45,
        ..Coat::default()
    };
    s.coat(
        "hall",
        Coat {
            wall: (stone, Material::Stone),
            door: p::WALL_NAVY,
            ..wing
        },
    );
    s.coat("west", wing);
    s.coat("east", wing);
    let (hall, west, east) = (s.wing("hall"), s.wing("west"), s.wing("east"));
    let cream = paint(p::TRIM_CREAM);
    for w in [&hall, &west, &east] {
        s.fit(w.eaves(0.5, slate, p::TRIM_CREAM));
        s.fit(w.corners(0.4, grit(p::TRIM_CREAM.shade(0.94)), false));
    }
    // Towers on the four outer corners of the front and on the hall.
    let roof = Surface::new(p::ROOF_PLUM, Material::Tiles);
    let wing_tower = Style {
        wall: Surface::new(rose, BRICKS),
        roof,
        trim: p::TRIM_CREAM,
    };
    s.fit(west.turret(west.s, -west.c, 1.35, &wing_tower, true));
    s.fit(east.turret(east.s, east.c, 1.35, &wing_tower, true));
    let hall_tower = Style {
        wall: grit(stone),
        roof,
        trim: p::TRIM_CREAM,
    };
    s.fit(hall.turret(hall.s, -hall.c + 0.2, 1.1, &hall_tower, true));
    s.fit(hall.turret(hall.s, hall.c - 0.2, 1.1, &hall_tower, true));
    for w in [&hall, &west, &east] {
        for (side, bay) in [(1.0, 1), (1.0, 2), (-1.0, 1), (-1.0, 2)] {
            s.fit([w.dormer(
                side,
                w.bay(bay),
                0.2,
                &Style {
                    wall: cream,
                    roof: slate,
                    trim: p::WALL_NAVY,
                },
                (bay == 1) == (side > 0.0),
            )]);
        }
    }
    // The porch: four columns' worth of trim that hangs on the wall, with a balcony on top.
    let y = 2.95;
    for c in [-1.5, 1.5] {
        let mut part = Shape::new()
            .slab(hall.at(hall.s + 0.75, y, c), v(3.0, 0.32, 1.6), cream)
            .slab(
                hall.at(hall.s + 1.5, y + 0.95, c),
                v(3.0, 0.12, 0.14),
                cream,
            );
        for x in 0..5 {
            part = part.turned(
                hall.at(hall.s + 1.5, y + 0.15, c - 1.2 + 0.6 * x as f32),
                &[(0.09, 0.0), (0.12, 0.25), (0.05, 0.5), (0.09, 0.76)],
                5,
                cream,
            );
        }
        for x in [-1.3, 1.3] {
            part = part.stick(
                hall.at(hall.s, y - 1.0, c + x),
                hall.at(hall.s + 1.2, y - 0.1, c + x),
                0.2,
                1.2,
                cream,
            );
        }
        s.fit([fitting(part.done(), hall.at(hall.s - 0.1, y + 0.2, c))]);
    }
    // The coat of arms: a mole hill and a crossed-out spade.
    let arms = hall.at(hall.s + 0.06, 5.9, 1.5);
    s.fit([fitting(
        Shape::new()
            .slab(arms, v(1.5, 1.7, 0.12), shiny(p::MONEY))
            .slab(
                arms + Vec3::Z * 0.06,
                v(1.24, 1.42, 0.1),
                paint(p::WALL_NAVY),
            )
            .stick(
                arms + v(0.0, 0.55, 0.13),
                arms + v(0.0, -0.1, 0.13),
                0.08,
                1.0,
                wood(p::WOOD_LIGHT),
            )
            .slab(
                arms + v(0.0, -0.3, 0.13),
                v(0.36, 0.46, 0.05),
                shiny(p::METAL),
            )
            .stick(
                arms + v(-0.5, -0.55, 0.17),
                arms + v(0.5, 0.55, 0.17),
                0.12,
                1.0,
                paint(p::DOOR_RED),
            )
            .done(),
        hall.at(hall.s - 0.1, 5.9, 1.5),
    )]);
    s.chimneys(cream, 3);
    let (red, blue, green) = (p::DOOR_RED, p::WALL_NAVY, p::HEDGE);
    s.rooms(
        "hall",
        &[
            (p::WALL_BUTTER.shade(0.9), PLAIN),
            (red.mix(p::PAPER, 0.15), PLAIN),
            (green.mix(p::PAPER, 0.25), PLAIN),
            (p::WALL_LILAC, PLAIN),
        ],
        vec![
            vec![counter(3.0, p::CLOUD), stove(), shelf(1.8, true)],
            vec![
                banquet(5.0),
                rug(6.4, 2.0, red),
                clock(),
                armour(),
                chandelier(),
            ],
            vec![
                armour(),
                picture(blue),
                picture(green),
                rug(3.6, 2.4, red),
                chandelier(),
            ],
            vec![
                shelf(1.8, false),
                shelf(1.8, false),
                lamp(p::MONEY),
                armchair(green),
                rug(3.4, 2.0, green),
            ],
            vec![
                piano(),
                sofa(2.4, red),
                armchair(red),
                picture(p::MONEY),
                rug(4.0, 2.4, blue),
            ],
            vec![
                four_poster(blue),
                wardrobe(p::WALL_ROSE),
                lamp(p::MONEY),
                clock(),
            ],
            vec![crates(), wardrobe(p::WOOD_LIGHT)],
            vec![
                picture(red),
                picture(blue),
                armour(),
                rug(4.0, 2.0, p::WALL_LILAC),
            ],
            vec![bed(1.7, red), bath(), plant(1.2)],
            vec![barrel(), barrel()],
            vec![shelf(1.8, true), crates()],
            vec![washer(), barrel()],
        ],
    );
    let papers = [
        (p::BLOSSOM.mix(p::PAPER, 0.35), PLAIN),
        (p::WALL_TEAL, PLAIN),
        (p::WALL_BUTTER, PLAIN),
    ];
    for id in ["west", "east"] {
        s.rooms(
            id,
            &papers,
            vec![
                vec![
                    sofa(2.2, blue),
                    lamp(p::MONEY),
                    plant(1.2),
                    rug(3.2, 2.2, blue),
                ],
                vec![armchair(green), picture(green), rug(3.2, 2.2, red)],
                vec![bath(), toilet(), wardrobe(p::CLOUD)],
                vec![
                    bed(1.6, green),
                    wardrobe(p::WALL_BUTTER),
                    lamp(p::BLOSSOM),
                    rug(2.8, 1.8, p::BLOSSOM),
                ],
                vec![bunk(red, blue)],
                vec![
                    bed(1.6, p::WALL_LILAC),
                    wardrobe(p::WALL_ROSE),
                    plant(1.1),
                    rug(3.0, 2.0, p::WALL_LILAC),
                ],
            ],
        );
    }
    // The fountain and the hedges fill the places that the guards walk around.
    s.put(fountain(2.35), 0.0, 15.5, 0.0);
    // The mole starts behind the first one, which is low so that the house shows above it.
    for (from, to, heights) in [
        (-24.0, -10.0, &[0.45, 0.45, 1.1, 1.7][..]),
        (10.0, 20.0f32, &[1.7, 1.7, 1.7]),
    ] {
        let w = (to - from) / heights.len() as f32;
        for (i, h) in heights.iter().enumerate() {
            let x = from + w * (i as f32 + 0.5);
            s.put(box_hedge(w, *h, 1.9, 80 + i as u32), x, -19.0, 0.0);
        }
    }
    for x in [-1.0f32, 1.0] {
        s.put(statue(), x * 6.6, 16.0, -x * 0.5);
        s.put(street_lamp(), x * 4.2, 21.6, 0.0);
        s.put(street_lamp(), x * 5.4, 9.9, 0.0);
        s.put(urn(), x * 3.4, 6.75, 0.0);
    }
    // The residents wait to the left of the fountain.
    s.put(bench(p::TRIM_CREAM), 5.2, 19.2, -2.5);
    s.put(bench(p::TRIM_CREAM), -8.4, 19.0, 2.3);
    s.home
}
