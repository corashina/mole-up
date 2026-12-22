# Shed prototype (throwaway)

A quick test of one question: is it fun to dig under a shed until it falls down?
It is not the start of the real game. It has no guards, upgrades or finished art.

- `src/terrain.rs`: soil as a density field that you can dig anywhere
- `src/house.rs`: the shed, made of 10 cm voxels grouped into jagged pieces joined by load-bearing bonds
- `src/sim.rs`: digging, load, collapse and mole movement, with no browser code
- `src/web.rs`: WebGL2 drawing, input and generated sound

`cargo test` runs the collapse checks. `./build.sh` writes `dist/index.html`, a single page that holds the whole game; it needs the `wasm32-unknown-unknown` target and `wasm-bindgen-cli` 0.2.130.
