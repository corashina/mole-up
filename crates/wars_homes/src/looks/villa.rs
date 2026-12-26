use wars_levels::Side::{East, North, South, West};

use std::f32::consts::FRAC_PI_2;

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
    s.home.age = 0.25;
    let w = s.wing("villa");
    let slate = tiles(p::ROOF_SLATE);
    let white = paint(p::CLOUD);
    s.fit(w.eaves(0.6, slate, p::TRIM_CREAM));
    s.roof(&w, w.cover(0.6, slate, paint(p::CLOUD.shade(0.9))));
    s.fit(w.corners(0.22, paint(p::CLOUD), false));
    for end in [1.0, -1.0] {
        s.fit(w.gable(end, paint(p::WALL_LILAC.mix(p::CLOUD, 0.12))));
    }
    let dormer = Style {
        wall: white,
        roof: slate,
        trim: p::TRIM_CREAM,
    };
    for c in [-3.2, 0.2, 3.4] {
        s.fit([w.dormer(1.0, c, 0.2, &dormer, false)]);
    }
    for door in w.doors().into_iter().take(2) {
        s.fit([w.porch(door, 1.9, &dormer), w.lantern(door, -0.8)]);
    }
    s.fit(glasshouse());
    s.chimneys(grit(p::PATH_STONE), 3);
    s.fit(roses(-0.62, 4.6));
    s.fit(roses(1.36, 5.0));
    s.fit(railing(house, p::CLOUD));
    let mint = (p::WALL_MINT.mix(p::CLOUD, 0.35), PLAIN);
    let blossom = (p::BLOSSOM.mix(p::CLOUD, 0.55), PLAIN);
    s.dens(
        0.2,
        vec![
            ("villa.s0.salon", blossom, |d| {
                d.wall(East, 1.3, piano())
                    .wall(West, 1.65, sofa(1.8, p::WALL_LILAC))
                    .wall(South, -3.0, armchair(p::BLOSSOM))
                    .wall(North, -1.75, picture(p::HEDGE))
                    .wall(North, -4.4, lamp(p::WALL_LILAC))
                    .stand(-3.2, 1.7, FRAC_PI_2, rug(2.2, 1.5, p::BLOSSOM))
                    .ceiling(-3.1, 1.7, pendant(p::WALL_BUTTER))
            }),
            ("villa.s0.kitchen", mint, |d| {
                d.wall(South, -1.82, counter(1.2, p::WALL_LILAC))
                    .wall(South, -4.2, shelf(0.9, true))
                    .wall(North, -4.38, fridge(p::CLOUD))
                    .wall(North, -1.7, stove().scale(0.95))
                    .stand(-3.7, -2.05, 0.0, table(1.1).scale(0.95))
                    .ceiling(-3.4, -2.4, pendant(p::BLOSSOM))
            }),
            (
                "villa.s0.hall",
                (p::WALL_LILAC.mix(p::CLOUD, 0.5), PLAIN),
                |d| {
                    d.wall(East, 0.75, clock())
                        .wall(East, -0.7, picture(p::BLOSSOM))
                        .stand(0.7, 0.2, FRAC_PI_2, rug(3.4, 0.8, p::WALL_LILAC))
                        .ceiling(0.4, 2.7, pendant(p::BLOSSOM))
                },
            ),
            ("villa.s0.conservatory", (p::CLOUD, PLAIN), |d| {
                d.wall(North, 3.0, hammock(p::HEDGE))
                    .wall(East, 0.4, plant(1.8))
                    .wall(South, 4.3, plant(1.6))
                    .wall(South, 2.05, plant(1.3))
                    .stand(3.1, 1.1, 0.0, table(1.1).scale(0.9))
                    .ceiling(3.1, 1.2, pendant(p::HEDGE))
            }),
            (
                "villa.s0.pantry",
                (p::WALL_BUTTER.mix(p::CLOUD, 0.4), PLAIN),
                |d| {
                    d.wall(South, 2.45, shelf(1.4, true))
                        .wall(North, 3.2, crates())
                        .wall(East, -2.38, shelf(1.2, true))
                        .ceiling(3.0, -2.7, pendant(p::CLOUD))
                },
            ),
            (
                "villa.s1.lilac",
                (p::WALL_LILAC.mix(p::CLOUD, 0.35), PLAIN),
                |d| {
                    d.wall(North, -3.2, four_poster(p::WALL_LILAC))
                        .wall(East, 0.95, dresser(p::CLOUD))
                        .wall(North, -4.53, nightstand(p::CLOUD))
                        .wall(South, -4.1, armchair(p::BLOSSOM))
                        .ceiling(-2.2, 3.05, pendant(p::BLOSSOM))
                },
            ),
            ("villa.s1.sewing", mint, |d| {
                d.wall(North, -3.0, sewing(p::WALL_CORAL).scale(0.93))
                    .wall(South, -3.6, clothes_rail())
                    .wall(South, -1.9, armchair(p::HEDGE))
                    .wall(East, -1.2, picture(p::WALL_SKY))
                    .stand(-2.9, -2.2, 0.0, rug(2.0, 1.2, p::HEDGE))
                    .ceiling(-2.9, -2.2, pendant(p::WALL_BUTTER))
            }),
            (
                "villa.s1.landing",
                (p::WALL_LILAC.mix(p::CLOUD, 0.5), PLAIN),
                |d| {
                    d.wall(East, 0.0, picture(p::WALL_SKY))
                        .wall(East, -3.35, lamp(p::BLOSSOM))
                        .wall(East, 3.3, plant(0.7))
                        .ceiling(0.7, 2.6, pendant(p::WALL_LILAC))
                },
            ),
            (
                "villa.s1.bedroom",
                (p::WALL_SKY.mix(p::CLOUD, 0.4), PLAIN),
                |d| {
                    d.wall(North, 3.3, bed(1.6, p::WALL_BUTTER))
                        .wall(West, 0.4, wardrobe(p::WALL_LILAC))
                        .wall(North, 4.5, nightstand(p::WALL_LILAC))
                        .wall(South, 3.2, armchair(p::WALL_SKY))
                        .stand(3.2, 2.3, 0.0, rug(2.0, 1.1, p::BLOSSOM))
                        .ceiling(3.1, 2.1, pendant(p::WALL_BUTTER))
                },
            ),
            (
                "villa.s1.bathroom",
                (p::BLOSSOM.mix(p::CLOUD, 0.7), TILES),
                |d| {
                    d.wall(North, 3.2, bath())
                        .wall(South, 2.2, toilet())
                        .wall(South, 3.45, washstand())
                        .wall(East, -1.05, washer())
                        .stand(3.1, -2.2, 0.0, rug(1.4, 0.9, p::WALL_LILAC))
                        .ceiling(3.1, -2.2, pendant(p::CLOUD))
                },
            ),
        ],
    );
    s.finish(|room| {
        let (panels, windows) = match room {
            "villa.s0.salon" => (Some(p::CLOUD), Hanging::Curtains(p::WALL_LILAC)),
            "villa.s0.hall" => (Some(p::CLOUD), Hanging::Nothing),
            "villa.s0.kitchen" => (None, Hanging::Blind(p::BLOSSOM)),
            "villa.s1.lilac" => (None, Hanging::Curtains(p::BLOSSOM)),
            "villa.s1.sewing" => (None, Hanging::Curtains(p::HEDGE)),
            "villa.s1.bedroom" => (None, Hanging::Curtains(p::WALL_BUTTER)),
            "villa.s1.bathroom" => (None, Hanging::Blind(p::WALL_LILAC)),
            _ => (None, Hanging::Nothing),
        };
        Finish {
            panels,
            windows,
            ..Finish::default()
        }
    });
    s.put(hedge_snail(), -8.6, 8.2, -0.4);
    s.put(fountain(1.2), 8.8, 4.0, 0.0);
    s.put(bench(p::TRIM_CREAM), -7.6, 3.4, 1.2);
    for (i, z) in [-0.6f32, 1.45].into_iter().enumerate() {
        s.put(box_hedge(2.0, 1.2, 0.9, 60 + i as u32), -11.6, z, FRAC_PI_2);
    }
    s.home
}

/// White arches and a cornice with points over the glass of the conservatory.
fn glasshouse() -> Vec<Fitting> {
    let white = paint(p::CLOUD);
    // From the front around the corner to the east side: start, end, and outwards.
    let sides = [
        (v(1.45, 0.0, 4.0), v(5.0, 0.0, 4.0), Vec3::Z, 3),
        (v(5.0, 0.0, 4.0), v(5.0, 0.0, -1.5), Vec3::X, 4),
    ];
    let mut all = Vec::new();
    for (from, to, out, n) in sides {
        for i in 0..n {
            let (a, b) = (
                from.lerp(to, i as f32 / n as f32),
                from.lerp(to, (i + 1) as f32 / n as f32),
            );
            let q = |t: f32, y: f32, o: f32| a.lerp(b, t) + Vec3::Y * y + out * o;
            let mut s = Shape::new();
            let middle = q(0.5, 2.6, 0.1);
            let size = (b - a).abs() + out.abs() * 0.34 + Vec3::Y * 0.16;
            s = s.slab(middle, size, white);
            for k in 0..5 {
                let foot = q((k as f32 + 0.5) / 5.0, 2.68, 0.2);
                s = s.stick(foot, foot + Vec3::Y * 0.26, 0.07, 0.1, white);
            }
            // The arch. Doors have their own frame.
            let arch = [
                (0.03, 1.75),
                (0.14, 2.15),
                (0.32, 2.38),
                (0.5, 2.46),
                (0.68, 2.38),
                (0.86, 2.15),
                (0.97, 1.75),
            ];
            for w in arch.windows(2) {
                s = s.stick(
                    q(w[0].0, w[0].1, 0.05),
                    q(w[1].0, w[1].1, 0.05),
                    0.07,
                    1.0,
                    white,
                );
            }
            all.push(fitting(s.done(), q(0.5, 2.45, -0.05)));
        }
    }
    all
}

/// A climbing rose on the front, `h` high.
fn roses(x: f32, h: f32) -> Vec<Fitting> {
    let one = |i: i32| {
        let y = 0.3 + i as f32 * 0.55;
        let at = v(x + 0.12 * (i as f32 * 1.7).sin(), y, 4.05);
        let mut leaf =
            Shape::new().blob(at, v(0.28, 0.3, 0.13), leaves(p::HEDGE.mix(p::GRASS, 0.3)));
        let side = if i % 2 == 0 { 0.1 } else { -0.1 };
        wars_art::house::kit::blossom(
            &mut leaf.0,
            at + v(side, 0.08, 0.14),
            Vec3::Z,
            0.14,
            cloth(if i % 3 == 0 { p::BLOSSOM } else { p::DOOR_RED }),
            paint(p::MONEY),
        );
        fitting(leaf.done(), at - Vec3::Z * 0.12)
    };
    (0..(h / 0.55) as i32).map(one).collect()
}
