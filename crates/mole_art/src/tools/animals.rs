//! Simple shapes of the animals that neighbours send, each in one stiff piece. The dog has a model
//! that moves in `characters`, and these are here until the others have one too.

use super::{cloth, shiny, v};
use crate::mesh::{Material, Mesh, Surface};
use crate::palette as pal;
use glam::{Quat, Vec3};

fn fur(c: pal::Rgb) -> Surface {
    Surface::new(c, Material::Soft)
}

fn egg(m: &mut Mesh, at: Vec3, radii: Vec3, detail: u32, s: Surface) {
    m.ball(at, radii, Quat::IDENTITY, detail, s);
}

/// Two of the same, left and right.
fn pair(m: &mut Mesh, at: Vec3, radii: Vec3, detail: u32, s: Surface) {
    for side in [-1.0, 1.0] {
        egg(m, at * v(side, 1.0, 1.0), radii, detail, s);
    }
}

/// Earth that a mole has pushed up.
pub fn molehill() -> Mesh {
    let mut m = Mesh::new();
    let soil = Surface::new(pal::SOIL_TOPSOIL, Material::Grit);
    let profile = [
        (0.55, 0.0),
        (0.46, 0.08),
        (0.28, 0.24),
        (0.12, 0.31),
        (0.0, 0.31),
    ];
    m.lathe(Vec3::ZERO, &profile, 10, soil);
    for (x, z, size) in [(0.5, 0.2, 0.09), (-0.42, 0.34, 0.07), (0.1, -0.56, 0.08)] {
        egg(&mut m, v(x, 0.03, z), Vec3::splat(size), 3, soil);
    }
    m
}

/// A mole down to its waist. It stands in a hill, so nobody sees the rest.
pub fn mole() -> Mesh {
    let mut m = Mesh::new();
    egg(
        &mut m,
        v(0.0, 0.12, 0.0),
        v(0.17, 0.27, 0.16),
        6,
        fur(pal::MOLE_FUR),
    );
    egg(
        &mut m,
        v(0.0, 0.25, -0.13),
        v(0.09, 0.07, 0.12),
        5,
        fur(pal::MOLE_FUR_LIGHT),
    );
    egg(
        &mut m,
        v(0.0, 0.27, -0.25),
        Vec3::splat(0.045),
        4,
        shiny(pal::MOLE_PINK),
    );
    pair(
        &mut m,
        v(0.07, 0.31, -0.12),
        Vec3::splat(0.025),
        3,
        shiny(pal::CABLE_BLACK),
    );
    pair(
        &mut m,
        v(0.2, 0.1, -0.1),
        v(0.075, 0.09, 0.03),
        4,
        cloth(pal::MOLE_PINK),
    );
    m
}

/// A goat with its nose up. The feet are on the ground.
pub fn goat() -> Mesh {
    let mut m = Mesh::new();
    let (coat, horn) = (fur(pal::TRIM_CREAM), cloth(pal::SOIL_GRAVEL));
    egg(&mut m, v(0.0, 0.62, 0.05), v(0.21, 0.23, 0.42), 6, coat);
    for z in [-0.22, 0.32] {
        for x in [-0.12, 0.12] {
            m.beam(v(x, 0.55, z), v(x, 0.05, z), (0.1, 0.1), 0.7, 0.01, coat);
            m.block(v(x, 0.03, z), v(0.09, 0.06, 0.1), 0.01, horn);
        }
    }
    m.beam(
        v(0.0, 0.7, -0.28),
        v(0.0, 1.0, -0.42),
        (0.2, 0.2),
        0.75,
        0.03,
        coat,
    );
    egg(&mut m, v(0.0, 1.03, -0.52), v(0.1, 0.11, 0.2), 5, coat);
    egg(
        &mut m,
        v(0.0, 1.0, -0.7),
        v(0.06, 0.05, 0.04),
        4,
        cloth(pal::MOLE_PINK),
    );
    // The beard.
    m.beam(
        v(0.0, 0.95, -0.6),
        v(0.0, 0.78, -0.62),
        (0.07, 0.05),
        0.3,
        0.005,
        horn,
    );
    pair(
        &mut m,
        v(0.09, 1.08, -0.56),
        Vec3::splat(0.028),
        3,
        shiny(pal::CABLE_BLACK),
    );
    pair(&mut m, v(0.17, 1.06, -0.4), v(0.09, 0.03, 0.045), 4, coat);
    for x in [-0.05, 0.05] {
        let path = [
            (v(x, 1.1, -0.45), 0.032),
            (v(x * 1.6, 1.26, -0.36), 0.024),
            (v(x * 2.2, 1.28, -0.2), 0.008),
        ];
        m.tube(&path, 5, horn);
    }
    egg(&mut m, v(0.0, 0.8, 0.46), v(0.05, 0.09, 0.05), 4, coat);
    m
}

/// Bees around the origin. They seem to fly when it turns.
pub fn swarm() -> Mesh {
    const BEES: usize = 14;
    let mut m = Mesh::new();
    let (honey, dark) = (cloth(pal::WALL_HONEY), cloth(pal::CABLE_BLACK));
    let wings = cloth(pal::EYE_WHITE);
    for i in 0..BEES {
        // Spread over a ball, from the bottom to the top.
        let up = (i as f32 + 0.5) / BEES as f32 * 2.0 - 1.0;
        let (sin, cos) = (i as f32 * 2.4).sin_cos();
        let out = (1.0 - up * up).sqrt() * (0.55 + 0.4 * ((i * 7 % 5) as f32 / 4.0));
        let at = v(cos * out, up * 0.75, sin * out);
        // Along the way round.
        let along = v(-sin, 0.0, cos);
        egg(&mut m, at, Vec3::splat(0.055), 3, honey);
        egg(&mut m, at + along * 0.06, Vec3::splat(0.045), 3, dark);
        egg(&mut m, at + Vec3::Y * 0.06, v(0.05, 0.012, 0.05), 3, wings);
    }
    m
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn animals_cost_little() {
        for (name, mesh) in [
            ("molehill", molehill()),
            ("mole", mole()),
            ("goat", goat()),
            ("swarm", swarm()),
        ] {
            let count = mesh.triangle_count();
            println!("{name}: {count}");
            assert!(count <= 1200, "{name} has {count} triangles");
        }
    }
}
