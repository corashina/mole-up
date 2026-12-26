//! Clouds, rain and tornadoes that somebody orders. [`wars_art::weather`] and
//! [`wars_art::tools::storm`] have the shaders and the model.
#![expect(unsafe_code, reason = "every WebGL call in glow is unsafe")]

use glam::{Mat4, Quat, Vec3, Vec4};
use glow::HasContext;
use wars_art::home::Home;
use wars_art::tools::storm;
use wars_art::weather::{ROOFS, drops, motion};
use wars_core::StormKind;

use crate::dress::{Piece, PieceKind};
use crate::gl::Program;
use crate::tools::{Drawn, Shape};

/// A storm over one house.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Storm {
    pub kind: StormKind,
    /// The lawn below the middle of the cloud.
    pub at: [f32; 3],
    /// How far the cloud has gathered, from 0 to 1.
    pub cloud: f32,
    /// How hard it rains or hails below it, from 0 to 1.
    pub falls: f32,
    /// Where the last bolt struck, and the seconds since then.
    pub bolt: Option<([f32; 3], f32)>,
    /// The foot of a tornado or the eye of a cyclone, and how much of it there is, from 0 to 1.
    pub wind: Option<([f32; 3], f32)>,
}

impl Storm {
    /// Its model. `clock` is in seconds.
    pub fn drawn(&self, clock: f32) -> Drawn {
        let place = |(at, much): ([f32; 3], f32)| (Vec3::from(at), much);
        let moment = storm::Moment {
            at: self.at.into(),
            cloud: self.cloud,
            bolt: self.bolt.map(place),
            wind: self.wind.map(place),
        };
        Drawn {
            shape: Shape::Storm(self.kind),
            joints: storm::pose(self.kind, &moment, clock),
            // Its heaps come from farther away.
            ball: (
                moment.at + Vec3::Y * storm::MIDDLE,
                storm::RADIUS * (2.0 - self.cloud.clamp(0.0, 1.0)),
            ),
        }
    }
}

/// The same storm as a flat sheet that throws its shadow straight below it, wherever the sun is. The
/// true shadow of something so high would fall far behind the house. `view` is the sun's.
pub fn shade(storm: &Drawn, view: &Mat4) -> Drawn {
    // Depth in the map grows along the sun's rays.
    let depth = view.row(2);
    let ray = depth.truncate().normalize_or(Vec3::NEG_Y);
    // First flat onto the lawn, and then along the rays to just behind the eye of the map, where
    // nothing can be in front of it.
    let steep = depth.truncate().dot(ray);
    let near = -0.97 - depth.w;
    let column = |along: Vec3| (along - ray * depth.truncate().dot(along) / steep).extend(0.0);
    let flat = Mat4::from_cols(
        column(Vec3::X),
        Vec4::ZERO,
        column(Vec3::Z),
        (ray * near / steep).extend(1.0),
    );
    Drawn {
        shape: storm.shape,
        joints: storm.joints.map(|joint| flat * joint),
        ball: storm.ball,
    }
}

/// Storms that one picture can have.
const STORMS: usize = 2;
/// Radius of the thick rain under a storm in metres.
const COLUMN: f32 = 5.6;
/// The same for the wind of a tornado: from its calm middle to its end.
const FUNNEL: [f32; 2] = [0.8, 2.4];
/// The rooms of a house as a few boxes, and how much of a roof each still has.
#[derive(Debug, Default)]
pub struct Shelter {
    covers: Vec<Cover>,
}

#[derive(Clone, Debug)]
struct Cover {
    /// First in the space of the house, and then on the plot.
    lo: Vec3,
    hi: Vec3,
    /// Numbers of the pieces above it: roof, and ceiling.
    above: [Vec<usize>; 2],
    left: f32,
}

impl Shelter {
    /// `pieces` are in the space of the house, which `turn` and `middle` move to the plot.
    pub fn new(home: &Home, pieces: &[Piece], turn: Quat, middle: f32) -> Self {
        let mut covers: Vec<Cover> = join(home.rooms.iter().map(|r| (r.min, r.max)).collect())
            .into_iter()
            .map(|(lo, hi)| {
                let over = |kind: PieceKind| {
                    let above = |p: &Piece| {
                        let [x, y, z] = p.position;
                        p.kind == kind
                            && y > hi.y - 0.4
                            && (lo.x..hi.x).contains(&x)
                            && (lo.z..hi.z).contains(&z)
                    };
                    (0..pieces.len()).filter(|&i| above(&pieces[i])).collect()
                };
                Cover {
                    lo,
                    hi,
                    above: [over(PieceKind::Roof), over(PieceKind::Floor)],
                    left: 1.0,
                }
            })
            .collect();
        for cover in &mut covers {
            let [a, b] = [cover.lo, cover.hi].map(|p| turn * p + Vec3::Z * middle);
            (cover.lo, cover.hi) = (a.min(b) - 0.12, a.max(b) + 0.12);
        }
        Self { covers }
    }

    /// Call it when pieces have moved. `moved` tells how far.
    pub fn follow(&mut self, moved: impl Fn(usize) -> f32) {
        for cover in &mut self.covers {
            let stands = |all: &Vec<usize>| {
                let left = all.iter().filter(|&&i| moved(i) < 0.5).count();
                left as f32 / all.len() as f32
            };
            let most = cover.above.iter().filter(|all| !all.is_empty()).map(stands);
            // A few holes let nothing in that one would miss. Half a roof keeps nothing out.
            let most = most.reduce(f32::max).unwrap_or(1.0);
            cover.left = ((most - 0.45) / 0.4).clamp(0.0, 1.0);
        }
    }
}

/// Joins the two boxes that go best together until half of [`ROOFS`] are left. Storeys stay apart
/// as long as they can, because rain falls into the upper one first.
fn join(mut all: Vec<(Vec3, Vec3)>) -> Vec<(Vec3, Vec3)> {
    let size = |(lo, hi): (Vec3, Vec3)| (hi - lo).element_product();
    while all.len() > ROOFS / 2 {
        let mut best = (f32::INFINITY, 0, 1);
        for i in 0..all.len() {
            for k in i + 1..all.len() {
                let (a, b) = (all[i], all[k]);
                let both = (a.0.min(b.0), a.1.max(b.1));
                let storeys = if (a.0.y - b.0.y).abs() > 1.0 {
                    500.0
                } else {
                    0.0
                };
                let waste = size(both) - size(a) - size(b) + storeys;
                if waste < best.0 {
                    best = (waste, i, k);
                }
            }
        }
        let (_, i, k) = best;
        let b = all.swap_remove(k);
        all[i] = (all[i].0.min(b.0), all[i].1.max(b.1));
    }
    all
}

/// The boxes of both houses for the shaders, two in each matrix.
pub fn roofs<'a>(all: impl Iterator<Item = &'a Shelter>) -> [[f32; 16]; ROOFS / 2] {
    let mut out = [[0.0; 16]; ROOFS / 2];
    let covers = all.flat_map(|s| &s.covers).filter(|c| c.left > 0.0);
    for (i, cover) in covers.take(ROOFS).enumerate() {
        let half = &mut out[i / 2][i % 2 * 8..][..8];
        half.copy_from_slice(&[
            cover.lo.x, cover.lo.y, cover.lo.z, cover.left, cover.hi.x, cover.hi.y, cover.hi.z, 1.0,
        ]);
    }
    out
}

/// One picture for [`fall`].
pub struct Fall<'a> {
    pub storms: &'a [Storm],
    pub camera: &'a Mat4,
    pub eye: Vec3,
    /// What light there is on a drop.
    pub light: Vec3,
    pub roofs: &'a [[f32; 16]; ROOFS / 2],
    /// Seconds.
    pub clock: f32,
}

/// The numbers of the last drop of the first storm and of the second.
fn counts(storms: &[Storm]) -> [u32; STORMS] {
    let mut end = 0;
    std::array::from_fn(|i| {
        end += storms.get(i).map_or(0, |s| {
            let much = s.wind.map_or(s.falls, |(_, there)| there);
            (drops(s.kind) as f32 * much.clamp(0.0, 1.0)).round() as u32
        });
        end
    })
}

/// Draws rain, ice and wind over the finished picture. Returns the number of drops, which are one
/// triangle each. `empty` is a vertex array without buffers.
pub fn fall(gl: &glow::Context, p: &Program, empty: glow::VertexArray, now: &Fall) -> u32 {
    let ends = counts(now.storms);
    let all = ends[STORMS - 1];
    if all == 0 {
        return 0;
    }
    let mut storms = [[0.0; 4]; 4];
    for (i, storm) in now.storms.iter().take(STORMS).enumerate() {
        let ([calm, wide], high) = match storm.kind {
            StormKind::Tornado => (FUNNEL, storm::BASE * 0.7),
            // Above the roof, one sees the hole in the cloud through it.
            StormKind::Cyclone => (StormKind::RING, storm::BASE * 0.7),
            StormKind::Thunder | StormKind::Hail => ([0.0, COLUMN], storm::BASE + 0.8),
        };
        let [x, _, z] = storm.wind.map_or(storm.at, |(at, _)| at);
        storms[i] = [x, z, wide, high];
        storms[STORMS + i] = [motion(storm.kind), calm, 0.0, 0.0];
    }
    p.bind(gl, &[]);
    p.set(gl, "u_view_proj", &now.camera.to_cols_array());
    p.set(gl, "u_eye", &now.eye.extend(now.clock).to_array());
    p.set(gl, "u_ends", &[ends[0] as f32, 0.0, 0.0, 0.0]);
    p.set(gl, "u_storms", storms.as_flattened());
    p.set(gl, "u_roofs", now.roofs.as_flattened());
    p.set(gl, "u_light", &now.light.to_array());
    // SAFETY: the vertex shader needs no buffers.
    unsafe {
        gl.enable(glow::BLEND);
        // The alpha of the picture is a distance and stays.
        let (from, to) = (glow::SRC_ALPHA, glow::ONE_MINUS_SRC_ALPHA);
        gl.blend_func_separate(from, to, glow::ZERO, glow::ONE);
        gl.depth_mask(false);
        gl.disable(glow::CULL_FACE);
        gl.bind_vertex_array(Some(empty));
        gl.draw_arrays_instanced(glow::TRIANGLES, 0, 3, all as i32);
        gl.depth_mask(true);
    }
    all
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dress::PieceMaterial;
    use std::f32::consts::PI;
    use wars_art::home::Room;
    use wars_art::palette::PLASTER;

    const STORM: Storm = Storm {
        at: [0.0, 0.0, -12.0],
        kind: StormKind::Thunder,
        cloud: 1.0,
        falls: 1.0,
        bolt: None,
        wind: None,
    };

    #[test]
    fn two_storms_stay_within_their_share_of_the_picture() {
        let cost = StormKind::ALL.map(|kind| {
            let drops = counts(&[Storm { kind, ..STORM }])[1];
            let model = storm::build(kind);
            let shade = storm::shade(kind).triangle_count();
            let all = drops as usize + model.triangle_count();
            println!(
                "{kind:?}: {all} triangles, {drops} of them drops, and {shade} for its shadow"
            );
            assert!(shade <= 400, "{shade}");
            all
        });
        // Two of the most expensive kind.
        let most = 2 * cost.into_iter().max().unwrap();
        assert!(most <= 3_000, "{most}");
    }

    #[test]
    fn a_cloud_shades_what_is_right_below_it() {
        let sun = Vec3::new(-0.52, 0.62, 0.59).normalize();
        let view =
            glam::camera::rh::proj::opengl::orthographic(-20.0, 20.0, -20.0, 20.0, -20.0, 20.0)
                * glam::camera::rh::view::look_to_mat4(Vec3::ZERO, -sun, Vec3::Z);
        let mut storm = STORM.drawn(0.0);
        storm.joints[0] = Mat4::from_translation(Vec3::new(2.0, 15.0, -9.0));
        let shade = view
            * shade(&storm, &view).joints[0]
                .transform_point3(Vec3::ZERO)
                .extend(1.0);
        let lawn = view * Vec4::new(2.0, 0.0, -9.0, 1.0);
        assert!(
            (shade - lawn).truncate().truncate().length() < 1e-4,
            "{shade} {lawn}"
        );
        assert!(shade.z > -1.0 && shade.z < lawn.z, "{shade} {lawn}");
    }

    fn room(min: [f32; 3], max: [f32; 3]) -> Room {
        Room {
            min: min.into(),
            max: max.into(),
            paper: (PLASTER, wars_art::Material::Paper),
        }
    }

    fn piece(kind: PieceKind, position: [f32; 3]) -> Piece {
        Piece {
            vertices: Vec::new(),
            position,
            rotation: [0.0, 0.0, 0.0, 1.0],
            material: PieceMaterial::Wood,
            kind,
        }
    }

    #[test]
    fn it_rains_in_only_when_much_of_the_roof_has_gone() {
        let home = Home {
            rooms: vec![room([-4.0, 0.2, -3.0], [4.0, 2.6, 3.0])],
            ..Home::default()
        };
        let mut pieces: Vec<Piece> = (0..10)
            .map(|i| piece(PieceKind::Roof, [i as f32 * 0.7 - 3.5, 3.4, 0.5]))
            .collect();
        pieces.push(piece(PieceKind::Wall, [0.0, 3.0, 0.0]));
        let mut shelter = Shelter::new(&home, &pieces, Quat::from_rotation_y(PI), 12.0);
        let left = |s: &Shelter| roofs([s].into_iter())[0][3];
        assert_eq!(left(&shelter), 1.0);
        let sent = roofs([&shelter].into_iter());
        assert!(sent[0][2] < 9.0 && sent[0][6] > 15.0, "{sent:?}");
        shelter.follow(|i| if i == 0 { 5.0 } else { 0.0 });
        assert_eq!(left(&shelter), 1.0, "one hole");
        shelter.follow(|i| if i < 6 { 5.0 } else { 0.0 });
        assert_eq!(left(&shelter), 0.0, "most of it gone");
    }

    #[test]
    fn rooms_become_a_few_boxes_storey_by_storey() {
        let rooms = |y: f32| {
            (0..4).map(move |i| {
                let x = i as f32 * 3.0;
                (Vec3::new(x, y, 0.0), Vec3::new(x + 2.8, y + 2.4, 4.0))
            })
        };
        let all = join(rooms(0.2).chain(rooms(3.0)).collect());
        assert_eq!(all.len(), ROOFS / 2);
        assert!(all.iter().all(|(lo, hi)| hi.y - lo.y < 2.5), "{all:?}");
    }
}
