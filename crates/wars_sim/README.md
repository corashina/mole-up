# wars_sim

Two houses that break, the soil below them, you, and things that fly, without any browser code. `Sim` is one fight.

| File | Job |
|---|---|
| `sim.rs` | The one struct that other crates use |
| `person.rs` | Walking in the garden and the house |
| `missile.rs` | Everything that flies. A new thing needs its size and weight here |
| `slab.rs`, `structure.rs` | Cuts the parts of both houses into pieces and finds which ones touch |
| `collapse.rs` | Holds the houses up, and brings them down |
| `collapse/hit.rs`, `collapse/blast.rs` | What a hit and an explosion break |
| `collapse/rubble.rs` | Turns what has come down into low rubble, which stops nothing that flies |
| `collapse/furniture.rs` | Furniture, lamps and pictures, which fall whole |
| `collapse/people.rs` | What houses are for people and things that fly |
| `soil.rs`, `soil_mesh.rs`, `flood.rs` | Soil on a 25 cm grid, its surface for drawing, and mud |

See how much each thing destroys and how long the steps take:

```sh
cargo run --release -p wars_sim --example bombard -- brick_cottage
```

See how much rubble hides the part of a house that still stands:

```sh
cargo run --release -p wars_sim --example clutter -- brick_cottage
```
