# Subagent roles, online skills and research

Written for the first version of the game, in which the player was a mole. The choice of skills still holds.

Checked 22 December 2026, before any skill was installed. Install counts come from skills.sh and measure popularity, not quality. The installed set is in `.claude/skills` on the foundation branch, and some picks below were left out there.

## Proposed subagents and their skills

"Gamedev pack" is [awesome-gamedev-agent-skills](https://www.skills.sh/gamedev-skills/awesome-gamedev-agent-skills), about 17,300 GitHub stars, Apache 2.0.

| Subagent | Owns | Ready-made skills (installs) |
|---|---|---|
| Game designer | Rules, difficulty, upgrades, houses | Gamedev pack: `level-design` (33.5K), `game-feel` (39.4K) |
| Engine and performance | Rust code, load time, frame time | [rust-best-practices](https://skills.sh/apollographql/skills/rust-best-practices) (26.8K); gamedev pack: `performance-optimization` (32.6K) |
| Physics and destruction | Digging, support, collapse, debris | Gamedev pack: `physics-tuning` (30.4K) |
| Graphics | Voxel rendering, lighting, effects | Gamedev pack: `shader-programming` (30.8K); [webgpu](https://www.skills.sh/cazala/webgpu-skill/webgpu) (882) |
| Gameplay | Mole controls, equipment, saves | Gamedev pack: `input-systems` (31.3K), `camera-systems` (32.2K), `save-systems` (32.0K) |
| Enemy AI | Humans, dogs, traps | Gamedev pack: `game-ai` (32.0K), `ai-behavior-trees-utility-ai` (27.6K) |
| Audio | Creaks, digging, music, warning sounds | Gamedev pack: `audio-design` (32.8K); [game-audio](https://skills.sh/opusgamelabs/game-creator/game-audio) (1.8K) |
| Interface | Menus, map, sonar display | Gamedev pack: `game-ui-ux` (39.3K) |
| Testing | Automated play, screenshots, speed checks | Gamedev pack: `web-game-playtest` (5.9K); [develop-web-game](https://skills.sh/openai/skills/develop-web-game) (1.1K, one of three security checks shows a warning) |

If Bevy is the engine, the engine and gameplay roles also get `bevy-ecs` (25.2K, gamedev pack).

**Gap:** the search found no popular skill for voxel destruction or structural collapse. That knowledge would have to go in the project's own notes.

**Alternative considered:** [Claude Code Game Studios](https://agentsroom.dev/blog/claude-code-game-studios-what-it-is), about 44,000 stars, ships 49 ready agents. Not recommended whole: that review mentions no Rust or Bevy support, and measured about 8,500 extra tokens at the start of every session.

## Findings that shape the design

- **Collapse:** Teardown does not simulate structural support. A house left on one voxel stays up ([developer interview](https://softwareengineeringdaily.com/wp-content/uploads/2024/12/SED1772-Teardown.txt)). A developer said computing it for every voxel would be [unrunnable](https://steamcommunity.com/app/1167630/discussions/0/2918850377439305091). This game needs its own cheaper model, working on beams, walls and floors instead of single voxels.
- **Physics library:** Rapier, written in Rust, has had voxel colliders [since April 2025](https://github.com/dimforge/rapier/blob/master/CHANGELOG.md). Its 2025 web packages were [2 to 5 times faster](https://dimforge.com/blog/2026/01/09/the-year-2025-in-dimforge/) than those of 2024. Moving voxel bodies still need a test.
- **Browser graphics:** WebGPU works for [about 83% of surveyed visitors](https://web3dsurvey.com/webgpu): 87% on Windows, 66% in Firefox, 18% on Linux. Running everywhere needs a WebGL2 version.
- **Download size:** one developer cut a Bevy 0.17 web build from 76.4 MB to [11.7 MB before compression](https://zenn.dev/cellfusion/articles/54e03352868f69?locale=en). A small custom engine would probably be smaller but slower to build.
- **Similar game:** [Voxplode](https://www.crazygames.com/game/voxplode-destruction-sim) is a browser voxel destruction game, released November 2026, rated 9.0 from 1,586 votes. It has no mole and no digging focus in its description.
