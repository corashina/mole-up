const float TURN = 6.2831853;

// The place of a direction in the picture of the sky. Rows are closer together low down,
// where clouds look flat.
vec2 place(vec3 d) {
    float up = asin(clamp(d.y, 0.0, 1.0)) / (TURN * 0.25);
    return vec2(atan(d.x, -d.z) / TURN + 0.5, pow(up, 0.8));
}
