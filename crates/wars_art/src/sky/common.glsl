// What the painted clouds and the sky behind them share.
// Colours without clouds: overhead, in the middle, low and away from the sun, low and towards it.
uniform mat4 u_tints;
// Light around the sun or moon, and how tight it is.
uniform vec4 u_glow;
// Where the sun or moon is drawn.
uniform vec3 u_sun_at;

//PLACE
// The way back.
vec3 direction(vec2 at) {
    vec2 p = at * 2.0 - 1.0;
    float far = dot(p, p);
    return normalize(vec3(2.0 * p.x, max(1.0 - far, 0.0), 2.0 * p.y));
}

vec3 background(vec3 d) {
    float up = max(d.y, 0.0);
    float side = 0.5 + 0.5 * dot(normalize(d.xz + 1e-5), normalize(u_sun_at.xz + 1e-5));
    vec3 low = mix(u_tints[2].rgb, u_tints[3].rgb, side * side);
    vec3 c = mix(low, u_tints[1].rgb, smoothstep(0.0, u_tints[1].w, up));
    c = mix(c, u_tints[0].rgb, smoothstep(u_tints[0].w, 0.85, up));
    float s = max(dot(d, u_sun_at), 0.0);
    return c + u_glow.rgb * (0.35 * pow(s, 5.0) + 0.65 * pow(s, u_glow.w));
}
