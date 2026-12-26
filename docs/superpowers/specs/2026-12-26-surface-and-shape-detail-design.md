# Finer textures and real shapes near the player

Status: waiting for Tomasz's approval. Nothing here is built yet.

## What and why

Tomasz wants more detailed textures and a game that looks "more amazing". Asked where it looks least amazing, the answer was: "Texture details. Geometry details." It is the third wish for a richer picture in four days. The earlier rounds added light, sky and air. This one is about the things themselves.

Close views of today's game show why:

- **Surfaces blur up close.** Each of the 16 surfaces is a picture of 256 x 256 dots for up to 4.6 m. One dot is about 18 mm on boards, 5 mm on bricks and 3 mm on wallpaper.
- **Everything is equally clean.** No dirt or wear where one expects it. A material shines the same all over.
- **Shapes are plain.** Shutters and doors are slabs, a door handle is a cube, trees are smooth balls, the lawn is a flat picture, the houses beyond the fence are boxes.
- **Damage looks drawn on.** Cracks are thin straight lines in a honeycomb, and walls break off with smooth, straight edges. In a game about breaking houses the player looks at this all the time.

## Goals

1. Right in front of a wall, the player sees fibres, pores and brush marks, and no blur.
2. Within about 6 m, things have real depth and an outline of their own.
3. A broken wall looks broken: splinters, brick teeth, plaster that has come off.
4. The ten houses look differently old. The garden shed is weathered, the glass villa is spotless.

## Not part of this

- Light, shadows and brightness (`2026-12-26-shadows-design.md`), sky and clouds, weather.
- New furniture, houses, tools, people or animals. They get the finer surfaces by themselves, but no new shapes. Your hands are the one exception, because they are always in the picture.
- Any change of rules, of what blocks people, or of how a house falls.

It has failed, even if it works, when the cartoon look turns into photo realism, when the picture is so busy that a thrown rock is hard to see, when detail visibly pops in, or when a slow PC gets slower or less sharp.

## Ways to build it

| Way | For | Against |
|---|---|---|
| **Detail made in code, with real shapes near the player (chosen by Tomasz)** | Improves textures and shapes. Keeps the style and the small download | Most work. Needs more triangles on faster PCs |
| Ready-made photo textures | Quick, very fine surfaces | Clash with the cartoon. Larger download. Shapes stay plain |
| Depth painted by the shader | No more triangles | Slows each pixel, which is already about 74% of drawing. Outlines stay flat |

## Textures, on every PC

- **Finer pictures.** Each surface becomes 512 x 512. Boards and other wide patterns cover fewer metres. One dot is then at most 5 mm on walls, floors and roofs, and at most 2 mm on wood, cloth and wallpaper. They stay made in code at load, in parts, so nothing is downloaded.
- **New drawings, not only larger ones.** The extra dots hold new things: fibres and end grain in wood, chips and pores in bricks, brush marks and flakes in paint, seams and loose threads in cloth, veins in leaves. A pattern must stay calm from 10 m away.
- **Uneven shine.** Worn wood, chipped paint and dirty glass shine less than what is polished. It is worked out from what the texture holds already, so there is no second texture.
- **Dirt and wear in the right places.** Rain streaks below window sills, moss and splashes at the foot of a wall, soot at the chimney, worn paint at the edges of doors, worn boards where people walk. It is stored in the corners of the models or worked out from height and shade, with a ragged edge from the texture. Each house has one number for its age.
- **Better cracks.** They branch, run along the joints of bricks and across boards, and have a light edge that gives depth. They grow with damage as today, so players can still read how weak a wall is.

The palette, the main colour of each house and the average brightness of each surface stay. The existing test for brightness and seams stays too.

## Closest detail, only on PCs that keep up

- A second look into the same textures at a finer scale replaces the plain grain that is there now. Within about 2 m it gives each material its own fine fibres or pores.

## Real shapes near the player, only on PCs that keep up

| Where | What |
|---|---|
| Lawn | Blades of grass that stand up, about 5 to 9 cm, and bend in the wind. None on paths, in houses, in holes or under rubble |
| Trees, hedges, bushes | Clumps of leaves that stand out from the ball, so the outline is leafy |
| Windows and shutters | Frames with a profile, a sill with thickness, shutters with slats and hinges |
| Doors | Panels, hinges, a round handle with a plate, a worn step |
| Roof and walls | Edges of single tiles or shingles along the eaves, gutters with a downpipe where the house suits them, bricks and board ends that stick out a little at the corners |
| Broken edges | Splinters on wood, teeth of single bricks, laths and torn paper on inner walls |
| Your hands | Rounder fingers, creases, nails |
| Houses beyond the fence | Window frames, a door, a gutter and tiles. These are far away, so they are a few hundred triangles more for each and every PC gets them |

- Shapes grow or fade in between about 8 and 6 m, so that nothing pops.
- Everything on a house is fixed to the nearest piece and falls with it, as today. It is decoration: it blocks nobody and changes no rule.
- Grass stays low enough that rocks, tools and people's feet remain visible. The red ring where something will land colours the blades as well.
- Broken edges appear only where a neighbouring piece is gone.
- The player's own house and the neighbour's house get the same treatment, and so do rooms: their doors, windows and broken edges.

## How it switches

There is no setting. `AutoResolution::extras` already takes the rich part away before the picture gets less sharp. The new shapes and the closest detail belong to that part. Without them a PC draws today's models with the finer textures.

## Limits

No limit in `tests/web/budgets.json` changes. Against `main` at the start of this work, with the new shadows if they are in by then:

| What | At most |
|---|---|
| Triangles without the new shapes | 150,000, as today |
| Triangles with the new shapes | 250,000. Tomasz agreed to this on 2026-12-26 |
| Draw calls | 4 more, and never above 100 |
| One picture at the plain level, software drawing, the five views of `docs/graphics-quality.md` | 5% more on average |
| The rich level | 15% more on average |
| Getting a fight ready | 200 ms more |
| The game's own work in a frame | 0.3 ms more |
| Download | 100 KB more |
| Graphics memory for the surfaces | 22 MB, today 6 MB |

Making all surfaces took 50 ms at today's size and 180 ms at 512 x 512 on the cloud PC, as a native program. At 1024 x 1024 it took 733 ms and would need 89 MB, so that size is out. If a limit does not hold, the detail gets simpler, not the limit higher.

All of this is software drawing. It says nothing about a real graphics card. So the first part goes to Tomasz as a page with an FPS counter and a switch between old and new, before the rest is built.

## Skills

| Skill | For | State |
|---|---|---|
| [procedural-texture-generation](https://github.com/cbevss/claude-procedural-texture-generation), MIT, no stars, released on 2026-12-23 | Textures that tile, relief from height, uneven shine, checks for seams | Its overview was read. Its scripts are Python, so only the method comes in |
| [environment-art](https://skills.sh/omer-metin/skills-for-antigravity/environment-art), Apache 2.0, about 295 stars | Where detail helps and where it is noise, reading a scene at a glance, reuse of parts | Its overview was read |

Both are read in full before they are copied, as `.claude/third-party/README.md` asks. One that turns out thin stays out, and the README says why. [shader-skills](https://github.com/gokayfem/shader-skills) has far more stars (about 1,560), but it draws whole scenes in a shader, and `shader-dev` in the repository covers what we need from it. The role `graphics-quality` loads the texture skill and `graphics` the other one.

## Order of work

1. Read and add the skills.
2. **First part: one pair of houses.** The brick cottage and the garden shed with all the new surfaces, cracks, grass, leaves, windows, doors and broken edges.
3. Tomasz gets the page with the FPS counter, and pictures before and after. Nothing goes further until Tomasz likes it and says what FPS it shows.
4. The other eight houses, rooms, hands and the houses beyond the fence.
5. Look at all ten houses by day, at sunset, at night, in rooms and in ruins. Measure. Update `ART_DIRECTION.md` and `docs/graphics-quality.md`.

The shadow work changes the light part of the same shader. This work changes only the part above it, which works out colour, relief and shine. Whoever is second merges the other one first.

## Left to the builder

How grass and leaves are placed and drawn, how shapes find broken edges, the exact sizes and distances, how the age of a house is stored, and which gutters and tiles suit which house.
