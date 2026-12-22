//! Every picture, drawn from code so nothing has to be downloaded.
//!
//! Shapes carry classes instead of colours; the stylesheet fills them in.

use super::build::{add_shape, add_svg};
use crate::hud::AlertStage;
use mole_gear::Equipment;
use mole_gear::vibration::GuardKind;
use wasm_bindgen::JsValue;
use web_sys::Element;

/// Shapes in a 48 by 48 square: a class and a path each.
///
/// Classes: `p` paper, `a` accent, `s` soil, `g` green, `k` ink, `n` only a line.
pub(super) type Icon = &'static [(&'static str, &'static str)];

pub(super) const PAW: Icon = &[
    (
        "p",
        "M4 22 1 8l10 11zM13 15 12 1l9 13zM24 14l5-13 4 14zM35 18 45 7l-2 15z",
    ),
    (
        "pink",
        "M24 46c-9 0-15-5-15-12L3 24c-1-4 4-6 7-3l2 3-1-9c0-4 7-5 8-1l2 8 2-9c1-4 8-3 8 1l-1 9 5-7c3-3 8 0 7 4l-4 12c0 8-6 14-14 14z",
    ),
];
pub(super) const COIN: Icon = &[
    (
        "y",
        "M24 4c12 0 19 8 20 19 0 12-8 21-20 21S4 36 4 24 12 4 24 4z",
    ),
    ("k", "M17 34V15l7 8 7-8v19h-4V25l-3 4-3-4v9z"),
];
const CLAWS: Icon = &[
    (
        "p",
        "M4 22 1 8l10 11zM13 15 12 1l9 13zM24 14l5-13 4 14zM35 18 45 7l-2 15z",
    ),
    (
        "pink",
        "M24 46c-9 0-15-5-15-12L3 24c-1-4 4-6 7-3l2 3-1-9c0-4 7-5 8-1l2 8 2-9c1-4 8-3 8 1l-1 9 5-7c3-3 8 0 7 4l-4 12c0 8-6 14-14 14z",
    ),
];
pub(super) const SONAR: Icon = &[
    (
        "n",
        "M6 21C9 11 16 5 25 5s15 6 18 15M14 24c2-6 6-9 11-9s8 3 10 8",
    ),
    ("s", "M14 45 21 30h8l7 14z"),
    ("a", "M25 34c-4 0-7-3-7-7s3-6 7-6 6 3 6 6-2 7-6 7z"),
];
pub(super) const MAP: Icon = &[
    ("p", "M4 10 17 5l14 6 13-5v31l-13 6-14-6-13 5z"),
    ("n", "M17 6v30M31 12v30"),
    ("x", "M21 19l7 8M28 18l-7 10"),
];
const SENSOR: Icon = &[
    ("s", "M21 27h7l-1 14-3 5-3-5z"),
    ("g", "M10 8 38 6l1 21-28 1z"),
    ("p", "M15 12l18-1 1 10-18 1z"),
    ("n", "M24 21l5-8M4 34c-2 4-2 7 0 10M44 33c2 4 2 7 0 10"),
];
const SLIPPER: Icon = &[
    (
        "a",
        "M5 38c-1-10 2-22 11-22 7 0 6 7 13 10 7 2 15 3 15 11 0 4-3 6-7 6H11c-4 0-6-2-6-5z",
    ),
    ("p", "M6 21C5 12 11 6 18 8c5 1 7 6 5 11-5-4-12-3-17 2z"),
    ("p", "M29 33c-4 0-6-3-6-6s3-5 6-5 6 2 6 5-2 6-6 6z"),
];
pub(super) const BOMB: Icon = &[
    ("n", "M31 13c1-8 9-9 12-3"),
    ("a", "M43 3l1 5 4 2-5 2-1 5-3-4-5 0 4-4-2-5z"),
    ("s", "M26 11l9 5-4 7-9-5z"),
    (
        "k",
        "M20 46C10 46 4 39 4 30s7-15 16-15 16 6 16 15-6 16-16 16z",
    ),
    ("shine", "M11 28c1-4 4-7 8-7"),
];
const DOG: Icon = &[
    (
        "y",
        "M11 13c4-4 22-5 26 0 4 6 3 15 0 22-3 9-23 10-26 0-3-7-4-16 0-22z",
    ),
    (
        "s",
        "M12 11C3 9 1 20 4 31c6 1 9-6 8-20zM36 11c9-3 12 9 8 20-6 1-9-6-8-20z",
    ),
    (
        "k",
        "M18 28c2-3 10-3 12 0 0 4-3 6-6 6s-6-2-6-6zM16 17h4v5h-4zM28 17h4v5h-4z",
    ),
];
const BOOT: Icon = &[
    ("g", "M12 4l17 1 0 20c5 4 15 3 15 12v3H10z"),
    ("k", "M9 38h36v6H9z"),
    ("n", "M13 12h16M13 19h16"),
];
pub(super) const LOCK: Icon = &[
    ("n", "M15 23v-8c0-12 19-12 19 0v8"),
    ("y", "M8 22l32-1 1 22-33 2z"),
    ("k", "M22 29h5v9h-5z"),
];
const FACE_HEAD: Icon = &[
    ("f", "M24 45C12 45 8 36 8 24l33-1c0 13-5 22-17 22z"),
    ("a", "M7 23C5 3 41 1 42 21z"),
    ("p", "M3 21c10-4 34-5 43-1l-1 5C34 22 14 23 4 26z"),
];
const FACE_CALM: Icon = &[("n", "M14 31c2 2 5 2 7 0M28 31c2 2 5 2 7 0M21 39h6")];
const FACE_CURIOUS: Icon = &[
    ("n", "M14 32h6M20 40l8-2M28 26l7 1"),
    ("k", "M29 30h5v5h-5z"),
];
const FACE_ALERT: Icon = &[
    ("p", "M13 28h8v8h-8zM27 28h8v8h-8z"),
    ("k", "M16 31h3v3h-3zM30 31h3v3h-3zM21 39h7v3h-7z"),
];
const FACE_HUNTING: Icon = &[
    ("n", "M12 27l9 4M36 26l-9 5"),
    ("k", "M15 31h5v4h-5zM28 31h5v4h-5zM17 37h15l-2 6H20z"),
];

/// The icon of a piece of equipment.
pub(super) fn equipment(equipment: Equipment) -> Icon {
    match equipment {
        Equipment::Claws => CLAWS,
        Equipment::Sonar => SONAR,
        Equipment::Map => MAP,
        Equipment::VibrationSensor => SENSOR,
        Equipment::QuietPaws => SLIPPER,
        Equipment::Explosives => BOMB,
    }
}

/// The icon for whoever is walking above.
pub(super) fn guard(guard: GuardKind) -> Icon {
    match guard {
        GuardKind::Dog => DOG,
        GuardKind::Homeowner | GuardKind::Gardener | GuardKind::PestController => BOOT,
    }
}

/// Adds an icon.
pub(super) fn icon(parent: &Element, class: &str, icon: Icon) -> Result<Element, JsValue> {
    let svg = add_svg(parent, class, "-2 -2 52 52")?;
    shapes(&svg, icon)?;
    Ok(svg)
}

/// Adds the guards' mood: a face whose look, not colour, tells the stage.
pub(super) fn face(parent: &Element, stage: AlertStage) -> Result<Element, JsValue> {
    let svg = icon(parent, "icon face", FACE_HEAD)?;
    shapes(
        &svg,
        match stage {
            AlertStage::Calm => FACE_CALM,
            AlertStage::Curious => FACE_CURIOUS,
            AlertStage::Alert => FACE_ALERT,
            AlertStage::Hunting => FACE_HUNTING,
        },
    )?;
    Ok(svg)
}

fn shapes(parent: &Element, icon: Icon) -> Result<(), JsValue> {
    for (class, path) in icon {
        add_shape(parent, "path", &[("class", class), ("d", path)])?;
    }
    Ok(())
}

/// The title, cut out of card.
pub(super) fn logo(parent: &Element) -> Result<(), JsValue> {
    const LETTERS: [(&str, &str, &str); 6] = [
        (
            "p",
            "translate(12 52) rotate(-3)",
            "M0 118 8 6 37 0 57 48 78 2 108 8 112 116 82 120 78 58 63 90 47 90 33 56 30 120Z",
        ),
        (
            "p",
            "translate(134 48) rotate(2)",
            "M50 0 94 12 112 60 92 110 48 122 8 102 0 52 14 10ZM54 34 36 44 32 72 48 90 68 86 78 62 72 40Z",
        ),
        (
            "p",
            "translate(260 54) rotate(-2)",
            "M4 2 38 0 40 84 86 80 88 114 4 120Z",
        ),
        (
            "p",
            "translate(358 48) rotate(1)",
            "M4 4 86 0 88 30 40 34 40 46 76 44 78 74 40 76 41 88 90 86 92 118 6 121Z",
        ),
        (
            "a",
            "translate(492 14) rotate(-5)",
            "M2 2 38 0 40 76 50 90 64 86 72 72 70 2 106 0 108 82 82 118 42 124 10 106Z",
        ),
        (
            "a",
            "translate(616 8) rotate(6)",
            "M4 4 66 0 98 20 102 58 76 82 42 82 44 122 8 124ZM40 30 40 54 60 54 68 43 62 31Z",
        ),
    ];
    let svg = add_svg(parent, "logo", "0 0 740 190")?;
    for layer in ["drop", "face"] {
        let group = add_shape(&svg, "g", &[("class", layer)])?;
        for (class, place, path) in LETTERS {
            let letter = [
                ("class", class),
                ("transform", place),
                ("fill-rule", "evenodd"),
                ("d", path),
            ];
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

/// The mole, helmet and all, in a 200 by 200 square.
const MOLE: &[(&str, &str)] = &[
    ("fur", "M30 200C14 120 40 52 104 50c62 0 88 66 76 150z"),
    ("belly", "M66 200c-6-44 14-66 40-66s46 22 40 66z"),
    (
        "snout",
        "M78 112c2-20 54-20 56 0 0 18-14 26-28 26s-28-8-28-26z",
    ),
    ("a", "M96 100c2-9 20-9 22 0 0 7-5 10-11 10s-11-3-11-10z"),
    (
        "k",
        "M74 88c0-7 10-7 10 0s-10 7-10 0zM128 88c0-7 10-7 10 0s-10 7-10 0z",
    ),
    ("y", "M52 74C52 10 160 8 162 72z"),
    ("y", "M40 74c30-12 104-14 134-2l-3 12C140 74 74 76 43 86z"),
    ("p", "M92 50c0-16 30-16 30 0s-30 16-30 0z"),
    (
        "snout",
        "M22 176 6 148l16 6 2-18 14 14 12-12 6 18c8 10 4 26-10 30-10 2-20-2-24-10z",
    ),
    (
        "snout",
        "M184 176l18-28-17 6-1-18-15 14-12-12-5 18c-8 10-4 26 10 30 10 2 18-2 22-10z",
    ),
];

pub(super) fn mole(parent: &Element, class: &str) -> Result<(), JsValue> {
    let svg = add_svg(parent, class, "0 0 208 206")?;
    shapes(&svg, MOLE)
}

/// The garden behind the menus, with trouble underneath.
pub(super) fn backdrop(parent: &Element) -> Result<Element, JsValue> {
    const TUNNEL: &str = "M700 1120C860 900 1080 1010 1230 900s300 40 420-50 160-40 330-60";
    const GARDEN: &[(&str, &str)] = &[
        (
            "sun",
            "M1700 60c70-4 120 50 118 116-2 70-54 112-120 110-70-2-114-50-112-116 2-62 50-106 114-110z",
        ),
        (
            "cloud",
            "M820 190c-46 0-52-62-6-68 8-50 82-54 100-14 50-22 90 20 70 56 20 30-6 30-30 28z",
        ),
        (
            "cloud",
            "M1080 330c-30 0-38-42-4-48 10-34 60-36 72-8 40-12 62 18 50 42 10 14-10 16-24 14z",
        ),
        (
            "hedge",
            "M0 600c40-70 120-70 170-20 50-60 150-50 190 0 60-60 140-40 180 10 60-70 160-50 200 0 50-60 150-60 200 0 60-50 140-50 190 0 60-70 150-50 200 0 50-60 150-50 190 0 60-60 150-50 200 0 50-50 130-60 200 0 60-40 140-40 200 10V720H0z",
        ),
    ];
    const GROUND: &[(&str, &str)] = &[
        (
            "grass",
            "M-20 652c260-34 560 20 960-8s640-20 1000 4v500H-20z",
        ),
        (
            "soil",
            "M-20 716c200 26 420-20 700 6s420-26 700-4 360 14 560-2v400H-20z",
        ),
        (
            "pebble",
            "M180 850c40-20 90-6 88 24s-60 36-88 18-30-30 0-42zM470 990c30-24 100-10 96 22s-80 34-100 14-20-22 4-36zM1010 800c30-12 60 0 56 20s-44 24-60 10-14-22 4-30zM1560 1010c40-16 90-6 90 18s-60 30-86 16-34-24-4-34zM1800 960c26-12 56-2 54 16s-40 20-54 8-14-18 0-24zM330 800c18-8 38 0 36 12s-26 14-36 6-10-12 0-18z",
        ),
    ];
    let svg = add_svg(parent, "backdrop", "0 0 1920 1080")?;
    // Narrow windows cut off the left, where the menu covers it anyway.
    svg.set_attribute("preserveAspectRatio", "xMaxYMax slice")?;
    shapes(&svg, GARDEN)?;
    shapes(&svg, GROUND)?;
    for class in ["tunnel-edge", "tunnel"] {
        add_shape(&svg, "path", &[("class", class), ("d", TUNNEL)])?;
    }
    let house = [(
        "transform",
        "translate(1170 164) rotate(-5 260 480) scale(4)",
    )];
    house_shapes(&add_shape(&svg, "g", &house)?, 5)?;
    shapes(
        &svg,
        &[(
            "n",
            "M1380 700l-26 40 34 26-20 44M1640 690l20 34-26 24 14 30",
        )],
    )?;
    let mole = [("transform", "translate(1330 770) rotate(8) scale(.92)")];
    shapes(&add_shape(&svg, "g", &mole)?, MOLE)?;
    Ok(svg)
}
