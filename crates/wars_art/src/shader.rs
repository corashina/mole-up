//! GLSL ES 3.00 sources and the light settings that go with them.
//!
//! One program draws every solid thing. It costs six texture reads per pixel (stains, detail and
//! four filtered shadow) and has no post-processing.

use crate::detail;
use crate::mesh::Material;
use crate::palette::{self, Rgb};
use glam::Vec3;

/// Joints a single draw can use. Rigid models use joint 0 only.
pub const MAX_JOINTS: usize = 16;

/// Rooms with a lamp that one picture can have.
pub const LAMPS: usize = 12;

/// Moving parts of a character, or the single place of a fixed model.
const JOINTS: &str = "uniform mat4 u_joints[16];
mat4 joint() { return u_joints[int(a_info.y + 0.5)]; }
float crack() { return 0.0; }";

/// House pieces: a texture holds a position and a quaternion for each, so
/// thousands move in one draw call. The fourth number tells how cracked it is, and the square of
/// the quaternion's length how large.
const PIECES: &str = "uniform highp sampler2D u_poses;
ivec2 texel() {
    int i = int(a_info.y + 0.5) + 256 * int(a_info.w + 0.5);
    return ivec2(i % 128 * 2, i / 128);
}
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
    /// `u_joints`: up to [`MAX_JOINTS`] matrices.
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
//JOINT
out vec3 v_world;
out vec3 v_local;
out vec3 v_normal;
out vec4 v_color;
out vec3 v_shadow;
// The lamp of this room, and how much of its light there is. Both times that share, because
// a triangle may reach into another room.
out vec4 v_lamp;
flat out float v_material;
flat out float v_crack;
// The axis that a triangle faces most, and where its pattern runs across and up in the world.
flat out int v_side;
flat out vec3 v_across;
flat out vec3 v_up;
void main() {
    mat4 m = joint();
    vec4 w = m * vec4(a_pos, 1.0);
    v_world = w.xyz;
    v_normal = mat3(m) * a_normal.xyz;
    // Patterns stick to the model, turned so that wood grain runs along Y.
    bool gx = a_info.z < 0.5, gz = a_info.z > 1.5;
    v_local = gx ? a_pos.yxz : gz ? a_pos.xzy : a_pos;
    vec3 a = abs(gx ? a_normal.yxz : gz ? a_normal.xzy : a_normal.xyz);
    v_color = a_color;
    v_material = a_info.x;
    v_crack = crack();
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
    vec4 s = u_shadow_proj * w;
    v_shadow = s.xyz * 0.5 + 0.5;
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
    SOLID_FRAGMENT.replace("//LAYERS", &code)
}

/// How much a surface shines, 0 to 1.
const fn gloss(material: Material) -> f32 {
    match material {
        Material::Shiny => 1.0,
        Material::Tiles => 0.22,
        Material::Wood => 0.20,
        Material::Paint | Material::Boards => 0.12,
        Material::Leaves => 0.10,
        _ => 0.0,
    }
}

const SOLID_FRAGMENT: &str = "#version 300 es
precision highp float;
precision mediump sampler2DShadow;
precision mediump sampler2DArray;
//LAYERS
in vec3 v_world;
in vec3 v_local;
in vec3 v_normal;
in vec4 v_color;
in vec3 v_shadow;
in vec4 v_lamp;
flat in float v_material;
flat in float v_crack;
flat in int v_side;
flat in vec3 v_across;
flat in vec3 v_up;
uniform sampler2D u_pattern;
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
out vec4 frag;

const int GRIT = 2, GLOW = 5, BRICKS = 7, PAPER = 9, LEAVES = 13, GRASS = 14, STONE = 15;

vec2 cell_point(vec2 i) {
    vec2 h = fract(sin(vec2(dot(i, vec2(127.1, 311.7)), dot(i, vec2(269.5, 183.3)))) * 43758.5);
    return i + 0.15 + 0.7 * h;
}

// Distance to the border between the two nearest random points.
float cell_edge(vec2 p) {
    vec2 i = floor(p), best = vec2(0.0);
    float near = 9.0, edge = 9.0;
    for (int k = 0; k < 9; k++) {
        vec2 q = cell_point(i + vec2(float(k % 3), float(k / 3)) - 1.0) - p;
        float d = dot(q, q);
        if (d < near) { near = d; best = q; }
    }
    for (int k = 0; k < 9; k++) {
        vec2 q = cell_point(i + vec2(float(k % 3), float(k / 3)) - 1.0) - p;
        vec2 gap = q - best;
        if (dot(gap, gap) > 1e-4) edge = min(edge, dot(0.5 * (q + best), normalize(gap)));
    }
    return edge;
}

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
        float stain = texture(u_pattern, p * 0.35).r;
        vec2 at = p * layer.xy;
        // The slope across and up, half the shade, and the mask.
        vec4 look = texture(u_detail, vec3(at, kind));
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
        }
        if (v_crack > 0.02) {
            // Cracks run between random cells, thin at first, then longer and wider.
            float width = 0.003 + 0.007 * v_crack;
            float line = smoothstep(width + fwidth(p.x) + fwidth(p.y), width * 0.5, cell_edge(p * 2.2) / 2.2);
            float reach = smoothstep(0.88 - 0.31 * v_crack, 0.95 - 0.31 * v_crack, texture(u_pattern, p * 0.33 + 0.6).r * 0.6 + 0.35);
            base *= 1.0 - 0.88 * line * reach;
        }
        // Lean the normal against the slope.
        n = normalize(n - (look.x * 4.0 - 2.0) * v_across - (look.y * 4.0 - 2.0) * v_up);
        float shiny = GLOSS[kind];

        float lit = 0.0;
        for (int i = 0; i < 4; i++) {
            vec2 o = vec2(float(i & 1), float(i >> 1)) * 1.6 - 0.8;
            lit += 0.25 * texture(u_shadow, vec3(v_shadow.xy + o / 1024.0, v_shadow.z - 0.0014));
        }
        vec2 e = abs(v_shadow.xy - 0.5);
        // Daylight fades below the lawn, where u_deep takes over.
        float deep = u_deep.w * smoothstep(-0.1, -1.4, v_world.y);
        lit = max(lit, step(0.495, max(e.x, e.y)) * (1.0 - deep));
        float d = dot(n, u_sun_dir);
        float key = smoothstep(-0.15, 0.85, d);
        float low = open * open;
        vec3 light = u_sun * key * mix(0.12, 1.0, lit) * mix(0.55, 1.0, open);
        // A thin warm band where light turns to shade keeps colours rich. Moonlight has none: on
        // grey stone it looks like rust.
        float warm = smoothstep(0.0, 0.3, u_sun.r - u_sun.b);
        light += u_sun * vec3(0.30, 0.09, 0.05) * warm * smoothstep(0.35, 0.0, abs(d - 0.05)) * lit;
        light += mix(mix(u_ground, u_sky, n.y * 0.5 + 0.5), u_deep.rgb * (n.y * 0.25 + 0.75), deep) * low;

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

        float top = smoothstep(0.1, 0.4, v_normal.y);
        for (int i = 0; i < 4 && u_marks[i].w > 0.0; i++) {
            vec4 mark = u_marks[i];
            float r = length(v_world.xz - mark.xy) / mark.z;
            base *= 1.0 - 0.8 * mark.w * (1.0 - smoothstep(0.55, 1.0, r));
            float ring = 1.0 - smoothstep(0.02, 0.05, abs(r - 1.0));
            base = mix(base, vec3(0.85, 0.10, 0.04), ring * top * mark.w);
        }
    }

    base = mix(u_fog.rgb, base, exp(-dist * u_fog.w));
    base = base * (1.0 + base * 0.12) / (1.0 + base * 0.45) * 1.25;
    frag = vec4(sqrt(clamp(base, 0.0, 1.0)), 1.0);
}";

const SHADOW_VERTEX: &str = "#version 300 es
precision highp float;
layout(location=0) in vec3 a_pos;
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

pub const SKY_FRAGMENT: &str = "#version 300 es
precision highp float;
in vec3 v_dir;
uniform vec3 u_sun_dir;
uniform vec3 u_top;
uniform vec3 u_horizon;
uniform vec3 u_sun;
out vec4 frag;
void main() {
    vec3 d = normalize(v_dir);
    vec3 c = mix(u_horizon, u_top, smoothstep(-0.12, 0.42, d.y));
    float band = clamp(d.y * 2.6 + 0.25, 0.0, 1.0);
    // A pale band, as strong as the daylight allows.
    c += vec3(0.16, 0.17, 0.15) * band * (1.0 - band) * 4.0 * min(dot(u_horizon, vec3(0.476)), 1.0);
    float s = max(dot(d, u_sun_dir), 0.0);
    c += u_sun * vec3(0.21, 0.165, 0.118) * pow(s, 8.0);
    c = mix(c, vec3(1.0, 0.93, 0.72), smoothstep(0.9965, 0.998, s));
    frag = vec4(sqrt(clamp(c, 0.0, 1.0)), 1.0);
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
out vec4 v_color;
flat out vec2 v_kind;
void main() {
    vec2 c = vec2(float(gl_VertexID & 1), float(gl_VertexID >> 1)) * 2.0 - 1.0;
    float s = sin(a_look.y), k = cos(a_look.y);
    vec2 r = mat2(k, s, -s, k) * c * a_center.w;
    v_uv = c;
    v_color = a_color;
    v_kind = a_look.xz;
    gl_Position = u_view_proj * vec4(a_center.xyz + u_right * r.x + u_up * r.y, 1.0);
}";

pub const SPRITE_FRAGMENT: &str = "#version 300 es
precision highp float;
in vec2 v_uv;
in vec4 v_color;
flat in vec2 v_kind;
uniform sampler2D u_pattern;
uniform vec3 u_light;
out vec4 frag;
void main() {
    float r = length(v_uv);
    float edge = texture(u_pattern, v_uv * 0.11 + v_kind.y).r;
    vec3 c = v_color.rgb * v_color.rgb;
    float a;
    if (v_kind.x < 0.5) {
        a = (1.0 - smoothstep(0.35, 1.0, r + (edge - 0.5) * 0.9)) * v_color.a;
        c *= u_light * (0.85 + 0.35 * (v_uv.y + edge - 0.5));
    } else if (v_kind.x < 1.5) {
        a = step(max(abs(v_uv.x) * 1.1, abs(v_uv.y)) + (edge - 0.5) * 0.7, 0.72) * v_color.a;
        c *= u_light * (0.8 + 0.5 * step(0.0, v_uv.y + v_uv.x * 0.5));
    } else {
        float star = 1.0 - smoothstep(0.0, 0.35, abs(v_uv.x * v_uv.y) * 6.0 + r * 0.35);
        a = star * v_color.a;
        c *= 2.0;
    }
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
