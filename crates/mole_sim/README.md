# mole_sim

Soil, houses and the mole, without any browser code. `Sim` is one level while it is played.

| File | Job |
|---|---|
| `soil.rs`, `soil_mesh.rs` | Diggable soil on a 25 cm grid, and its surface for drawing |
| `slab.rs`, `structure.rs` | Cuts the parts of a house into pieces and finds which ones touch |
| `collapse.rs` | Holds the house up, and brings it down |
| `mole.rs` | Digging, crawling and walking |
| `sim.rs` | The one struct that other crates use |

See how a house falls and how long the steps take:

```sh
cargo run --release -p mole_sim --example undermine -- 10 0.6
```

The first number is the house, or 0 for all. The second is the share that loses its soil.
