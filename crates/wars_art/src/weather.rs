//! What moves under a cloud that somebody ordered: rain, small hail, and streaks of wind.
//!
//! Everything comes from the number of the drop and the time, in the vertex shader. Each drop is
//! one triangle, all of them are one draw call, and nothing is kept from frame to frame.

use wars_core::StormKind;

/// Drops of rain, grains of ice or streaks of wind under a cloud when it is at its worst.
pub const fn drops(kind: StormKind) -> u32 {
    match kind {
        StormKind::Thunder => 110,
        StormKind::Hail => 240,
        StormKind::Tornado => 70,
        StormKind::Cyclone => 210,
    }
}

/// How each of them moves, as a number for the shader.
pub const fn motion(kind: StormKind) -> f32 {
    match kind {
        StormKind::Thunder => 0.0,
        StormKind::Hail => 1.0,
        StormKind::Tornado | StormKind::Cyclone => 2.0,
    }
}

/// Boxes that keep the rain out: rooms with a roof over them. Two in each matrix.
pub const ROOFS: usize = 8;

/// How much of a roof there is over a point.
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

pub fn fall_vertex() -> String {
    FALL_VERTEX.replace("//SHELTER", SHELTER)
}

const FALL_VERTEX: &str = "#version 300 es
precision highp float;
uniform mat4 u_view_proj;
// The last number is the time in seconds.
uniform vec4 u_eye;
// The number of the last drop of the first storm.
uniform vec4 u_ends;
// One storm in each of the first two columns: x and z of its middle, its radius, and its height.
// The other two have what moves there, see [`motion`], and the radius of the calm in the middle.
uniform mat4 u_storms;
//SHELTER
out vec2 v_uv;
out float v_much;
flat out float v_kind;

const vec2 CORNERS[3] = vec2[3](vec2(0.0, 1.0), vec2(-1.0, -1.0), vec2(1.0, -1.0));
// How far the wind carries a drop while it falls one metre.
const vec3 WAY = vec3(0.34, -1.0, 0.10);
// A triangle around a circle of radius 1.
const vec2 AROUND[3] = vec2[3](vec2(0.0, 2.0), vec2(-1.732, -1.0), vec2(1.732, -1.0));
// Grains of ice jump on the lawn for as long as they need to fall so many metres.
const float HOP = 6.0;

vec3 dice(vec3 from) { return fract(sin(from * vec3(12.9898, 78.233, 37.719)) * 43758.5453); }

void main() {
    float id = float(gl_InstanceID);
    vec3 h = dice(vec3(id * 0.731 + 0.17, id * 0.277 + 0.31, id * 0.519 + 0.73));
    // Not from the height at the start, or all drops would meet at one height after some seconds.
    float own = fract(h.x * 7.13 + h.z * 3.71);
    v_uv = CORNERS[gl_VertexID];
    // A column over one house, seen from the other garden.
    bool first = id < u_ends.x;
    vec4 storm = first ? u_storms[0] : u_storms[1];
    vec4 more = first ? u_storms[2] : u_storms[3];
    v_kind = more.x;
    if (v_kind > 1.5) {
        // Wind: a streak along its way around the calm middle. High up it comes closer.
        // Every third one sweeps the lawn, most of them where the calm ends.
        bool low = own < 0.35;
        float y = low ? 0.1 + 0.5 * h.y : 0.4 + h.y * storm.w;
        float wide = mix(storm.z, more.y + 1.0, low ? 0.0 : smoothstep(0.55, 1.0, h.y));
        float far = mix(more.y, wide, low ? h.z * h.z : sqrt(h.z));
        float turn = h.x * 6.2832 - u_eye.w * (7.0 + 3.0 * own) / far;
        float back = turn + (0.9 + 1.3 * own) / far;
        vec3 p = vec3(storm.x + cos(turn) * far, y, storm.y + sin(turn) * far);
        vec3 tail = vec3(storm.x + cos(back) * far, y - 0.12, storm.y + sin(back) * far);
        v_much = smoothstep(0.9, 3.0, length(p - u_eye.xyz));
        float thick = max(0.035, length(p - u_eye.xyz) * 0.0016);
        float covered = max(roof(p), roof(tail));
        vec3 aside = normalize(cross(p - tail, p - u_eye.xyz) + vec3(0.0, 1e-4, 0.0));
        p = v_uv.y > 0.0 ? tail : p + aside * v_uv.x * thick;
        gl_Position = v_much < 0.01 || h.x < covered || covered > 0.99 ? vec4(2.0, 2.0, 2.0, 1.0) : u_view_proj * vec4(p, 1.0);
        return;
    }
    if (v_kind > 0.5) {
        float whole = storm.w + HOP;
        float fallen = mod(h.y * whole + (15.0 + 3.0 * own) * u_eye.w, whole);
        float turn = h.x * 6.2832, far = sqrt(h.z) * storm.z;
        vec2 outward = vec2(cos(turn), sin(turn));
        float hop = max(fallen - storm.w, 0.0) / HOP;
        vec3 p = vec3(storm.x, max(storm.w - fallen, 0.0), storm.y);
        p.y += 0.05 + (0.5 + 1.1 * own) * 4.0 * hop * (1.0 - hop);
        p.xz += outward * (far + 0.9 * hop);
        vec3 look = p - u_eye.xyz;
        float away = length(look);
        v_much = smoothstep(0.7, 2.2, away);
        float covered = roof(p);
        // Never smaller than about a pixel, or it flickers.
        float size = max(0.04 + 0.035 * own, away * 0.0014);
        v_uv = AROUND[gl_VertexID];
        vec3 right = normalize(vec3(look.z, 0.0, -look.x) + vec3(1e-4, 0.0, 0.0));
        vec3 up = normalize(cross(look, right));
        // A little longer than wide while it falls.
        p += (right * -v_uv.x + up * v_uv.y * (hop > 0.0 ? 1.0 : 1.5)) * size;
        gl_Position = v_much < 0.01 || h.x < covered || covered > 0.99 ? vec4(2.0, 2.0, 2.0, 1.0) : u_view_proj * vec4(p, 1.0);
        return;
    }
    float fallen = mod(h.y * storm.w + (11.0 + 3.0 * own) * 1.15 * u_eye.w, storm.w);
    float turn = h.x * 6.2832, far = sqrt(h.z) * storm.z;
    vec3 p = vec3(storm.x + cos(turn) * far, storm.w - fallen, storm.y + sin(turn) * far);
    p.xz += WAY.xz * (fallen - storm.w * 0.5);
    // A streak: pointed at the top and flat below, along its way.
    vec3 along = WAY * (1.0 + 0.5 * h.z);
    vec3 top = p - along;
    // Never thinner than about a pixel, or it flickers.
    float wide = max(0.026, length(p - u_eye.xyz) * 0.0012);
    p = v_uv.y > 0.0 ? top : p + normalize(cross(along, p - u_eye.xyz)) * v_uv.x * wide;
    // What is right at the eye would hide too much.
    v_much = smoothstep(0.7, 2.2, length(top - u_eye.xyz));
    // As much of the roof as is left keeps out the same share of the drops.
    float covered = max(roof(top), roof(p));
    gl_Position = v_much < 0.01 || h.x < covered || covered > 0.99 ? vec4(2.0, 2.0, 2.0, 1.0) : u_view_proj * vec4(p, 1.0);
}";

pub const FALL_FRAGMENT: &str = "#version 300 es
precision mediump float;
in vec2 v_uv;
in float v_much;
flat in float v_kind;
uniform vec3 u_light;
out vec4 frag;
void main() {
    if (v_kind > 1.5) {
        frag = vec4(sqrt(clamp(vec3(0.95, 0.97, 0.94) * u_light, 0.0, 1.0)), v_much * smoothstep(-1.0, -0.5, v_uv.y) * (0.55 - 0.40 * v_uv.y));
        return;
    }
    if (v_kind > 0.5) {
        // A grain: white above and blue below, so that it stands out from clouds and from walls.
        float r = length(v_uv);
        vec3 c = mix(vec3(0.24, 0.42, 0.74), vec3(1.15, 1.2, 1.25), smoothstep(-0.7, 0.2, v_uv.y));
        frag = vec4(sqrt(clamp(c * u_light, 0.0, 1.0)), v_much * (1.0 - smoothstep(0.7, 1.0, r)));
        return;
    }
    // Brighter towards the thick end.
    float a = v_much * (0.42 + 0.38 * (0.5 - 0.5 * v_uv.y));
    frag = vec4(sqrt(clamp(vec3(0.70, 0.82, 0.96) * u_light, 0.0, 1.0)), a);
}";

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_shader_knows_the_roofs() {
        let source = fall_vertex();
        assert!(source.contains("float roof(vec3 p)"));
        assert!(source.contains(&format!("u_roofs[{}]", ROOFS / 2)));
    }
}
