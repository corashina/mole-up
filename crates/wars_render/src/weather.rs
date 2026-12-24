//! Rain, snow, fog and the storms that somebody orders. [`wars_art::weather`] and
//! [`wars_art::tools::storm`] have the shaders and the model.
#![expect(unsafe_code, reason = "every WebGL call in glow is unsafe")]

use glam::{Mat4, Quat, Vec3};
use glow::HasContext;
use wars_art::home::{Home, Light};
use wars_art::shader::Mood;
use wars_art::tools::storm;
use wars_art::weather::{DROPS, RINGS, ROOFS, STORM_DROPS};
use wars_core::Air;

use crate::dress::{Piece, PieceKind};
use crate::gl::Program;
use crate::tools::{Drawn, Shape};

/// A storm over one house.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Storm {
    /// The lawn below the middle of the cloud.
    pub at: [f32; 3],
    /// How far the cloud has gathered, from 0 to 1.
    pub cloud: f32,
    /// How hard it rains below it, from 0 to 1.
    pub rain: f32,
    /// Where the last bolt struck, and the seconds since then.
    pub bolt: Option<([f32; 3], f32)>,
    /// Where the foot of the tornado is, and how much of it there is, from 0 to 1.
    pub tornado: Option<([f32; 3], f32)>,
}

impl Storm {
    /// Its model. `clock` is in seconds.
    pub fn drawn(&self, clock: f32) -> Drawn {
        let place = |(at, much): ([f32; 3], f32)| (Vec3::from(at), much);
        let moment = storm::Moment {
            at: self.at.into(),
            cloud: self.cloud,
            bolt: self.bolt.map(place),
            tornado: self.tornado.map(place),
        };
        Drawn {
            shape: Shape::Storm,
            joints: storm::pose(&moment, clock),
            // Its heaps come from farther away.
            ball: (
                moment.at + Vec3::Y * storm::MIDDLE,
                storm::RADIUS * (2.0 - self.cloud.clamp(0.0, 1.0)),
            ),
        }
    }
}

/// Storms that one picture can have.
const STORMS: usize = 2;
/// Radius of the thick rain under a storm, and the height that it falls from, in metres.
const COLUMN: f32 = 5.6;
/// Half the width of the box of rain around the eye, in metres. The eye looks into it from the edge.
const BOX: f32 = 6.0;
const AHEAD: f32 = 5.0;
/// How far the strongest wind carries a drop aside while it falls one metre.
const SLANT: [f32; 2] = [0.34, 0.10];
/// Leaves and clouds move so much faster in the strongest wind, and leaves so much farther.
const HURRIES: f32 = 1.6;
const BENDS: f32 = 1.5;
/// How much of a warning on the ground shows through the thickest fog.
const WARNS: f32 = 0.85;

/// The light of a house as the weather leaves it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Look {
    pub mood: Mood,
    /// The sky at the top and at the horizon.
    pub sky: [[f32; 3]; 2],
    /// Metres from which on the haze begins, and how much the sun colours it.
    pub haze: [f32; 2],
    /// For the sky: the colour of the fog and how much there is.
    pub mist: [f32; 4],
}

fn bright([r, g, b]: [f32; 3]) -> f32 {
    0.30 * r + 0.59 * g + 0.11 * b
}

/// Takes a share of the colour out, and then of the light.
fn dull(c: [f32; 3], gray: f32, light: f32) -> [f32; 3] {
    // Clouds are a little blue.
    let l = bright(c);
    let to = [l * 0.93, l, l * 1.12];
    std::array::from_fn(|i| (c[i] + (to[i] - c[i]) * gray) * light)
}

/// Mixes the weather into the light of a house. Air without weather changes nothing.
pub fn look(light: &Light, air: &Air) -> Look {
    let clear = &light.mood;
    let [top, horizon] = [light.sky_top, light.sky_horizon].map(|c| c.linear());
    let c = air.clouds;
    // At night there is little light to lose, and one still has to see.
    let day = bright(horizon).min(1.0);
    let gone = (c + 0.45 * air.rain) * (0.35 + 0.65 * day);
    // Soft, and the same everywhere. It never turns the picture white, and eyes that are used to
    // the night get less of it.
    let flash = [0.80, 0.88, 1.0].map(|k| k * air.flash * (0.45 + 0.55 * day));
    let lit = |c: [f32; 3], much: f32| std::array::from_fn(|i| c[i] + flash[i] * much);
    let sky = [
        lit(dull(top, 0.90 * c, 1.0 - 0.40 * gone), 0.10),
        lit(dull(horizon, 0.80 * c, 1.0 - 0.42 * gone), 0.12),
    ];
    let [r, g, b, density] = clear.fog;
    let far = dull([r, g, b], 0.75 * c, 1.0 - 0.38 * gone);
    // Fog is pale by day and has a little light of its own at night.
    let pale = [0.94, 1.0, 1.05].map(|k| k * (0.05 + 0.56 * day));
    let fog = air.fog;
    let far = lit(
        std::array::from_fn(|i| far[i] + (pale[i] - far[i]) * fog),
        0.10,
    );
    let mood = Mood {
        sun: dull(clear.sun, 0.55 * c, 1.0 - 0.66 * c),
        sky: lit(dull(clear.sky, 0.45 * c, 1.0 + 0.14 * c), 0.34),
        ground: lit(dull(clear.ground, 0.45 * c, 1.0 - 0.08 * c), 0.16),
        fog: [
            far[0],
            far[1],
            far[2],
            density + 0.062 * fog + 0.006 * air.rain + 0.007 * air.snow,
        ],
        ..*clear
    };
    // The solid shader brightens the haze at the end. The sky takes it as it comes.
    let tone = |c: f32| c * (1.0 + c * 0.12) / (1.0 + c * 0.45) * 1.25;
    Look {
        mood,
        sky,
        haze: [9.0 - 6.5 * fog, 0.16 * (1.0 - 0.85 * c)],
        mist: [
            tone(far[0]),
            tone(far[1]),
            tone(far[2]),
            0.97 * fog.sqrt() * fog.min(1.0),
        ],
    }
}

/// How fast the clock of leaves, pollen and clouds goes.
pub fn hurry(air: &Air) -> f32 {
    1.0 + HURRIES * air.wind
}

/// How far leaves swing, against a calm day.
pub fn bends(air: &Air) -> f32 {
    1.0 + BENDS * air.wind
}

/// What the solid shader needs to know about the ground.
pub fn cover(air: &Air) -> [f32; 4] {
    [air.wet, air.white, WARNS * air.fog.sqrt(), 0.0]
}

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
    pub air: &'a Air,
    pub storms: &'a [Storm],
    pub camera: &'a Mat4,
    pub eye: Vec3,
    pub forward: Vec3,
    /// What light there is on a drop.
    pub light: Vec3,
    pub roofs: &'a [[f32; 16]; ROOFS / 2],
    /// Seconds. It goes on at the same speed in every wind.
    pub clock: f32,
}

/// The numbers of the last drop, flake, ring, drop of the first storm and drop of the second.
fn counts(air: &Air, storms: &[Storm]) -> [u32; 5] {
    let share = |most: u32, k: f32| (most as f32 * k.clamp(0.0, 1.0)).round() as u32;
    let rain = share(DROPS, air.rain);
    // Rain that turns into snow does not become more.
    let snow = share(DROPS, air.snow).min(DROPS - rain);
    let storm = |i: usize| share(STORM_DROPS, storms.get(i).map_or(0.0, |s| s.rain));
    let mut end = 0;
    [rain, snow, share(RINGS, air.rain), storm(0), storm(1)].map(|n| {
        end += n;
        end
    })
}

/// Draws rain and snow over the finished picture. Returns the number of drops, which are one
/// triangle each. `empty` is a vertex array without buffers.
pub fn fall(gl: &glow::Context, p: &Program, empty: glow::VertexArray, now: &Fall) -> u32 {
    let ends = counts(now.air, now.storms);
    let all = ends[STORMS + 2];
    if all == 0 {
        return 0;
    }
    let slant = SLANT.map(|k| k * now.air.wind);
    let middle = now.eye + now.forward * Vec3::new(AHEAD, AHEAD * 0.6, AHEAD) + Vec3::Y * 1.0;
    let mut storms = [0.0; 16];
    for (column, storm) in storms.chunks_mut(4).zip(now.storms.iter().take(STORMS)) {
        column.copy_from_slice(&[storm.at[0], storm.at[2], COLUMN, storm::BASE + 0.8]);
    }
    p.bind(gl, &[]);
    p.set(gl, "u_view_proj", &now.camera.to_cols_array());
    p.set(gl, "u_eye", &now.eye.extend(now.clock).to_array());
    p.set(gl, "u_box", &middle.extend(BOX).to_array());
    p.set(gl, "u_ends", &[0, 1, 2, 3].map(|i| ends[i] as f32));
    p.set(gl, "u_lean", &[slant[0], slant[1], 0.0, 0.0]);
    p.set(gl, "u_storms", &storms);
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
    use wars_core::{Climate, Weather};

    #[test]
    fn a_clear_day_looks_as_it_did_without_weather() {
        let (light, air) = (Light::default(), Air::default());
        let look = look(&light, &air);
        assert_eq!(look.mood, light.mood);
        let sky = [light.sky_top, light.sky_horizon].map(|c| c.linear());
        assert_eq!(look.sky, sky);
        assert_eq!((look.haze, look.mist[3]), ([9.0, 0.16], 0.0));
        assert_eq!((hurry(&air), bends(&air)), (1.0, 1.0));
        assert_eq!(cover(&air), [0.0; 4]);
        assert_eq!(counts(&air, &[]), [0; 5]);
    }

    #[test]
    fn a_flash_is_a_soft_brightening() {
        for weather in Weather::ALL {
            let air = Climate::of(weather, 1).air();
            let at = |flash| look(&Light::default(), &Air { flash, ..air });
            let (dark, lit) = (at(0.0), at(1.0));
            for (a, b) in [
                (bright(dark.sky[0]), bright(lit.sky[0])),
                (bright(dark.sky[1]), bright(lit.sky[1])),
                (bright(dark.mood.sky), bright(lit.mood.sky)),
            ] {
                assert!(b > a && b - a < 0.35, "{weather:?}: {a} to {b}");
            }
        }
    }

    const STORM: Storm = Storm {
        at: [0.0, 0.0, -12.0],
        cloud: 1.0,
        rain: 1.0,
        bolt: None,
        tornado: None,
    };

    #[test]
    fn the_worst_weather_stays_within_its_share_of_the_picture() {
        let worst = Air {
            rain: 1.0,
            snow: 1.0,
            ..Air::default()
        };
        let drops = counts(&worst, &[STORM, STORM])[4];
        let all = drops as usize + 2 * storm::build().triangle_count();
        println!("{drops} drops, {all} triangles with two storms");
        assert!(all <= 3_000, "{all}");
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
