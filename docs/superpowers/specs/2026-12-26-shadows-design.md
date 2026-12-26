# Traced light and deeper shadows

Status: approved by Tomasz on 2026-12-26 and built. Tomasz tries it before the merge. What it costs is in `docs/graphics-quality.md`. The shadow map stays at 1024. Trial code and pictures are in the shared project files, folder `shadows`.

## What and why

Tomasz finds the game "very bright" and wants better and more shadows, with ray tracing or baked light, at little cost in speed.

It looks bright because nothing is ever really dark:

- A place in the shadow still gets 12% of the sun.
- The light that the sunny lawn throws back also reaches places in the shadow.
- Light from the sky passes through walls, so a room without windows is as bright as one with three.
- Haze lies over everything from 9 m on, and the lawn is a very light yellow-green.

## Decided with Tomasz

The look "traced light, sunny", picked on 2026-12-26 from three trials: rooms darken away from windows, shade is clearly darker, and the garden stays cheerful.

## Ways to build it

| Way | For | Against |
|---|---|---|
| **Follow rays on the processor and keep the result in a small 3D picture (chosen)** | Daylight falls through windows and holes, and follows the house as it breaks. One read for each pixel | Knows nothing smaller than half a metre |
| Follow rays for each pixel in every frame | Sharpest | Far too slow without a strong graphics card |
| Bake light into the houses beforehand | Cheapest | Wrong as soon as a wall falls, and in this game walls fall all the time |
| Only change the numbers of today's light | Almost free | Rooms and corners stay flat. Tomasz saw it and picked another one |

## How it works

**Traced light, on every PC.** Both houses and the garden go into a grid of 25 cm cells. From each half metre, 48 rays go out in all directions. A ray that reaches the sky brings sky light. A ray that ends on something sunny brings a little of its colour. Glass lets rays through. The result is a 3D picture of about 270 KB, which the solid shader reads once for each pixel.

**When something breaks.** Only the damaged house and the space around it are traced again, a little in each frame, and the new light fades in. Nothing jumps. The order and number of rays are fixed, so a fight that is repeated looks the same.

**Shadows of the sun.** No sun in the shadow, and softer edges the farther a thing is from its shadow. A small shift along the surface keeps shadows free of stripes and lets them start right at the foot of a thing.

**Corners close to the eye, only at the rich level.** A pass at half the width and height darkens the places where things meet: books on a shelf, a table on the floor. It needs real depth, which the finishing pass gets from the picture it already draws. It goes first when a PC is slow.

**Brightness.** Less light from sky and ground, thinner haze that starts later, and a darker lawn that is less yellow. These are a few numbers in one place that count for all ten houses. The sun of each house keeps its direction and colour.

**Never too dark to play.** Every place keeps a small share of light. People, thrown things and the red rings on the ground stay easy to see, at night too.

## Limits

No limit in `tests/web/budgets.json` changes. Against `main` before this work:

| What | At most |
|---|---|
| One picture at the plain level, software drawing, five views of `docs/graphics-quality.md` | 15% more on average |
| The rich level on top of that | another 15% |
| Tracing while a house breaks | 1 ms in a frame, and done within 3 seconds |
| Getting a fight ready | 300 ms more |
| Draw calls | 2 more, only at the rich level |

The trial took 20 to 25% more at the plain level and another 28 to 37% for the corners. The plain level gets there with fewer reads of the shadow map, and with today's four when a PC is slow. The corners get there at half size. If a limit does not hold, the effect gets simpler, not the limit higher. All of this is software drawing. The real speed shows only on Tomasz's PC, so he gets a page with an FPS counter and a switch between the old and the new light before the merge.

## Not part of this

- Sky, clouds and weather: the threads for skies and weather own them. Ten new skies are coming with light of their own. They set the colour of the light, this work sets how it falls. The new skies get a last tuning after both are in.
- Textures and surface detail: the thread about visual quality owns them.
- Shadows of single lamps, and shadows of clouds that move over the lawn. Both can come later.

It has failed, even if it works, when the game looks gloomy, when a thrown rock is hard to see, when light shines through a closed wall, or when a slow PC gets a less sharp picture because of it.

## The skill

[real-time-lighting](https://github.com/jamescalam/skill-real-time-lighting) by James Calam, MIT licence, read in full. It teaches what this work needs: shadows without stripes, finding light that leaks through walls, baked light, brightness and cost. It is new and has no stars yet. The popular `lighting` skill of blender-skills turned out to be one page about lamps in Blender, so it stays out. We leave out its example page and its link to a website, and note both in `.claude/third-party/README.md`. The role `graphics-quality` loads it, next to `shader-dev`.

## Order of work

1. Add the skill.
2. The grid and the rays as plain Rust in `wars_art`, with tests: a closed room gets no light from the sky, a room with a window does, and a room gets light once its wall is gone.
3. Join it to the renderer, spread over frames. Then sun shadows and brightness.
4. The corners at the rich level.
5. Look at all ten houses by day and night, in rooms, and in ruins. Measure.
6. The page with the FPS counter for Tomasz. Then the merge, and `ART_DIRECTION.md` and `docs/graphics-quality.md`.

## Left to the builder

The size of the shadow map (1024 today, 2048 in the trial), the exact numbers for brightness, how the grid is stored, and how the rays are spread over frames.
