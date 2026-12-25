# Graphics quality and its cost

What makes the picture richer, what each part costs, and how to measure a new one. How the parts look and where they are: [Light and air](../crates/wars_art/ART_DIRECTION.md#light-and-air).

## Two levels

| Level | Who gets it | What it holds |
|---|---|---|
| Plain | Every PC | Everything in the one solid shader and the sky: colour, haze, bounce light, contact shade, clouds, stars, wind, reflections |
| Rich | PCs that keep up | Plain, and god rays, window shafts, glow, a darker rim, fine grain and sharper floors at a slant |

`AutoResolution` starts at rich. When frames take too long, its first step leaves out the rich part and keeps the full resolution. Only later steps make the picture less sharp. There is no setting for it.

## Cost

Milliseconds for one picture of 1280 x 720, drawn by the processor in Chromium (SwiftShader) on 2026-12-24. **These numbers only compare versions. They say nothing about the frame rate on a real graphics card**, which has not been measured yet.

| View | Before | Plain | Rich |
|---|---|---|---|
| Both houses from above | 216 | 243 | 306 |
| Street, from the garden | 195 | 202 | 263 |
| Room | 293 | 318 | 398 |
| Towards the sun | 201 | 212 | 273 |
| Cracked house, close | 312 | 314 | 360 |

| | Before | Rich | Limit |
|---|---|---|---|
| Most triangles, both houses whole | 95,885 | 95,165 | 150,000 |
| Most triangles, both houses fallen | 128,299 | 127,579 | 150,000 |
| Draw calls, both houses fallen | 67 | 71 | 100 |

The triangles are from 9 places in 16 directions each, with the brick cottage and the garden shed. Clouds are painted on the sky now, so their models are gone.

## Weather

`Frame::air` changes the light, and `Frame::storms` adds what somebody ordered by phone. All of it shows at both levels. Air without weather gives the same picture as before, to the pixel.

| Effect | Where | Cost |
|---|---|---|
| Overcast sky, softer sun, closer fog, a soft flash | `look` in `wars_render/src/weather.rs`, a few numbers for each picture | none |
| Clouds that close the sky, fog in the sky | `shader.rs`, sky | none |
| Wet ground and roofs, puddles that show the sky | `shader.rs`, solid | one texture read for each pixel of wet lawn |
| Snow on what faces up | `shader.rs`, solid | none |
| No rain, wet or snow in a room with a roof | `roof` in `wars_art/src/weather.rs`, up to 8 boxes for each vertex, only when it is wet or white | none that shows |
| Leaves bend in the wind | `shader.rs`, vertices | none |
| Rain, snow and rings on the lawn | `wars_art/src/weather.rs`, all from the number of the drop and the time | up to 380 triangles, 1 draw call |
| Thicker rain under a storm | the same draw call | 110 triangles for each storm |
| Cloud, bolt and tornado | `wars_art/src/tools/storm.rs`, no shadow | 1,190 triangles and 1 draw call for each storm |

With rain and a storm on each side that is 2,980 triangles and 3 draw calls. A test in `wars_render/src/weather.rs` keeps it below 3,000.

Milliseconds for one picture of 1280 x 720 at the plain level, measured with software drawing like the table above on 2026-12-24, the middle of 7 rounds. Rounds differ by up to 40 ms, so most of these differences mean nothing.

| View | No weather | Rain | Snow | Fog | Rain and two storms |
|---|---|---|---|---|---|
| Street, from the garden | 201 | 213 | 194 | 226 | 212 |
| Both houses from above | 237 | 253 | | | 268 |

A warning on the ground shows through fog, and fog hides what flies less than it hides the houses.

## What kept it cheap

- **Clouds and cracks come from one texture** (`Sheet` in `texture.rs`, made at load). Computing them for each pixel cost much more.
- **The shade on the lawn is baked at load** (`yard.rs`) and read only on flat ground.
- **Distance is kept in the alpha of the picture.** So the finishing pass needs no second depth picture.
- **Rays and glow are drawn at a quarter of the width and height** and blurred there.
- **Grain and sharper floors belong to rich.** They read the detail texture more often.

## Measure a change

1. Build the viewer before and after the change with `cargo xtask web wars_art_viewer`, and keep both folders.
2. Open both in one Chromium. Set `window.PAUSED = true` before the page loads, so that only your calls draw.
3. Pick a view with `viewer.show("garden")` and `viewer.look(x, y, z, yaw, pitch, back)`, and the level with `viewer.rich(true)` or `viewer.rich(false)`.
4. Draw with `viewer.frame(0.02, 1280, 720)`, then call `gl.readPixels` for one pixel. Without that the clock stops before the picture is ready.
5. Take turns between the versions for at least four rounds. Other programs on the machine change the result more than most effects do.
6. Read triangles and draw calls from `viewer.stats()`. For the worst case use `viewer.houses(2, 0)` and `viewer.act("both")`.
7. For weather use `viewer.weather("rain")` with a name from `Weather::id`, and `viewer.storm(false, 18)` for a storm over the neighbour's house 18 seconds after the call. `viewer.storm(false, -1)` ends it.
8. Look at both pictures at full size, by day, at sunset, at night, in a room and with a broken house.
