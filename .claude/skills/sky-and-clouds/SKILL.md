---
name: sky-and-clouds
description: "Skies and volumetric clouds that read as big sculpted bodies: a painted sky picture, light that spreads inside clouds, silver edges, high thin layers, sunset and night skies, god rays. Use when building or changing a sky, clouds, sunset, moon or stars. Not for the math of one effect (`shader-dev`) or frame-rate problems (`performance-optimization`)."
---

# Sky and clouds

The chapter [sky-clouds-atmosphere.md](references/sky-clouds-atmosphere.md) comes unchanged from the [Three.js Cinematic Skill](https://github.com/michaelheina/threejs-cinematic-skill-for-agents) by Michael Heina (MIT, see `LICENSE`). The other chapters of that skill are about film scenes in JavaScript and are left out.

## How to use it here

The chapter is written for trailers in Three.js on a PC with a good graphics card. Take its method and its numbers, not its code structure.

- Paint clouds into a picture of the sky, a small part in each frame. Never walk through clouds for each pixel of each frame.
- Leave out what it says about trailer time, shots, cuts, jets, temporal accumulation and offline rendering.
- Its noise volumes of 128³ are too large to make on a processor at load. 64³ with two scales is enough for a cartoon.
- Our clouds are sculpted and have firm edges. The chapter aims at film-like softness, so use less erosion and more density.

## What makes a sky work

These rules come from the same skill, in short:

1. **One body, not clippings.** Large merged masses first, then billows, then small detail.
2. **Several octaves of scattering**, or thick clouds turn grey and flat. Add a lobe towards the sun for silver edges.
3. **Bellies are grey-blue.** Warm grey bellies look like dirty sepia. Warm light, cool shade.
4. **Low light is the strongest:** 12 to 15 degrees up, with bright sky or lit cloud edges next to the sun. Rays need that bright place and something that breaks it.
5. **A high thin layer** stays sparse, or the whole sky turns into a white blanket.
6. **Haze is cool away from the sun and warm only towards it.**
7. **Compose for one view.** Leave a gap where the sun is, and put the largest cloud where the player looks.
