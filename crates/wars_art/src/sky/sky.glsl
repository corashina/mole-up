#version 300 es
precision highp float;
//COMMON
//GRADE
in vec3 v_dir;
// Two pictures of the clouds. The second one takes over from the first one.
uniform sampler2D u_before;
uniform sampler2D u_after;
// How far the wind has carried the clouds since each was painted (x and z, over their height).
uniform vec4 u_drift;
// Billows in red, soft heaps in green.
uniform highp sampler3D u_noise;
// How far the second one has taken over, seconds, stars, and the Milky Way.
uniform vec4 u_now;
// Colour of the sun or moon, and the cosine of its radius. Then how much of a moon it is.
uniform vec4 u_disc;
uniform vec4 u_moon;
out vec4 frag;

// Across the Milky Way, and along it.
const vec3 BAND = vec3(0.742, 0.557, -0.371);
const vec3 ALONG = vec3(-0.6, 0.8, 0.0);

vec4 clouds(sampler2D from, vec3 d, vec2 drift) {
    vec3 was = normalize(vec3(d.x + drift.x * d.y, d.y, d.z + drift.y * d.y));
    vec2 at = place(was);
    // The turn jumps from 1 to 0 behind the player, and the picture goes on there.
    vec4 c = textureLod(from, at, 0.0);
    return vec4(c.rgb * c.rgb * 2.0, c.a);
}

float speck(vec3 g, float rare, float size) {
    vec3 cell = floor(g);
    float h = fract(sin(dot(cell, vec3(12.99, 78.23, 37.72))) * 43758.5);
    vec3 off = fract(g) - 0.5 - 0.3 * (fract(h * vec3(91.7, 173.3, 57.1)) - 0.5);
    return step(rare, h) * (1.0 - smoothstep(0.0, size * (0.6 + 0.8 * fract(h * 531.0)), length(off)))
        * (0.7 + 0.3 * sin(u_now.y * 1.6 + h * 900.0));
}

void main() {
    vec3 d = normalize(v_dir);
    vec3 c = background(d);
    if (u_now.z > 0.0 && d.y > 0.0) {
        float stars = speck(d * 70.0, 0.975, 0.16) + 0.55 * speck(d.zxy * 140.0, 0.97, 0.22);
        c += u_now.z * stars * vec3(0.9, 0.94, 1.0) * smoothstep(0.03, 0.3, d.y);
        if (u_now.w > 0.0) {
            // A band of dust and faint stars across the sky.
            vec3 b = vec3(dot(d, BAND), dot(d, ALONG), dot(d, cross(BAND, ALONG)));
            float wide = textureLod(u_noise, b * vec3(1.4, 0.9, 0.9) + 0.2, 0.0).g;
            float dust = textureLod(u_noise, b * vec3(3.4, 2.1, 2.1) + 0.6, 0.0).g;
            float off = b.x + (wide - 0.5) * 0.30;
            float light = exp(-off * off * 26.0) * (0.35 + 1.1 * wide * wide);
            float dark = exp(-off * off * 160.0) * smoothstep(0.42, 0.66, dust);
            vec3 milk = mix(vec3(0.36, 0.44, 0.86), vec3(0.92, 0.70, 0.74), exp(-off * off * 90.0));
            float dots = speck(d * 190.0, 0.90, 0.30) * light;
            c += u_now.w * smoothstep(0.02, 0.35, d.y) * (milk * light * (1.0 - 0.75 * dark) * 0.42 + dots * 0.5);
        }
    }
    float s = dot(d, u_sun_at);
    float px = fwidth(s) * 1.5;
    float round_ = smoothstep(u_disc.w - px, u_disc.w + px, s);
    vec3 disc = u_disc.rgb;
    if (u_moon.x > 0.0 && round_ > 0.0) {
        vec3 right = normalize(cross(vec3(0.0, 1.0, 0.0), u_sun_at));
        vec2 p = vec2(dot(d, right), dot(d, cross(u_sun_at, right))) / sqrt(1.0 - u_disc.w * u_disc.w);
        float seas = 0.0;
        seas += smoothstep(0.36, 0.20, length(p - vec2(-0.30, 0.34)));
        seas += smoothstep(0.30, 0.16, length(p - vec2(0.18, 0.40)));
        seas += smoothstep(0.42, 0.22, length((p - vec2(-0.42, -0.12)) * vec2(1.0, 0.8)));
        seas += smoothstep(0.24, 0.12, length(p - vec2(0.45, 0.02)));
        disc *= 1.0 - 0.20 * min(seas, 1.0);
        for (int i = 0; i < 5; i++) {
            float k = float(i);
            vec2 at = vec2(fract(k * 0.618 + 0.2), fract(k * 0.377 + 0.1)) * 1.3 - 0.65;
            float r = (0.06 + 0.07 * fract(k * 0.731)), off = length(p - at);
            disc *= 1.0 - 0.10 * smoothstep(r, r * 0.8, off) + 0.08 * smoothstep(r * 0.25, 0.0, abs(off - r));
        }
        disc *= 0.80 + 0.20 * sqrt(max(1.0 - dot(p, p), 0.0));
    }
    c = mix(c, disc, round_);
    vec4 cloud = mix(clouds(u_before, d, u_drift.xy), clouds(u_after, d, u_drift.zw), u_now.x);
    c = c * (1.0 - cloud.a) + cloud.rgb;
    frag = vec4(grade(c), 1.0);
}
