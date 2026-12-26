# Neighbor Wars

A browser game written in Rust. Two neighbours live in two equal houses, and each destroys the other's house with things found at home. The first house with 70% of it down loses.

![A fight](docs/art/first-fight.jpg)

"Pick a house" on the title leads through the ten neighbours, with a shop between the fights. "Free play" opens every house and every tool at once.

The rules are in [docs/plan.md](docs/plan.md).

## Run it

You need [Rust](https://rustup.rs). It installs the right version for this project by itself.

```sh
cargo xtask web      # build into dist/wars_app
cargo xtask serve    # then open http://127.0.0.1:8080
```

## Test it

```sh
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo clippy --workspace --exclude xtask --target wasm32-unknown-unknown -- -D warnings
cargo test --workspace

cd tests/web && npm ci && npx playwright install chromium && npm test
```

GitHub runs these on Linux for each pull request, and everybody waits for them. So keep only tests that guard something important: that the game starts and can be won, that saves survive, that houses break by the rules, that each tool works, and the limits below. Test one thing once, and in the cheapest place: a rule in Rust, and only what needs a browser in `tests/web`. A check of every house in every way does not belong here.

The rule tests of a large crate are one program, `tests/rules`, because 41 small ones took much longer to build and run. Add a new file there to its `main.rs`. GitHub divides the tests over several machines (`.github/workflows/ci.yml`).

`npm test` builds the game first. It checks that the game starts, keeps running without errors and stays within `tests/web/budgets.json`:

| Limit | Value |
|---|---|
| Download, compressed | 3,000 KB |
| First frame at 25 Mbit/s | 3 s |
| Loading the largest house | 3 s |
| Starting the next house of the street, after a moment in the menu | 0.3 s |
| The game's work per frame, 95% of frames | 8 ms |
| The game's work per frame, slowest | 33 ms |
| Draw calls in a frame | 100 |

`npm run test:others` plays the game in Firefox and WebKit, the engine of Safari. Install them first with
`npx playwright install firefox webkit`. On Linux without a screen, put `xvfb-run` in front.

The speed tests run without a graphics card, so they do not measure drawing speed. The work per frame is processor time, without the time that other programs take. Check the real speed on a real PC.

## Layout

| Folder | What it holds |
|---|---|
| `crates/wars_app` | The page: start-up, frame loop, one fight and all wiring |
| `crates/wars_sim` | Houses that break, soil, people and things that fly |
| `crates/wars_tools` | Rules of all tools, from rocks to bees, and of repairs |
| `crates/wars_rival` | The neighbour played by the computer |
| `crates/wars_levels` | The ten houses, their neighbours, the shop's goods, the plot and all numbers, as data |
| `crates/wars_gear` | Coins, results, the shop, the ten tools you take along, and saves |
| `crates/wars_ui`, `crates/wars_guide` | Menus and display, and hints for new players |
| `crates/wars_art`, `crates/wars_homes`, `crates/wars_render` | Models, the look of each house, and drawing |
| `crates/wars_audio*` | Sounds and music made from code |
| `crates/wars_feel`, `crates/wars_core` | Camera movements, and the fixed time step |
| `crates/*_viewer` | Pages to look at or listen to one part. Not in the game |
| `xtask` | The `cargo xtask` commands |
| `tests/web` | Browser and speed tests |
| `.claude` | Ten Claude subagents, one per role, and the ready-made skills they load |

## Add a crate

Create `crates/wars_<name>`. The workspace finds it without any edit to a root file.

```toml
[package]
name = "wars_<name>"
version.workspace = true
edition.workspace = true
rust-version.workspace = true
publish.workspace = true

[lints]
workspace = true
```

- Units are metres, seconds and radians. Y points up and the lawn is at `y = 0`.
- Keep game rules free of browser and engine code, so they can be tested with `cargo test`.
- A crate with a page needs `crate-type = ["cdylib"]` and a `web/index.html`. Build it with
  `cargo xtask web wars_<name>`.
- Unsafe code is refused by default. A module that needs it, for example for WebGL, starts with
  `#![expect(unsafe_code, reason = "...")]`.
