use super::*;

/// Tall navy brick with lit windows at dusk, on a street with other tall houses.
pub fn town_house(house: &House) -> Home {
    let grounds = Grounds {
        lawn: (hex(0x4E7F55), hex(0x6C9C62)),
        path: p::CONCRETE.shade(0.9),
        plants: 0.7,
        fence: Fence::Iron,
        trees: Trees::Clipped,
        land: Land {
            near: hex(0x7F8399),
            far: hex(0x4D5578),
            hills: 0.35,
            neighbours: 2.3,
        },
        clutter: false,
        ..Grounds::default()
    };
    let dusk = light(
        v(-0.62, 0.52, 0.6),
        (hex(0xFFB68C), 1.4),
        (hex(0x979CEE), 0.86),
        (hex(0x7F7296), 0.5),
        hex(0x3B4A92),
        hex(0xF2A48C),
        0.009,
    );
    let mut s = Site::new(
        house,
        crook(house, (0.022, 0.0), 0.007, 0.022, 0.2),
        grounds,
        dusk,
    );
    s.coat(
        "house",
        Coat {
            wall: (p::WALL_NAVY, BRICKS),
            roof: (p::ROOF_PLUM.shade(0.9), TILES),
            chimney: (p::BRICK, BRICKS),
            door: p::DOOR_RED,
            lit: 0.55,
            flowers: false,
            ..Coat::default()
        },
    );
    let w = s.wing("house");
    let door = w.doors()[0];
    let roof = tiles(p::ROOF_PLUM.shade(0.9));
    let cream = paint(p::TRIM_CREAM);
    s.fit(w.eaves(0.4, roof, p::TRIM_CREAM));
    s.fit(w.corners(0.34, grit(p::TRIM_CREAM.shade(0.92)), true));
    let dormer = Style {
        wall: cream,
        roof,
        trim: p::WALL_NAVY,
    };
    s.fit([
        w.porch(
            door,
            2.2,
            &Style {
                wall: paint(p::TRIM_CREAM),
                roof,
                trim: p::TRIM_CREAM,
            },
        ),
        w.dormer(1.0, w.bay(0) + 0.3, 0.24, &dormer, true),
        w.dormer(1.0, w.bay(2), 0.24, &dormer, false),
        w.dormer(1.0, w.bay(4) - 0.3, 0.24, &dormer, true),
        w.dormer(-1.0, w.bay(1), 0.24, &dormer, true),
        w.dormer(-1.0, w.bay(3), 0.24, &dormer, false),
    ]);
    // Bay windows, one part for each floor.
    for storey in 0..w.block.storeys {
        let y = 0.2 + storey as f32 * w.block.storey_height;
        let c = w.bay(3);
        let pane = if storey == 1 {
            shiny(p::WINDOW_GLASS)
        } else {
            glow(p::WINDOW_GLOW)
        };
        let mut bay = Shape::new()
            .slab(w.at(w.s + 0.34, y + 0.35, c), v(1.8, 0.7, 0.7), cream)
            .slab(w.at(w.s + 0.36, y + 2.32, c), v(1.95, 0.3, 0.86), cream)
            .slab(w.at(w.s + 0.3, y + 1.45, c), v(1.62, 1.5, 0.62), pane);
        for x in [-0.84, -0.28, 0.28, 0.84] {
            bay = bay.slab(w.at(w.s + 0.62, y + 1.45, c + x), v(0.11, 1.5, 0.11), cream);
        }
        s.fit([fitting(bay.done(), w.at(w.s - 0.05, y + 0.4, c))]);
    }
    s.chimneys(grit(p::TRIM_CREAM), 4);
    s.rooms(
        "house",
        &[
            (p::HEDGE.mix(p::PAPER, 0.35), PLAIN),
            (p::WALL_BUTTER, PLAIN),
            (p::WALL_CORAL.mix(p::PAPER, 0.3), PLAIN),
            (p::WALL_SKY, PLAIN),
        ],
        vec![
            vec![
                counter(2.2, p::WALL_NAVY),
                stove(),
                fridge(p::CLOUD),
                shelf(1.3, true),
                table(1.4),
                pendant(p::DOOR_RED),
            ],
            vec![
                piano(),
                clock(),
                picture(p::DOOR_RED),
                shelf(1.4, false),
                rug(3.0, 1.8, p::DOOR_RED),
                pendant(p::MONEY),
            ],
            vec![
                sofa(2.0, p::HEDGE),
                lamp(p::WALL_BUTTER),
                armchair(p::DOOR_RED),
                plant(1.2),
                rug(2.6, 1.7, p::WALL_NAVY),
            ],
            vec![bath(), toilet(), washer(), shelf(1.0, false)],
            vec![
                shelf(1.6, false),
                shelf(1.6, false),
                armchair(p::HEDGE),
                lamp(p::HEDGE),
                picture(p::WALL_NAVY),
                rug(2.8, 1.7, p::WALL_BUTTER),
            ],
            vec![
                bed(1.6, p::WALL_NAVY),
                wardrobe(p::WALL_CORAL),
                plant(1.0),
                pendant(p::WALL_CORAL),
            ],
            vec![bunk(p::DOOR_RED, p::WALL_SKY), shelf(1.2, false), crates()],
            vec![crates(), picture(p::WALL_LILAC), crates(), clock()],
            vec![
                bed(1.3, p::BLOSSOM),
                wardrobe(p::CLOUD),
                lamp(p::BLOSSOM),
                rug(2.4, 1.6, p::BLOSSOM),
            ],
            vec![barrel(), barrel(), crates(), sacks(p::ROOT)],
            vec![shelf(1.6, true), shelf(1.6, true), crates()],
            vec![washer(), workbench(1.6), barrel()],
        ],
    );
    s.put(street_lamp(), -3.6, 15.4, 0.0);
    s.put(street_lamp(), 9.4, 15.4, 0.0);
    s.put(pillar_box(), 4.4, 15.8, 0.0);
    s.put(bench(p::HEDGE), 12.4, 3.4, -1.57);
    s.put(bins(), 5.5, -3.6, 1.57);
    s.put(bicycle(p::WALL_TEAL), -6.0, 3.0, 1.62);
    s.put(urn(), -3.9, 5.8, 0.0);
    s.put(urn(), 0.1, 5.8, 0.0);
    s.home
}
