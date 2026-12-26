# Finer surfaces and shapes: plan of the first part

The design is `docs/superpowers/specs/2026-12-26-surface-and-shape-detail-design.md`. This plan covers its steps 1 to 3: the player's brick cottage, the garden shed of the neighbour, and a page where Tomasz tries them. Every step ends with a build that runs, pictures of the same views, and a commit.

## 0. Before

- Build the viewer from `main` and keep it. Count triangles and draw calls of the five views again. All limits compare with this build.

## 1. Surfaces (`wars_art/src/detail.rs`, `wars_render/src/gl.rs`, `shader.rs`)

- `SIZE` becomes 512. Noise with more cells for what was too small before; large shapes stay where they are, so that a wall looks the same from afar.
- Each kind gets the features that the design lists. A test asks that no layer changes the brightness of its colour by more than a few percent, and that the edges of a layer fit together.
- Shine depends on height and shade: worn crests shine, joints and pits do not. No second texture.
- The renderer uploads one layer in each frame while a fight gets ready, not two.
- In the top step, one more read of the same texture at a finer scale within 2 m of the eye.

## 2. Dirt, wear and cracks (`texture.rs`, `shader.rs`)

- The crack map gets bent, branching lines in two sizes. In bricks they follow the joints, in boards the grain, and one side catches the light.
- `u_age` tells how old each house is. Moss at the foot of outer walls, soot high up, lighter worn places, all with an edge from the pattern texture that the shader reads anyway.

## 3. Shapes that grow near the player (`mesh.rs`, `shader.rs`)

- The unused fourth number of a normal says along which axis a corner sinks and how far. The vertex shader pulls it in by how far away it is. Old models have 0 there, so nothing changes for them.
- `AutoResolution` gets a new top step. `Frame` tells the renderer whether the shapes are on, and the renderer lets them grow or shrink for about a second.

## 4. Grass and leaves (`wars_art/src/sward.rs`, `wars_render/src/sward.rs`)

- One patch of blades, drawn many times around the eye in one draw call. A small map of the lawn tells colour and height; it is 0 on paths, in houses, and in holes.
- Leaves are scattered over what is green on trees and hedges near the player.

## 5. Windows, doors, gutters, roof edges (`wars_render/src/fine.rs`)

- All from the openings and boxes that a house has already, bound to the nearest piece, so that they fall with it.

## 6. Broken edges (`wars_render/src/torn.rs`)

- For each side where two pieces touch, a jagged strip that shows once the neighbour is gone: brick teeth, splinters, torn plaster. The list of what shows is made again only when a piece goes.

## 7. Measure and show

- The five views by day, sunset and night, a room and a ruin: triangles, draw calls, software drawing time in turns with the old build.
- The checks from `README.md`, and `docs/graphics-quality.md` and `ART_DIRECTION.md` brought up to date.
- A private page with the real game, a counter of frames per second, and a switch between old and new.

Stop there and ask Tomasz. The other eight houses, rooms, hands and the land beyond the fence come after his yes.
