//! Rain and snow around the eye, and the thicker rain under an ordered storm.
//!
//! Everything comes from the number of the drop and the time, in the vertex shader. Each drop is
//! one triangle, all of them are one draw call, and nothing is kept from frame to frame.

/// Drops or flakes around the eye when it rains or snows as hard as it can.
pub const DROPS: u32 = 330;
/// Rings that they leave on the lawn.
pub const RINGS: u32 = 50;
/// More drops under each ordered storm.
pub const STORM_DROPS: u32 = 110;

/// Boxes that keep the rain out: rooms with a roof over them. Two in each matrix.
pub const ROOFS: usize = 8;

/// The part that the solid shader has too: how much of a roof there is over a point.
const SHELTER: &str =
    "// Two boxes in each: the low corner with how much of the roof is left, and the high corner.
uniform mat4 u_roofs[4];
float roof(vec3 p) {
    float most = 0.0;
    for (int i = 0; i < 4 && u_roofs[i][1].w > 0.0; i++) {
        for (int k = 0; k < 4; k += 2) {
            vec4 low = u_roofs[i][k];
            if (all(greaterThan(p, low.xyz)) && all(lessThan(p, u_roofs[i][k + 1].xyz)))
                most = max(most, low.w);
        }
    }
    return most;
}";

/// Puts [`SHELTER`] where a shader asks for it.
pub(crate) fn with_shelter(source: &str) -> String {
    source.replace("//SHELTER", SHELTER)
}

pub fn fall_vertex() -> String {
    with_shelter(FALL_VERTEX)
}

const FALL_VERTEX: &str = "#version 300 es
precision highp float;
uniform mat4 u_view_proj;
// The last number is the time in seconds.
uniform vec4 u_eye;
// The middle of the box that is full of drops, and half of its width. It lies ahead of the eye.
uniform vec4 u_box;
// The numbers of the last drop, flake, ring and drop of the first storm.
uniform vec4 u_ends;
// How far the wind carries a drop while it falls one metre, along x and z.
uniform vec4 u_lean;
// One storm in each of the first two columns: x and z of its middle, its radius, and its height.
uniform mat4 u_storms;
//SHELTER
out vec2 v_uv;
out float v_much;
flat out int v_kind;

const vec2 CORNERS[3] = vec2[3](vec2(0.0, 1.0), vec2(-1.0, -1.0), vec2(1.0, -1.0));

vec3 dice(vec3 from) { return fract(sin(from * vec3(12.9898, 78.233, 37.719)) * 43758.5453); }

void main() {
    float id = float(gl_InstanceID);
    float t = u_eye.w;
    vec3 h = dice(vec3(id * 0.731 + 0.17, id * 0.277 + 0.31, id * 0.519 + 0.73));
    // Not from the height at the start, or all drops would meet at one height after some seconds.
    float own = fract(h.x * 7.13 + h.z * 3.71);
    vec2 c = CORNERS[gl_VertexID];
    vec3 size = vec3(u_box.w, u_box.w * 0.8, u_box.w) * 2.0;
    vec3 low = u_box.xyz - size * 0.5;
    v_uv = c;
    vec3 p, other;
    float much = 1.0;
    if (id < u_ends.x || id >= u_ends.z) {
        // A streak: pointed at the top and flat below, along its way.
        vec3 way = vec3(u_lean.x, -1.0, u_lean.y);
        float speed = 11.0 + 3.0 * own;
        float tall, wide;
        if (id < u_ends.x) {
            p = low + mod(h * size + way * speed * t - low, size);
            tall = 0.45 + 0.4 * h.z;
            wide = 0.009;
        } else {
            // A column over one house, seen from the other garden.
            vec4 storm = id < u_ends.w ? u_storms[0] : u_storms[1];
            float fallen = mod(h.y * storm.w + speed * 1.15 * t, storm.w);
            float turn = h.x * 6.2832, far = sqrt(h.z) * storm.z;
            p = vec3(storm.x + cos(turn) * far, storm.w - fallen, storm.y + sin(turn) * far);
            p.xz += way.xz * (fallen - storm.w * 0.5);
            tall = 1.0 + 0.5 * h.z;
            wide = 0.026;
        }
        vec3 along = way * tall;
        float dist = length(p - u_eye.xyz);
        // Never thinner than about a pixel, or it flickers.
        wide = max(wide, dist * 0.0012);
        vec3 aside = normalize(cross(along, p - u_eye.xyz));
        other = p - along;
        p = c.y > 0.0 ? other : p + aside * c.x * wide;
        v_kind = 0;
    } else if (id < u_ends.y) {
        // Each flake swings on its way.
        float speed = 1.1 + 0.8 * own;
        vec3 way = vec3(u_lean.x * 3.0, -1.0, u_lean.y * 3.0) * speed;
        p = low + mod(h * size + way * t - low, size);
        p.xz += 0.16 * vec2(sin(t * 1.3 + id), cos(t * 1.1 + id * 1.7));
        other = p;
        vec3 to = normalize(p - u_eye.xyz);
        vec3 right = normalize(cross(to, vec3(0.0, 1.0, 0.0)));
        // The disc of the flake just fits into the triangle.
        float r = max(0.024 + 0.030 * h.z, length(p - u_eye.xyz) * 0.005);
        v_uv = vec2(c.x * 1.7321, c.y * 1.5 + 0.5);
        p += (right * v_uv.x + cross(right, to) * v_uv.y) * r;
        v_kind = 1;
    } else {
        // Rings on the lawn, each time in another place.
        float life = t * 2.6 + h.x;
        float age = fract(life);
        vec2 at = dice(vec3(floor(life) * 0.137 + h.x, floor(life) * 0.071 + h.y, h.z)).xy;
        p = vec3(low.x + mod(at.x * size.x - low.x, size.x), 0.03, low.z + mod(at.y * size.z - low.z, size.z));
        other = p + vec3(0.0, 0.4, 0.0);
        v_uv = vec2(c.x * 1.7321, c.y * 1.5 + 0.5);
        p.xz += v_uv * vec2(1.0, -1.0) * (0.03 + 0.11 * age);
        much = 1.0 - age;
        v_kind = 2;
    }
    vec2 e = abs(other.xz - u_box.xz) / u_box.w;
    float dist = length(other - u_eye.xyz);
    if (id < u_ends.z) much *= 1.0 - smoothstep(0.7, 1.0, max(e.x, e.y));
    // What is right at the eye would hide too much.
    much *= smoothstep(0.7, 2.2, dist);
    // As much of the roof as is left keeps out the same share of the drops.
    float covered = max(roof(other), roof(p));
    v_much = much;
    gl_Position = much < 0.01 || h.x < covered || covered > 0.99 ? vec4(2.0, 2.0, 2.0, 1.0) : u_view_proj * vec4(p, 1.0);
}";

pub const FALL_FRAGMENT: &str = "#version 300 es
precision mediump float;
in vec2 v_uv;
in float v_much;
flat in int v_kind;
uniform vec3 u_light;
out vec4 frag;
void main() {
    float a = v_much;
    vec3 c = vec3(0.70, 0.82, 0.96);
    if (v_kind == 0) {
        // Brighter towards the thick end.
        a *= 0.42 + 0.38 * (0.5 - 0.5 * v_uv.y);
    } else {
        float r = length(v_uv);
        if (v_kind == 1) {
            a *= 0.92 * (1.0 - smoothstep(0.6, 1.0, r));
            c = vec3(1.0);
        } else {
            a *= 0.55 * smoothstep(0.45, 0.75, r) * (1.0 - smoothstep(0.85, 1.0, r));
        }
    }
    frag = vec4(sqrt(clamp(c * u_light, 0.0, 1.0)), a);
}";

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn both_shaders_know_the_roofs() {
        for source in [
            fall_vertex(),
            crate::shader::solid_vertex(crate::shader::Placing::Pieces),
        ] {
            assert!(source.contains("float roof(vec3 p)") && !source.contains("//SHELTER"));
            assert!(source.contains(&format!("u_roofs[{}]", ROOFS / 2)));
        }
    }
}
