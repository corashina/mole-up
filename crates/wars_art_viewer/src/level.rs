//! Hands `wars_sim`'s soil and house pieces to `wars_render`.

use wars_levels::PartKind;
use wars_render::{PieceKind, PieceMaterial, PieceVertex, Place, Soil, SoilVertex};
use wars_sim::{Pose, Sim, SoilMesh};

/// One piece, with its corners in the form that `wars_render` takes.
pub struct Slab {
    pub vertices: Vec<PieceVertex>,
    pub place: Place,
    pub material: PieceMaterial,
    pub kind: PieceKind,
}

/// Every piece of both houses, as they stand at first.
pub fn slabs(sim: &Sim) -> Vec<Slab> {
    let materials: Vec<_> = sim.materials().map(material).collect();
    sim.pieces()
        .iter()
        .map(|piece| {
            let vertices: Vec<_> = piece
                .slab
                .mesh()
                .iter()
                .map(|c| PieceVertex {
                    position: c.position.to_array(),
                    normal: c.normal.to_array(),
                    edge: c.edge,
                })
                .collect();
            Slab {
                vertices,
                place: place(piece.slab.pose, 0.0, 1.0),
                material: materials[piece.material],
                kind: kind(piece.kind),
            }
        })
        .collect()
}

pub fn place(pose: Pose, crack: f32, size: f32) -> Place {
    Place {
        position: pose.translation.to_array(),
        rotation: pose.rotation.to_array(),
        crack,
        size,
    }
}

pub fn soil_vertices(mesh: &SoilMesh) -> Vec<SoilVertex> {
    mesh.corners
        .iter()
        .map(|c| SoilVertex {
            position: c.position.to_array(),
            normal: c.normal.to_array(),
            soil: if c.wet { Soil::Mud } else { Soil::Topsoil },
        })
        .collect()
}

pub fn material(name: &str) -> PieceMaterial {
    match name {
        "brick" => PieceMaterial::Brick,
        "stone" => PieceMaterial::Stone,
        "concrete" => PieceMaterial::Concrete,
        "glass" => PieceMaterial::Glass,
        "metal" => PieceMaterial::Metal,
        "roof_tile" => PieceMaterial::RoofTile,
        _ => PieceMaterial::Wood,
    }
}

fn kind(kind: PartKind) -> PieceKind {
    match kind {
        PartKind::Footing => PieceKind::Footing,
        PartKind::Floor => PieceKind::Floor,
        PartKind::Wall => PieceKind::Wall,
        PartKind::Roof => PieceKind::Roof,
        PartKind::Chimney => PieceKind::Chimney,
    }
}
