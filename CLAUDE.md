# Fence Feud

A first-person browser game in Rust. Two neighbours fight with household tools and destroy each other's house. The computer plays the other neighbour. Read `README.md` for commands, limits and folder layout.

## Rules for every change

- **Everything in the game is Rust.** JavaScript is only for the small page loader and for tests.
- **Speed comes first.** The game must run well on a PC without a graphics card of its own. Do not add costly graphics options. The limits are in `tests/web/budgets.json`. Do not raise a limit to make a test pass.
- **Keep rules apart from the browser.** Game rules go in crates without browser or engine code, so `cargo test` covers them.
- **The simulation is repeatable.** Use a fixed step (`mole_core::FixedStep`) and a seeded random generator. Never read the clock inside game rules.
- **Units:** metres, seconds, radians. Y points up and the lawn is at `y = 0`.
- **The tone is a harmless cartoon.** A hit knocks a person over for three seconds. Nobody gets hurt.
- **Crate names still start with `mole_`**, from the first version with a mole as the player. They change in one step later, so do not rename one alone.
- **No game engine.** The approved plan uses `rapier3d` for physics and `glow` on WebGL2 for drawing. Read `docs/plan.md` before you start a new part.

## Who owns what

Root files, `.github/`, `xtask/` and `tests/web/` belong to the engine and testing roles. Other roles work in their own crates. `Cargo.lock` is shared: on a conflict take either side, then run `cargo check`.

## The skills are general

The skills in `.claude/skills` teach methods, and most of their examples are for Godot or Unity. Use the method and write it in Rust. Do not add those engines, their tools or JavaScript packages. Where a skill and this file disagree, this file wins.

## Before you say it is done

Run the checks under "Test it" in `README.md` that your change can affect, and report what they printed. For a change that players can see or feel, run the page and look at it too.
