# Ten skies with 3D clouds

Status: built. Tomasz approved this design on 2026-12-26 and liked the first three skies.

## What and why

The sky takes up almost half of the picture, but today it is the least interesting part of it. All ten houses share one flat cloud picture and differ only in colour. Tomasz wants "various visually breathtaking and beautiful skyboxes" and volumetric clouds. A new house should also mean a new view that makes the player stop for a moment.

## Decided with Tomasz

1. **Style:** like a big animated film. Huge sculpted clouds, rich colours and dramatic light, but not like a photo.
2. **Which sky:** each house has its own sky, always the same one. In free play the player can pick any sky for any house.
3. **During a fight** the sky stays the same. Only the clouds drift and change shape, slowly. No weapon changes the sky.
4. **How unreal:** natural wonders, larger than life. No alien planets and no floating islands.
5. **Light:** each sky also colours the garden, the haze and the reflections. What flies at the player stays easy to see.
6. **Slow PCs** get the same skies and 3D clouds, softer and repainted less often. There is no setting for it. Cloud detail goes before frame rate.
7. **Sun or moon** stands ahead of the player and off to one side in the evening, dawn and night skies. Today it is behind the player in all ten.
8. **Movement:** slow drift and a few small surprises, such as a rare shooting star. Nothing fast.
9. **Order:** three skies first (shed, beach house, mansion), on a page with an FPS counter that Tomasz opens on his PC. The other seven follow only after he likes them.

| House | Sky | Sun or moon |
|---|---|---|
| Garden shed | Fresh morning, white heaped clouds in deep blue | behind the player, as now |
| Holiday cabin | Golden evening, sunbeams through gaps in the clouds | ahead, to one side |
| Brick cottage | A rainbow in front of a dark shower that is moving away | behind the player, lower than now |
| Bungalow | Hot noon, one gigantic thunderhead far away | behind the player, as now |
| Beach house | Burning pink sunset over the sea, clouds lit from below | ahead, to one side |
| Garden villa | Peach sunrise, hundreds of tiny clouds in rows | ahead, to one side |
| Town house | Blue dusk, last orange light, thin moon, first stars | glow of the set sun ahead, to one side |
| Farmhouse | Long rolls of cloud, red and gold, running to the horizon | ahead, to one side |
| Glass villa | Violet twilight with waving northern lights | glow of the set sun ahead, to one side |
| Grand mansion | A giant moon, silver clouds and the Milky Way | ahead, to one side |

## Not part of this

- Removing the weather types and building the weather weapons. The thread "Make weather come only from weapons" does both, on `claude/project-thread-tkkmfk`.
- Shadows and ambient occlusion. The shadow thread owns them, and the solid shader. This work makes only two small changes there, see "What it touches".
- Shadows of clouds that move over the lawn. They belong to the shadow thread if somebody wants them.
- Flying through clouds, and a day that passes during a fight.

It has failed, even if it works, when the sky looks like a photo behind a cartoon, when somebody mistakes something in the sky for a thrown thing, when two skies look alike, or when the game gets slower.

## Limits

- Rust only. No photos and no downloaded pictures: everything is calculated.
- WebGL2 without extensions that a PC might lack. If one makes the picture better, there must be a way without it that looks almost the same.
- No limit in `tests/web/budgets.json` changes. On top of that, against `main` before this work:

| What | At most |
|---|---|
| Draw calls in a frame | 3 more |
| Download, compressed | 60 KB more |
| Getting a fight ready, cloud computer | 150 ms more |
| One picture at the plain level, software drawing, repainting included | 5% more in each of the five views of `docs/graphics-quality.md` |
| Memory of the graphics card | 24 MB more |

- On Tomasz's PC, the FPS with the new sky are no lower than with the old one, on the same page.

## Ways to build it

| Way | For | Against |
|---|---|---|
| **A sky picture that the game keeps repainting (chosen)** | Real depth and light at a small, steady cost. The same clouds on every PC | One can't fly through them, and they change only slowly |
| Full 3D clouds in every frame | They move most freely | Cost in every frame. A PC without a graphics card would need a flat sky |
| Ready-made pictures | Fastest to draw | Clouds never change shape. Ten large pictures would probably break the download limit |

Claude chose the first one and told Tomasz, because it is the only one that keeps decisions 3 and 6.

## How it works

**A sky as data.** One description holds everything about a sky: its colours from top to horizon, sun or moon, light and haze for the garden, layers of cloud (height, amount, shape, direction, speed) and extras. Extras are stars, Milky Way, northern lights, rainbow, sunbeams and shooting stars. `wars_art` holds the ten descriptions and the shaders, `wars_homes` says which one a house has, and `wars_render` paints them. The light of a house in `wars_homes/src/looks` moves into its sky, so that a sky picked in free play brings its own light.

**The clouds.** A shader walks through layers of 3D noise and adds up the light: bright edges towards the sun, blue-grey bellies, and light that spreads inside. It paints into a picture of the whole upper half of the sky. Colour is stored together with how much of the background shows through.

**Repainting.** Each frame paints a small part of the next picture. When it is complete, it blends in over several seconds, and the next one begins. The amount of work for a frame depends only on the level of `AutoResolution`: less at a lower level, and none at the lowest one. There the clouds keep drifting, but keep their shape. Only the first picture of a fight is always finished, at every level; on a slow PC it just takes longer. One must see no jump, no seam and no double edges.

**The start.** The first full picture is painted while the player looks at the page about the neighbour, together with the rest of the fight. If there is no time, a coarse one comes first and sharpens within ten seconds, or within thirty at the lowest level. A sky without clouds never shows during a fight. Starting the same house again keeps the picture.

**What stays sharp.** Sun, moon, stars, rainbow and northern lights are drawn in each frame by the sky shader, behind the clouds. The painted picture is too soft for them. The sunbeams of the cabin are part of the sky too, because the god rays of today run only on PCs with time to spare.

**What it touches.** The solid shader gets two small changes. The haze takes the colour of the horizon in the direction that one looks, so that hills melt into a sunset that is pink on one side and violet on the other. Glass and metal show the painted picture instead of the flat one. Tell the shadow thread before merging them; whoever comes second merges. God rays start from the drawn sun. The old flat clouds go; the cracks in the same texture stay.

**A low sun.** Shadows get too long when the light comes from below about 25 degrees. So the light comes from 25 to 40 degrees in the skies with the sun ahead, and the drawn sun may stand up to 12 degrees lower. It is 35 to 50 degrees to the side of the line to the neighbour's house, on the side where that house covers less, so that it is in the picture but not behind the house.

**A bright enough front.** With the sun ahead, no direct light falls on the front of the neighbour's house, and its shadow covers much of the garden. So these skies get stronger light from the sky and the ground. The front stays at least 60% as bright as it is now, measured in the same view. If the beach house still looks too dark, its light comes exactly from the side instead. Later changes to this strength belong to the shadow thread.

**The view that counts.** Each sky is composed for a player who stands on the lawn between the fence and the own house and faces the neighbour (`Plot::start`), because most of the fight looks like that. The opening scene and the first look behind the own house only have to look good; the sun may be hidden there.

**The rainbow** may be larger and further to the side than in nature, so that one sees it next to the neighbour's roof in that view.

**Free play.** The page about the neighbour gets one row, "Sky", with "As usual" and the ten names. The choice is kept in the save of free play. Old saves without it load as before. Which windows are lit stays with the house. The interface thread is changing the layout of this page, so this row comes last and follows its new layout.

## The skill

[Three.js Cinematic Skill](https://github.com/michaelheina/threejs-cinematic-skill-for-agents), MIT licence. Its chapter about sky and clouds fits best: layered clouds, light that spreads inside, a sky picture painted in parts, and what makes sunbeams work. The rest is about film scenes in JavaScript. So the repository gets only that chapter and the parts it needs, with the licence, in `.claude/skills/`, after reading all of it. The role `graphics-quality` lists it. `shader-dev`, which is there already, has the basic formulas.

## Order of work

1. Add the skill. Wait for the message that the weather is removed. If it takes longer, build the painting and the three skies next to the old sky, which touches none of the weather files.
2. Build the painting, the shed, the beach house and the mansion. Measure. Publish the viewer as a private page. It has a choice of sky, a switch between the old and the new sky, and shows both FPS and the time for one picture, because FPS stops at the refresh rate of the screen. The counter stays out of the game.
3. **Tomasz looks at it on his PC.** Change what he does not like.
4. Build the other seven, the row in free play, and remove the old clouds. Send him one picture of all ten.
5. Update `ART_DIRECTION.md` and `docs/graphics-quality.md`.

## When it is done

- All ten skies are in the game, and somebody who sees only the sky can tell which house it is.
- The measurements above hold and are written down.
- In each sky, a thrown rock and the marks on the ground are easy to see in the view that counts. Pictures show it.
- Rust tests check that every house has a sky of its own, and that a fight started twice gets the same one. The browser tests pass. The one that looks for a blue pixel must also pass when a white cloud is there.

## Left to the builder

Size and projection of the picture, number of steps, kind of noise, the format of the texture, how long a repaint and a blend take, how the drift avoids double edges, and the exact colours.

## Changed while building

- The picture of the sky is a disc and not a wide strip. It is sharper, needs less painting, and the sky shader reads it without trigonometry.
- On the slowest PCs clouds still get a very small part painted in each frame, so they change very slowly and do not stop. The wind slows down with them, or they would lose their shape.
- The moon stands 27 degrees to the side, because it looked like an egg further out.
