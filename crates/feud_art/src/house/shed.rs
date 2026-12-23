//! Level 1: a leaning garden shed held up by habit.

use super::build::*;
use super::kit::{loop_path, noise, rail, timber};
use super::{House, Part, PartKind};
use crate::mesh::{Grain, Material, Mesh, Rng, Surface, box_corners};
use crate::palette;
use glam::{Affine3A, Quat, Vec3};

const fn v(x: f32, y: f32, z: f32) -> Vec3 {
    Vec3::new(x, y, z)
}

pub fn shed() -> House {
    let (w, d) = (3.2, 2.6);
    let (hw, hd) = (w * 0.5, d * 0.5);
    let mut rng = Rng::new(11);
    let mut parts: Vec<Part> = vec![];
    let mut add = |name, kind, mesh| parts.push(Part { name, kind, mesh });
    let base = 0.14;
    let roof = RoofCurve {
        run: hw + 0.42,
        ridge: 2.7,
        eave: 1.6,
        hollow: 0.12,
    };
    let top = move |x: f32| roof.height(x.abs()) - 0.07;

    for side in Side::ALL {
        let (half, out) = if matches!(side, Side::Front | Side::Back) {
            (hw + 0.04, hd + 0.03)
        } else {
            (hd - 0.12, hw + 0.03)
        };
        let mut m = foundation((-half, half), base, 0.2, &mut rng);
        m.transform_from(0, side.place(out));
        add("foundation", PartKind::Foundation, m);
    }
    for (x, name) in [
        ((-hw + 0.06, 0.1), "floor left"),
        ((0.1, hw - 0.06), "floor right"),
    ] {
        add(
            name,
            PartKind::Floor,
            floor(
                x,
                (-hd + 0.08, hd - 0.08),
                base + 0.04,
                (-hw + 0.06, hw - 0.06),
                palette::WOOD_DARK,
                4,
            ),
        );
    }

    // Weathered planks, with a few replacements from other people's fences.
    let tone = |seed: u32| {
        move |k: i32| match (seed, k) {
            (1, 2) => palette::WALL_TEAL.shade(0.95),
            (1, -4) | (2, 1) => palette::TRIM_CREAM.shade(0.9),
            (2, -4) => palette::WALL_CORAL.shade(0.95),
            (4, 0) => palette::WALL_TEAL.shade(1.05),
            _ => palette::WOOD_LIGHT
                .mix(palette::WOOD_DARK, 0.5 * noise(seed, k, 40))
                .shade(0.92 + 0.2 * noise(seed, k, 41)),
        }
    };
    let entry = Opening::new(-0.16, base, 0.96, 1.62);
    let light = Opening::new(0.156, 0.76, 0.94, 0.58);
    let mut planks = |name, side: Side, range, openings: &[Opening]| {
        let (seed, m) = match side {
            Side::Front | Side::Back => {
                let seed = if side == Side::Front { 1 } else { 3 };
                (
                    side.place(hd),
                    plank_wall(range, 0.32, base, &top, openings, &tone(seed), seed),
                )
            }
            _ => {
                let seed = if side == Side::Right { 2 } else { 4 };
                (
                    side.place(hw),
                    plank_wall(
                        range,
                        0.3125,
                        base,
                        &|_| top(hw) + 0.03,
                        openings,
                        &tone(seed),
                        seed,
                    ),
                )
            }
        };
        let mut m = m;
        m.transform_from(0, seed);
        add(name, PartKind::Wall, m);
    };
    planks("front left", Side::Front, -5..-2, &[entry]);
    planks("front over door", Side::Front, -2..1, &[entry]);
    planks("front right", Side::Front, 1..5, &[entry]);
    planks("back left", Side::Back, -5..-1, &[]);
    planks("back middle", Side::Back, -1..2, &[]);
    planks("back right", Side::Back, 2..5, &[]);
    planks("right front", Side::Right, -4..-1, &[light]);
    planks("right back", Side::Right, -1..4, &[light]);
    planks("left back", Side::Left, -4..0, &[]);
    planks("left front", Side::Left, 0..4, &[]);

    for (x, z) in [(1.0, 1.0), (1.0, -1.0), (-1.0, -1.0), (-1.0, 1.0)] {
        let at = v(x * (hw - 0.02), 0.02, z * (hd - 0.02));
        add(
            "corner post",
            PartKind::Beam,
            beam(
                at,
                at.with_y(top(hw) + 0.02),
                Vec3::Z,
                (0.19, 0.19),
                palette::WOOD_DARK.shade(rng.range(0.95, 1.15)),
            ),
        );
    }
    add(
        "ridge beam",
        PartKind::Beam,
        beam(
            v(0.0, roof.ridge - 0.17, -hd - 0.3),
            v(0.0, roof.ridge - 0.17, hd + 0.36),
            Vec3::Y,
            (0.13, 0.18),
            palette::WOOD_DARK,
        ),
    );

    // Roof slopes face +X and -X; the ridge runs front to back.
    let overhang = hd + 0.34;
    let style = RoofStyle {
        color: palette::ROOF_BRICK,
        tile: (0.42, 0.36),
        deck: palette::WOOD_DARK,
    };
    let rows = (roof.length() / style.tile.1).ceil() as i32;
    let style = RoofStyle {
        tile: (2.0 * overhang / 8.0, roof.length() / rows as f32),
        ..style
    };
    for (sign, name) in [(1.0f32, "roof right"), (-1.0, "roof left")] {
        let at = move |u: f32, s: f32| {
            let x = roof.up(s);
            v(sign * x, roof.height(x), -sign * u)
        };
        for columns in [-5..0, 0..5] {
            let mut m = roof_slab(
                &at,
                0..rows,
                columns.clone(),
                &|_| vec![(-overhang, overhang)],
                &style,
                21 + sign as u32,
            );
            // Boards along the two gable ends.
            let end = if columns.start < 0 {
                -overhang
            } else {
                overhang
            };
            let path: Vec<Vec3> = (0..=5)
                .map(|i| at(end, roof.length() * i as f32 / 5.0) - Vec3::Y * 0.02)
                .collect();
            m.append(&curved_trim(
                &path,
                Vec3::Z,
                (0.17, 0.07),
                palette::TRIM_CREAM.shade(0.96),
            ));
            add(name, PartKind::Roof, m);
        }
    }
    let ridge: Vec<Vec3> = (0..=6)
        .map(|i| {
            v(
                0.0,
                roof.ridge + 0.05,
                -overhang + 2.0 * overhang * i as f32 / 6.0,
            )
        })
        .collect();
    add(
        "ridge caps",
        PartKind::Roof,
        ridge_caps(&ridge, 0.17, palette::ROOF_BRICK.shade(0.85), &mut rng),
    );
    add(
        "stovepipe",
        PartKind::Chimney,
        stovepipe(v(-0.75, roof.height(0.75) - 0.1, -0.55), 1.0, 0.1),
    );

    let mut m = door(
        &entry,
        palette::WALL_TEAL,
        palette::TRIM_CREAM.shade(0.95),
        false,
        -0.28,
        0.06,
        &mut rng,
    );
    m.bend_from(0, |p| p + v(0.03 * (p.y - 1.0), 0.03 * (p.x + 0.2), 0.0));
    m.transform_from(0, Side::Front.place(hd));
    add("door", PartKind::Trim, m);
    let pane = WindowStyle {
        frame: palette::TRIM_CREAM,
        pane: Pane::Lit,
        grid: (2, 2),
        shutters: None,
        flower_box: true,
        curtains: None,
        thickness: 0.06,
    };
    let mut m = window(&light, &pane, &mut rng);
    m.transform_from(0, Side::Right.place(hw));
    add("window", PartKind::Trim, m);

    let mut m = horseshoe(0.17);
    m.transform_from(
        0,
        Side::Front.place(hd)
            * Affine3A::from_rotation_translation(
                Quat::from_rotation_z(0.22),
                v(-0.14, 2.17, 0.03),
            ),
    );
    add("horseshoe", PartKind::Trim, m);
    // Two boards nailed across a hole, as you do.
    let mut m = Mesh::new();
    for (a, b, c) in [
        (
            v(0.52, 0.95, 0.03),
            v(1.42, 1.32, 0.03),
            palette::TRIM_CREAM,
        ),
        (
            v(0.55, 1.36, 0.075),
            v(1.38, 0.98, 0.075),
            palette::WALL_BUTTER,
        ),
    ] {
        timber(
            &mut m,
            a,
            b,
            Vec3::Z,
            (0.17, 0.045),
            1,
            Surface::wood(c.shade(0.92), Grain::X),
        );
    }
    m.transform_from(0, Side::Front.place(hd));
    m.append_at(
        &porch_lamp(Vec3::ZERO),
        Side::Front.place(hd) * Affine3A::from_translation(v(-0.98, 1.6, 0.0)),
    );
    add("patch and lantern", PartKind::Trim, m);

    let mut m = shovel(1.35);
    m.transform_from(
        0,
        Affine3A::from_rotation_translation(
            Quat::from_euler(glam::EulerRot::XYZ, -0.2, 0.3, 0.1),
            v(1.38, 0.0, hd + 0.36),
        ),
    );
    let mut rake = rake(1.5);
    rake.transform_from(
        0,
        Affine3A::from_rotation_translation(
            Quat::from_euler(glam::EulerRot::XYZ, -0.15, -0.2, -0.1),
            v(1.02, 0.0, hd + 0.33),
        ),
    );
    m.append(&rake);
    add("tools", PartKind::Trim, m);
    let mut m = Mesh::new();
    for (x, z, r, k) in [
        (-1.35, hd + 0.35, 0.2, 0.0),
        (-1.02, hd + 0.52, 0.14, 1.0),
        (-1.38, hd + 0.8, 0.12, 0.3),
    ] {
        m.append_at(
            &flower_pot(r, k > 0.1, &mut rng),
            Affine3A::from_translation(v(x, 0.0, z)),
        );
    }
    add("pots", PartKind::Trim, m);

    // Inside: a bench with paint tins and a rain barrel.
    let mut m = Mesh::new();
    let wood = Surface::wood(palette::WOOD_LIGHT, Grain::X);
    m.block(v(-0.55, 0.92, -0.95), v(1.7, 0.09, 0.5), 0.025, wood);
    m.block(v(-0.55, 0.45, -0.95), v(1.5, 0.06, 0.42), 0.02, wood);
    for x in [-1.3, 0.2] {
        m.block(
            v(x, 0.52, -0.95),
            v(0.1, 0.74, 0.44),
            0.025,
            Surface::wood(palette::WOOD_DARK, Grain::Y),
        );
    }
    for (x, c) in [
        (-1.15, palette::WALL_CORAL),
        (-0.85, palette::WALL_BUTTER),
        (-0.3, palette::WALL_LILAC),
    ] {
        m.lathe(
            v(x, 0.965, -0.95),
            &[(0.0, 0.0), (0.1, 0.0), (0.1, 0.2), (0.0, 0.2)],
            9,
            Surface::new(c, Material::Shiny),
        );
    }
    add("bench", PartKind::Furniture, m);
    let mut m = Mesh::new();
    let stave = Surface::wood(palette::WOOD_LIGHT.shade(0.85), Grain::Y);
    let at = v(1.12, base + 0.05, -0.8);
    m.lathe(
        at,
        &[
            (0.0, 0.0),
            (0.24, 0.0),
            (0.31, 0.35),
            (0.25, 0.72),
            (0.2, 0.72),
            (0.2, 0.62),
            (0.0, 0.62),
        ],
        12,
        stave,
    );
    for y in [0.14, 0.52] {
        m.lathe(
            at + Vec3::Y * y,
            &[(0.27, 0.0), (0.315, 0.0), (0.315, 0.07), (0.27, 0.07)],
            12,
            Surface::new(palette::METAL_DARK, Material::Shiny),
        );
    }
    add("barrel", PartKind::Furniture, m);

    let crook = Crook {
        half: (hw, overhang),
        lean: (0.13, 0.04),
        twist: 0.02,
        flare: 0.06,
        sag: 0.17,
        sag_from: 1.3,
        sag_to: 2.6,
        sag_along_x: false,
    };
    super::finish(&mut parts, &crook, |p, c| {
        // Damp, mossy feet.
        c.mix(palette::HEDGE, 0.3 * (1.0 - p.y / 0.7).clamp(0.0, 1.0))
    });
    House {
        name: "Shed",
        size: (w, d),
        parts,
    }
}

/// Lucky horseshoe facing +Z, `r` metres in radius.
pub fn horseshoe(r: f32) -> Mesh {
    let mut m = Mesh::new();
    let path: Vec<Vec3> = loop_path(Vec3::ZERO, (r * 0.85, r), 16)
        .into_iter()
        .cycle()
        .skip(5)
        .take(14)
        .collect();
    rail(
        &mut m,
        &path,
        Vec3::Z,
        (r * 0.36, 0.05),
        0.012,
        false,
        Surface::new(palette::METAL, Material::Shiny),
    );
    m
}

/// Garden shovel standing on its blade.
pub fn shovel(h: f32) -> Mesh {
    let mut m = Mesh::new();
    let wood = Surface::wood(palette::WOOD_LIGHT, Grain::Y);
    m.tube(
        &[
            (v(0.0, 0.3, 0.0), 0.028),
            (v(0.02, h * 0.6, 0.0), 0.026),
            (v(0.0, h, 0.0), 0.026),
        ],
        6,
        wood,
    );
    m.tube(
        &[(v(-0.1, h, 0.0), 0.028), (v(0.1, h, 0.0), 0.028)],
        6,
        wood.color(palette::DOOR_RED),
    );
    let mut blade = box_corners(v(-0.13, 0.0, -0.02), v(0.13, 0.36, 0.02));
    blade[0].x = -0.05;
    blade[1].x = 0.05;
    blade[4].x = -0.05;
    blade[5].x = 0.05;
    m.hexa(blade, 0.015, Surface::new(palette::METAL, Material::Shiny));
    m
}

/// Garden rake standing on its handle, teeth up.
pub fn rake(h: f32) -> Mesh {
    let mut m = Mesh::new();
    m.tube(
        &[
            (v(0.0, 0.0, 0.0), 0.026),
            (v(-0.02, h * 0.5, 0.0), 0.024),
            (v(0.0, h, 0.0), 0.024),
        ],
        6,
        Surface::wood(palette::WOOD_LIGHT.shade(1.1), Grain::Y),
    );
    let iron = Surface::new(palette::DOOR_RED, Material::Shiny);
    timber(
        &mut m,
        v(-0.2, h, 0.0),
        v(0.2, h, 0.0),
        Vec3::Z,
        (0.05, 0.05),
        1,
        iron,
    );
    for i in 0..5 {
        let x = -0.18 + 0.09 * i as f32;
        timber(
            &mut m,
            v(x, h, 0.02),
            v(x, h + 0.02, 0.13),
            Vec3::Y,
            (0.025, 0.025),
            1,
            iron,
        );
    }
    m
}

/// Clay flower pot, `r` metres in radius at the rim.
pub fn flower_pot(r: f32, blooming: bool, rng: &mut Rng) -> Mesh {
    let mut m = Mesh::new();
    let clay = Surface::new(
        palette::PIPE_COPPER.shade(rng.range(0.9, 1.05)),
        Material::Grit,
    );
    m.lathe(
        Vec3::ZERO,
        &[
            (0.0, 0.0),
            (r * 0.65, 0.0),
            (r * 0.9, r * 1.25),
            (r * 1.08, r * 1.25),
            (r * 1.08, r * 1.6),
            (r * 0.88, r * 1.6),
            (r * 0.86, r * 1.4),
            (0.0, r * 1.45),
        ],
        11,
        clay,
    );
    m.ball(
        v(0.0, r * 1.7, 0.0),
        v(r * 0.95, r * 0.7, r * 0.95),
        Quat::IDENTITY,
        4,
        Surface::new(palette::HEDGE.mix(palette::GRASS, 0.4), Material::Soft),
    );
    if blooming {
        for i in 0..5 {
            let a = i as f32 * 1.26;
            let up = v(a.cos() * 0.8, 0.8, a.sin() * 0.8);
            super::kit::blossom(
                &mut m,
                v(0.0, r * 1.75, 0.0) + up * r * 0.85,
                up,
                r * 0.5,
                Surface::new(palette::BLOSSOM, Material::Soft),
                Surface::paint(palette::MONEY),
            );
        }
    } else {
        for i in 0..5 {
            let a = i as f32 * 1.26 + 0.3;
            let d = v(a.cos(), 0.0, a.sin());
            m.tube(
                &[
                    (v(0.0, r * 1.7, 0.0), 0.02),
                    (v(0.0, r * 3.2, 0.0) + d * r * 0.8, 0.045),
                    (v(0.0, r * 3.4, 0.0) + d * r * 1.7, 0.01),
                ],
                4,
                Surface::new(palette::GRASS.shade(0.9), Material::Soft),
            );
        }
    }
    m
}
