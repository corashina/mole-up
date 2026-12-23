use super::*;

/// Cream stone and a red barn with hay, a tractor and pumpkins in autumn.
pub fn farmhouse(house: &House) -> Home {
    let grounds = Grounds {
        lawn: (hex(0x8F9A46), hex(0xBDB558)),
        stripe: 2.0,
        path: p::SOIL_TOPSOIL.mix(p::PATH_STONE, 0.6),
        plants: 0.8,
        fence: Fence::Rails(p::WOOD_LIGHT.shade(0.85)),
        trees: Trees::Autumn,
        land: Land {
            near: hex(0xC9A94C),
            far: hex(0xA9683A),
            hills: 0.9,
            neighbours: 0.0,
        },
        clutter: false,
        ..Grounds::default()
    };
    let autumn = light(
        v(-0.6, 0.5, 0.6),
        (hex(0xFFD08A), 1.6),
        (hex(0xA6AEE0), 0.6),
        (hex(0xB08C64), 0.46),
        hex(0x6FA0CF),
        hex(0xFFE6BC),
        0.008,
    );
    let mut s = Site::new(
        house,
        crook(house, (0.02, 0.012), 0.006, 0.014, 0.42),
        grounds,
        autumn,
    );
    let thatch = Surface::new(p::HAY.shade(0.78), Material::Fur);
    s.coat(
        "house",
        Coat {
            wall: (p::TRIM_CREAM.mix(p::PATH_STONE, 0.45), Material::Stone),
            roof: (thatch.color, thatch.material),
            chimney: (p::PATH_STONE.shade(0.9), Material::Stone),
            trim: p::WOOD_DARK,
            door: p::HEDGE,
            shutters: Some(p::ROOF_BRICK),
            flowers: true,
            lit: 0.2,
            ..Coat::default()
        },
    );
    s.coat(
        "barn",
        Coat {
            wall: (p::WALL_BARN, BOARDS),
            roof: (p::METAL.mix(p::ROOF_BRICK, 0.25), BOARDS),
            trim: p::TRIM_CREAM,
            door: p::WALL_BARN.shade(0.8),
            ..Coat::default()
        },
    );
    let (w, barn) = (s.wing("house"), s.wing("barn"));
    let door = w.doors()[0];
    let tin = boards(p::METAL.mix(p::ROOF_BRICK, 0.25));
    s.fit(w.eaves(0.8, thatch, p::WOOD_DARK));
    s.fit(w.gable_timbers(p::WOOD_DARK));
    let cream = grit(p::TRIM_CREAM);
    for (side, bay) in [(1.0, 0), (1.0, 2), (1.0, 4), (-1.0, 1), (-1.0, 4)] {
        s.fit([w.dormer(
            side,
            w.bay(bay),
            0.2,
            &Style {
                wall: cream,
                roof: thatch,
                trim: p::WOOD_DARK,
            },
            bay == 2,
        )]);
    }
    s.fit([w.porch(
        door,
        2.4,
        &Style {
            wall: paint(p::WOOD_DARK),
            roof: thatch,
            trim: p::WOOD_DARK,
        },
    )]);
    s.fit(barn.eaves(0.6, tin, p::TRIM_CREAM));
    s.fit(barn.corners(0.24, paint(p::TRIM_CREAM), false));
    // White crosses on the barn's sides, and an owl's window under the roof.
    let white = paint(p::TRIM_CREAM);
    for end in [1.0f32, -1.0] {
        let c = end * (barn.c + 0.1);
        for a in [-1.9f32, 1.9] {
            let at = |s: f32, y: f32| barn.at(a + s, y, c);
            let cross = Shape::new()
                .stick(at(-1.4, 0.4), at(1.4, 3.2), 0.2, 1.0, white)
                .stick(at(1.4, 0.4), at(-1.4, 3.2), 0.2, 1.0, white)
                .stick(at(-1.4, 0.35), at(1.4, 0.35), 0.2, 1.0, white)
                .stick(at(-1.4, 3.25), at(1.4, 3.25), 0.2, 1.0, white);
            s.fit([fitting(
                cross.done(),
                barn.at(a, 2.2, end * (barn.c - 0.05)),
            )]);
        }
        let hatch = barn.at(0.0, barn.top + 0.9, c);
        s.fit([fitting(
            Shape::new()
                .slab(hatch, v(1.1, 1.1, 0.08), white)
                .slab(
                    hatch + Vec3::Z * (end * 0.04),
                    v(0.82, 0.82, 0.08),
                    paint(p::INK),
                )
                .done(),
            barn.at(0.0, barn.top + 0.7, end * (barn.c - 0.05)),
        )]);
    }
    s.chimneys(grit(p::PATH_STONE.shade(0.8)), 2);
    s.rooms(
        "house",
        &[
            (p::WALL_BUTTER.mix(p::PAPER, 0.4), PLAIN),
            (p::WOOD_LIGHT, BOARDS),
            (p::WALL_MINT, PLAIN),
            (p::WALL_CORAL.mix(p::PAPER, 0.4), PLAIN),
        ],
        vec![
            vec![
                stove(),
                counter(2.4, p::HEDGE),
                shelf(1.6, true),
                sacks(p::ROOT),
                barrel(),
                barrel(),
                fridge(p::WALL_BUTTER),
            ],
            vec![
                table(2.2),
                table(2.2),
                clock(),
                shelf(1.6, true),
                picture(p::HEDGE),
                rug(4.0, 1.8, p::ROOF_BRICK),
                pendant(p::MONEY),
                pendant(p::MONEY),
            ],
            vec![
                sofa(2.2, p::ROOF_BRICK),
                armchair(p::HEDGE),
                television(),
                lamp(p::WALL_BUTTER),
                plant(1.0),
                shelf(1.3, false),
            ],
            vec![
                bath(),
                toilet(),
                washer(),
                wardrobe(p::WOOD_LIGHT),
                bed(1.2, p::HEDGE),
            ],
            vec![
                bunk(p::DOOR_RED, p::HEDGE),
                bunk(p::WALL_SKY, p::WALL_BUTTER),
                shelf(1.3, false),
                rug(3.4, 1.7, p::WALL_TEAL),
            ],
            vec![
                bed(1.7, p::ROOF_BRICK),
                wardrobe(p::HEDGE),
                clock(),
                lamp(p::BLOSSOM),
                rug(2.8, 1.8, p::WALL_BUTTER),
            ],
        ],
    );
    s.rooms(
        "barn",
        &[(p::WOOD_LIGHT.shade(0.9), BOARDS)],
        vec![vec![
            hay(),
            hay(),
            workbench(1.8),
            barrel(),
            sacks(p::HAY),
            crates(),
            hay(),
            pendant(p::DOOR_RED),
        ]],
    );
    s.put(tractor(p::HEDGE), 0.4, -12.4, 0.8);
    s.put(wind_pump(), -19.6, -13.6, 0.4);
    s.put(hay_stack(), 12.6, 12.6, 0.4);
    s.put(hay_stack(), 9.4, -11.6, 1.2);
    s.put(pumpkins(), -11.6, 11.8, 0.2);
    s.put(pumpkins(), -14.2, 12.6, 1.4);
    s.put(scarecrow(), -12.4, 14.6, 0.2);
    s.put(vegetables(5.0, 2.5), -6.5, -16.8, 0.0);
    s.put(milk_churns(), -3.6, 4.9, 0.0);
    s.put(well(), -20.6, 2.0, 0.6);
    s.home
}
