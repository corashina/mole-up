//! An early house: one storey and an attic under far too much roof.

use super::build::*;
use super::furniture;
use super::kit::{cut, loop_path, noise, rail, timber};
use super::{House, Part, PartKind};
use crate::mesh::{Grain, Material, Mesh, Rng, Surface};
use crate::palette;
use glam::{Affine3A, Vec3};

const fn v(x: f32, y: f32, z: f32) -> Vec3 {
    Vec3::new(x, y, z)
}

/// Wall bottom, course height and wall top.
const FOOT: f32 = 0.42;
const BOARD: f32 = 0.24;
const EAVE: f32 = FOOT + 10.0 * BOARD;
/// Middle of the front door and porch.
const DOOR_X: f32 = -0.5;
const DORMER_X: f32 = 2.25;
const THICK: f32 = 0.16;

pub fn cottage() -> House {
    let (w, d) = (8.0, 6.5);
    let (hw, hd) = (w * 0.5, d * 0.5);
    let mut rng = Rng::new(29);
    let mut parts: Vec<Part> = vec![];
    let mut add = |name, kind, mesh| parts.push(Part { name, kind, mesh });

    let main = RoofCurve {
        run: hd + 0.62,
        ridge: 6.45,
        eave: 2.58,
        hollow: 0.5,
    };
    let porch = RoofCurve {
        run: 1.98,
        ridge: 4.12,
        eave: 2.62,
        hollow: 0.14,
    };
    let dormer = RoofCurve {
        run: 1.12,
        ridge: 5.75,
        eave: 4.55,
        hollow: 0.08,
    };
    let (dormer_half, dormer_z) = (0.82, 2.5);

    // Foundation, floors.
    for side in Side::ALL {
        let (half, out) = if matches!(side, Side::Front | Side::Back) {
            (hw + 0.06, hd + 0.04)
        } else {
            (hd - 0.2, hw + 0.04)
        };
        let mut m = foundation((-half, half), FOOT, 0.3, &mut rng);
        m.transform_from(0, side.place(out));
        add("foundation", PartKind::Foundation, m);
    }
    let inside = (-hw + THICK, hw - THICK);
    for x in [(inside.0, 0.4), (0.4, inside.1)] {
        for z in [(-hd + THICK, 0.0), (0.0, hd - THICK)] {
            add(
                "floor",
                PartKind::Floor,
                floor(x, z, FOOT, inside, palette::WOOD_LIGHT, 8),
            );
        }
    }

    // Ground floor walls.
    let style = WallStyle {
        outside: palette::WALL_TEAL,
        inside: palette::INTERIOR_PAPER,
        thickness: THICK,
        board: BOARD,
        siding: true,
        stripe: Some(palette::INTERIOR_PAPER.mix(palette::WALL_CORAL, 0.6)),
    };
    let row = |k: f32| FOOT + k * BOARD;
    let entry = Opening::new(DOOR_X - 0.12, FOOT, 1.1, 9.0 * BOARD);
    let small = Opening::new(-3.05, row(3.0), 0.8, 4.0 * BOARD);
    let big = Opening::new(2.72, row(2.0), 1.15, 5.0 * BOARD);
    let east = Opening::new(-0.6, row(2.0), 1.4, 5.0 * BOARD);
    let west = Opening::new(0.9, row(3.0), 0.9, 4.0 * BOARD);
    let north = Opening::new(1.9, row(3.0), 1.1, 4.0 * BOARD);
    let all = |_: f32| (-99.0, 99.0);
    type Row<'a> = (&'static str, Side, f32, &'a [f32], &'a [Opening]);
    let sides: [Row; 4] = [
        (
            "front wall",
            Side::Front,
            hd,
            &[-hw, -2.1, 0.55, 1.65, hw],
            &[entry, small, big],
        ),
        (
            "right wall",
            Side::Right,
            hw,
            &[-hd + 0.09, -1.7, 0.45, hd - 0.09],
            &[east],
        ),
        ("back wall", Side::Back, hd, &[-hw, -2.0, 0.7, hw], &[north]),
        (
            "left wall",
            Side::Left,
            hw,
            &[-hd + 0.09, -0.9, 1.7, hd - 0.09],
            &[west],
        ),
    ];
    for (i, (name, side, out, joints, holes)) in sides.into_iter().enumerate() {
        let whole = (joints[0], joints[joints.len() - 1]);
        for x in joints.windows(2) {
            let mut m = wall(
                (x[0], x[1]),
                (FOOT, EAVE),
                whole,
                holes,
                &all,
                &style,
                100 + i as u32,
            );
            m.transform_from(0, side.place(out));
            add(name, PartKind::Wall, m);
        }
    }
    // Inner wall with a doorway, papered on both sides.
    let paper = WallStyle {
        outside: palette::PLASTER.mix(palette::WALL_CORAL, 0.35),
        inside: palette::PLASTER.mix(palette::WALL_CORAL, 0.35),
        thickness: 0.12,
        board: 0.48,
        siding: false,
        stripe: None,
    };
    let gap = Opening::new(-0.6, FOOT, 1.0, 4.0 * 0.48);
    for x in [(-hd + THICK, 0.3), (0.3, hd - THICK)] {
        let mut m = wall(
            x,
            (FOOT, EAVE),
            (-hd + THICK, hd - THICK),
            &[gap],
            &all,
            &paper,
            140,
        );
        m.transform_from(0, Side::Right.place(0.46));
        add("inner wall", PartKind::Wall, m);
    }

    // Corner boards, wall plates, joists, attic floor.
    for (x, z) in [(1.0, 1.0), (1.0, -1.0), (-1.0, -1.0), (-1.0, 1.0)] {
        let at = v(x * (hw - 0.03), FOOT - 0.05, z * (hd - 0.03));
        add(
            "corner post",
            PartKind::Beam,
            beam(
                at,
                at.with_y(EAVE + 0.04),
                Vec3::Z,
                (0.3, 0.3),
                palette::TRIM_CREAM,
            ),
        );
    }
    for z in [hd - 0.05, 0.05 - hd] {
        add(
            "wall plate",
            PartKind::Beam,
            beam(
                v(-hw - 0.05, EAVE + 0.02, z),
                v(hw + 0.05, EAVE + 0.02, z),
                Vec3::Y,
                (0.24, 0.2),
                palette::TRIM_CREAM,
            ),
        );
    }
    for x in [-2.6, -0.9, 1.6, 3.0] {
        add(
            "joist",
            PartKind::Beam,
            beam(
                v(x, EAVE - 0.06, 0.2 - hd),
                v(x, EAVE - 0.06, hd - 0.2),
                Vec3::Y,
                (0.17, 0.2),
                palette::WOOD_DARK,
            ),
        );
    }
    for x in [(-hw + 0.1, -1.3), (-1.3, 1.3), (1.3, hw - 0.1)] {
        add(
            "attic floor",
            PartKind::Floor,
            floor(
                x,
                (0.25 - hd, hd - 0.25),
                EAVE + 0.1,
                (0.1 - hw, hw - 0.1),
                palette::WOOD_LIGHT.shade(0.85),
                9,
            ),
        );
    }

    // Gable ends with fish-scale colour and an odd round window.
    let gable = WallStyle {
        outside: palette::WALL_TEAL.mix(palette::TRIM_CREAM, 0.28),
        inside: palette::PLASTER,
        board: 0.23,
        stripe: None,
        ..style
    };
    let peak = main.ridge - 0.12;
    let slope = |y: f32| {
        let r = main.reach(y + 0.07);
        (-r, r)
    };
    let porthole = Opening::round(-0.25, 4.45, 0.5);
    let slit = Opening::new(0.0, EAVE + 5.0 * 0.23, 0.6, 4.0 * 0.23);
    for (side, name, hole, split) in [
        (Side::Right, "right gable", porthole, 0.75),
        (Side::Left, "left gable", slit, -0.65),
    ] {
        for x in [(-hd, split), (split, hd)] {
            let mut m = wall(
                x,
                (EAVE, peak),
                (-hd, hd),
                &[hole],
                &slope,
                &gable,
                150 + side as u32,
            );
            m.transform_from(0, side.place(hw));
            add(name, PartKind::Wall, m);
        }
    }
    // Roof frame.
    for (x, tail) in [(-3.0, 0.4), (-0.7, -0.1), (1.6, 0.4)] {
        let mut m = Mesh::new();
        for z in [1.0f32, -1.0] {
            let path: Vec<Vec3> = (0..=6)
                .map(|i| {
                    let t = (hd + tail) * i as f32 / 6.0;
                    v(x, main.height(t) - 0.17, z * t)
                })
                .collect();
            rail(
                &mut m,
                &path,
                Vec3::X,
                (0.17, 0.14),
                0.03,
                false,
                Surface::wood(palette::WOOD_DARK, Grain::Z),
            );
        }
        m.append(&beam(
            v(x, 5.0, -main.reach(5.1)),
            v(x, 5.0, main.reach(5.1)),
            Vec3::X,
            (0.16, 0.1),
            palette::WOOD_DARK,
        ));
        add("rafters", PartKind::Beam, m);
    }
    add(
        "ridge beam",
        PartKind::Beam,
        beam(
            v(-hw - 0.45, main.ridge - 0.19, 0.0),
            v(hw + 0.45, main.ridge - 0.19, 0.0),
            Vec3::Y,
            (0.15, 0.2),
            palette::WOOD_DARK,
        ),
    );

    // Main roof: three stretches per slope, each in an upper and a lower half.
    let reach = hw + 0.6;
    let style = RoofStyle {
        color: palette::ROOF_PLUM.shade(0.86),
        tile: (2.0 * reach / 18.0, 0.44),
        deck: palette::WOOD_LIGHT.shade(0.8),
    };
    let rows = (main.length() / style.tile.1).round() as i32;
    let style = RoofStyle {
        tile: (style.tile.0, main.length() / rows as f32),
        ..style
    };
    for (sign, name) in [(1.0f32, "front roof"), (-1.0, "back roof")] {
        let at = move |u: f32, s: f32| {
            let z = main.up(s);
            v(sign * u, main.height(z), sign * z)
        };
        let open = move |s: f32| {
            let z = main.up(s);
            let y = main.height(z);
            let mut holes = vec![];
            if sign > 0.0 {
                // Leave out what the porch and dormer roofs cover.
                if y < porch.ridge - 0.25 {
                    let r = porch.reach(y + 0.1) - 0.02;
                    holes.push((DOOR_X - r, DOOR_X + r));
                }
                if z < dormer_z - 0.3 && y < dormer.ridge - 0.3 {
                    let r = (dormer.reach(y + 0.12) - 0.12).min(dormer_half - 0.12);
                    holes.push((DORMER_X - r, DORMER_X + r));
                }
            }
            cut(-reach, reach, holes)
        };
        for half in [0..rows / 2, rows / 2..rows] {
            for columns in [-10..-3, -3..3, 3..10] {
                let mut m = roof_slab(&at, half.clone(), columns.clone(), &open, &style, 60);
                if columns.start != -3 {
                    let end = if columns.start < 0 { -reach } else { reach };
                    let path: Vec<Vec3> = (0..=4)
                        .map(|i| {
                            let s = (half.start as f32
                                + (half.end - half.start) as f32 * i as f32 / 4.0)
                                * style.tile.1;
                            at(
                                end,
                                (s - if half.start == 0 {
                                    0.1 * (1.0 - i as f32 / 4.0)
                                } else {
                                    0.0
                                })
                                .max(0.0),
                            ) - Vec3::Y * 0.03
                        })
                        .collect();
                    m.append(&curved_trim(
                        &path,
                        Vec3::X,
                        (0.24, 0.09),
                        palette::TRIM_CREAM,
                    ));
                }
                add(name, PartKind::Roof, m);
            }
        }
    }
    let ridge: Vec<Vec3> = (0..=15)
        .map(|i| {
            v(
                -reach + 2.0 * reach * i as f32 / 15.0,
                main.ridge + 0.04,
                0.0,
            )
        })
        .collect();
    add(
        "ridge caps",
        PartKind::Roof,
        ridge_caps(&ridge, 0.21, palette::ROOF_PLUM.shade(0.8), &mut rng),
    );

    // Dormer: a small house of its own, looking out over the big window.
    let mut m = Mesh::new();
    let face = WallStyle {
        board: 0.22,
        thickness: 0.12,
        ..gable
    };
    let y0 = main.height(dormer_z) - 0.12;
    let hatch = Opening::new(0.0, y0 + 0.22 * 2.0, 0.92, 0.22 * 4.0);
    let mut front = wall(
        (-dormer_half, dormer_half),
        (y0, dormer.ridge - 0.1),
        (-dormer_half, dormer_half),
        &[hatch],
        &|y| {
            let r = dormer.reach(y + 0.06).min(dormer_half);
            (-r, r)
        },
        &face,
        170,
    );
    let lit = WindowStyle {
        frame: palette::TRIM_CREAM,
        pane: Pane::Lit,
        grid: (2, 2),
        shutters: None,
        flower_box: false,
        curtains: None,
        thickness: 0.12,
    };
    front.append(&window(&hatch, &lit, &mut rng));
    for x in [-dormer_half + 0.02, dormer_half - 0.02] {
        timber(
            &mut front,
            v(x, y0, 0.02),
            v(x, dormer.height(dormer_half) - 0.02, 0.02),
            Vec3::Z,
            (0.16, 0.14),
            1,
            Surface::paint(palette::TRIM_CREAM),
        );
    }
    m.append_at(
        &front,
        Affine3A::from_translation(v(DORMER_X, 0.0, dormer_z)),
    );
    for sign in [1.0f32, -1.0] {
        let place = Affine3A::from_translation(v(DORMER_X, 0.0, 0.0))
            * if sign > 0.0 { Side::Right } else { Side::Left }.place(dormer_half);
        let span = |y: f32| {
            let (a, b) = (main.reach(y + 0.05) - 0.05, dormer_z - 0.05);
            if sign > 0.0 { (-b, -a) } else { (a, b) }
        };
        let cheek = wall(
            (-3.0, 3.0),
            (y0, dormer.height(dormer_half) - 0.02),
            (-3.0, 3.0),
            &[],
            &span,
            &face,
            171,
        );
        m.append_at(&cheek, place);
    }
    add("dormer", PartKind::Wall, m);
    let cap = RoofStyle {
        tile: (0.4, 0.34),
        ..style
    };
    let mut m = gable_roof(
        &dormer,
        DORMER_X,
        dormer_z + 0.36,
        &|y| main.reach(y) - 0.1,
        &cap,
        180,
    );
    let back = main.reach(dormer.ridge) - 0.1;
    let ridge: Vec<Vec3> = (0..=4)
        .map(|i| {
            v(
                DORMER_X,
                dormer.ridge + 0.03,
                back + (dormer_z + 0.38 - back) * i as f32 / 4.0,
            )
        })
        .collect();
    m.append(&ridge_caps(
        &ridge,
        0.15,
        palette::ROOF_PLUM.shade(0.8),
        &mut rng,
    ));
    add("dormer roof", PartKind::Roof, m);

    // Porch.
    let front = hd + 1.42;
    let deck = (DOOR_X - 1.72, DOOR_X + 1.72);
    add(
        "porch deck",
        PartKind::Floor,
        porch_deck(deck, (hd + 0.02, front - 0.05), FOOT - 0.04, 2, &mut rng),
    );
    let post_top = porch.height(1.56) - 0.23;
    for (x, bow) in [(DOOR_X - 1.54, -0.05f32), (DOOR_X + 1.54, 0.06)] {
        let mut m = porch_post(post_top - FOOT + 0.04, bow);
        m.transform_from(
            0,
            Affine3A::from_translation(v(x, FOOT - 0.04, front - 0.2)),
        );
        // Railing from the post back to the wall.
        let paint = Surface::paint(palette::TRIM_CREAM);
        for y in [0.32, 0.86] {
            timber(
                &mut m,
                v(x, FOOT + y, front - 0.22),
                v(x, FOOT + y + 0.02, hd + 0.05),
                Vec3::Y,
                (0.09, 0.09),
                1,
                paint,
            );
        }
        for i in 0..5 {
            let z = hd + 0.17 + 0.2 * i as f32;
            timber(
                &mut m,
                v(x, FOOT + 0.3, z),
                v(
                    x + rng.range(-0.03, 0.03),
                    FOOT + 0.86,
                    z + rng.range(-0.04, 0.04),
                ),
                Vec3::Z,
                (0.07, 0.07),
                1,
                paint,
            );
        }
        m.append(&beam(
            v(x, post_top + 0.02, front - 0.05),
            v(x, post_top + 0.02, hd + 0.02),
            Vec3::Y,
            (0.15, 0.17),
            palette::TRIM_CREAM,
        ));
        add("porch post", PartKind::Beam, m);
    }
    let mut m = gable_roof(
        &porch,
        DOOR_X,
        front + 0.2,
        &|y| main.reach(y).min(hd + 0.1) - 0.1,
        &cap,
        190,
    );
    // The little gable above the door: planks, a beam and a round badge.
    let boards = WallStyle {
        outside: palette::TRIM_CREAM,
        thickness: 0.08,
        board: 0.2,
        ..gable
    };
    let tri = wall(
        (-1.8, 1.8),
        (post_top + 0.08, porch.ridge - 0.12),
        (-1.8, 1.8),
        &[],
        &|y| {
            let r = porch.reach(y + 0.07);
            (-r, r)
        },
        &boards,
        191,
    );
    m.append_at(
        &tri,
        Affine3A::from_translation(v(DOOR_X, 0.0, front - 0.02)),
    );
    m.append(&beam(
        v(DOOR_X - 1.8, post_top + 0.03, front - 0.02),
        v(DOOR_X + 1.8, post_top + 0.03, front - 0.02),
        Vec3::Y,
        (0.2, 0.2),
        palette::TRIM_CREAM,
    ));
    let badge: Vec<Vec3> = loop_path(v(DOOR_X, 3.2, front + 0.09), (0.21, 0.21), 12);
    rail(
        &mut m,
        &badge,
        Vec3::Z,
        (0.1, 0.09),
        0.025,
        true,
        Surface::paint(palette::DOOR_RED),
    );
    m.ball(
        v(DOOR_X, 3.2, front + 0.05),
        v(0.18, 0.18, 0.08),
        glam::Quat::IDENTITY,
        5,
        Surface::new(palette::WALL_BUTTER, Material::Shiny),
    );
    let back = main.reach(porch.ridge) - 0.1;
    let ridge: Vec<Vec3> = (0..=5)
        .map(|i| {
            v(
                DOOR_X,
                porch.ridge + 0.03,
                back + (front + 0.22 - back) * i as f32 / 5.0,
            )
        })
        .collect();
    m.append(&ridge_caps(
        &ridge,
        0.16,
        palette::ROOF_PLUM.shade(0.8),
        &mut rng,
    ));
    add("porch roof", PartKind::Roof, m);

    // Chimney above the roof, fireplace stack below it.
    let hearth = v(-2.45, 0.0, -0.75);
    add(
        "chimney",
        PartKind::Chimney,
        chimney(
            hearth.with_y(main.height(0.75) - 0.35),
            0.82,
            2.65,
            0.17,
            2,
            &mut rng,
        ),
    );
    add(
        "fireplace",
        PartKind::Chimney,
        fireplace(hearth.with_y(FOOT), EAVE - FOOT - 0.02, &mut rng),
    );

    // Doors and windows.
    let mut m = door(
        &entry,
        palette::DOOR_RED,
        palette::TRIM_CREAM,
        true,
        0.0,
        THICK,
        &mut rng,
    );
    m.append(&porch_lamp(v(DOOR_X - 1.1, FOOT + 1.6, 0.05)));
    m.transform_from(0, Side::Front.place(hd));
    add("front door", PartKind::Trim, m);
    let warm = WindowStyle {
        frame: palette::TRIM_CREAM,
        pane: Pane::Lit,
        grid: (2, 2),
        shutters: Some(palette::ROOF_PLUM),
        flower_box: true,
        curtains: Some(palette::WALL_CORAL),
        thickness: THICK,
    };
    let plain = WindowStyle {
        shutters: None,
        flower_box: false,
        ..warm
    };
    for (name, side, out, hole, look) in [
        (
            "small window",
            Side::Front,
            hd,
            small,
            WindowStyle {
                flower_box: false,
                ..warm
            },
        ),
        (
            "big window",
            Side::Front,
            hd,
            big,
            WindowStyle {
                grid: (3, 2),
                shutters: Some(palette::ROOF_PLUM),
                ..warm
            },
        ),
        (
            "side window",
            Side::Right,
            hw,
            east,
            WindowStyle {
                grid: (3, 2),
                ..warm
            },
        ),
        (
            "bathroom window",
            Side::Left,
            hw,
            west,
            WindowStyle {
                curtains: None,
                ..plain
            },
        ),
        ("back window", Side::Back, hd, north, plain),
        (
            "porthole",
            Side::Right,
            hw,
            porthole,
            WindowStyle {
                curtains: None,
                ..plain
            },
        ),
        (
            "attic slit",
            Side::Left,
            hw,
            slit,
            WindowStyle {
                grid: (1, 2),
                curtains: None,
                ..plain
            },
        ),
    ] {
        let mut m = window(&hole, &look, &mut rng);
        m.transform_from(0, side.place(out));
        add(name, PartKind::Trim, m);
    }

    // Belongings. Front door opens into the kitchen; the parlour is on the right.
    let quarter = std::f32::consts::FRAC_PI_2;
    for (name, m, at, yaw) in [
        (
            "sofa",
            furniture::sofa(1.9, palette::WALL_CORAL),
            v(3.2, FOOT, -1.6),
            -quarter,
        ),
        ("lamp", furniture::lamp(1.7), v(3.3, FOOT, 0.2), 0.0),
        ("table", furniture::table(1.3, 0.8), v(1.75, FOOT, 0.9), 0.3),
        (
            "bathtub",
            furniture::bathtub(1.7),
            v(-3.1, FOOT, 1.6),
            quarter,
        ),
        ("stove", furniture::stove(), v(-0.9, FOOT, -2.65), 0.0),
        (
            "bed",
            furniture::bed(1.25, 2.1, palette::WALL_LILAC),
            v(2.2, EAVE + 0.1, -0.1),
            0.0,
        ),
    ] {
        let mut m = m;
        m.transform_from(
            0,
            Affine3A::from_rotation_translation(glam::Quat::from_rotation_y(yaw), at),
        );
        add(name, PartKind::Furniture, m);
    }

    let crook = Crook {
        half: (reach, hd),
        lean: (0.045, -0.012),
        twist: 0.016,
        flare: 0.032,
        sag: 0.42,
        sag_from: 3.0,
        sag_to: 6.4,
        sag_along_x: true,
    };
    super::finish(&mut parts, &crook, |p, c| {
        // Splashes near the ground and a sun-bleached top.
        c.mix(
            palette::SOIL_TOPSOIL,
            0.22 * (1.0 - (p.y - 0.3) / 0.7).clamp(0.0, 1.0),
        )
    });
    House {
        name: "Cottage",
        size: (w, d),
        parts,
    }
}

/// Two-sided roof with its ridge along Z at `x`, from `front` back to where
/// `back(y)` says it meets another roof.
pub fn gable_roof(
    curve: &RoofCurve,
    x: f32,
    front: f32,
    back: &dyn Fn(f32) -> f32,
    style: &RoofStyle,
    seed: u32,
) -> Mesh {
    let mut m = Mesh::new();
    let rows = (curve.length() / style.tile.1).round().max(1.0) as i32;
    let style = RoofStyle {
        tile: (style.tile.0, curve.length() / rows as f32),
        ..*style
    };
    for sign in [1.0f32, -1.0] {
        // Along the eave: from the front backwards on the right, forwards on the left.
        let at = |u: f32, s: f32| {
            let d = curve.up(s);
            v(x + sign * d, curve.height(d), -sign * u)
        };
        let open = |s: f32| {
            let b = back(curve.height(curve.up(s)));
            vec![if sign > 0.0 { (-front, -b) } else { (b, front) }]
        };
        let n = (front / style.tile.0).ceil() as i32 + 1;
        m.append(&roof_slab(
            &at,
            0..rows,
            -n..n,
            &open,
            &style,
            seed + (sign > 0.0) as u32,
        ));
        let path: Vec<Vec3> = (0..=4)
            .map(|i| at(-sign * front, curve.length() * i as f32 / 4.0) - Vec3::Y * 0.02)
            .collect();
        m.append(&curved_trim(
            &path,
            Vec3::Z,
            (0.18, 0.08),
            palette::TRIM_CREAM,
        ));
    }
    m
}

/// Turned porch post, `h` metres tall, bowed sideways by `bow`.
pub fn porch_post(h: f32, bow: f32) -> Mesh {
    let mut m = Mesh::new();
    let s = Surface::paint(palette::TRIM_CREAM);
    m.block(v(0.0, 0.14, 0.0), v(0.32, 0.28, 0.32), 0.04, s);
    m.lathe(
        Vec3::ZERO,
        &[
            (0.13, 0.27),
            (0.09, 0.36),
            (0.12, 0.7),
            (0.105, h * 0.6),
            (0.08, h - 0.32),
            (0.14, h - 0.26),
            (0.09, h - 0.2),
        ],
        10,
        s,
    );
    m.block(v(0.0, h - 0.11, 0.0), v(0.28, 0.2, 0.28), 0.04, s);
    m.bend_from(0, |p| {
        p + v(bow * (p.y / h * std::f32::consts::PI).sin(), 0.0, 0.0)
    });
    m
}

/// Open fireplace with a glowing fire and the stack above it, facing +Z.
pub fn fireplace(base: Vec3, h: f32, rng: &mut Rng) -> Mesh {
    let mut m = Mesh::new();
    let brick = |k: f32| Surface::new(palette::BRICK.shade(k), Material::Grit);
    m.block(
        v(0.0, 0.06, 0.12),
        v(1.5, 0.12, 1.1),
        0.03,
        Surface::new(palette::CONCRETE, Material::Grit),
    );
    for x in [-0.55, 0.55] {
        for i in 0..4 {
            m.block(
                v(x + rng.range(-0.015, 0.015), 0.24 + 0.25 * i as f32, 0.0),
                v(0.32, 0.24, 0.72),
                0.03,
                brick(rng.range(0.85, 1.15)),
            );
        }
    }
    m.block(v(0.0, 0.6, -0.26), v(0.9, 1.0, 0.16), 0.03, brick(0.6));
    m.block(
        v(0.0, 1.2, 0.05),
        v(1.62, 0.14, 0.92),
        0.035,
        Surface::wood(palette::WOOD_DARK, Grain::X),
    );
    let steps = ((h - 1.27) / 0.24).round() as i32;
    let dy = (h - 1.27) / steps as f32;
    for i in 0..steps {
        let w = 1.25 - 0.4 * (i as f32 / steps as f32);
        m.block(
            v(rng.range(-0.01, 0.01), 1.27 + dy * (i as f32 + 0.5), -0.02),
            v(w, dy - 0.008, 0.66),
            0.03,
            brick(0.85 + 0.3 * noise(5, i, 0)),
        );
    }
    for (x, r) in [(-0.15, 0.4), (0.15, -0.3)] {
        m.beam(
            v(x - 0.2, 0.2, -0.05),
            v(x + 0.2, 0.22 + r * 0.1, 0.12),
            (0.11, 0.11),
            1.0,
            0.03,
            Surface::wood(palette::WOOD_DARK, Grain::X),
        );
    }
    let fire = |c| Surface::new(c, Material::Glow);
    m.lathe(
        v(0.0, 0.22, 0.02),
        &[(0.12, 0.0), (0.18, 0.12), (0.1, 0.3), (0.0, 0.48)],
        7,
        fire(palette::PIPE_COPPER),
    );
    m.lathe(
        v(0.05, 0.22, 0.1),
        &[(0.08, 0.0), (0.12, 0.08), (0.06, 0.2), (0.0, 0.32)],
        7,
        fire(palette::WINDOW_GLOW),
    );
    m.bend_from(0, |p| p + base);
    m
}
