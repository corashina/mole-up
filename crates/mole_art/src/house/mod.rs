//! Houses as separate parts, so the collapse code can move, crack and drop
//! each one. A part keeps its look when it is broken off.
//!
//! [`shed`] and [`cottage`] are put together from the pieces in [`build`] and
//! [`furniture`]; other houses can feed their own sizes into the same pieces.

use crate::mesh::Mesh;
use crate::palette::Rgb;
use glam::Vec3;

pub mod build;
mod cottage;
pub mod furniture;
pub(crate) mod kit;
mod shed;

pub use build::*;
pub use cottage::{cottage, fireplace, gable_roof, porch_post};
pub use shed::{flower_pot, horseshoe, rake, shed, shovel};

/// What a part does in the building. Collapse code reads this; it also decides
/// which dust and debris a break makes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PartKind {
    Foundation,
    Floor,
    /// Load-bearing post or beam.
    Beam,
    Wall,
    Roof,
    Chimney,
    /// Doors, windows, shutters, porch lamps: decoration that falls off first.
    Trim,
    Furniture,
}

/// Where the collapse code may break a part from its neighbours: parts are
/// authored so that their meshes meet, never overlap by more than a few cm.
#[derive(Clone, Debug)]
pub struct Part {
    pub name: &'static str,
    pub kind: PartKind,
    /// In house space: metres, ground at `y = 0`, front door facing +Z.
    pub mesh: Mesh,
}

#[derive(Clone, Debug)]
pub struct House {
    pub name: &'static str,
    /// Footprint, width by depth.
    pub size: (f32, f32),
    pub parts: Vec<Part>,
}

impl House {
    /// Whole house as one mesh, for drawing it in a single call while intact.
    pub fn merged(&self) -> Mesh {
        let mut m = Mesh::new();
        for p in &self.parts {
            m.append(&p.mesh);
        }
        m
    }

    /// Centre of a part's bounding box, a good pivot for a falling body.
    pub fn center(part: &Part) -> Vec3 {
        part.mesh
            .bounds()
            .map_or(Vec3::ZERO, |(a, b)| (a + b) * 0.5)
    }
}

/// Bends and weathers every part of a finished building together. `paint`
/// adjusts colours by position before the bend.
pub fn finish(parts: &mut [Part], crook: &Crook, paint: impl Fn(Vec3, Rgb) -> Rgb) {
    for p in parts {
        if matches!(p.kind, PartKind::Wall | PartKind::Trim | PartKind::Beam) {
            p.mesh.tint_from(0, &paint);
        }
        crook.bend(&mut p.mesh);
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::mesh::Vertex;

    fn check(
        h: &House,
        triangles: std::ops::RangeInclusive<usize>,
        count: std::ops::RangeInclusive<usize>,
    ) {
        let n: usize = h.parts.iter().map(|p| p.mesh.triangle_count()).sum();
        println!("{}: {n} triangles in {} parts", h.name, h.parts.len());
        for kind in [
            PartKind::Foundation,
            PartKind::Floor,
            PartKind::Beam,
            PartKind::Wall,
            PartKind::Roof,
            PartKind::Chimney,
            PartKind::Trim,
            PartKind::Furniture,
        ] {
            let of = || h.parts.iter().filter(|p| p.kind == kind);
            println!(
                "  {kind:?}: {} parts, {} triangles",
                of().count(),
                of().map(|p| p.mesh.triangle_count()).sum::<usize>()
            );
            assert!(of().count() > 0, "{} has no {kind:?}", h.name);
        }
        assert!(triangles.contains(&n), "{} has {n} triangles", h.name);
        assert!(
            count.contains(&h.parts.len()),
            "{} has {} parts",
            h.name,
            h.parts.len()
        );
        for p in &h.parts {
            sound(p.name, &p.mesh);
            assert!(
                p.mesh.bounds().unwrap().0.y > -0.6,
                "{} is too deep",
                p.name
            );
        }
    }

    /// Finite, not empty, and every triangle faces the way its normals say.
    pub(crate) fn sound(name: &str, m: &Mesh) {
        assert!(m.triangle_count() > 0, "{name} is empty");
        assert!(
            m.vertices.iter().all(|v| v.position().is_finite()),
            "{name} has broken positions"
        );
        let bad = m.indices.chunks_exact(3).filter(|t| {
            let v = [0, 1, 2].map(|i| m.vertices[t[i] as usize]);
            let [a, b, c] = v.map(|v| v.position());
            let face = (b - a).cross(c - a);
            // Slivers at the poles of a ball have no direction of their own.
            face.length() > 1e-4 && face.dot(v.iter().map(Vertex::normal_vec).sum()) < 0.0
        });
        assert_eq!(bad.count(), 0, "{name} has inverted faces");
    }

    #[test]
    fn shed_is_sound() {
        check(&shed(), 6_000..=15_000, 20..=40);
    }

    #[test]
    fn cottage_is_sound() {
        check(&cottage(), 25_000..=45_000, 70..=90);
    }

    #[test]
    fn furniture_is_sound() {
        use crate::palette::WALL_CORAL;
        for (name, m) in [
            ("bed", furniture::bed(1.2, 2.0, WALL_CORAL)),
            ("sofa", furniture::sofa(1.8, WALL_CORAL)),
            ("table", furniture::table(1.2, 0.8)),
            ("bathtub", furniture::bathtub(1.6)),
            ("lamp", furniture::lamp(1.6)),
            ("stove", furniture::stove()),
        ] {
            sound(name, &m);
        }
    }

    /// Builders must cope with sizes other than those used here.
    #[test]
    fn builders_take_other_sizes() {
        let style = WallStyle {
            outside: crate::palette::WALL_BUTTER,
            inside: crate::palette::PLASTER,
            thickness: 0.2,
            board: 0.3,
            siding: true,
            stripe: None,
        };
        let holes = [
            Opening::new(1.0, 0.9, 1.2, 1.2),
            Opening::round(4.0, 1.8, 0.5),
        ];
        let whole = wall(
            (0.0, 6.0),
            (0.0, 3.0),
            (0.0, 6.0),
            &holes,
            &|_| (-9.0, 9.0),
            &style,
            1,
        );
        sound("long wall", &whole);
        let mut rng = crate::mesh::Rng::new(1);
        sound(
            "tall chimney",
            &chimney(Vec3::ZERO, 1.2, 6.0, 0.3, 3, &mut rng),
        );
        let roof = RoofCurve {
            run: 6.0,
            ridge: 9.0,
            eave: 5.0,
            hollow: 0.0,
        };
        assert!((roof.reach(roof.height(2.5)) - 2.5).abs() < 0.01);
        assert!((roof.up(roof.length()) - 0.0).abs() < 0.01 && (roof.up(0.0) - 6.0).abs() < 0.01);
    }
}
