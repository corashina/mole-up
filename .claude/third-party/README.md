# Where the skills come from

The skills in `.claude/skills` were copied on 22 December 2026 from the commits below, `shader-dev` on 24 December 2026, and `procedural-texture-generation`, `environment-art` and `real-time-lighting` on 26 December 2026. They are copies, so nothing updates by itself. Read a new version before you replace one.

| Skills | Source | Commit | Licence |
|---|---|---|---|
| `ai-behavior-trees-utility-ai`, `audio-design`, `camera-systems`, `create-game-assets`, `game-ai`, `game-feel`, `game-ui-ux`, `game-visuals`, `input-systems`, `level-design`, `performance-optimization`, `physics-tuning`, `save-systems`, `shader-programming`, `web-game-playtest` | gamedev-skills/awesome-gamedev-agent-skills | `2edd54a2af7234030770e862b155057df79988be` | Apache 2.0 |
| `rust-best-practices` | apollographql/skills | `7bb6475737811c4e20d6cee177d582b091ad44e0` | MIT |
| `game-audio` | opusgamelabs/game-creator | `53676bd2a524989745ce7cbd4128c17e8a20dd3d` | MIT, as its README and the skill state. The repository has no licence file. |
| `refactoring-ui` | wondelai/skills | version 1.6.1, copied on 24 December 2026 | MIT |
| `shader-dev` | MiniMax-AI/skills | `02853d885acb1abc157477ce00c4d98a8ed14a71` | MIT |
| `procedural-texture-generation` | cbevss/claude-procedural-texture-generation | `34c8b2e5b9bf352b98fa61e56d3995877753c9b4` | MIT |
| `environment-art` | omer-metin/skills-for-antigravity | `e8dcf4e8737921a10088bd5c9eb65e81f74c051f` | Apache 2.0 |
| `real-time-lighting` | jamescalam/skill-real-time-lighting | `dce0868080e43f47d7c01444054149957245b57b` | MIT |

## What we changed

- `rust-best-practices`: removed the `allowed-tools` line, which let the skill edit files and run Cargo without asking.
- `game-audio`: removed the optional Strudel part and its two files, because Strudel is AGPL-3.0.
- `refactoring-ui`: removed "Further Reading", whose shop links pay the author. The examples use Tailwind and React, which this project does not use.
- `web-game-playtest`, `game-visuals` and `create-game-assets`: removed `agents/openai.yaml`, which Claude does not use.
- `shader-dev`: kept 17 of its 36 techniques, those that fit a game with models. Removed ray-marched worlds, simulations, fractals, 2D patterns and sound, and the parts about pages of their own. Shortened the description.
- `procedural-texture-generation`: kept the method and five of its references. Left out the Python and Blender scripts, presets, examples and pictures, because everything here is Rust. Shortened the description and removed the parts about those scripts.
- `environment-art`: removed the invented life story, the order to correct the user, and the checks for Unity and Unreal files. Shortened the description.
- `real-time-lighting`: removed the example scene, the part about Three.js on the author's website, and the links to them. The code in it is for Three.js. Use the method.

## Considered and left out

- `game-ui-frontend` (openai/plugins) covers browser game displays, but its source and licence could not be read on 24 December 2026.
- `develop-web-game` (openai/skills) is no longer in that repository. `web-game-playtest` covers the same work.
- `webgpu` (cazala/webgpu-skill) does not fit, because the code so far draws with WebGL2.
- `godot-lighting-environment` (laurentvv/godot-skill-quality) is good but is about Godot's settings.
- `lighting` (arjun988/blender-skills) is popular, but it is one page about lamps in Blender.
- `bevy-ecs` (the gamedev pack) is useful only if the game moves to the Bevy engine.
- `shader-skills` (gokayfem) is popular and covers noise and wear in shaders. `shader-dev` has the same formulas, and noise worked out for each pixel is too slow here.
