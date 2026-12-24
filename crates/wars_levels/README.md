# wars_levels

The houses, the plot that two of them share, prizes and building materials. Everything is plain data with no engine types.

| File | Holds |
|---|---|
| `data/houses/*.json` | One neighbour's house each. You live in the brick cottage, see `Campaign::pair` |
| `data/rules.json` | Winning share, prizes, sizes of the gardens, building materials |
| `src/parts.rs` | The boxes that a house is built from, and its chimneys |
| `src/plan.rs` | Turns the rooms of a house into boxes: footings, floors, walls, doors, stairs, ceilings, roof |
| `src/rooms.rs` | The rooms of a house and which boxes belong to each |
| `src/plot.rs` | Puts two houses front to front, with the fence at z = 0 |
| `src/support.rs` | A quick estimate of what stands, for the checks |
| `src/check.rs` | Finds mistakes in the data |

A house is described around x = 0, z = 0 with its front to the south (+z), and it needs a door there.

## Houses with rooms

All ten houses are 10 x 8 m with two floors and ten rooms. Each has a `plan` in its block, with one entry for each floor:

- `rooms`: an `id`, an `area` as `[west, north, east, south]`, and the sides that have a `windows` entry. A side can come twice for two windows. Its outer walls can have a material of their own in `walls`, such as the glass rooms of the glass villa. The rooms of a floor must fill the block without gaps. They meet in the middle of the wall between them.
- `doors`: the `room`, one of its sides, and the place `at` along the wall. A door on an outer side leads to the garden. One on an inner side is an open passage.
- `stairs`: their place in x, where the `foot` and the `top` are in z, and the number of `steps`.

`House::rooms` gives each room as a box. Its ids, such as `cottage.s0.living`, are the start of the ids of its walls and its floor. `tests/rooms.rs` checks that a person can walk to every room, also up the stairs. Furniture and wallpaper for the rooms are in `wars_homes/src/looks`.

`toughness` in a house says how hard both houses are to break in the fight against that neighbour. The first house is a wreck at 0.16, so that rocks alone can win. The others go from 0.5 to 1.8. Use it to set the length of a fight.

Long walls without a window break in one piece, so put a window into a stretch of 5 m. After a change, compare the house with the others:

```sh
cargo run --release -p wars_sim --example hits farmhouse
cargo run --release -p wars_rival --example duel farmhouse 16
```
