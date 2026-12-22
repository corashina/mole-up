use super::*;

/// Sky blue on stilts with a sea-green roof. Sand all around, and the sea behind it at sunset.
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
    let w = s.wing("house");
    let door = w.doors()[0];
    s.fit(w.eaves(0.75, sea, p::CLOUD));
    s.fit(w.corners(0.2, paint(p::CLOUD), false));
    s.fit(w.gable_timbers(p::CLOUD));
    let dormer = Style {
        wall: boards(p::CLOUD),
        roof: sea,
        trim: p::WALL_CORAL,
    };
    s.fit([
        w.dormer(1.0, 2.6, 0.2, &dormer, true),
        w.dormer(1.0, -2.6, 0.2, &dormer, false),
    ]);
    // A balcony along the front, one length for each bay.
    let y = w.base + w.block.storey_height;
    for bay in 0..w.block.bays {
        let c = w.bay(bay);
        let half = w.c / w.block.bays as f32;
        let mut deck = Shape::new().slab(
            w.at(w.s + 0.6, y + 0.1, c),
            v(half * 2.0, 0.12, 1.2),
            wood(p::WOOD_LIGHT),
        );
        for h in [0.62, 1.0] {
            deck = deck.slab(
                w.at(w.s + 1.16, y + h, c),
                v(half * 2.0, 0.07, 0.07),
                paint(p::CLOUD),
            );
        }
        for x in [-0.98, -0.33, 0.33, 0.98] {
            deck = deck.slab(
                w.at(w.s + 1.16, y + 0.55, c + x * half),
                v(0.07, 0.9, 0.07),
                paint(p::CLOUD),
            );
        }
        deck = deck.stick(
            w.at(w.s, y - 0.7, c),
            w.at(w.s + 1.0, y + 0.02, c),
            0.1,
            1.0,
            paint(p::CLOUD),
        );
        if bay % 2 == 0 {
            // Towels hung out to dry.
            let tone = cloth([p::DOOR_RED, p::WALL_BUTTER, p::BLOSSOM][bay as usize / 2 % 3]);
            let q = [(-0.3, 0.42), (0.3, 0.42), (0.3, 1.04), (-0.3, 1.04)]
                .map(|(x, h)| w.at(w.s + 1.22, y + h, c + x));
            deck = deck.sheet(q, tone);
        }
        s.fit([fitting(deck.done(), w.at(w.s - 0.05, y + 0.1, c))]);
    }
    s.rooms(
        "house",
        &[
            (p::CLOUD, BOARDS),
            (p::WALL_SKY.mix(p::CLOUD, 0.5), BOARDS),
            (p::WALL_BUTTER.mix(p::CLOUD, 0.45), BOARDS),
        ],
        vec![
            vec![
                counter(2.2, p::ROOF_SEA),
                fridge(p::CLOUD),
                stove(),
                shelf(1.2, true),
                washer(),
            ],
            vec![
                table(1.8),
                rug(3.0, 1.9, p::ROOF_SEA),
                sofa(2.0, p::WALL_CORAL),
                hammock(p::DOOR_RED),
                picture(p::ROOF_SEA),
                plant(1.2),
            ],
            vec![
                sofa(1.8, p::WALL_SKY),
                lamp(p::WALL_CORAL),
                plant(1.1),
                television(),
            ],
            vec![bath(), toilet(), wardrobe(p::WALL_SKY), washer()],
            vec![
                bed(1.6, p::ROOF_SEA),
                bunk(p::WALL_CORAL, p::WALL_BUTTER),
                wardrobe(p::CLOUD),
                rug(2.6, 1.6, p::WALL_CORAL),
                pendant(p::WALL_BUTTER),
            ],
            vec![
                bed(1.2, p::WALL_CORAL),
                shelf(1.1, false),
                armchair(p::WALL_BUTTER),
                plant(1.0),
            ],
        ],
    );
    s.put(
        steps(w.floor(), 1.5, p::WOOD_LIGHT),
        door.1,
        w.s + 0.05,
        0.0,
    );
    s.put(boat(3.4, p::WALL_CORAL), 11.5, 11.5, 0.5);
    s.put(parasol(p::DOOR_RED), -11.4, 4.0, 0.0);
    s.put(deck_chair(p::ROOF_SEA), -12.4, 5.6, 0.2);
    s.put(deck_chair(p::WALL_BUTTER), -10.8, 5.6, -0.2);
    s.put(surfboard(p::WALL_BUTTER), 11.2, -4.6, -0.3);
    s.put(surfboard(p::WALL_CORAL), 12.0, -4.3, 0.2);
    s.put(surfboard(p::ROOF_SEA), 12.8, -4.7, 0.0);
    s.put(sandcastle(), -5.4, 11.6, 0.3);
    s.put(life_ring(), 6.0, 15.4, 0.0);
    s.put(campfire(), 13.0, 3.4, 0.9);
    s.put(fairy_lights(5.0), -12.0, 11.4, 0.3);
    s.home
}
