# Graphics quality and its cost

What makes the picture richer, what each part costs, and how to measure a new one. How the parts look and where they are: [Light and air](../crates/wars_art/ART_DIRECTION.md#light-and-air).

## Three levels

| Level | Who gets it | What it holds |
|---|---|---|
| Plain | Every PC | Everything in the one solid shader and the sky: colour, haze, traced daylight, contact shade, clouds, stars, wind, reflections |
| Rich | PCs that keep up | Plain, and god rays, window shafts, glow, a darker rim, dark corners, soft shadow edges, fine grain and sharper floors at a slant |
| Shapes | PCs with time to spare | Rich, and small shapes near the player: standing grass, loose leaves, parts of windows, doors and roofs, torn edges |

`AutoResolution` starts at shapes. When frames take too long, its first step leaves out the small shapes and its second the rich part. Both keep the full resolution. Only later steps make the picture less sharp. Shapes that were too much twice are not tried again before the next fight. There is no setting for it.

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

The triangles are from 9 places in 16 directions each, with the brick cottage and the garden shed. The clouds are part of the sky, so their models are gone.

## Traced daylight and shadows

Added on 2026-12-26. The numbers of the table above are older, so compare only within this one. Milliseconds for one picture, measured the same way, the middle of 3 rounds.

| View | Plain before | Plain | Rich before | Rich |
|---|---|---|---|---|
| Both houses from above | 192 | 210 | 244 | 301 |
| Street, from the garden | 160 | 176 | 203 | 248 |
| Room upstairs | 230 | 258 | 283 | 354 |
| Room | 268 | 302 | 328 | 416 |
| House, close | 223 | 246 | 275 | 344 |

That is 11% more at the plain level and 25% at the rich one. The corners add 2 draw calls.

| Work of the processor | Before | After |
|---|---|---|
| Getting a fight ready | 251 ms | 492 ms |
| A frame while a house falls, middle | 0.5 ms | 1.1 ms |
| A frame while both fall, 95% of frames | 4.0 ms | 4.9 ms |

New light starts to fade in about 2 seconds after a wall breaks, and about 3.5 seconds at the plain level, which gets half of the time for it. The work follows the time and not the number of frames, so a slow PC does not get its light later still.

- **Rays go through a grid of 25 cm cells** and stop after 10 m. Only the way to the sun has no limit.
- **Only the house that broke is traced again**, with 2.5 m around it.
- **The outermost blocks of the picture stay open**, so the shader needs no test for the edge of the plot.
- **Hands use the front tenth of the depth** instead of a cleared one, or the corners would lose the world behind them.

## Surfaces and small shapes

Added on 2026-12-26. Surfaces are at every level: 512 texels where there were 256, uneven shine, dirt, streaks and new cracks.

Compared with the version before it, measured as above:

| | Change |
|---|---|
| Drawing at the plain level | 4% more in the garden, 3% more in a room |
| Drawing at the rich level | 2 to 6% more |
| Shapes instead of rich | 15% more |
| Draw calls | 2 to 4 more |
| A first fight that starts at once | 150 to 180 ms later |
| Memory for the surfaces | about 22 MB instead of 6 |

| Most with shapes, 5 places in 12 directions | Triangles | Draw calls | Limit |
|---|---|---|---|
| Both houses whole | 189,749 | 61 | 250,000 |
| Both houses fallen | 223,626 | 69 | 250,000 |

These are the four houses with the most triangles, each beside the brick cottage: another brick cottage, the villa, the town house and the mansion. Without shapes it was at most 145,642, and the limit is 150,000.

- **A house gets small shapes only if its `Home` has an `age`**, which also says how dirty it is. All ten have one.
- **Grass and leaves stand in rings around the player** and fade in before they are close (`sward.rs`, `foliage.rs`).
- **Parts of a house belong to zones** (`fine.rs`). Zones next to each other share a draw call.
- **The small shapes of a house are made after the fight has begun** (`small.rs`), a little in each frame, and only at the top level. Before the start they took over 100 ms.
- **A house that has come down loses its small shapes.** They begin to shrink away when three quarters of it still stand, and are gone at half. Rubble with all of them had up to 298,586 triangles.
- **Streaks on a wall cost no texture read of their own.** They use the stains, drawn out in height. A read of their own cost 2.5% of the whole picture.
- **Houses beyond the fence have no backs**, and their tall thin parts no ends.

## Skies

Added on 2026-12-26. Milliseconds for one picture against the flat clouds before, measured the same way with the grand mansion, whose sky has the most in it.

| View | Plain before | Plain | Rich before | Rich |
|---|---|---|---|---|
| Both houses from above | 195 | 198 | 300 | 293 |
| Street, from the garden | 160 | 163 | 236 | 238 |
| Where a fight starts | 161 | 168 | 226 | 237 |
| Room | 301 | 301 | 415 | 446 |
| Mostly sky | 116 | 123 | 183 | 191 |

The northern lights of the glass villa cost most: 9% more in a view of mostly sky, and 2% more in the street. Loading takes as long as before. The pictures of the clouds need about 20 MB of the graphics card, and painting them is one more draw call.

- **Clouds are painted into a picture, one small tile in each frame.** The first rough picture is there with the first frame, and a sharp one after some ten seconds. Then each picture takes about 40 seconds, and the two finished ones fade into each other.
- **Less time means smaller tiles**, never a coarser picture. At the plain level a tile costs 2 to 4 ms in software. The wind blows more slowly then, because a cloud that drifts too far from where it was painted loses its shape.
- **The picture is a disc**, so that the sky shader finds a place in it with one division. A wide strip needed trigonometry and cost up to 10%.
- **One grid of stars** with large and small ones, instead of two grids. It saved half of their 12 ms.
- **The northern lights are made of sine waves.** Reading 3D noise for them cost three times as much.

## Storms

The sky and the light never change during a fight. `Frame::storms` adds what somebody ordered by phone, over one house. It shows at both levels.

| Storm | How to tell it | Model | What moves below it |
|---|---|---|---|
| Tornado | rings that open up to a flat cloud | 1,368 triangles | 70 streaks of wind |
| Thundercloud | high, nearly black, with a bolt | 1,293 | 110 streaks of rain |
| Hail cloud | pale and icy, with icicles | 1,248 | 240 grains that jump on the lawn |
| Cyclone | a flat spiral with a hole | 1,104 | 210 streaks of wind, none in the calm middle |

| Part | Where | Cost |
|---|---|---|
| Clouds, bolt and tornado | `wars_art/src/tools/storm.rs`, `cyclone.rs` | 1 draw call for each storm |
| Rain, ice and wind | `wars_art/src/weather.rs`, all from the number of the drop and the time | 1 triangle for each drop, 1 draw call for all storms |
| No rain in a room with a roof | `roof` in the same shader, up to 8 boxes for each vertex | none that shows |
| Shadow on the house below | `shade` in `wars_render/src/weather.rs` | up to 352 triangles in 1 draw call into the shadow map for each storm |

- The shadow falls straight down, whatever the sun does. With the sun of most houses the true one would miss the house by far. The hole of a cyclone leaves a spot of sun, so one sees where it is calm.
- A test in `wars_render/src/weather.rs` keeps any two storms below 3,000 triangles.

## What kept it cheap

- **Cracks come from a texture** (`Cracks` in `texture.rs`, made at load). Computing them for each pixel cost much more.
- **The shade on the lawn is baked at load** (`yard.rs`) and read only on flat ground.
- **Distance is kept in the alpha of the picture** for rays and rim. It is too coarse for the dark corners, which read a copy of the real depth.
- **Rays and glow are drawn at a quarter of the width and height** and blurred there.
- **Grain and sharper floors belong to rich.** They read the detail texture more often.

## Measure a change

1. Build the viewer before and after the change with `cargo xtask web wars_art_viewer`, and keep both folders.
2. Open both in one Chromium. Set `window.PAUSED = true` before the page loads, so that only your calls draw.
3. Call `viewer.clouds(40)` and draw 420 small frames, so that the sharp clouds are ready. Then set `viewer.clouds(0.8)` for the plain level or `viewer.clouds(1)` for the rich one, as in the game.
4. Pick a view with `viewer.show("garden")` and `viewer.look(x, y, z, yaw, pitch, back)`, and the level with `viewer.rich(true)` or `viewer.rich(false)`. `viewer.fine(true)` adds the small shapes.
5. Draw with `viewer.frame(0.02, 1280, 720)`, then call `gl.readPixels` for one pixel. Without that the clock stops before the picture is ready.
6. Take turns between the versions for at least four rounds. Other programs on the machine change the result more than most effects do.
7. Read triangles and draw calls from `viewer.stats()`. For the worst case use `viewer.houses(3, 6)` and `viewer.act("both")`. Your house comes first and is always 3, the brick cottage, in the game. Houses count from 1.
8. Use `viewer.storm(false, "hail", 14)` for a hail cloud over the neighbour's house 14 seconds after the call. The other kinds are "tornado", "thunder" and "cyclone", and `true` takes your house. An age of -1 ends it.
9. Look at both pictures at full size, by day, at sunset, at night, in a room and with a broken house.
