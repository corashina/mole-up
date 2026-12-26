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
// Colour of the sun or moon, and the cosine of its radius. Then how much of a moon it is, and how
// far a shooting star has come on its way, from 0 to 1.
// Where that star begins, and the way it goes.
uniform vec4 u_disc;
uniform vec4 u_moon;
uniform vec3 u_star;
uniform vec3 u_falls;
out vec4 frag;

// Across the Milky Way, and along it.
const vec3 BAND = vec3(0.742, 0.557, -0.371);
const vec3 ALONG = vec3(-0.6, 0.8, 0.0);

vec4 clouds(sampler2D from, vec3 d, vec2 drift) {
    d.xz += drift * d.y;
    vec4 c = textureLod(from, place(normalize(d)), 0.0);
    return vec4(c.rgb * c.rgb * 2.0, c.a);
}

float speck(vec3 g, float rare, float size) {
    vec3 cell = floor(g);
    vec3 mixed = fract(cell * vec3(0.1031, 0.1030, 0.0973));
    mixed += dot(mixed, mixed.yzx + 33.33);
    float h = fract((mixed.x + mixed.y) * mixed.z);
    // Most cells have no star.
    if (h < rare) return 0.0;
    h = fract(h * 731.0);
    vec3 off = fract(g) - 0.5 - 0.3 * (fract(h * vec3(91.7, 173.3, 57.1)) - 0.5);
    return (1.0 - smoothstep(0.0, size * (0.6 + 0.8 * fract(h * 531.0)), length(off)))
        * (0.7 + 0.3 * sin(u_now.y * 1.6 + h * 900.0));
}

void main() {
    vec3 d = normalize(v_dir);
    vec3 c = background(d);
    vec4 cloud = mix(clouds(u_before, d, u_drift.xy), clouds(u_after, d, u_drift.zw), u_now.x);
    if (u_now.z > 0.0 && d.y > 0.0 && cloud.a < 0.97) {
        float stars = speck(d * 60.0, 0.975, 0.17) + 0.6 * speck(d.zxy * 130.0, 0.955, 0.24);
        c += u_now.z * stars * vec3(0.9, 0.94, 1.0) * smoothstep(0.03, 0.3, d.y);
        float across = dot(d, BAND);
        if (u_now.w > 0.0 && abs(across) < 0.38) {
            // A band of dust and faint stars across the sky.
            vec3 b = vec3(across, dot(d, ALONG), dot(d, cross(BAND, ALONG)));
            float wide = textureLod(u_noise, b * vec3(1.4, 0.9, 0.9) + 0.2, 0.0).g;
            float off = across + (wide - 0.5) * 0.30;
            float light = exp(-off * off * 32.0) * (1.0 - smoothstep(0.26, 0.38, abs(across))) * (0.35 + 1.1 * wide * wide);
            float dark = 0.0;
            if (abs(off) < 0.16) {
                float dust = textureLod(u_noise, b * vec3(3.4, 2.1, 2.1) + 0.6, 0.0).g;
                dark = exp(-off * off * 160.0) * smoothstep(0.42, 0.66, dust);
            }
            vec3 milk = mix(vec3(0.22, 0.38, 0.95), vec3(0.78, 0.66, 1.0), exp(-off * off * 70.0));
            float dots = light > 0.06 ? speck(d * 170.0, 0.86, 0.32) * light : 0.0;
            c += u_now.w * smoothstep(0.02, 0.35, d.y) * (milk * light * (1.0 - 0.8 * dark) * 0.62 + dots * 0.9);
        }
    }
    if (u_moon.y > 0.0 && u_moon.y < 1.0) {
        // Bright at the head, with a tail that fades.
        vec3 off = d - u_star;
        float along = dot(off, u_falls), head = u_moon.y * 0.5;
        float tail = clamp((along - head + 0.16) / 0.16, 0.0, 1.0) * step(along, head);
        float wide = length(off - u_falls * along) / (0.0006 + 0.0016 * tail);
        c += vec3(0.85, 0.93, 1.0) * tail * tail * exp(-wide * wide) * sin(u_moon.y * 3.1416);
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
    c = c * (1.0 - cloud.a) + cloud.rgb;
    frag = vec4(grade(c), 1.0);
}
