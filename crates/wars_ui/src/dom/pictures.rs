//! Every picture, drawn from code so nothing has to be downloaded.
//!
//! Shapes carry classes instead of colours; the stylesheet fills them in.

use super::build::{add_shape, add_svg};
pub(super) use super::tools::picture as tool;
use crate::arsenal::Group;
use crate::settings::Page;
use wasm_bindgen::JsValue;
use web_sys::Element;

/// Shapes in a 48 by 48 square: a class and a path each.
///
/// Classes: `p` paper, `a` accent, `y` yellow, `k` ink, `n` only a line, `w2` skin.
pub(super) type Icon = &'static [(&'static str, &'static str)];

pub(super) const COIN: Icon = &[
    (
        "y",
        "M24 4c12 0 19 8 20 19 0 12-8 21-20 21S4 36 4 24 12 4 24 4z",
    ),
    ("k", "M12 25 24 13l12 12h-3v10h-6v-6h-6v6h-6V25z"),
];
pub(super) const LOCK: Icon = &[
    ("n", "M15 23v-8c0-12 19-12 19 0v8"),
    ("y", "M8 22l32-1 1 22-33 2z"),
    ("k", "M22 29h5v9h-5z"),
];
pub(super) const ROCK: Icon = &[
    ("stone", "M5 31 11 14 26 7l14 8 5 16-10 11-20 1z"),
    ("n", "M12 28l6-9 8-3"),
];
pub(super) const CATAPULT: Icon = &[
    ("light", "M3 34l40-3 1 7-41 2z"),
    ("p", "M12 47c-4 0-7-2-7-6s3-6 7-6 6 3 6 6-2 6-6 6z"),
    ("p", "M36 46c-4 0-6-2-6-6s2-6 6-6 7 2 7 6-3 6-7 6z"),
    ("light", "M20 33 31 9l5 2-10 23z"),
    ("stone", "M27 9c-2-5 3-9 8-7s7 6 4 10-10 2-12-3z"),
];
pub(super) const PLANKS: Icon = &[
    ("light", "M3 13l41-4 1 10-41 4z"),
    ("light", "M4 28l40-2 1 10-41 3z"),
    ("k", "M8 16h3v3H8zM38 12h3v3h-3zM9 31h3v3H9zM38 29h3v3h-3z"),
];
pub(super) const HAMMER: Icon = &[
    ("light", "M21 18l6-1 3 28-7 1z"),
    ("stone", "M8 6l29-3 4 7-3 9-28 1z"),
];
pub(super) const PIANO: Icon = &[
    ("k", "M5 41V12C5 3 24 2 26 12c1 8 6 9 13 10 5 1 6 5 6 10v9z"),
    ("p", "M5 28l39 1v7H5z"),
    ("n", "M12 29v6M19 29v6M26 29v6M33 29v6M39 29v6"),
];
pub(super) const STAR: Icon = &[("y", "M24 3l6 14 15 1-12 10 4 16-13-9-14 9 5-16L3 18l15-1z")];

pub(super) const ARROW_LEFT: Icon = &[("a", "M5 24 24 7v11h19v12H24v11z")];

/// The sign of a kind of tool.
pub(super) fn group(group: Group) -> Icon {
    match group {
        Group::Hand => &[(
            "p",
            "M15 45 6 30c-2-4 3-6 5-3l5 6V10c0-5 6-5 6 0v14-18c0-5 6-5 6 0v18-15c0-5 6-5 6 0v17-11c0-5 6-5 6 0v18c0 7-3 9-5 14z",
        )],
        Group::Machines => &[
            (
                "light",
                "M4 45V15l5-6 5 6v30zM19 45V15l5-6 5 6v30zM34 45V15l5-6 5 6v30z",
            ),
            ("light", "M2 21h44v6H2zM2 34h44v6H2z"),
        ],
        Group::Phone => &[(
            "a",
            "M6 12c0-4 5-9 8-8l6 10-5 6c2 5 7 10 13 13l6-5 10 6c1 4-4 9-8 9C20 43 6 27 6 12z",
        )],
        Group::Animals => &[
            (
                "s",
                "M24 23c7 0 13 9 13 15 0 7-8 6-13 4-5 2-13 3-13-4 0-6 6-15 13-15z",
            ),
            (
                "s",
                "M9 27c-4 0-6-9-2-10s7 9 2 10zM39 27c4 0 6-9 2-10s-7 9-2 10zM18 18c-5 0-6-12-1-13s6 12 1 13zM30 18c5 0 6-12 1-13s-6 12-1 13z",
            ),
        ],
        Group::Defence => &[
            ("stone", "M24 3l18 6v14c0 11-8 18-18 22C14 41 6 34 6 23V9z"),
            ("p", "M24 11v26c-6-3-10-8-10-14v-9z"),
        ],
        // A large head and a small one.
        Group::Family => &[
            ("p", "M3 45c0-11 4-17 13-17s13 6 13 17z"),
            ("w2", "M16 27c-6 0-8-5-8-10S11 6 17 6s8 5 8 10-3 11-9 11z"),
            ("a", "M26 45c0-8 3-12 9-12s10 4 10 12z"),
            ("w2", "M35 32c-4 0-6-3-6-7s2-7 6-7 6 3 6 7-2 7-6 7z"),
        ],
    }
}

/// The sign of a page of the settings.
pub(super) fn page(page: Page) -> Icon {
    match page {
        Page::Sound => &[
            ("y", "M4 17h9L25 6v36L13 31H4z"),
            ("n", "M32 16c5 5 5 11 0 16M38 10c9 8 9 20 0 28"),
        ],
        Page::Comfort => &[
            ("p", "M12 18C12 0 36 0 36 18v12c0 18-24 18-24 0z"),
            ("n", "M12 20h24M24 5v15"),
        ],
        Page::Keys => &[
            ("p", "M5 9h38v30H5z"),
            ("n", "M12 18h2M20 18h2M28 18h2M36 18h1M14 30h20"),
        ],
        Page::Game => &[("n", "M10 4v42"), ("a", "M10 6l30 6-9 8 9 8-30 2z")],
    }
}

/// Adds an icon.
pub(super) fn icon(parent: &Element, class: &str, icon: Icon) -> Result<Element, JsValue> {
    let svg = add_svg(parent, class, "-2 -2 52 52")?;
    shapes(&svg, icon)?;
    Ok(svg)
}

fn shapes(parent: &Element, icon: Icon) -> Result<(), JsValue> {
    for (class, path) in icon {
        add_shape(parent, "path", &[("class", class), ("d", path)])?;
    }
    Ok(())
}

/// The title, cut out of card. Holes run the same way round as the edge:
/// the stylesheet cuts them out of the face and leaves the shadow solid.
pub(super) fn logo(parent: &Element) -> Result<(), JsValue> {
    const N: &str = "M4 4 36 0 68 58 66 4 100 0 104 116 74 120 37 60 40 118 8 122Z";
    const E: &str = "M4 4 86 0 88 30 40 34 40 46 76 44 78 74 40 76 41 88 90 86 92 118 6 121Z";
    const I: &str = "M4 4 42 0 46 118 8 122Z";
    const G: &str = "M50 0 88 10 96 38 66 48 54 34 38 42 32 72 46 90 62 86 62 78 48 78 46 54 98 50 100 106 46 124 8 102 0 52 14 10Z";
    const H: &str = "M4 4 38 0 40 42 64 40 62 4 98 0 102 116 68 120 66 72 42 74 44 118 8 122Z";
    const B: &str = "M4 4 64 0 92 18 92 44 80 57 100 76 98 104 70 120 6 122ZM36 28 54 27 61 37 56 46 37 47ZM38 72 58 71 66 82 60 92 39 94Z";
    const O: &str = "M46 0 86 8 106 44 102 90 68 122 28 118 2 84 0 36 16 8ZM48 34 64 40 73 62 66 84 50 91 35 78 33 48Z";
    const R: &str = "M4 4 66 0 94 20 94 52 78 70 104 112 68 122 46 84 40 84 42 118 8 122ZM36 29 56 28 64 42 56 54 38 55Z";
    const W: &str =
        "M0 6 36 0 48 62 60 24 86 20 98 62 104 2 142 4 122 116 86 122 72 80 58 122 22 118Z";
    const A: &str = "M40 2 78 0 114 114 78 122 70 100 44 102 38 122 0 116ZM58 34 67 73 48 74Z";
    const S: &str = "M50 0 90 8 94 36 64 40 52 32 40 42 86 56 98 88 78 116 38 124 4 108 2 80 34 78 48 92 60 86 12 64 2 32 18 8Z";
    const LETTERS: [(&str, &str, &str); 12] = [
        ("p", "translate(14 26)", N),
        ("p", "translate(126 18)", E),
        ("p", "translate(224 22)", I),
        ("p", "translate(282 16)", G),
        ("p", "translate(394 22)", H),
        ("p", "translate(506 16)", B),
        ("p", "translate(614 20)", O),
        ("p", "translate(734 16)", R),
        ("a", "translate(116 166) scale(1.3)", W),
        ("a", "translate(304 164) scale(1.3)", A),
        ("a", "translate(458 166) scale(1.3)", R),
        ("a", "translate(589 160) scale(1.3)", S),
    ];
    let svg = add_svg(parent, "logo", "0 0 850 340")?;
    for layer in ["drop", "face"] {
        let group = add_shape(&svg, "g", &[("class", layer)])?;
        for (class, place, path) in LETTERS {
            let letter = [("class", class), ("transform", place), ("d", path)];
            add_shape(&group, "path", &letter)?;
        }
    }
    Ok(())
}

/// A house that gets wider and taller with its size, 1 to 10.
pub(super) fn house(parent: &Element, class: &str, size: u8) -> Result<(), JsValue> {
    let svg = add_svg(parent, class, "0 0 160 130")?;
    house_shapes(&svg, size)
}

fn house_shapes(parent: &Element, size: u8) -> Result<(), JsValue> {
    let size = size.clamp(1, 10);
    let path = |class: &str, d: &str| add_shape(parent, "path", &[("class", class), ("d", d)]);
    let storeys = 1 + i32::from(size >= 4) + i32::from(size >= 8);
    let width = 46 + i32::from(size) * 8;
    let (left, right) = (80 - width / 2, 80 + width / 2);
    let top = 122 - storeys * 28;

    if size >= 2 {
        let x = right - width / 4;
        path("s", &format!("M{x} {} v-24l12-1v30z", top - 2))?;
    }
    if size >= 7 {
        path("w2", &format!("M{} 122V{}h26V122z", left - 8, top - 16))?;
        let (x, y) = (left - 14, top - 15);
        path("a", &format!("M{x} {y} l19-26 20 25z"))?;
        path("k", &format!("M{} {} h7v11h-7z", left + 1, top - 6))?;
    }
    let wall = ["w1", "w2", "w3"][usize::from(size % 3)];
    let (lean_left, lean_right) = (left - 3, right + 3);
    path(
        wall,
        &format!(
            "M{left} 122 {lean_left} {top} {lean_right} {} {right} 122z",
            top - 3
        ),
    )?;
    let (eave_left, eave_right) = (left - 11, right + 10);
    path(
        "a",
        &format!(
            "M{eave_left} {} {} {} {} {} {eave_right} {}z",
            top + 2,
            left + width / 5,
            top - 25,
            right - width / 4,
            top - 29,
            top - 2
        ),
    )?;
    let columns = width / 24;
    for storey in 0..storeys {
        for column in 0..columns {
            // The door takes the place of a window downstairs.
            if storey == 0 && column == columns / 2 {
                continue;
            }
            let x = left + (width - columns * 24) / 2 + column * 24 + 5;
            let y = 101 - storey * 28 + column % 2;
            path("glass", &format!("M{x} {y}l13-1 1 12-13 1z"))?;
        }
    }
    let door = left + (width - columns * 24) / 2 + columns / 2 * 24 + 5;
    path("s", &format!("M{door} 122l1-22 13-1 1 23z"))?;
    Ok(())
}

/// What is left afterwards.
pub(super) fn rubble(parent: &Element, class: &str) -> Result<(), JsValue> {
    const PIECES: &[(&str, &str)] = &[
        ("a", "M28 100 74 70l12 14-44 30z"),
        ("w1", "M12 122 20 98l22-4 14 12 8 16z"),
        ("s", "M84 96 98 52l12 4-10 46z"),
        ("w2", "M60 122l6-26 26-8 22 12 4 22z"),
        ("glass", "M74 104l14-4 4 11-14 5z"),
        ("w1", "M108 122l2-16 20-6 18 22z"),
        ("a", "M96 106l40-20 6 10-38 20z"),
        ("n", "M36 84V40"),
        ("p", "M36 40l28 6-28 16z"),
        ("k", "M42 48l8 2-7 4z"),
    ];
    let svg = add_svg(parent, class, "0 0 160 130")?;
    shapes(&svg, PIECES)
}

/// Two gardens behind the menus, with a piano on its way.
pub(super) fn backdrop(parent: &Element) -> Result<Element, JsValue> {
    const GARDEN: &[(&str, &str)] = &[
        (
            "sun",
            "M1240 70c60-4 104 42 102 100-2 60-46 96-104 94-60-2-98-42-96-100 2-54 42-90 98-94z",
        ),
        (
            "cloud",
            "M1390 290c-46 0-52-62-6-68 8-50 82-54 100-14 50-22 90 20 70 56 20 30-6 30-30 28z",
        ),
        (
            "cloud",
            "M1760 400c-30 0-38-42-4-48 10-34 60-36 72-8 40-12 62 18 50 42 10 14-10 16-24 14z",
        ),
        (
            "hedge",
            "M0 720c40-70 120-70 170-20 50-60 150-50 190 0 60-60 140-40 180 10 60-70 160-50 200 0 50-60 150-60 200 0 60-50 140-50 190 0 60-70 150-50 200 0 50-60 150-50 190 0 60-60 150-50 200 0 50-50 130-60 200 0 60-40 140-40 200 10V860H0z",
        ),
        (
            "grass",
            "M-20 782c260-34 560 20 960-8s640-20 1000 4v400H-20z",
        ),
    ];
    // Where the rocks come from and how they fly.
    const FLIGHT: &str = "M1010 700C1090 430 1320 380 1490 520";
    let svg = add_svg(parent, "backdrop", "0 0 1920 1080")?;
    // Narrow windows cut off the left, where the menu covers it anyway.
    svg.set_attribute("preserveAspectRatio", "xMaxYMid slice")?;
    shapes(&svg, GARDEN)?;
    let group =
        |class: &str, place: &str| add_shape(&svg, "g", &[("class", class), ("transform", place)]);
    house_shapes(&group("home", "translate(660 334) scale(4)")?, 6)?;
    house_shapes(
        &group("home", "translate(1310 340) rotate(3 320 480) scale(4)")?,
        5,
    )?;
    let holes = group("home", "translate(1310 340) rotate(3 320 480) scale(4)")?;
    shapes(
        &holes,
        &[
            ("k", "M98 40l9-5 5 5 9 0-3 8 4 7-10 1-7 5-3-7-8-3z"),
            ("n", "M52 92l6 7-5 6 6 9M108 70l-5 7 7 5-4 8"),
        ],
    )?;
    for post in 0..9 {
        let x = 1190 + post * 27;
        let y = 838 + post * 22;
        let lean = [-3, 2, -1, 4, -2, 1, 3, -4, 2][post];
        let post = group(
            "fence",
            &format!(
                "translate({x} {y}) rotate({lean}) scale({})",
                1.0 + post as f32 * 0.06
            ),
        )?;
        shapes(&post, &[("light", "M-15 0v-112l15-20 16 18 1 116z")])?;
    }
    shapes(&svg, &[("flight", FLIGHT)])?;
    for (icon, place) in [
        (ROCK, "translate(1454 500) rotate(20) scale(1.7)"),
        (ROCK, "translate(1226 404) rotate(-30) scale(1.4)"),
        (CATAPULT, "translate(880 740) scale(4)"),
        (PIANO, "translate(1610 190) rotate(-16) scale(4)"),
    ] {
        shapes(&group("toy", place)?, icon)?;
    }
    shapes(&svg, &[("n", "M1640 172V122M1710 152V92M1780 142V104")])?;
    Ok(svg)
}
