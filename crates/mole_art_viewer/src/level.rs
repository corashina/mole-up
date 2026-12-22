//! Hands `mole_sim`'s soil and house pieces to `mole_render`.

use mole_art::soil::{Service, Soil};
use mole_levels::{PartKind, UtilityKind};
use mole_render::{PieceKind, PieceMaterial, PieceVertex, Place, SoilVertex};
use mole_sim::{Pose, Sim, SoilMesh};

/// One piece, with its corners in the form that `mole_render` takes.
pub struct Slab {
    pub vertices: Vec<PieceVertex>,
    pub indices: Vec<u32>,
    pub place: Place,
    pub material: PieceMaterial,
    pub kind: PieceKind,
}

/// Every piece of the standing house.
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
                indices: (0..vertices.len() as u32).collect(),
                vertices,
                place: place(piece.slab.pose, 0.0),
                material: materials[piece.material],
                kind: kind(piece.kind),
            }
        })
        .collect()
}

pub fn place(pose: Pose, crack: f32) -> Place {
    Place {
        position: pose.translation.to_array(),
        rotation: pose.rotation.to_array(),
        crack,
    }
}

/// The names that `mole_levels` uses, in the order of `Soil::kinds`.
pub fn soils(sim: &Sim) -> Vec<Soil> {
    let look = |name: &str| match name {
        "clay" => Soil::Clay,
        "sand" => Soil::Sand,
        "mud" => Soil::Mud,
        "gravel" => Soil::Gravel,
        "topsoil" => Soil::Topsoil,
        _ => Soil::Rock,
    };
    sim.soil().kinds().iter().map(|k| look(&k.name)).collect()
}

pub fn soil_vertices(mesh: &SoilMesh, soils: &[Soil]) -> Vec<SoilVertex> {
    mesh.corners
        .iter()
        .map(|c| SoilVertex {
            position: c.position.to_array(),
            normal: c.normal.to_array(),
            soil: soils[usize::from(c.kind)],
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
        PartKind::Post => PieceKind::Post,
        PartKind::Floor => PieceKind::Floor,
        PartKind::Wall => PieceKind::Wall,
        PartKind::Roof => PieceKind::Roof,
        PartKind::Chimney => PieceKind::Chimney,
    }
}

pub fn service(kind: UtilityKind) -> Service {
    match kind {
        UtilityKind::WaterPipe => Service::Water,
        UtilityKind::PowerCable => Service::PowerCable,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use glam::Vec3;

    #[test]
    fn every_face_points_out_of_its_piece() {
        let campaign = mole_levels::campaign().unwrap();
        for house in &campaign.houses[..3] {
            for slab in slabs(&Sim::new(house, &campaign.rules)) {
                for t in slab.vertices.chunks(3) {
                    let [a, b, c] = [0, 1, 2].map(|i| Vec3::from(t[i].position));
                    let around = (b - a).cross(c - a);
                    assert!(around.dot(t[0].normal.into()) >= 0.0, "{t:?}");
                    assert!(a.dot(t[0].normal.into()) > -0.001, "{t:?}");
                }
            }
        }
    }
}
