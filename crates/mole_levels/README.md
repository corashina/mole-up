# mole_levels

The houses, the plot that two of them share, prizes and building materials. Everything is plain data with no engine types.

| File | Holds |
|---|---|
| `data/houses/*.json` | One neighbour's house each. In a fight you get the same house |
| `data/rules.json` | Winning share, prizes, sizes of the gardens, building materials |
| `src/parts.rs` | Turns a house into boxes: footings, floors, walls, roof |
| `src/plot.rs` | Puts two houses front to front, with the fence at z = 0 |
| `src/support.rs` | A quick estimate of what stands, for the checks |
| `src/check.rs` | Finds mistakes in the data |

A house is described around x = 0, z = 0 with its front to the south (+z), and it needs a door there.
