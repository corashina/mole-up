# Mole Up: development plan

Status: approved by Tomasz on 22 December 2026.

Marks used here:
- **[T]** Tomasz decided it.
- **[C]** Claude decided it. Tomasz can change it.

## 1. The game

You are a mole. You dig under a house until it falls down.

**Goal [T]:** the game is fun. Everything else comes second.

| Topic | Decision | |
|---|---|---|
| Platform | Web browser on a PC, mouse and keyboard, one player | [T] browser, [C] rest |
| Language | Rust for the whole game | [T] |
| Camera | First person, 3D | [T] |
| Digging | Free digging in any direction. Wide and fast | [T] |
| Collapse | In stages, like Teardown: creak, crack, sag, break, smash | [T] |
| Levels | One house in each level, small to large | [T] |
| Tone | Harmless cartoon, similar in style to Hello Neighbor, with original characters | [T] |
| Win | 70% of the house is destroyed. More damage pays more | [T] |
| Lose | Three hits, then the house starts again. You keep your upgrades | [T] |
| Time limit | None. Noise makes the guards more alert | [T] |
| Graphics | One modest look for everybody. No expensive options | [T] |

**What would make it fail**
- The collapse is slow, looks fake or comes too late to connect to your digging.
- Digging is a chore.
- The game stutters when the house falls.
- The guards stop you from digging more than they make digging exciting.

**Not in this plan [T]:** tunnels that collapse on the player, recorded replays of the collapse, bonus goals, a daily leaderboard, a sandbox mode.
**Also not in this plan [C]:** multiplayer, phones, gamepads, accounts, a server.

## 2. One level, start to finish

1. **Look.** You start in the garden. You see the house, the guards and your entry hole.
2. **Dig.** You tunnel to the foundation. Soil type changes your speed and your noise.
3. **Undermine.** You remove the soil under the foundation. The map shows weak points if you bought it.
4. **Avoid.** Guards hear you. You move away, go deeper, or distract them.
5. **Warn.** The house creaks. Dust falls in your tunnel.
6. **Watch.** You climb out and see it fall.
7. **Earn.** Damage becomes money. You buy equipment and go to the next house.

**Rules that follow from this [C]**

- **Length.** A small house takes 2 to 4 minutes, a large one 8 to 10. Digging stays fast. The time comes from the garden, the guards, harder soils and larger foundations, never from slow digging.
- **After 70%.** The level does not stop. You can leave with your money, or stay and destroy more while the guards search for you.
- **If the house stops falling before 70%.** You can dig under the parts that still stand or lie on the soil, or use explosives. A test proves for every house that 70% is possible with the equipment it asks for.
- **Seeing the fall.** Before a large fall you get at least five seconds of warning. One key takes you to the nearest open hole. If you stay below, the rubble pushes you aside and does not hurt you.
- **Money.** Three hits lose the money of that attempt only. Money in the bank and equipment stay.
- **Playing a house again.** You can, for 25% of its pay. So nobody can get stuck without the claws for a later house.

## 3. How we build it

### 3.1 Approaches compared

| Approach | For | Against |
|---|---|---|
| **A. Small custom engine: `rapier3d` physics, `glow` on WebGL2** | Prototype is a 0.8 MB download. Runs in every current browser. Full control of speed | We write our own renderer, menus and sound layer |
| B. Bevy engine | Many parts ready, large community | One published trimmed build is 11.7 MB before compression. Voxel digging and collapse still need custom code |
| C. Custom engine on WebGPU | Faster graphics features, physics on the graphics card | Only about 83% of surveyed visitors have it, and 18% on Linux |

**Choice: A [C].** The prototype already proves the hard parts with it. It gives the smallest download and the widest browser support. Sources are in `docs/planning/skills-and-research.md`.

Change this choice only if the drawing on a real PC is too slow and the cause is WebGL2 itself.

### 3.2 Parts of the program

| Crate | Job | Owner thread |
|---|---|---|
| `mole_core` | Fixed time step, seeded random numbers, shared types | Foundation |
| `mole_app` | Page, frame loop, input, joins all parts | Foundation |
| `mole_sim` (new) | Soil, digging, house support, collapse, mole movement | This thread |
| `mole_levels` | Ten houses, soils, prices and rules as data | Houses and levels |
| `mole_guards` | Homeowner, dog, gardener, pest controller | Guards |
| `mole_residents` | The people in the house: they wake, run out and watch from the garden | Residents |
| `mole_art` | Palette, models, characters | Graphics |
| `mole_homes` | Look of each level: colours, roofs, rooms, garden, light | Graphics |
| `mole_render` (new) | WebGL2 drawing of soil, houses, characters, dust | Graphics |
| Equipment and interface crates | Upgrades, shop, map, sonar, menus, saves | Equipment and interface |
| Audio crates | Generated sounds, warning creaks, music | Audio |

**Rules between parts [C]**
- `mole_sim` is the only part that changes soil or houses. Other parts send it requests, such as "dig here", "explode here" or "flood here".
- `mole_sim` sends out events, such as "soil dug", "bond cracked", "section fell" and "noise made". Audio, dust, guards and interface read them.
- `mole_app` calls each part in a fixed order: input, equipment, simulation, guards, events, sound, drawing.
- Game rules contain no browser code, so tests run without a browser.

### 3.3 Soil

- Store the soil as a density field with 25 cm cells. Draw it as a smooth surface.
- Rebuild only the parts of the surface that changed, a few each frame.
- Types: topsoil, clay, sand, mud, gravel, rock. Each has a digging speed, a noise level and a hardness.
- Sand fills an old tunnel again after a few seconds. It never hurts or traps the mole.
- Base speed: with starter claws in topsoil, digging must feel like the prototype of 22 December, 16:30. That is a tunnel about 2 m wide at about 2.3 m/s, or about 0.15 seconds for each cubic metre.

### 3.4 Collapse

This is the largest risk. The prototype shows that the method works for one shed.

- A house is a set of parts joined by bonds. Each part sinks a little under its load. Bonds share the load with their neighbours.
- Only load beyond the resting load counts as strain, so every house stands at the start.
- A bond above 85% of its limit wears out, then breaks. This gives the player seconds of warning.
- A group of parts with no soil under it becomes a falling body. It shatters when it lands.
- One level of detail is enough. Pieces are 0.55 to 1.6 m wide and get larger with the house. The mansion has about 1,800 pieces. Measured on 22 December.
- A house that has lost its balance creaks for 1.5 seconds, then tips over.
- Above 250 moving bodies, fallen parts stop breaking up until some rubble comes to rest.
- A pinned test must show that the same digging gives the same collapse in the same build.

### 3.5 Graphics

- One shadow map, no image files, no full-screen effects. Details are in the art direction document.
- Limits for the whole screen: 150,000 triangles and 100 draw calls.
- If the PC is slow, the game lowers the resolution by itself. There is no graphics menu.

### 3.6 Speed targets

| Item | Target | Known today |
|---|---|---|
| Download, compressed | 3 MB at most | Prototype 0.8 MB |
| First frame at 25 Mbit/s | 3 s at most | Prototype starts in about 0.5 s from a local file |
| Frame rate | 60 FPS at 1080p on a 2018 laptop without its own graphics card | Prototype: 144 FPS on Tomasz's PC (RTX 4070 Ti, 144 Hz screen). Not measured on a weak laptop |
| Game work in each frame, 95% of frames | 8 ms at most | Mansion collapse in headless Chromium on a cloud computer, simulation only: about 4.8 ms average, 7 to 10 ms for 95%, so on this computer sometimes above the limit of 8 ms. Farmhouse: about 5 ms for 95% |
| Slowest frame of a collapse | 33 ms at most | about 15 ms for one step of the mansion, 8 ms for the farmhouse and 6 ms for the shed |

If a weak laptop can't hold 60 FPS during a large collapse, a short drop to 30 FPS is acceptable. Physics uses one processor core, so the game runs on any simple web host.

All targets are **[C]**. A target that fails stops new features until it passes again.

## 4. Content

### 4.1 Houses

| # | House | New idea | Guards |
|---|---|---|---|
| 1 | Garden shed | Dig, hear the creaks, watch | None |
| 2 | Holiday cabin | Noise attracts the homeowner | Homeowner |
| 3 | Brick cottage | Break a water pipe to soften clay | Homeowner |
| 4 | Bungalow | Dog digs into shallow tunnels. Cut the power to hide | Homeowner, dog |
| 5 | Beach house | Sand is quick and quiet, but fills in | 2 |
| 6 | Garden villa | Hose floods tunnels, traps on the lawn | 2 |
| 7 | Town house | Cellar and gravel. Better claws needed | 3 |
| 8 | Farmhouse | Scanner and smoke. A blackout stops the scanner | 3 |
| 9 | Glass villa | Deep pillars in rock. Best claws needed | 4 |
| 10 | Grand mansion | Everything together | 5 |

The source is the level data in `mole_levels`.

### 4.2 Guards

- Each guard has one clear weakness. Each attack has a visible or audible warning.
- After a hit you are safe for three seconds.
- Going deeper is safer, but does less damage to the house.

### 4.3 Equipment

Claws, sonar, map, vibration sensor, quiet paws and explosives. Each has two to four levels. Prices are in the level data.

The starter claws are already fast. Better claws dig harder soils without a loss of speed, and make wider tunnels **[C]**.

No item may be required without a warning before the level starts.

### 4.4 Pipes and cables

- **Water pipe:** floods the area, turns soil to mud, distracts the gardener.
- **Power cable:** causes a blackout, halves guard sight, stops the scanner.

### 4.5 Ideas for later

Tomasz has not chosen these. They are not part of the work below.
- A noise maker that you throw to distract guards
- Molehills as fast exits that you place yourself
- Funny objects inside houses that pay extra, such as a piano or a fish tank
- Weather, such as rain that softens the soil
- Skins for the mole

## 5. Milestones

Each milestone ends with a version that Tomasz can play. The next one is not finished until the "done" line of the one before it is true. Work that does not depend on it can start early, as Tomasz asked.

### Milestone 0: is it fun? (now)
- [x] Prototype: one shed, digging, collapse
- [x] Wider and faster digging, from Tomasz's feedback
- [x] FPS measured on Tomasz's PC: 144, the limit of the screen
- **Done when:** Tomasz says that bringing down the shed is fun.

### Milestone 1: the shed in the real game
- [ ] Merge the foundation, guards, art, levels, equipment and audio branches
- [x] Physics: build `mole_sim` from the lessons of the prototype, with tests first
- [x] Physics: read all ten houses from `mole_levels`
- [ ] Graphics: build `mole_render` and draw soil, shed, paws and dust in the final style
- [ ] Audio: connect creaks, cracks, impacts and digging to simulation events
- [ ] Interface: show damage and strain, pause menu
- [ ] Testing: a scripted mole wins the level in the browser test
- **Done when:** level 1 plays from start to finish and passes every speed target on Tomasz's PC.

### Milestone 2: the full loop
- [ ] Levels 1 to 3, with money, shop and saved progress
- [ ] Homeowner, with noise, hits and restart
- [ ] Claws, map and vibration sensor
- [ ] Topsoil, clay and mud, and the water pipe
- [ ] Balance guards and prices for the new digging speed
- **Done when:** a new player finishes three levels without help, and wants to play the fourth.

### Milestone 3: variety
- [ ] Levels 4 to 6
- [ ] Dog and gardener
- [ ] Sand and the power cable
- [ ] Sonar and quiet paws
- [ ] Music that follows the danger
- **Done when:** each new level makes the player change their plan.
- **First possible release.** Six houses and three guards are a complete small game. Tomasz can choose to put it online here and add the large houses later.

### Milestone 4: large houses
- [x] Test the farmhouse and the mansion early, before their final art
- [ ] Levels 7 to 10
- [ ] Pest controller, gravel, rock and explosives
- **Done when:** the mansion falls within the speed targets. If it can't, we make the late houses smaller.

### Milestone 5: finish
- [ ] Balance all ten levels with people who have not seen the game
- [ ] Settings: volume, mouse speed, key choice, reduced camera shake
- [x] Text subtitles for warning sounds
- [ ] Test in Chrome, Edge, Firefox and Safari
- [ ] Put the game online. Tomasz chooses the place
- **Done when:** a stranger can open a link and play to the end.

**The mansion's physics was tested on 22 December.** It is fast enough, so the level list stays.

## 6. Who does what

| Subagent | Main skills | First task |
|---|---|---|
| Game designer | `level-design`, `game-feel` | Balance for the new digging speed |
| Engine and performance | `rust-best-practices`, `performance-optimization` | Merge the branches, keep speed targets |
| Physics and destruction | `physics-tuning`, `rust-best-practices` | `mole_sim`, then the mansion experiment |
| Graphics | `shader-programming` | `mole_render` |
| Gameplay | `input-systems`, `camera-systems`, `save-systems` | Mole movement, equipment, saves |
| Enemy AI | `game-ai`, `ai-behavior-trees-utility-ai` | Tune the homeowner for level 2 |
| Audio | `audio-design`, `game-audio` | Connect sounds to events |
| Interface | `game-ui-ux` | Damage display, shop, map |
| Testing | `web-game-playtest` | Scripted mole that wins level 1 |

The definitions are in `.claude/agents`. Each thread uses the subagent for its role, and each change goes through a pull request.

## 7. Tests

| Test | When | Checks |
|---|---|---|
| Rules, without a browser | Every change | A whole house stands. An undermined house falls. The same digging gives the same result |
| Scripted mole | Every change | Each level can be won with normal controls |
| Browser | Every change | The game starts, has no errors and meets the size and time limits |
| Real PC | Every milestone | FPS during the largest collapse. Press B in the prototype |
| People | Every milestone | Is it fun? Where do they stop? |

## 8. Risks

| Risk | What we do |
|---|---|
| Mansion collapse is too slow | Two levels of detail. Test early. Reduce houses if needed |
| Slow drawing on weak PCs | Measure on Tomasz's PC now. Find a weak laptop for milestone 1: nobody has one lined up yet. Lower resolution automatically |
| Guards make digging annoying | Level 1 has no guard. Test guards one at a time |
| Collapse is hard to understand | Strong sounds, visible cracks, map with weak points |
| Many threads change the same code | One owner for each crate. Shared types only in `mole_core` |

## 9. Known mismatches between threads

Fix these in milestone 1.
- **Digging speed.** Solved on 22 December. The level data now uses 0.15 seconds for each cubic metre of topsoil. The guards aim ahead of the mole, so they work from 0.7 to 2.3 m/s.
- **Level length.** Pure digging takes about 6 seconds for the shed and 36 for the mansion. Guards and exploring must fill the rest of the 2 to 10 minutes. Check this in play tests.
- **Shadow map.** The art direction allows 1024. The prototype uses 2048.
- **Piece count.** Solved. Larger houses use larger pieces.

## 10. Left to the builder

- Names and folders inside each crate
- Exact strength of each material, if the tests in section 7 pass
- Exact prices and payouts, after play tests
- The look of effects, inside the art direction
