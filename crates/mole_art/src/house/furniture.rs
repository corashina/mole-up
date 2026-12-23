//! Simple chunky furniture. Each piece stands at the origin and faces +Z.

use super::kit::{lid, timber};
use crate::mesh::{Grain, Material, Mesh, Surface, box_corners};
use crate::palette::{self, Rgb};
use glam::{Affine3A, Quat, Vec3};

const fn v(x: f32, y: f32, z: f32) -> Vec3 {
    Vec3::new(x, y, z)
}

fn legs(m: &mut Mesh, half: (f32, f32), top: f32, r: f32, s: Surface) {
    for (x, z) in [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
        m.beam(
            v(x * half.0 * 1.08, 0.0, z * half.1 * 1.08),
            v(x * half.0, top, z * half.1),
            (r, r),
            1.5,
            0.02,
            s,
        );
    }
}

/// Bed with a patchwork quilt; `w` by `l` metres.
pub fn bed(w: f32, l: f32, quilt: Rgb) -> Mesh {
    let mut m = Mesh::new();
    let wood = Surface::wood(palette::WOOD_DARK, Grain::X);
    m.block(v(0.0, 0.28, 0.0), v(w, 0.2, l), 0.04, wood);
    legs(&mut m, (w * 0.45, l * 0.46), 0.3, 0.1, wood);
    let mut head = box_corners(
        v(-w * 0.5, 0.2, -l * 0.5 - 0.05),
        v(w * 0.5, 1.05, -l * 0.5 + 0.06),
    );
    head[2].x -= 0.08;
    head[6].x -= 0.08;
    head[3].x += 0.1;
    head[7].x += 0.1;
    m.hexa(head, 0.05, wood);
    m.block(v(0.0, 0.42, l * 0.5), v(w + 0.04, 0.5, 0.1), 0.04, wood);
    m.block(
        v(0.0, 0.46, 0.0),
        v(w * 0.95, 0.22, l * 0.95),
        0.09,
        Surface::new(palette::CLOUD, Material::Cloth),
    );
    let mut p = Mesh::new();
    p.block(
        Vec3::ZERO,
        v(w * 0.62, 0.2, 0.38),
        0.09,
        Surface::new(palette::TRIM_CREAM, Material::Cloth),
    );
    m.append_at(
        &p,
        Affine3A::from_rotation_translation(
            Quat::from_euler(glam::EulerRot::XYZ, -0.35, 0.12, 0.0),
            v(0.03, 0.66, -l * 0.34),
        ),
    );
    // Quilt squares, puffed up.
    let (nx, nz) = (4, 4);
    for i in 0..nx {
        for k in 0..nz {
            let (x0, z0) = (
                -w * 0.52 + i as f32 * w * 0.26,
                -l * 0.12 + k as f32 * l * 0.152,
            );
            let c = [
                quilt,
                palette::TRIM_CREAM,
                quilt.mix(palette::WALL_BUTTER, 0.6),
                palette::BLOSSOM,
            ][(i + 3 * k) % 4];
            let at = |y: f32| {
                [
                    v(x0, y, z0 + l * 0.15),
                    v(x0 + w * 0.258, y, z0 + l * 0.15),
                    v(x0 + w * 0.258, y, z0),
                    v(x0, y, z0),
                ]
            };
            lid(
                &mut m,
                at(0.65),
                at(0.4),
                0.05,
                Surface::new(c, Material::Cloth),
            );
        }
    }
    m
}

/// Fat sagging sofa, `w` metres wide.
pub fn sofa(w: f32, cloth: Rgb) -> Mesh {
    let mut m = Mesh::new();
    let s = |k: f32| Surface::new(cloth.shade(k), Material::Cloth);
    legs(
        &mut m,
        (w * 0.42, 0.32),
        0.18,
        0.09,
        Surface::wood(palette::WOOD_DARK, Grain::Y),
    );
    m.block(v(0.0, 0.28, 0.0), v(w, 0.26, 0.86), 0.07, s(0.8));
    for side in [-1.0f32, 1.0] {
        let mut arm = box_corners(v(-0.13, 0.15, -0.44), v(0.13, 0.68, 0.46));
        arm.iter_mut()
            .for_each(|p| p.x += side * (w * 0.5 - 0.05 + 0.12 * p.y));
        m.hexa(arm, 0.09, s(0.94));
        let mut back = box_corners(v(-w * 0.22, 0.3, -0.46), v(w * 0.22, 1.02, -0.2));
        back.iter_mut()
            .for_each(|p| *p += v(side * w * 0.21, side * p.x * 0.05, -0.16 * p.y));
        m.hexa(back, 0.1, s(1.0));
        let y = 0.46 - 0.02 * side;
        m.block(
            v(side * w * 0.21, y, 0.08),
            v(w * 0.41, 0.2, 0.72),
            0.08,
            s(1.08),
        );
    }
    let mut p = Mesh::new();
    p.block(
        Vec3::ZERO,
        v(0.4, 0.38, 0.14),
        0.07,
        Surface::new(palette::WALL_BUTTER, Material::Cloth),
    );
    m.append_at(
        &p,
        Affine3A::from_rotation_translation(
            Quat::from_euler(glam::EulerRot::XYZ, -0.4, 0.3, 0.3),
            v(-w * 0.28, 0.72, -0.1),
        ),
    );
    m
}

/// Table with a mug, a plate and a stool pushed under it.
pub fn table(w: f32, d: f32) -> Mesh {
    let mut m = Mesh::new();
    let wood = Surface::wood(palette::WOOD_LIGHT.shade(0.9), Grain::X);
    for i in 0..3 {
        let z = d * (i as f32 / 3.0 - 1.0 / 3.0);
        m.block(
            v(0.0, 0.78, z),
            v(w + 0.05 * (i % 2) as f32, 0.09, d / 3.0 - 0.006),
            0.025,
            Surface {
                color: wood.color.shade(0.92 + 0.08 * i as f32),
                ..wood
            },
        );
    }
    legs(
        &mut m,
        (w * 0.4, d * 0.36),
        0.76,
        0.1,
        Surface::wood(palette::WOOD_DARK, Grain::Y),
    );
    let china = Surface::new(palette::CLOUD, Material::Shiny);
    m.lathe(
        v(-w * 0.2, 0.82, 0.05),
        &[
            (0.0, 0.0),
            (0.1, 0.0),
            (0.17, 0.035),
            (0.09, 0.02),
            (0.0, 0.02),
        ],
        10,
        china,
    );
    m.lathe(
        v(w * 0.24, 0.82, 0.02),
        &[
            (0.0, 0.0),
            (0.07, 0.0),
            (0.08, 0.15),
            (0.06, 0.15),
            (0.055, 0.1),
            (0.0, 0.1),
        ],
        8,
        china.color(palette::DOOR_RED),
    );
    m.tube(
        &[
            (v(w * 0.24 + 0.07, 0.94, 0.02), 0.014),
            (v(w * 0.24 + 0.13, 0.9, 0.02), 0.014),
            (v(w * 0.24 + 0.07, 0.85, 0.02), 0.014),
        ],
        4,
        china.color(palette::DOOR_RED),
    );
    m.lathe(
        v(0.05, 0.0, d * 0.62),
        &[(0.0, 0.42), (0.2, 0.42), (0.21, 0.5), (0.0, 0.52)],
        10,
        Surface::wood(palette::WALL_CORAL, Grain::X),
    );
    for a in [0.3f32, 2.4, 4.5] {
        m.beam(
            v(0.05 + 0.2 * a.cos(), 0.0, d * 0.62 + 0.2 * a.sin()),
            v(0.05 + 0.1 * a.cos(), 0.44, d * 0.62 + 0.1 * a.sin()),
            (0.06, 0.06),
            1.0,
            0.012,
            wood,
        );
    }
    m
}

/// Claw-foot bathtub with a tap and foam.
pub fn bathtub(l: f32) -> Mesh {
    let mut m = Mesh::new();
    let white = Surface::new(palette::EYE_WHITE, Material::Shiny);
    let start = m.vertices.len();
    m.lathe(
        Vec3::ZERO,
        &[
            (0.0, 0.14),
            (0.24, 0.16),
            (0.36, 0.36),
            (0.4, 0.66),
            (0.46, 0.67),
            (0.47, 0.73),
            (0.38, 0.74),
            (0.34, 0.55),
        ],
        14,
        white,
    );
    m.lathe(
        Vec3::ZERO,
        &[(0.35, 0.58), (0.0, 0.62)],
        14,
        white.color(palette::WINDOW_GLASS.mix(palette::CLOUD, 0.3)),
    );
    m.transform_from(start, Affine3A::from_scale(v(l / 0.9, 1.0, 0.95)));
    let brass = Surface::new(palette::MONEY, Material::Shiny);
    for (x, z) in [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
        m.ball(
            v(x * l * 0.27, 0.09, z * 0.2),
            v(0.08, 0.1, 0.08),
            Quat::IDENTITY,
            3,
            brass,
        );
    }
    let x = l * 0.42;
    m.tube(
        &[
            (v(x + 0.12, 0.0, 0.0), 0.03),
            (v(x + 0.12, 0.92, 0.0), 0.028),
            (v(x + 0.08, 1.03, 0.0), 0.028),
            (v(x, 1.05, 0.0), 0.028),
            (v(x - 0.07, 0.99, 0.0), 0.028),
            (v(x - 0.09, 0.9, 0.0), 0.03),
        ],
        6,
        brass,
    );
    for (x, y, z, r) in [
        (-0.3, 0.66, 0.05, 0.16),
        (-0.12, 0.68, -0.1, 0.13),
        (-0.42, 0.68, -0.06, 0.12),
        (0.05, 0.64, 0.08, 0.1),
    ] {
        m.ball(
            v(x * l * 0.8, y, z),
            Vec3::splat(r),
            Quat::IDENTITY,
            4,
            Surface::new(palette::CLOUD, Material::Cloth),
        );
    }
    m
}

/// Standing lamp with a lit, crooked shade.
pub fn lamp(h: f32) -> Mesh {
    let mut m = Mesh::new();
    let iron = Surface::new(palette::METAL_DARK, Material::Shiny);
    m.lathe(
        Vec3::ZERO,
        &[(0.0, 0.0), (0.2, 0.0), (0.18, 0.06), (0.03, 0.09)],
        10,
        iron,
    );
    m.tube(
        &[
            (v(0.0, 0.05, 0.0), 0.028),
            (v(0.04, h * 0.45, 0.0), 0.025),
            (v(-0.02, h * 0.85, 0.0), 0.025),
        ],
        6,
        iron,
    );
    let start = m.vertices.len();
    let shade = Surface::new(
        palette::WINDOW_GLOW.mix(palette::WALL_CORAL, 0.35),
        Material::Glow,
    );
    m.lathe(
        Vec3::ZERO,
        &[(0.0, 0.03), (0.27, 0.0), (0.15, 0.36), (0.0, 0.37)],
        10,
        shade,
    );
    m.transform_from(
        start,
        Affine3A::from_rotation_translation(Quat::from_rotation_z(0.14), v(-0.02, h * 0.8, 0.0)),
    );
    m
}

/// Iron cooking stove with an oven door, a pot and a lit grate.
pub fn stove() -> Mesh {
    let mut m = Mesh::new();
    let iron = Surface::new(palette::METAL_DARK, Material::Shiny);
    let mut body = box_corners(v(-0.42, 0.14, -0.32), v(0.42, 0.9, 0.32));
    body[2].x -= 0.05;
    body[6].x -= 0.05;
    m.hexa(body, 0.05, iron.color(palette::WALL_BUTTER));
    m.block(v(-0.02, 0.93, 0.0), v(0.98, 0.09, 0.74), 0.03, iron);
    legs(&mut m, (0.34, 0.24), 0.16, 0.08, iron);
    m.block(
        v(-0.1, 0.55, 0.33),
        v(0.5, 0.42, 0.06),
        0.03,
        iron.color(palette::TRIM_CREAM),
    );
    m.block(
        v(-0.1, 0.55, 0.36),
        v(0.32, 0.2, 0.03),
        0.01,
        Surface::new(
            palette::HAZARD.mix(palette::WINDOW_GLOW, 0.4),
            Material::Glow,
        ),
    );
    timber(
        &mut m,
        v(-0.32, 0.8, 0.39),
        v(0.12, 0.8, 0.39),
        Vec3::Z,
        (0.04, 0.04),
        1,
        iron,
    );
    for y in [0.45, 0.65] {
        m.ball(
            v(0.29, y, 0.34),
            Vec3::splat(0.045),
            Quat::IDENTITY,
            3,
            iron,
        );
    }
    m.lathe(
        v(0.18, 0.97, 0.02),
        &[
            (0.0, 0.0),
            (0.17, 0.0),
            (0.18, 0.22),
            (0.2, 0.23),
            (0.19, 0.25),
            (0.05, 0.29),
            (0.0, 0.33),
        ],
        10,
        Surface::new(palette::PIPE_COPPER, Material::Shiny),
    );
    m.tube(
        &[(v(-0.25, 0.95, -0.2), 0.08), (v(-0.25, 1.75, -0.2), 0.08)],
        7,
        iron,
    );
    m
}
