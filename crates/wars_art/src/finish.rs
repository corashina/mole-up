//! Shaders that finish a picture on a PC that has time to spare: light in the air, a glow around
//! what is bright and a darker rim.
//!
//! The solid shader leaves the distance in the alpha of the picture. A small copy of the picture
//! then holds the glow in its colours and the light in the air in its alpha. Both are soft, so a
//! quarter of the width and height is enough, and only the last step costs a read for each pixel.

use crate::shader::{REACH, SHADOW_SIZE};

/// The small copy has this part of the width and height.
pub const SMALL: u32 = 4;

/// A triangle over the whole picture, without a buffer.
pub const VERTEX: &str = "#version 300 es
precision highp float;
out vec2 v_uv;
void main() {
    vec2 p = vec2(float(gl_VertexID & 1), float(gl_VertexID >> 1)) * 4.0 - 1.0;
    v_uv = p * 0.5 + 0.5;
    gl_Position = vec4(p, 0.0, 1.0);
}";

/// Collects what glows, and walks from the eye through the shadow map to see where sun is in the
/// air.
pub fn air_fragment() -> String {
    AIR.replace("REACH_METRES", &format!("{REACH:.1}"))
        .replace("SHADOW_TEXELS", &format!("{SHADOW_SIZE}.0"))
}

const AIR: &str = "#version 300 es
precision highp float;
precision highp sampler2DShadow;
in vec2 v_uv;
uniform sampler2D u_scene;
uniform sampler2DShadow u_shadow;
uniform mat4 u_inverse_view_proj;
uniform mat4 u_shadow_proj;
// The last number is how far to walk, in metres.
uniform vec4 u_eye;
uniform vec3 u_sun_dir;
// Light in the air: towards the sun, in every direction. Then the size of a pixel of the scene.
uniform vec4 u_air;
// Where the sun is in the picture, how much of it to use, and width by height.
uniform vec4 u_sun_at;
out vec4 frag;

const int STEPS = 10;
const int RAYS = 12;

vec3 glow(vec2 at, vec3 d) {
    vec4 c = texture(u_scene, at);
    // The sky is bright everywhere. Only the sun in it glows.
    float own = c.a < 0.98 ? 1.0 : smoothstep(0.985, 0.998, dot(d, u_sun_dir));
    float top = max(c.r, max(c.g, c.b));
    return c.rgb * smoothstep(0.84, 1.0, top) * own;
}

void main() {
    vec4 b = u_inverse_view_proj * vec4(v_uv * 2.0 - 1.0, 1.0, 1.0);
    vec3 d = normalize(b.xyz / b.w - u_eye.xyz);
    vec2 o = u_air.zw;
    vec3 bright = 0.25 * (glow(v_uv + o, d) + glow(v_uv - o, d)
        + glow(v_uv + vec2(o.x, -o.y), d) + glow(v_uv + vec2(-o.x, o.y), d));

    float away = texture(u_scene, v_uv).a;
    float reach = min(away > 0.99 ? 8.0 : away * away * REACH_METRES, u_eye.w);
    float s = max(dot(d, u_sun_dir), 0.0);
    float strength = u_air.y + u_air.x * s * s * s;
    float start = fract(52.9829 * fract(dot(gl_FragCoord.xy, vec2(0.06711, 0.00584))));

    // Rays past roofs and trees: how much sky there is on the way to the sun.
    float rays = 0.0;
    vec2 to_sun = u_sun_at.xy - v_uv;
    float far = length(to_sun * vec2(u_sun_at.w, 1.0));
    float close = 1.0 - smoothstep(0.1, 1.15, far);
    if (u_sun_at.z * close > 0.0) {
        for (int i = 0; i < RAYS; i++) {
            float k = (float(i) + start) / float(RAYS);
            vec2 at = v_uv + to_sun * k * 0.92;
            vec2 e = abs(at - 0.5);
            // Beyond the picture there is some sky and some shade.
            rays += max(e.x, e.y) > 0.5 ? 0.4 : step(0.99, textureLod(u_scene, at, 0.0).a);
        }
        rays = rays / float(RAYS);
        rays *= rays * close * u_sun_at.z * (away > 0.99 ? 0.25 : 1.0);
    }

    float light = 0.0;
    if (strength > 0.001) {
        // Each pixel starts elsewhere. The blur turns the difference into a smooth picture.
        float before = 0.0;
        for (int i = 0; i < STEPS; i++) {
            float k = (float(i) + start) / float(STEPS);
            // Short steps near the eye, where one can tell the shafts apart.
            float t = reach * k * (0.4 + 0.6 * k);
            vec4 q = u_shadow_proj * vec4(u_eye.xyz + d * t, 1.0);
            q.xyz = q.xyz * 0.5 + 0.5;
            vec2 e = abs(q.xy - 0.5);
            float lit = max(e.x, e.y) > 0.495 ? 0.55 : textureLod(u_shadow, vec3(q.xy, q.z - 0.0014), 0.0);
            light += lit * (t - before) * exp(-0.045 * t);
            before = t;
        }
        light = light / 12.0 * strength;
    }
    frag = vec4(bright, min(light + rays, 1.0));
}";

/// Blurs the small copy along `u_step`.
pub const BLUR_FRAGMENT: &str = "#version 300 es
precision mediump float;
in vec2 v_uv;
uniform sampler2D u_scene;
uniform vec4 u_step;
out vec4 frag;
void main() {
    vec2 a = u_step.xy * 1.3846, b = u_step.xy * 3.2308;
    frag = texture(u_scene, v_uv) * 0.2270
        + (texture(u_scene, v_uv + a) + texture(u_scene, v_uv - a)) * 0.3162
        + (texture(u_scene, v_uv + b) + texture(u_scene, v_uv - b)) * 0.0703;
}";

/// Puts the picture and the small copy together.
pub const JOIN_FRAGMENT: &str = "#version 300 es
precision highp float;
in vec2 v_uv;
uniform sampler2D u_scene;
uniform sampler2D u_small;
// Colour of the light in the air, and how strong the glow is.
uniform vec4 u_beam;
out vec4 frag;
void main() {
    vec3 c = texture(u_scene, v_uv).rgb;
    vec4 soft = texture(u_small, v_uv);
    vec3 more = soft.rgb * u_beam.w + u_beam.rgb * soft.a;
    c = 1.0 - (1.0 - c) * (1.0 - min(more, 1.0));
    vec2 m = v_uv - 0.5;
    c *= 1.0 - 0.15 * smoothstep(0.12, 0.5, dot(m, m));
    c += (fract(52.9829 * fract(dot(gl_FragCoord.xy, vec2(0.06711, 0.00584)))) - 0.5) / 255.0;
    frag = vec4(c, 1.0);
}";
