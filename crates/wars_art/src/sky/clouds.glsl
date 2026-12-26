#version 300 es
precision highp float;
precision highp sampler3D;
//COMMON
// Paints clouds into a part of the picture of the sky. All lengths are in kilometres.
// Billows in red, soft heaps in green.
uniform sampler3D u_noise;
// One over the size of the picture, and how far the wind has carried the clouds.
uniform vec4 u_frame;
// How far their shape has changed.
uniform vec4 u_grown;
// Colour of the light on the clouds, and how much shines through their edges.
uniform vec4 u_light;
// Where that light comes from. At sunset that is below the horizon, so that the bellies glow.
uniform vec3 u_from;
// Light from the sky on their tops, and on their bellies.
uniform vec4 u_top;
uniform vec4 u_belly;
// Height of the flat bellies, thickness of the layer, how much of the sky it covers, size of a heap.
uniform vec4 u_deck;
// Depth of large and small billows, density, and distance after which they fade into the haze.
uniform vec4 u_form;
// Single large heaps: middle (x and z), radius, height. The height is in layers. Below 0 it is a
// gap in the clouds.
uniform mat4 u_heaps;
// Rows of clouds: waves in a kilometre along x and z, how strong they are, and how much they bend.
uniform vec4 u_rows;
// The flat top of a thunderhead: middle (x and z), radius and height.
uniform vec4 u_anvil;
// A curtain of rain: middle (x and z), radius, and how much it hides.
uniform vec4 u_rain;
// Sunbeams between the clouds: their colour.
uniform vec4 u_beams;
// A thin layer high up: how much, height, length of its streaks, and their turn.
uniform vec4 u_veil;
out vec4 frag;

// The earth is small here, so that clouds sink behind the horizon.
const float EARTH = 700.0;
const int STEPS = 128;

// Distance to a height above the ground.
float reach(vec3 d, float height) {
    float b = EARTH * d.y;
    return -b + sqrt(b * b + 2.0 * EARTH * height + height * height);
}

float noise(vec3 p, float size, float level) { return textureLod(u_noise, p / size, level).r; }

// How high clouds reach here, in layers. Below 0 there are none.
float heaps(vec2 at) {
    float wide = textureLod(u_noise, vec3(at / (u_deck.w * 4.0), 0.37), 0.0).g;
    float near = textureLod(u_noise, vec3(at / (u_deck.w * 1.5), 0.81), 0.0).g;
    float top = ((0.62 * wide + 0.38 * near) - 1.0 + u_deck.z) * 3.2;
    if (u_rows.z > 0.0) top += u_rows.z * cos((dot(at, u_rows.xy) + (wide - 0.5) * u_rows.w) * 6.2831853);
    for (int i = 0; i < 4; i++) {
        vec4 heap = u_heaps[i];
        float off = length(at - heap.xy) / heap.z;
        float own = heap.w * (1.0 - off * off) + (near - 0.5) * 0.7 * heap.w * min(off, 1.0);
        if (heap.w > 0.0) top = max(top, own);
        else if (off < 1.0) top += heap.w * (1.0 - off * off);
    }
    return top;
}

// How deep a point is in a cloud, in layers. Below 0 it is outside.
float inside(vec3 p, float height, float t, bool fine) {
    float up = (height - u_deck.x) / u_deck.y;
    float top = heaps(p.xz + u_frame.zw);
    vec3 q = vec3(p.x + u_frame.z, height - u_grown.x, p.z + u_frame.w);
    float sag = 0.22 * (textureLod(u_noise, vec3(q.xz / u_deck.w, 0.5), 0.0).r - 0.55);
    float deep = min(top - up, 3.0 * (up + sag) + 0.04);
    float calm = 1.0;
    if (u_anvil.z > 0.0) {
        // Air that rose as far as it can spreads out there: flat on top, thinner towards the edge.
        // The wind has drawn it out to both sides, as seen from here.
        vec2 away = normalize(u_anvil.xy), at = p.xz + u_frame.zw - u_anvil.xy;
        float off = length(vec2(dot(at, away) * 2.4, dot(at, vec2(-away.y, away.x)))) / u_anvil.z;
        float slab = min(u_anvil.w - height, height - u_anvil.w + 5.5 * (1.0 - off)) / u_deck.y;
        if (slab > deep) calm = 0.85;
        deep = max(deep, slab);
    }
    if (deep < -0.75 * u_form.x) return deep + 0.4 * u_form.x;
    float round_ = min(0.25 + up * 2.2, 1.0) * calm;
    deep += u_form.x * round_ * (noise(q, u_deck.w * 1.9, 0.0) - 0.62) * 1.6;
    if (fine) {
        float level = log2(1.0 + t * 0.10);
        deep += u_form.y * round_ * (noise(q + 3.1, u_deck.w * 0.55, level) - 0.6) * 1.5;
        deep += u_form.y * 0.4 * (noise(q, u_deck.w * 0.17, level + 1.0) - 0.6);
    }
    return deep;
}

float thick(float deep) { return smoothstep(0.0, 0.10, deep); }

float lobe(float c, float g) { return (1.0 - g * g) / pow(1.0 + g * g - 2.0 * g * c, 1.5); }

void main() {
    vec3 d = direction(gl_FragCoord.xy * u_frame.xy);
    vec3 behind = background(d);
    float facing = dot(d, u_sun_at);
    vec3 c = vec3(0.0);
    float left = 1.0;

    float from = reach(d, u_deck.x), to = reach(d, u_deck.x + u_deck.y * max(1.0, max(max(u_heaps[0].w, u_heaps[1].w), max(u_heaps[2].w, u_heaps[3].w))));
    if (u_anvil.z > 0.0) to = max(to, reach(d, u_anvil.w + 1.5));
    to = min(to, from + 60.0);
    float start = fract(52.9829 * fract(dot(gl_FragCoord.xy, vec2(0.06711, 0.00584))));
    float t = from, first = 0.0;
    float grain = u_deck.y * 0.03 + from * 0.002;
    float before = 0.0, step_ = 0.0;
    for (int i = 0; i < STEPS && t < to && left > 0.015; i++) {
        vec3 p = d * t;
        float height = p.y + dot(p.xz, p.xz) / (2.0 * EARTH);
        float deep = inside(p, height, t, true);
        if (deep <= 0.0) {
            before = deep;
            step_ = max(-deep * u_deck.y * 0.36, grain);
            t += step_;
            continue;
        }
        if (before < 0.0) {
            // Back to where the cloud begins, or its edge shows the steps.
            t -= step_ * deep / (deep - before);
            before = 0.0;
            deep = 0.0;
            p = d * t;
            height = p.y + dot(p.xz, p.xz) / (2.0 * EARTH);
        }
        if (first == 0.0) first = t;
        float much = thick(deep);
        float stride = grain * (0.9 + 0.2 * start) * 1.3;
        // How much cloud there is towards the sun.
        float shade = 0.0, off = u_deck.y * 0.05;
        for (int k = 0; k < 4; k++) {
            vec3 q = p + u_from * off;
            float high = q.y + dot(q.xz, q.xz) / (2.0 * EARTH);
            shade += thick(inside(q, high, t, k < 2)) * off;
            off *= 2.2;
        }
        shade *= u_form.z;
        // Light that has turned several times inside gets deeper each time.
        float light = 0.0, a = 1.0, b = 1.0, g = 1.0;
        for (int k = 0; k < 4; k++) {
            float turned = mix(lobe(facing, 0.62 * g), lobe(facing, -0.22 * g), 0.42) + 0.03 * u_light.w * lobe(facing, 0.86 * g);
            light += a * exp(-shade * b) * (0.55 + 0.45 * turned);
            a *= 0.52; b *= 0.36; g *= 0.55;
        }
        light /= 2.05;
        float up = clamp((height - u_deck.x) / u_deck.y, 0.0, 1.0);
        // Folds between billows are darker.
        float open = 0.55 + 0.45 * smoothstep(0.35, 0.02, deep);
        vec3 body = u_light.rgb * light + mix(u_belly.rgb, u_top.rgb, smoothstep(0.0, 0.75, up)) * open;
        float gone = 1.0 - exp(-much * u_form.z * stride);
        c += left * gone * body;
        left *= 1.0 - gone;
        t += stride;
    }
    float cover = 1.0 - left;
    // Far away they melt into the haze.
    float haze = 1.0 - exp(-max(first - 4.0, 0.0) / u_form.w);
    c = mix(c, behind * cover, haze);

    if (u_rain.w > 0.0) {
        // Rain falls from the belly of a cloud, in slanted streaks.
        float wide = length(d.xz), far = length(u_rain.xy);
        vec2 to_rain = u_rain.xy / far;
        float off = dot(d.xz / wide, vec2(-to_rain.y, to_rain.x)) * far;
        float high = d.y / wide * far;
        float slant = off + high * 0.45;
        float streaks = textureLod(u_noise, vec3(slant * 0.23, high * 0.05, 0.4), 0.0).g * 0.6
            + textureLod(u_noise, vec3(slant * 0.9, high * 0.08, 0.8), 0.0).g * 0.4;
        float much = u_rain.w * (1.0 - smoothstep(0.35, 1.0, abs(slant) / u_rain.z))
            * (1.0 - smoothstep(u_deck.x * 0.9, u_deck.x * 1.5, high)) * smoothstep(0.15, 0.75, streaks + 0.12);
        much *= step(0.0, dot(d.xz, to_rain));
        c += left * much * mix(u_belly.rgb * 0.8, behind, 0.25);
        left *= 1.0 - much;
    }

    if (u_veil.x > 0.0) {
        float far = reach(d, u_veil.y);
        vec2 p = d.xz * far + u_frame.zw * 1.5;
        float s = sin(u_veil.w), k = cos(u_veil.w);
        p = mat2(k, s, -s, k) * p;
        float bend = textureLod(u_noise, vec3(p / 60.0, 0.2), 0.0).g - 0.5;
        p.y += bend * 9.0;
        vec2 q = p / vec2(u_veil.z, 7.0);
        float wide = textureLod(u_noise, vec3(q * 0.35, 0.55), 0.0).g;
        float hair = textureLod(u_noise, vec3(q, 0.1), 0.0).g * 0.6 + textureLod(u_noise, vec3(q * 2.9, 0.7), 0.0).g * 0.4;
        float much = smoothstep(0.42, 0.72, wide) * smoothstep(0.35, 0.75, hair) * u_veil.x;
        much *= smoothstep(0.03, 0.22, d.y);
        vec3 body = u_light.rgb * (0.42 + 0.10 * min(lobe(facing, 0.7), 6.0)) + u_top.rgb * 0.7;
        c += left * much * body;
        left *= 1.0 - much;
    }
    if (dot(u_beams.rgb, vec3(1.0)) > 0.0 && facing > 0.0) {
        vec3 right = normalize(cross(vec3(0.0, 1.0, 0.0), u_sun_at));
        vec2 off = vec2(dot(d, right), dot(d, cross(u_sun_at, right)));
        float far = length(off);
        vec2 way = off / max(far, 1e-4);
        float gaps = textureLod(u_noise, vec3(way * 0.42, 0.15), 0.0).g * 0.6 + textureLod(u_noise, vec3(way * 1.05, 0.65), 0.0).g * 0.4;
        float beam = smoothstep(0.44, 0.62, gaps) * exp(-far * 1.6) * smoothstep(0.05, 0.22, far);
        c += u_beams.rgb * beam * (0.55 - 0.45 * way.y);
    }
    left = mix(1.0, left, smoothstep(0.0, 0.03, d.y));
    c *= smoothstep(0.0, 0.03, d.y);
    // Half as bright, so that bright edges fit, and a root, so that dark shades do too.
    frag = vec4(sqrt(min(c * 0.5, 1.0)), 1.0 - left);
}
