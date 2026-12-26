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
// Where the sun or moon is, its colour, and the cosine of its radius. Then whether it is a moon, how
// far a shooting star has come on its way, how much of the moon is lit, and the northern lights.
// Where that star begins, and the way it goes.
uniform vec3 u_disc_at;
uniform vec4 u_disc;
uniform vec4 u_moon;
uniform vec3 u_star;
uniform vec3 u_falls;
// Middle of the rainbow, and the cosine of its radius. Without one it is 1.
uniform vec4 u_bow;
// Smoke around the eye: its colour, and how much of the sky it hides.
uniform vec4 u_smoke;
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
    // A few are large and bright, and most are small.
    float great = fract(h * 531.0);
    great *= great * great;
    return (1.0 - smoothstep(0.0, size * (0.6 + 0.8 * great), length(off)))
        * (0.6 + 0.4 * great) * (0.8 + 0.2 * sin(u_now.y * 1.6 + h * 900.0));
}

// Curtains of light. Each stands on a line that winds along the sky.
vec3 northern_lights(vec3 d) {
    float wide = length(d.xz), up = d.y / wide, t = u_now.y;
    float ahead = smoothstep(0.35, -0.15, d.z / wide);
    // Above them, below them and behind the player is nothing.
    if (ahead == 0.0 || up > 1.6 || up < 0.08) return vec3(0.0);
    // Along the sky, from the left of the neighbour's house to the right of it.
    float along = d.x / wide * 1.4;
    vec3 sum = vec3(0.0);
    for (int i = 0; i < 3; i++) {
        float k = float(i);
        float foot = 0.24 + 0.18 * k + 0.12 * sin(along * (2.3 + 0.7 * k) + k * 2.1 + t * 0.05);
        float high = (up - foot) / (0.40 + 0.10 * k);
        if (high < -0.2 || high > 0.9) continue;
        // Waves of different lengths make broad folds with thin rays in them.
        vec3 at = (along + 0.05 * high) * vec3(6.1, 15.7, 47.0) + t * vec3(0.031, -0.047, 0.11) + k * vec3(1.9, 4.1, 2.7);
        vec3 wave = sin(at + 1.3 * sin(at.yzx * 0.37));
        float folds = smoothstep(-0.7, 1.1, wave.x + 0.45 * wave.y);
        high -= 0.07 * wave.y;
        float fall = max(0.9 - high, 0.0);
        float light = smoothstep(-0.12, 0.05, high) * fall * fall * fall * folds * (0.95 + 0.35 * wave.z);
        sum += light * mix(vec3(0.10, 1.0, 0.52), vec3(0.62, 0.22, 1.0), smoothstep(0.05, 0.55, high)) * (1.0 - 0.22 * k);
    }
    return sum * ahead;
}

vec3 rainbow(vec3 d) {
    // How far outside the bow it is, in widths of the bow.
    float off = (u_bow.w - dot(d, u_bow.xyz)) / (sqrt(1.0 - u_bow.w * u_bow.w) * 0.055);
    if (off > 4.5 || off < -9.0 || d.y <= 0.0) return vec3(0.0);
    vec3 c = vec3(0.10 * smoothstep(0.1, -2.0, off) * smoothstep(-9.0, -2.0, off));
    if (off > -0.8) {
        // The second one is wider, fainter and the other way round.
        bool second = off > 1.5;
        vec3 x = (vec3(second ? 2.3 - off * 0.647 : off) - vec3(0.80, 0.45, 0.12)) * 3.6;
        c += exp(-x * x) * (second ? 0.28 : 1.0);
    }
    return c * smoothstep(0.0, 0.12, d.y);
}

void main() {
    vec3 d = normalize(v_dir);
    vec3 c = background(d);
    vec4 cloud = mix(clouds(u_before, d, u_drift.xy), clouds(u_after, d, u_drift.zw), u_now.x);
    if (u_now.z > 0.0 && d.y > 0.0 && cloud.a < 0.97) {
        c += u_now.z * speck(d * 105.0, 0.955, 0.30) * vec3(0.9, 0.94, 1.0) * smoothstep(0.03, 0.3, d.y);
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
    if (u_moon.w > 0.0 && d.y > 0.05 && cloud.a < 0.97) c += u_moon.w * northern_lights(d);
    float s = dot(d, u_disc_at);
    float px = fwidth(s) * 1.5;
    float round_ = smoothstep(u_disc.w - px, u_disc.w + px, s);
    vec3 disc = u_disc.rgb;
    if (u_moon.x > 0.0 && round_ > 0.0) {
        vec3 right = normalize(cross(vec3(0.0, 1.0, 0.0), u_disc_at));
        vec3 high = cross(u_disc_at, right);
        vec2 p = vec2(dot(d, right), dot(d, high)) / sqrt(1.0 - u_disc.w * u_disc.w);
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
        if (u_moon.z < 1.0) {
            // Lit from where the sun has set. The rest is almost as dark as the sky.
            vec2 sunny = normalize(vec2(dot(u_sun_at, right), dot(u_sun_at, high)));
            float x = dot(p, sunny), y = dot(p, vec2(-sunny.y, sunny.x));
            float edge = (1.0 - 2.0 * u_moon.z) * sqrt(max(1.0 - y * y, 0.0));
            disc = mix(c * 1.12 + 0.01, disc, smoothstep(-0.05, 0.05, x - edge));
        }
    }
    c = mix(c, disc, round_);
    c = c * (1.0 - cloud.a) + cloud.rgb;
    if (u_bow.w < 1.0) c += 0.30 * rainbow(d);
    c = mix(c, u_smoke.rgb, u_smoke.a);
    frag = vec4(grade(c), 1.0);
}
