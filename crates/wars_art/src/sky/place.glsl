// The place of a direction in the picture of the sky: straight up is in the middle and the horizon
// is the circle around it. Low down, where clouds look small, it has twice as many texels. What
// looks down mirrors the sky.
vec2 place(vec3 d) { return 0.5 + 0.5 * d.xz / (1.0 + abs(d.y)); }
