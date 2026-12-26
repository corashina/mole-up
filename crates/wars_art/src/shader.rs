//! GLSL ES 3.00 sources and the light settings that go with them.
//!
//! One program draws every solid thing. It costs seven texture reads per pixel (stains, detail,
//! daylight and four filtered shadow), one more near the eye and two more for a lawn. A PC that keeps
//! up reads the shadow six times. Everything that a player needs to see is here.
//! What only makes the picture richer is in [`crate::finish`].

use crate::detail;
use crate::mesh::Material;
use crate::palette::{self, Rgb};
use crate::texture;
use glam::Vec3;

/// Joints a single draw can use. Rigid models use joint 0 only, so a draw can hold as many copies.
pub const MAX_JOINTS: usize = 19;

/// Rooms with a lamp that one picture can have.
pub const LAMPS: usize = 12;

/// Moving parts of a character, or the places of copies of a rigid model that one call draws.
const JOINTS: &str = "uniform mat4 u_joints[19];
// Whether the vertex has a second joint, see [`crate::mesh::Vertex::follow`].
bool skin() { return a_info.w > 0.5; }
mat4 joint() {
    mat4 m = u_joints[int(a_info.y + 0.5) + gl_InstanceID];
    // Skin near a joint follows both bones.
    return skin() ? m * (1.0 - a_normal.w) + u_joints[int(a_info.w - 0.5)] * a_normal.w : m;
}
float crack() { return 0.0; }";

/// House pieces: a texture holds a position and a quaternion for each, so
/// thousands move in one draw call. The fourth number tells how cracked it is, and the square of
/// the quaternion's length how large.
const PIECES: &str = "uniform highp sampler2D u_poses;
ivec2 texel() {
    int i = int(a_info.y + 0.5) + 256 * int(a_info.w + 0.5);
    return ivec2(i % 128 * 2, i / 128);
}
bool skin() { return false; }
float crack() { return texelFetch(u_poses, texel(), 0).w; }
mat4 joint() {
    ivec2 at = texel();
    vec4 p = texelFetch(u_poses, at, 0);
    vec4 q = texelFetch(u_poses, at + ivec2(1, 0), 0);
    vec3 d = q.xyz * 2.0, a = q.xyz * d, b = q.xxy * d.yzz, c = q.www * d;
    float size = dot(q, q);
    return mat4(
        vec4(size - a.y - a.z, b.x + c.z, b.y - c.y, 0.0),
        vec4(b.x - c.z, size - a.x - a.z, b.z + c.x, 0.0),
        vec4(b.y + c.y, b.z - c.x, size - a.x - a.y, 0.0),
        vec4(p.xyz, 1.0));
}";

/// This in place of the cracks turns a piece into rough planks.
pub const PATCHED: f32 = 2.0;

/// Texels across the pose texture: two for each of 128 pieces.
pub const POSE_WIDTH: u32 = 256;

/// Which kind of model a vertex shader draws.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Placing {
    /// `u_joints`: up to [`MAX_JOINTS`] matrices, for one model with joints or for rigid copies.
    Joints,
    /// `u_poses`: a [`POSE_WIDTH`] wide RGBA32F texture.
    Pieces,
}

/// Vertex shader for everything solid.
pub fn solid_vertex(p: Placing) -> String {
    with_placing(SOLID_VERTEX, p)
}

/// Fills the shadow map. Redraw it only when something above ground moves.
pub fn shadow_vertex(p: Placing) -> String {
    with_placing(SHADOW_VERTEX, p)
}

fn with_placing(source: &str, p: Placing) -> String {
    let code = match p {
        Placing::Joints => JOINTS,
        Placing::Pieces => PIECES,
    };
    source.replace("//JOINT", code)
}

/// Side length of the one shadow map, in texels.
pub const SHADOW_SIZE: u32 = 1024;

/// Ends each picture shader: a little more colour and contrast, and noise too weak to see, without
/// which a clear sky has stripes.
const GRADE: &str = "vec3 grade(vec3 c) {
    c = max(mix(vec3(dot(c, vec3(0.30, 0.59, 0.11))), c, 1.14), 0.0);
    c = sqrt(min(c, 1.0));
    c = mix(c, c * c * (3.0 - 2.0 * c), 0.42);
    return c + (fract(52.9829 * fract(dot(gl_FragCoord.xy, vec2(0.06711, 0.00584)))) - 0.5) / 255.0;
}";

/// Metres that the alpha of a picture can hold, see [`crate::finish`].
pub const REACH: f32 = 64.0;

const SOLID_VERTEX: &str = "#version 300 es
precision highp float;
layout(location=0) in vec3 a_pos;
layout(location=1) in vec4 a_normal;
layout(location=2) in vec4 a_color;
layout(location=3) in vec4 a_info;
uniform mat4 u_view_proj;
uniform mat4 u_shadow_proj;
// One room in each: the low corner with a 1, the high corner, the lamp.
uniform mat4 u_rooms[12];
// Seconds, strength, and half the size of the plot.
uniform vec4 u_wind;
uniform vec3 u_eye;
// What grows out of a model near the eye: all of it up to the first distance, nothing from the
// second on, and how much of it now.
uniform vec4 u_grow;
// Colour and height of the grass, see [`crate::sward`]. Only for its blades: `u_grow.w` is 1 then.
uniform sampler2D u_turf;
// Half the size of the house along x and z, and how old it is. 0 for everything else.
uniform vec4 u_house;
//JOINT
out vec3 v_world;
out vec3 v_local;
out vec3 v_normal;
out vec4 v_color;
out vec3 v_shadow;
out vec3 v_day;
// The lamp of this room, and how much of its light there is. Both times that share, because
// a triangle may reach into another room.
out vec4 v_lamp;
// How much weather an outer wall or a roof has seen, and how high up it was built.
out vec2 v_age;
flat out float v_material;
flat out float v_crack;
// The axis that a triangle faces most, and where its pattern runs across and up in the world.
flat out int v_side;
flat out vec3 v_across;
flat out vec3 v_up;
// The lowest corner of the daylight on the plot, and what turns metres into a place in it.
uniform vec3 u_day_low;
uniform vec3 u_day_scale;
void main() {
    mat4 m = joint();
    vec4 w = m * vec4(a_pos, 1.0);
    vec4 turf = vec4(1.0);
    if (u_grow.w > 0.5) {
        turf = textureLod(u_turf, w.xz / u_wind.zw * 0.5 + 0.5, 0.0);
        w.y = w.y * turf.a - 0.1 * (1.0 - smoothstep(0.0, 0.3, turf.a));
    }
    // A corner that has not grown yet lies back in the model, see [`crate::mesh::Grow`].
    if (a_normal.w != 0.0 && !skin()) {
        float code = round(a_normal.w * 127.0);
        int number = int(code > 0.0 ? code : 127.0 - code) - 1;
        int way = number / 36;
        vec3 out_ = a_normal.xyz;
        if (way > 0) {
            out_ = vec3(0.0);
            out_[(way - 1) / 2] = (way & 1) == 1 ? 1.0 : -1.0;
        }
        float grown = u_grow.z * (1.0 - smoothstep(u_grow.x, u_grow.y, distance(u_eye, w.xyz)));
        w.xyz -= mat3(m) * out_ * (float(number % 36 + 1) * 0.01 * (1.0 - grown));
    }
    // Leaves and blades of grass move, more so high up. The land beyond the fence stands still.
    if (u_wind.y > 0.0 && w.y > 0.02 && all(lessThan(abs(w.xz), u_wind.zw))) {
        float leaves = abs(a_info.x - 13.0) < 0.5 ? 0.014 * min(w.y, 4.0)
            : abs(a_info.x - 3.0) < 0.5 ? 0.11 * min(w.y, 0.25) : u_grow.w * 0.22 * w.y;
        float t = u_wind.x * 1.7 + dot(w.xz, vec2(0.55, 0.35));
        float gust = 0.6 + 0.4 * sin(u_wind.x * 0.37 + w.x * 0.11);
        w.xz += u_wind.y * leaves * gust * vec2(sin(t) + 0.5 * sin(t * 2.7 + w.y * 3.0), cos(t * 0.8));
    }
    v_world = w.xyz;
    v_normal = mat3(m) * a_normal.xyz;
    // Patterns stick to the model, turned so that wood grain runs along Y.
    bool gx = a_info.z < 0.5, gz = a_info.z > 1.5;
    v_local = gx ? a_pos.yxz : gz ? a_pos.xzy : a_pos;
    vec3 a = abs(gx ? a_normal.yxz : gz ? a_normal.xzy : a_normal.xyz);
    v_color = a_color;
    v_material = a_info.x;
    if (u_grow.w > 0.5) {
        // Dark at the root and light at the tip, each blade a little different.
        v_color.rgb = min(turf.rgb * (0.84 + 0.38 * a_color.r) * (0.90 + 0.22 * a_color.g), 1.0);
        v_color.rb *= 0.92 + 0.22 * a_color.g * a_color.r;
    }
    v_crack = crack();
    vec2 past = abs(a_pos.xz) - u_house.xy + 0.35;
    vec2 faces = a_normal.xz * sign(a_pos.xz);
    bool outer = past.x > 0.0 && faces.x > 0.5 || past.y > 0.0 && faces.y > 0.5
        || a_normal.y > 0.3 && a_info.x > 5.5 && a_info.x < 8.5 && a_pos.y > 5.0;
    v_age = vec2(outer ? u_house.z : 0.0, a_pos.y);
    if (v_crack > 1.5) {
        // Somebody nailed planks here.
        float tone = fract(sin(a_info.y * 12.99 + a_info.w * 78.23) * 43758.5);
        v_color.rgb = mix(vec3(0.80, 0.58, 0.34), vec3(0.93, 0.74, 0.47), tone);
        v_material = 6.0;
        v_crack = 0.0;
    }
    // Bricks, tiles and boards lie level on all but the flattest roofs, and along Z on floors.
    bool rows = v_material > 5.5 && v_material < 8.5;
    v_side = a.y > (rows ? 0.85 : max(a.x, a.z)) ? (rows ? 3 : 1) : a.x > a.z ? 0 : 2;
    vec3 across = v_side == 0 || v_side == 3 ? vec3(0, 0, 1) : vec3(1, 0, 0);
    vec3 up = v_side == 1 ? vec3(0, 0, 1) : v_side == 3 ? vec3(1, 0, 0) : vec3(0, 1, 0);
    v_across = mat3(m) * (gx ? across.yxz : gz ? across.xzy : across);
    v_up = mat3(m) * (gx ? up.yxz : gz ? up.xzy : up);
    // A little off the surface, or it would throw a shadow on itself.
    vec3 out_ = normalize(v_normal);
    vec4 s = u_shadow_proj * vec4(w.xyz + out_ * 0.05, 1.0);
    v_shadow = s.xyz * 0.5 + 0.5;
    // A wall reads the light in the room, not the light inside itself.
    v_day = (w.xyz + out_ * 0.45 - u_day_low) * u_day_scale;
    v_lamp = vec4(0.0);
    vec3 before = w.xyz + v_normal * 0.2;
    for (int i = 0; i < 12 && u_rooms[i][0].w > 0.0; i++) {
        if (all(greaterThan(before, u_rooms[i][0].xyz)) && all(lessThan(before, u_rooms[i][1].xyz)))
            v_lamp = vec4(u_rooms[i][2].xyz, 1.0);
    }
    gl_Position = u_view_proj * w;
}";

/// Fragment shader for everything solid.
pub fn solid_fragment() -> String {
    let list = |f: &dyn Fn(Material) -> String| Material::ALL.map(f).join(", ");
    let layers = list(&|m| {
        let ([x, y], [across, up]) = (detail::metres(m), detail::rows(m).unwrap_or([0, 0]));
        format!("vec4({:.5}, {:.5}, {across}.0, {up}.0)", 1.0 / x, 1.0 / y)
    });
    let gloss = list(&|m| format!("{:.2}", gloss(m)));
    let n = detail::LAYERS;
    let code = format!(
        "// Repeats per metre, then bricks or boards in one repeat.
const vec4 LAYERS[{n}] = vec4[{n}]({layers});
const float GLOSS[{n}] = float[{n}]({gloss});"
    );
    SOLID_FRAGMENT
        .replace("//LAYERS", &code)
        .replace("//GRADE", GRADE)
        .replace(
            "CELLS_PER_METRE",
            &format!("{:.5}", 2.2 / texture::CELLS as f32),
        )
        .replace(
            "CELL_EDGE_METRES",
            &format!("{:.5}", texture::CELL_EDGE / 2.2),
        )
        .replace("SHINY_NUMBER", &(Material::Shiny as u8).to_string())
        .replace("SOFT_NUMBER", &(Material::Soft as u8).to_string())
        .replace("REACH_METRES", &format!("{REACH:.1}"))
        .replace("SHADOW_TEXELS", &format!("{SHADOW_SIZE}.0"))
        .replace("//BRIGHTNESS", BRIGHTNESS)
}

/// How bright the world is, for all houses. Their own colours of sun, sky and ground come on top.
const BRIGHTNESS: &str = "// The share of the light from the sky and the ground that arrives.
const vec3 SKY_LIGHT = vec3(0.66, 0.72, 0.80);
// The share of it that even a closed cellar gets.
const float DARKEST = 0.06;
// Of the light that things throw back. The texture holds twice as much.
const float BOUNCED = 0.28;
// Of the colour of the lawn.
const float LAWN = 0.62;
// Of the haze.
const float HAZE = 0.7;
// Depth in the shadow map from which a shadow has soft edges.
const float FAR_THING = 0.07;";

/// How much a surface shines, 0 to 1.
const fn gloss(material: Material) -> f32 {
    match material {
        Material::Shiny => 1.0,
        Material::Tiles => 0.28,
        Material::Wood => 0.26,
        Material::Paint | Material::Boards => 0.16,
        Material::Leaves => 0.14,
        Material::Bricks | Material::Stone => 0.05,
        _ => 0.0,
    }
}

const SOLID_FRAGMENT: &str = "#version 300 es
precision highp float;
precision mediump sampler2DShadow;
precision mediump sampler2DArray;
//LAYERS
//BRIGHTNESS
//GRADE
in vec3 v_world;
in vec3 v_local;
in vec3 v_normal;
in vec4 v_color;
in vec3 v_shadow;
// The place in u_daylight.
in vec3 v_day;
in vec4 v_lamp;
in vec2 v_age;
flat in float v_material;
flat in float v_crack;
flat in int v_side;
flat in vec3 v_across;
flat in vec3 v_up;
uniform sampler2D u_pattern;
// Clouds and cracks, see [`crate::texture::Sheet`].
uniform sampler2D u_sheet;
uniform sampler2DArray u_detail;
uniform sampler2DShadow u_shadow;
uniform vec3 u_eye;
uniform vec3 u_sun_dir;
uniform vec3 u_sun;
uniform vec3 u_sky;
uniform vec3 u_ground;
uniform vec4 u_fog;
uniform vec3 u_lamp_dir;
uniform vec4 u_lamp;
uniform vec4 u_deep;
// Where something is about to land, one in each column: x, z, radius, strength.
uniform mat4 u_marks;
// Haze starts so far away, how much the sun colours it, and seconds.
uniform vec4 u_air;
uniform vec3 u_zenith;
uniform vec3 u_horizon;
// Baked shade of the lawn: red at things in the garden, green at the houses.
uniform sampler2D u_yard;
// Half the size of the plot, and how much of your and the neighbour's house still stands.
uniform vec4 u_plot;
// Metres from the eye that have a fine grain, and those that have the finest of all. 0 on a slow PC.
uniform vec4 u_near;
// How much of the sky each half metre sees, and the sun that comes back to it from things around,
// see [`crate::daylight`].
uniform mediump sampler3D u_daylight;
out vec4 frag;

const int WOOD = 1, BOARDS = 6, TILES = 8, GRIT = 2, SHINY = SHINY_NUMBER, SOFT = SOFT_NUMBER, GLOW = 5, BRICKS = 7, PAPER = 9, LEAVES = 13, GRASS = 14, STONE = 15;

void main() {
    vec3 base = v_color.rgb * v_color.rgb;
    vec3 n = normalize(v_normal);
    vec3 to_eye = u_eye - v_world;
    float dist = length(to_eye);
    vec3 v = to_eye / dist;
    float open = v_color.a;
    int kind = int(v_material + 0.5);

    if (kind == GLOW) {
        base *= 1.7;
    } else {
        vec4 layer = LAYERS[kind];
        vec2 p = v_side == 0 ? v_local.zy : v_side == 1 ? v_local.xz
            : v_side == 2 ? v_local.xy : v_local.zx;
        // On an old outer wall the rain has drawn the stains out into streaks.
        bool flat_top = kind == TILES || v_normal.y > 0.3;
        vec3 stains = texture(u_pattern, v_age.x > 0.0 && !flat_top ? p * vec2(0.55, 0.05) : p * 0.35).rgb;
        float stain = stains.r;
        vec2 at = p * layer.xy;
        // The slope across and up, half the shade, and the mask.
        vec4 look = texture(u_detail, vec3(at, kind));
        float shiny = GLOSS[kind];
        if (dist < u_near.y && kind != LEAVES && kind != GRASS) {
            // Right in front of the eye the surface has fibres or grains of its own.
            float much = 1.0 - smoothstep(u_near.y * 0.4, u_near.y, dist);
            vec4 close = kind == WOOD ? texture(u_detail, vec3(p.yx * vec2(1.3, 4.1) + 0.3, SOFT))
                : kind == BOARDS ? texture(u_detail, vec3(p.yx * 3.1, WOOD))
                : texture(u_detail, vec3(p * (kind == 0 ? 2.3 : 4.3), SOFT));
            if (kind == WOOD || kind == BOARDS) close.xy = close.yx;
            much *= kind == SHINY ? 0.0 : kind == 0 ? 0.3 : 1.0;
            look.xy += (close.xy - 0.502) * 0.7 * much;
            look.z *= 1.0 + (close.z * 2.0 - 1.0) * 0.6 * much;
        }
        // What is worn smooth shines, and what lies deep or is rough does not.
        shiny *= clamp(look.z * 4.4 - 1.2, 0.0, 1.8) * (1.0 - look.w * 0.9);
        base *= (1.0 + (stain - 0.5) * 0.35) * look.z * 2.0;
        if (layer.z > 0.0) {
            // Each brick, tile or board has its own tone. From afar they are too small for that.
            vec2 cell = at * layer.zw;
            float row = floor(cell.y);
            float column = floor(cell.x + fract(mod(row, layer.w) * 0.37 + 0.13));
            float own = fract(sin(dot(vec2(column, row), vec2(12.99, 78.23))) * 43758.5) - 0.5;
            base *= 1.0 + 0.4 * own * (1.0 - smoothstep(150.0, 400.0, dist * layer.y * layer.w));
            base = mix(base, kind == BRICKS ? vec3(0.60, 0.50, 0.38) : base * 0.28, look.w);
        } else if (kind == STONE) {
            base = mix(base, vec3(0.42, 0.37, 0.31), look.w);
        } else if (kind == PAPER) {
            base = mix(base, base * 1.35 + 0.07, look.w);
        } else if (kind == GRIT) {
            // Buried pebbles, some lighter and some darker than the soil.
            base *= 1.0 + look.w * (stain - 0.42) * 1.5;
        } else if (kind == GRASS || kind == LEAVES) {
            base *= mix(vec3(0.84, 0.94, 1.0), vec3(1.16, 1.06, 0.78), look.w);
            // Large lush and dry places, so that a meadow is not one colour.
            float dry = textureLod(u_pattern, v_world.xz * 0.043, 0.0).r;
            base *= mix(vec3(0.74, 0.90, 0.82), vec3(1.10, 1.02, 0.86), smoothstep(0.25, 0.75, dry));
        }
        // A fine grain, so that a wall right in front of the eye is not smooth.
        if (dist < u_near.x) {
            float grain = texture(u_pattern, p * 3.1).g;
            float much = kind == 0 ? 0.10 : kind == SHINY ? 0.0 : 0.30;
            base *= 1.0 + (grain - 0.5) * much * (1.0 - smoothstep(u_near.x * 0.3, u_near.x, dist));
        }
        if (v_age.x > 0.0 && kind != SHINY) {
            // Moss at the foot of a wall and in the joints of a roof, and streaks that the rain
            // left. The stains that are there anyway give all of it a ragged edge.
            float ragged = stain * 1.4 - 0.7;
            float damp = flat_top ? smoothstep(0.05, 0.45, ragged) * 0.8
                : 1.0 - smoothstep(0.0, 0.75, v_age.y + ragged * 0.9);
            if (!flat_top) base *= 1.0 - 0.25 * v_age.x * smoothstep(0.50, 0.85, stains.b + 0.30 * ragged);
            if (damp > 0.0) {
                float deep_ = clamp(1.15 - look.z * 0.9 + look.w * 0.6, 0.0, 1.0);
                float moss = damp * v_age.x * smoothstep(0.30, 0.75, damp * 0.6 + deep_ * 0.55);
                base *= 1.0 - 0.30 * v_age.x * damp;
                base = mix(base, vec3(0.105, 0.150, 0.035) * look.z * 2.0, moss * 0.85);
                shiny *= 1.0 - moss;
            }
        } else if (kind == BOARDS && v_normal.y > 0.8) {
            // Feet have worn the floor.
            float worn = smoothstep(0.42, 0.70, stain);
            base *= 0.94 + 0.16 * worn;
            shiny *= 0.7 + 1.1 * worn;
        }
        if (v_crack > 0.02) {
            // Cracks are thin at first, then longer and wider, with branches. They follow the
            // joints of bricks and the grain of wood.
            float width = 0.0025 + 0.0085 * v_crack;
            if (kind == BRICKS || kind == STONE) width *= 0.7 + 1.3 * look.w;
            vec2 q = kind == BOARDS ? p * vec2(0.35, 1.0) : kind == WOOD ? p * vec2(1.0, 0.35) : p;
            float soft_ = fwidth(p.x) + fwidth(p.y);
            float reach = smoothstep(0.88 - 0.31 * v_crack, 0.95 - 0.31 * v_crack, texture(u_pattern, p * 0.33 + 0.6).r * 0.6 + 0.35);
            float away = texture(u_sheet, q * CELLS_PER_METRE).g * CELL_EDGE_METRES;
            float line = smoothstep(width + soft_, width * 0.4, away);
            // The lower side of a crack catches the light.
            float lip = smoothstep(width * 1.6 + soft_, width * 0.6, texture(u_sheet, (q + vec2(-0.004, 0.009)) * CELLS_PER_METRE).g * CELL_EDGE_METRES);
            base *= 1.0 + 0.45 * reach * lip * (1.0 - line);
            base *= 1.0 - 0.80 * line * reach;
            shiny *= 1.0 - reach * line;
        }
        // Lean the normal against the slope.
        n = normalize(n - (look.x * 4.0 - 2.0) * v_across - (look.y * 4.0 - 2.0) * v_up);
        if (kind == GRASS) base *= LAWN;

        // Things stand on the ground, not over it: the lawn is darker around them, and so is
        // the foot of a wall.
        if (v_world.y < 0.6 && v_world.y > -0.4) {
            float flat_ = smoothstep(0.3, 0.8, v_normal.y);
            if (flat_ > 0.0) {
                vec2 near = textureLod(u_yard, v_world.xz / u_plot.xy * 0.5 + 0.5, 0.0).rg;
                float shade = max(near.r, near.g * (v_world.z > 0.0 ? u_plot.z : u_plot.w));
                open *= 1.0 - 0.75 * shade * flat_ * (1.0 - smoothstep(0.05, 0.4, v_world.y));
            }
            float foot = clamp(1.0 - 2.4 * v_world.y, 0.0, 1.0);
            open *= 1.0 - 0.38 * (1.0 - flat_) * min(foot * foot, 1.0);
        }

        float lit = 0.0;
        if (u_near.x > 0.0) {
            // The farther away the thing is that throws the shadow, the softer the edge.
            float far = 1.0 - texture(u_shadow, vec3(v_shadow.xy, v_shadow.z - FAR_THING));
            float wide = mix(0.7, 2.6, far) / SHADOW_TEXELS;
            // Grain hides the steps of the edge, but so close to the eye it would show as dots.
            float turn = 6.2832 * step(1.5, dist) * fract(52.9829 * fract(dot(gl_FragCoord.xy, vec2(0.06711, 0.00584))));
            for (int i = 0; i < 5; i++) {
                float a = turn + float(i) * 1.2566;
                vec2 o = i == 0 ? vec2(0.0) : vec2(cos(a), sin(a)) * wide;
                lit += 0.2 * texture(u_shadow, vec3(v_shadow.xy + o, v_shadow.z - 0.0008));
            }
        } else {
            for (int i = 0; i < 4; i++) {
                vec2 o = vec2(float(i & 1), float(i >> 1)) * 1.6 - 0.8;
                lit += 0.25 * texture(u_shadow, vec3(v_shadow.xy + o / SHADOW_TEXELS, v_shadow.z - 0.0008));
            }
        }
        vec2 e = abs(v_shadow.xy - 0.5);
        // Daylight fades below the lawn, where u_deep takes over.
        float deep = u_deep.w * smoothstep(-0.1, -1.4, v_world.y);
        lit = max(lit, step(0.495, max(e.x, e.y)) * (1.0 - deep));
        float d = dot(n, u_sun_dir);
        float key = smoothstep(-0.15, 0.85, d);
        vec4 day = textureLod(u_daylight, v_day, 0.0);
        day *= day;
        // Never so dark that nobody sees where to go.
        float seen = min(day.a * 1.15, 1.0);
        float low = open * open * mix(mix(DARKEST, 1.0, seen * mix(0.68, 1.0, seen)), 1.0, deep);
        vec3 light = u_sun * key * lit * mix(0.55, 1.0, open);
        // A thin warm band where light turns to shade keeps colours rich. Moonlight has none: on
        // grey stone it looks like rust.
        float warm = smoothstep(0.0, 0.3, u_sun.r - u_sun.b);
        light += u_sun * vec3(0.30, 0.09, 0.05) * warm * smoothstep(0.35, 0.0, abs(d - 0.05)) * lit;
        light += mix(SKY_LIGHT * mix(u_ground, u_sky, n.y * 0.5 + 0.5), u_deep.rgb * (n.y * 0.25 + 0.75), deep) * low;
        // The sun that comes back from walls, floors and the lawn.
        light += u_sun * day.rgb * BOUNCED * open * (1.0 - deep);
        // The sunny lawn lights what is low and does not face the sky.
        light += u_sun * u_ground * (0.21 - 0.20 * n.y) * exp(-0.45 * max(v_world.y, 0.0)) * open * lit * (1.0 - deep);
        // The sun shines through leaves and grass.
        if (kind == LEAVES || kind == GRASS || kind == SOFT) {
            float through = max(dot(-v, u_sun_dir), 0.0);
            light += u_sun * vec3(0.34, 0.36, 0.10) * through * through * through * mix(0.25, 1.0, lit) * open;
        }

        // The lamp of the room. Its shade keeps the light off the ceiling.
        if (v_lamp.w > 0.01) {
            vec3 to = v_lamp.xyz / v_lamp.w - v_world;
            float far = dot(to, to);
            to *= inversesqrt(far + 0.01);
            float down = mix(0.30, 1.0, smoothstep(-0.25, 0.35, to.y));
            light += vec3(1.30, 0.86, 0.46) * v_lamp.w * down * open
                * (0.30 + 0.70 * max(dot(n, to), 0.0)) / (0.6 + 0.22 * far);
        }

        // Head lamp: a cone from the eye with a soft edge.
        float cone = smoothstep(0.62, 0.93, dot(-v, u_lamp_dir));
        float fall = clamp(1.0 - dist / u_lamp.w, 0.0, 1.0);
        light += u_lamp.rgb * cone * fall * fall * (0.35 + 0.65 * max(dot(n, v), 0.0)) * open;

        float rim = pow(1.0 - clamp(dot(n, v), 0.0, 1.0), 3.0);
        vec3 glint = mix(u_sky, u_deep.rgb, deep) * rim * (0.25 + 0.75 * shiny) * low;
        vec3 h = normalize(u_sun_dir + v);
        float tight = mix(14.0, 60.0, shiny);
        glint += shiny * (u_sun * lit * key * pow(max(dot(n, h), 0.0), tight) * 1.5
               + u_lamp.rgb * cone * fall * pow(max(dot(n, v), 0.0), 40.0) * 0.6);
        base = base * light + glint * 0.6;
        // Glass, metal and enamel show the sky, its clouds and the meadow.
        if (kind == SHINY) {
            vec3 r = reflect(-v, n);
            float cloud = textureLod(u_sheet, (r.xz / (abs(r.y) + 0.16) + u_air.z * vec2(0.004, 0.0015)) * 0.19, 2.0).r;
            vec3 seen = mix(u_horizon, u_zenith, smoothstep(0.0, 0.6, r.y));
            seen += (0.35 * u_sun + 0.2 * u_sky) * smoothstep(0.50, 0.62, cloud) * smoothstep(0.02, 0.2, r.y);
            seen = mix(u_ground * 0.45, seen, smoothstep(-0.06, 0.03, r.y));
            float bent = 1.0 - clamp(dot(n, v), 0.0, 1.0);
            float share = (0.26 + 0.60 * bent * bent * bent) * mix(0.4, 1.0, open) * (1.0 - 0.75 * min(v_lamp.w, 1.0)) * (1.0 - deep);
            base = mix(base, seen, share);
        }

        float top = smoothstep(0.1, 0.4, v_normal.y);
        for (int i = 0; i < 4 && u_marks[i].w > 0.0; i++) {
            vec4 mark = u_marks[i];
            float r = length(v_world.xz - mark.xy) / mark.z;
            base *= 1.0 - 0.8 * mark.w * (1.0 - smoothstep(0.55, 1.0, r));
            float ring = 1.0 - smoothstep(0.02, 0.05, abs(r - 1.0));
            base = mix(base, vec3(0.85, 0.10, 0.04), ring * top * mark.w);
        }
    }

    // Below 0 it is something that the player can take, and glows, most of all at its edges.
    if (v_crack < -0.01) {
        float edge = 1.0 - clamp(dot(normalize(v_normal), v), 0.0, 1.0);
        float beat = 0.65 + 0.35 * sin(u_air.z * 4.5);
        base += vec3(1.0, 0.72, 0.30) * -v_crack * beat * (0.36 + 0.75 * edge * edge);
    }

    // Haze, brighter towards the sun. What is near stays clear.
    float sunward = max(dot(-v, u_sun_dir), 0.0);
    vec3 haze = u_fog.rgb + u_sun * u_air.y * sunward * sunward * sunward * sunward;
    base = mix(haze, base, exp(-max(dist - u_air.x - 6.0, 0.0) * u_fog.w * HAZE));
    base = base * (1.0 + base * 0.12) / (1.0 + base * 0.45) * 1.25;
    // The distance is for the light in the air. A canvas ignores it.
    frag = vec4(grade(base), sqrt(min(dist / REACH_METRES, 1.0)));
}";

const SHADOW_VERTEX: &str = "#version 300 es
precision highp float;
layout(location=0) in vec3 a_pos;
layout(location=1) in vec4 a_normal;
layout(location=3) in vec4 a_info;
uniform mat4 u_shadow_proj;
//JOINT
void main() {
    gl_Position = u_shadow_proj * joint() * vec4(a_pos, 1.0);
}";

pub const SHADOW_FRAGMENT: &str = "#version 300 es
precision mediump float;
void main() {}";

/// One big triangle behind everything. No vertex buffer is needed.
pub const SKY_VERTEX: &str = "#version 300 es
precision highp float;
uniform mat4 u_inverse_view_proj;
out vec3 v_dir;
void main() {
    vec2 p = vec2(float(gl_VertexID & 1), float(gl_VertexID >> 1)) * 4.0 - 1.0;
    vec4 a = u_inverse_view_proj * vec4(p, -1.0, 1.0);
    vec4 b = u_inverse_view_proj * vec4(p, 1.0, 1.0);
    v_dir = b.xyz / b.w - a.xyz / a.w;
    gl_Position = vec4(p, 1.0, 1.0);
}";

/// The sky with painted clouds, and stars at night.
pub fn sky_fragment() -> String {
    SKY_FRAGMENT.replace("//GRADE", GRADE)
}

const SKY_FRAGMENT: &str = "#version 300 es
precision highp float;
//GRADE
in vec3 v_dir;
// How thick the clouds are, see [`crate::texture::Sheet`].
uniform sampler2D u_sheet;
uniform vec3 u_sun_dir;
uniform vec3 u_top;
uniform vec3 u_horizon;
uniform vec3 u_sun;
// As for solid things. The last number is how dark the night is.
uniform vec4 u_air;
out vec4 frag;

void main() {
    vec3 d = normalize(v_dir);
    vec3 c = mix(u_horizon, u_top, smoothstep(-0.10, 0.55, d.y));
    float band = clamp(d.y * 2.6 + 0.25, 0.0, 1.0);
    float day = min(dot(u_horizon, vec3(0.476)), 1.0);
    // A pale band, as strong as the daylight allows.
    c += vec3(0.16, 0.17, 0.15) * band * (1.0 - band) * 4.0 * day;
    float s = max(dot(d, u_sun_dir), 0.0);
    c += u_sun * vec3(0.21, 0.165, 0.118) * pow(s, 8.0);
    if (u_air.w > 0.0 && d.y > 0.0) {
        vec3 g = d * 90.0;
        vec3 cell = floor(g);
        float h = fract(sin(dot(cell, vec3(12.99, 78.23, 37.72))) * 43758.5);
        float r = length(fract(g) - 0.5);
        float twinkle = 0.7 + 0.3 * sin(u_air.z * 2.0 + h * 900.0);
        c += u_air.w * vec3(0.9, 0.93, 1.0) * step(0.985, h) * (1.0 - smoothstep(0.0, 0.32, r)) * twinkle * smoothstep(0.05, 0.3, d.y);
    }
    // The disc of the sun or moon.
    vec3 disc = mix(vec3(1.0, 0.93, 0.72), vec3(0.93, 0.95, 1.0), u_air.w);
    c += disc * (0.10 * pow(s, 90.0) + 0.25 * pow(s, 900.0));
    c = mix(c, disc, smoothstep(0.9965, 0.9975, s));
    if (d.y > 0.015) {
        vec2 p = (d.xz / (d.y + 0.16) + u_air.z * vec2(0.004, 0.0015)) * 0.19;
        float thick = texture(u_sheet, p).r;
        // The sun finds a gap.
        float cover = smoothstep(0.50, 0.585, thick) * (1.0 - 0.85 * smoothstep(0.90, 0.99, s));
        // Thicker towards the sun means shade on this side.
        float shade = clamp((texture(u_sheet, p + u_sun_dir.xz * 0.03).r - thick) * 5.0 + 0.42 + (thick - 0.55) * 1.6, 0.0, 1.0);
        vec3 bright = min(u_sun * 0.42 + c * 0.35 + 0.16 * day, vec3(1.15));
        vec3 dark = mix(c, u_top * 0.55 + u_horizon * 0.42, 0.75);
        vec3 body = mix(bright, dark, shade);
        body += u_sun * 0.25 * pow(s, 6.0) * (1.0 - cover * 0.5);
        c = mix(c, body, cover * smoothstep(0.015, 0.14, d.y) * 0.94);
    }
    frag = vec4(grade(c), 1.0);
}";

/// Dust, dirt and sparks. Four vertices as a strip, one instance per sprite,
/// alpha blended, no depth writes. Layout: see [`crate::effects::Sprite`].
pub const SPRITE_VERTEX: &str = "#version 300 es
precision highp float;
layout(location=0) in vec4 a_center;
layout(location=1) in vec4 a_color;
layout(location=2) in vec4 a_look;
uniform mat4 u_view_proj;
uniform vec3 u_right;
uniform vec3 u_up;
out vec2 v_uv;
out float v_up;
out vec4 v_color;
flat out vec2 v_kind;
void main() {
    vec2 c = vec2(float(gl_VertexID & 1), float(gl_VertexID >> 1)) * 2.0 - 1.0;
    float s = sin(a_look.y), k = cos(a_look.y);
    vec2 r = mat2(k, s, -s, k) * c;
    v_uv = c;
    v_up = r.y;
    v_color = a_color;
    v_kind = a_look.xz;
    int kind = int(a_look.x + 0.5);
    r *= a_center.w;
    vec3 at = a_center.xyz + (kind == 9 ? vec3(r.x, 0.0, r.y) : u_right * r.x + u_up * r.y);
    gl_Position = u_view_proj * vec4(at, 1.0);
    if (kind == 4 || kind == 5 || kind == 8 || kind == 15) {
        // A blast at a wall is round, so its front must not end where the wall begins.
        vec4 front = u_view_proj * vec4(at + cross(u_right, u_up) * min(a_center.w * 0.5, 0.6), 1.0);
        if (front.w > 0.1) gl_Position.z = front.z / front.w * gl_Position.w;
    }
}";

/// The numbers are those of [`crate::effects::Shape`].
pub const SPRITE_FRAGMENT: &str = "#version 300 es
precision highp float;
in vec2 v_uv;
in float v_up;
in vec4 v_color;
flat in vec2 v_kind;
uniform sampler2D u_pattern;
uniform vec3 u_light;
out vec4 frag;
void main() {
    int kind = int(v_kind.x + 0.5);
    float r = length(v_uv);
    float edge = texture(u_pattern, v_uv * (kind < 4 ? 0.11 : 0.2) + v_kind.y).r;
    // About a pixel, for smooth outlines. `d` is the distance to an outline, below 0 inside.
    float px = 1.5 * length(vec2(dFdx(v_uv.x), dFdy(v_uv.x)));
    float d = 1.0;
    vec3 c = v_color.rgb * v_color.rgb;
    float a = v_color.a;
    float x = abs(v_uv.x), y = v_uv.y;
    if (kind == 0) {
        a *= 1.0 - smoothstep(0.35, 1.0, r + (edge - 0.5) * 0.9);
        c *= u_light * (0.85 + 0.35 * (v_uv.y + edge - 0.5));
    } else if (kind == 1) {
        a *= step(max(x * 1.1, abs(y)) + (edge - 0.5) * 0.7, 0.72);
        c *= u_light * (0.8 + 0.5 * step(0.0, y + v_uv.x * 0.5));
    } else if (kind == 2) {
        a *= 1.0 - smoothstep(0.0, 0.35, abs(v_uv.x * y) * 6.0 + r * 0.35);
        c *= 2.0;
    } else if (kind == 3) {
        // Something tiny that shines: pollen in the sun or a firefly.
        a *= (exp(-r * r * 9.0) - 0.02) * step(r, 0.95);
        c *= 1.3;
    } else if (kind == 4) {
        // Fire: holes eat it up from the edge.
        float body = 1.0 - r - (edge - 0.5) * 1.5;
        float gone = (1.0 - a) * 0.8 + 0.08;
        a = smoothstep(gone, gone + 0.1, body) * (1.0 - smoothstep(0.9, 1.0, r));
        c = mix(c * 0.8, min(c * 1.7 + vec3(0.18, 0.12, 0.0), 1.0), smoothstep(gone + 0.1, gone + 0.55, body));
    } else if (kind == 5) {
        a *= smoothstep(0.06, 0.28, 1.0 - r - (edge - 0.45) * 1.3) * (1.0 - smoothstep(0.8, 1.0, r));
        c *= u_light * (0.72 + 0.34 * v_up + 0.5 * (edge - 0.5));
    } else if (kind == 6) {
        d = r - 0.9;
        float shine = 1.0 - smoothstep(0.12, 0.2, length(v_uv - vec2(-0.36, 0.4)));
        a *= max(0.22 + 0.7 * smoothstep(0.5, 0.85, r), shine) * clamp(0.5 - d / px, 0.0, 1.0);
        c = mix(c * 1.1, vec3(1.0), shine);
    } else if (kind == 7) {
        float point = abs(fract(atan(v_uv.x, y) / 1.2566) - 0.5) * 2.0;
        d = r - mix(0.42, 0.95, point * (0.6 + 0.4 * point));
        c *= d > -0.13 ? 0.45 : 1.25;
    } else if (kind == 8) {
        float wide = 0.05 + 0.13 * a;
        a *= 1.0 - smoothstep(wide * 0.5, wide, abs(r - 0.8));
        c *= 1.2;
    } else if (kind == 9) {
        a *= 1.0 - smoothstep(0.06, 0.2, abs(r - 0.78 + (edge - 0.5) * 0.3));
        c *= u_light * (0.7 + edge * 0.5);
    } else if (kind == 10) {
        d = r - 0.85;
        c = mix(c * (0.8 + 0.35 * v_up), vec3(1.0), 1.0 - smoothstep(0.15, 0.25, length(v_uv - vec2(-0.3, 0.35))));
    } else if (kind == 11) {
        float bend = (abs(fract(y * 2.5 + v_kind.y * 7.0) - 0.5) - 0.25) * 0.5 * min(y * 5.0, 1.0);
        float wide = 0.012 + 0.05 * (1.0 - y);
        float off = abs(v_uv.x - bend) / wide;
        a *= max(1.0 - smoothstep(0.8, 1.2, off), 0.45 * (1.0 - smoothstep(1.0, 4.0, off))) * step(0.0, y) * step(y, 0.97);
        c = mix(vec3(1.0), c, smoothstep(0.5, 1.6, off));
    } else if (kind == 12) {
        d = max(x - 0.3, abs(y) - 0.9);
        c *= u_light * (0.75 + 0.35 * step(0.0, v_uv.x));
    } else if (kind == 13) {
        float belly = 0.38 * sqrt(max(1.0 - (y + 0.35) * (y + 0.35) * 2.4, 0.0));
        float head = sqrt(max(0.05 - (y - 0.68) * (y - 0.68), 0.0));
        float neck = y > -0.3 && y < 0.7 ? 0.13 : 0.0;
        d = max(x - max(belly, max(head, neck)), -y - 0.88);
        // Two stripes around the neck.
        if (abs(abs(y - 0.3) - 0.11) < 0.055) c = vec3(0.65, 0.05, 0.03);
        c *= u_light * (0.72 + 0.35 * step(-0.08, v_uv.x));
    } else if (kind == 14) {
        d = x - 0.5 * (1.0 - y * y) * (0.8 - 0.3 * y);
        c *= u_light * (0.85 + 0.2 * step(0.0, v_uv.x));
    } else {
        a *= max(exp(-r * r * 4.0) - 0.02, 0.0);
    }
    // What has a hard outline.
    if (kind == 7 || kind == 10 || kind >= 12 && kind <= 14) a *= clamp(0.5 - d / px, 0.0, 1.0);
    frag = vec4(sqrt(clamp(c, 0.0, 1.0)), a);
}";

/// Light and fog for one place. All colours are linear.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Mood {
    /// Points from the scene to the sun.
    pub sun_dir: Vec3,
    pub sun: [f32; 3],
    pub sky: [f32; 3],
    pub ground: [f32; 3],
    /// Fog colour, then density per metre.
    pub fog: [f32; 4],
    /// Head lamp colour, then range in metres.
    pub lamp: [f32; 4],
}

impl Mood {
    /// Light above ground from colours and strengths. `haze` is the fog and its density per metre.
    pub fn of(
        sun_dir: Vec3,
        sun: (Rgb, f32),
        sky: (Rgb, f32),
        ground: (Rgb, f32),
        haze: (Rgb, f32),
    ) -> Self {
        Self {
            sun_dir: sun_dir.normalize_or(Vec3::Y),
            sun: scaled(sun.0, sun.1),
            sky: scaled(sky.0, sky.1),
            ground: scaled(ground.0, ground.1),
            fog: fog(haze.0, haze.1),
            lamp: [0.0, 0.0, 0.0, 1.0],
        }
    }

    /// Late golden afternoon: warm sun, cool violet shade.
    pub fn garden() -> Self {
        Self {
            sun_dir: Vec3::new(-0.52, 0.62, 0.59).normalize(),
            sun: scaled(Rgb::hex(0xFFDFA8), 1.55),
            sky: scaled(Rgb::hex(0x9FB4F0), 0.62),
            ground: scaled(Rgb::hex(0xA98A9A), 0.42),
            fog: fog(palette::SKY_HORIZON.mix(palette::SKY_TOP, 0.12), 0.007),
            lamp: [0.0, 0.0, 0.0, 1.0],
        }
    }

    /// In a tunnel: a warm lamp in cool, readable gloom. Never fully black.
    pub fn tunnel() -> Self {
        Self {
            sun_dir: Vec3::Y,
            sun: [0.0; 3],
            sky: scaled(Rgb::hex(0x7C77C4), 0.30),
            ground: scaled(Rgb::hex(0x5B4A7A), 0.22),
            fog: fog(Rgb::hex(0x2A2140), 0.075),
            lamp: {
                let [r, g, b] = scaled(Rgb::hex(0xFFD49A), 2.6);
                [r, g, b, 14.0]
            },
        }
    }

    /// Blend for climbing out of a molehill; `t` runs 0 to 1.
    pub fn mix(self, o: Self, t: f32) -> Self {
        fn m<const N: usize>(a: [f32; N], b: [f32; N], t: f32) -> [f32; N] {
            std::array::from_fn(|i| a[i] + (b[i] - a[i]) * t)
        }
        Self {
            sun_dir: self.sun_dir.lerp(o.sun_dir, t).normalize_or(Vec3::Y),
            sun: m(self.sun, o.sun, t),
            sky: m(self.sky, o.sky, t),
            ground: m(self.ground, o.ground, t),
            fog: m(self.fog, o.fog, t),
            lamp: m(self.lamp, o.lamp, t),
        }
    }
}

fn scaled(c: Rgb, k: f32) -> [f32; 3] {
    c.linear().map(|v| v * k)
}

fn fog(c: Rgb, density: f32) -> [f32; 4] {
    let [r, g, b] = c.linear();
    [r, g, b, density]
}
