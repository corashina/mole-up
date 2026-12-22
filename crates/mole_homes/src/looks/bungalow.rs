use super::*;

/// Mint walls, a coral roof and a pink flamingo in the heat of noon.
pub fn bungalow(house: &House) -> Home {
    let grounds = Grounds {
        lawn: (hex(0x6FB24A), hex(0xA3CF5C)),
        path: p::CONCRETE,
        plants: 0.7,
        fence: Fence::Pickets(p::WALL_SKY.mix(p::CLOUD, 0.55)),
        trees: Trees::Palms,
        land: Land {
            near: hex(0x8DB554),
            far: hex(0x5E9A58),
            hills: 0.6,
            neighbours: 0.85,
        },
        clutter: false,
        ..Grounds::default()
    };
    let noon = light(
        v(0.45, 0.8, 0.62),
        (hex(0xFFF6DA), 1.7),
        (hex(0x9CC9F5), 0.72),
        (hex(0xC5B48C), 0.5),
        hex(0x2F93E0),
        hex(0xBFE8F2),
        0.005,
    );
    let mut s = Site::new(
        house,
        crook(house, (0.02, 0.0), 0.006, 0.03, 0.16),
        grounds,
        noon,
    );
    let coral = p::WALL_CORAL.shade(0.92);
    s.coat(
        "main",
        Coat {
            wall: (p::WALL_MINT, PLAIN),
            roof: (coral, TILES),
            trim: p::CLOUD,
            door: p::WALL_BUTTER,
            shutters: Some(p::WALL_CORAL),
            ..Coat::default()
        },
    );
    s.coat(
        "garage",
        Coat {
            wall: (p::CLOUD, BOARDS),
            roof: (p::METAL, PLAIN),
            trim: p::WALL_CORAL,
            door: p::WALL_BUTTER,
            ..Coat::default()
        },
    );
    let (w, garage) = (s.wing("main"), s.wing("garage"));
    let door = w.doors()[0];
    s.fit(w.eaves(0.7, tiles(coral), p::CLOUD));
    s.fit([w.lantern(door, 0.8)]);
    s.fit(garage.parapet(0.22, 0.12, paint(p::WALL_CORAL)));
    // A star on the garage and an aerial on the roof.
    let mut star = Shape::new();
    for i in 0..5 {
        let a = i as f32 * std::f32::consts::TAU / 5.0 + std::f32::consts::FRAC_PI_2;
        star = star.stick(
            Vec3::ZERO,
            v(a.cos() * 0.62, a.sin() * 0.62, 0.0),
            0.26,
            0.05,
            shiny(p::WALL_BUTTER),
        );
    }
    let front = garage.at(garage.s + 0.12, garage.top + 0.1, 0.0);
    s.fit([fitting(
        Shape::new()
            .with(&star.0, front + Vec3::Z * 0.1, 0.0)
            .done(),
        front - Vec3::Z * 0.3,
    )]);
    let foot = w.at(0.0, w.top + w.block.roof.height, -3.2);
    let tin = shiny(p::METAL_DARK);
    let mut aerial = Shape::new().stick(foot, foot + Vec3::Y * 1.5, 0.05, 1.0, tin);
    for (y, l) in [(0.9, 0.55), (1.15, 0.45), (1.4, 0.32)] {
        aerial = aerial.stick(foot + v(-l, y, 0.0), foot + v(l, y, 0.0), 0.04, 1.0, tin);
    }
    s.fit([fitting(aerial.done(), foot)]);
    s.rooms(
        "main",
        &[
            (p::WALL_BUTTER.mix(p::CLOUD, 0.3), PLAIN),
            (p::WALL_CORAL.mix(p::CLOUD, 0.45), PLAIN),
        ],
        vec![
            vec![
                bed(1.6, p::WALL_CORAL),
                wardrobe(p::CLOUD),
                bath(),
                toilet(),
                counter(1.8, p::WALL_CORAL),
                fridge(p::WALL_MINT),
                washer(),
                lamp(p::WALL_BUTTER),
                pendant(p::WALL_TEAL),
            ],
            vec![
                television(),
                sofa(2.2, p::WALL_BUTTER),
                plant(1.4),
                lamp(p::BLOSSOM),
                shelf(1.2, false),
                picture(p::WALL_TEAL),
                table(1.5),
                rug(2.8, 1.8, p::WALL_TEAL),
                armchair(p::WALL_TEAL),
                pendant(p::DOOR_RED),
            ],
        ],
    );
    s.rooms(
        "garage",
        &[(p::CONCRETE, PLAIN)],
        vec![vec![
            car(p::WALL_SKY),
            workbench(1.6),
            shelf(1.2, true),
            crates(),
        ]],
    );
    for (x, z, yaw) in [(-7.6, 9.6, 0.4), (-6.6, 10.4, -0.5), (-8.4, 10.8, 1.4)] {
        s.put(flamingo(), x, z, yaw);
    }
    s.put(paddling_pool(), -14.4, -1.0, 0.0);
    s.put(barbecue(), 14.6, -3.2, -0.8);
    s.put(parasol(p::WALL_CORAL), 14.6, 1.0, 0.0);
    s.put(deck_chair(p::WALL_TEAL), 14.3, 2.9, 0.3);
    s.put(bins(), 9.5, 0.6, 1.57);
    s.home
}
