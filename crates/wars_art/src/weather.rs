//! Rain under a cloud that somebody ordered.
//!
//! Everything comes from the number of the drop and the time, in the vertex shader. Each drop is
//! one triangle, all of them are one draw call, and nothing is kept from frame to frame.

/// Drops under each cloud when it rains as hard as it can.
pub const DROPS: u32 = 110;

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
uniform mat4 u_storms;
//SHELTER
out vec2 v_uv;
out float v_much;

const vec2 CORNERS[3] = vec2[3](vec2(0.0, 1.0), vec2(-1.0, -1.0), vec2(1.0, -1.0));
// How far the wind carries a drop while it falls one metre.
const vec3 WAY = vec3(0.34, -1.0, 0.10);

vec3 dice(vec3 from) { return fract(sin(from * vec3(12.9898, 78.233, 37.719)) * 43758.5453); }

void main() {
    float id = float(gl_InstanceID);
    vec3 h = dice(vec3(id * 0.731 + 0.17, id * 0.277 + 0.31, id * 0.519 + 0.73));
    // Not from the height at the start, or all drops would meet at one height after some seconds.
    float own = fract(h.x * 7.13 + h.z * 3.71);
    v_uv = CORNERS[gl_VertexID];
    // A column over one house, seen from the other garden.
    vec4 storm = id < u_ends.x ? u_storms[0] : u_storms[1];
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
uniform vec3 u_light;
out vec4 frag;
void main() {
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
