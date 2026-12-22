# mole_levels

The ten houses, the ground under them, who guards them, what they pay and what equipment costs. Everything is plain data with no engine types.

| File | Holds |
|---|---|
| `data/houses/*.json` | One level each, in playing order |
| `data/rules.json` | Soils, building materials, broken pipes and cables, payouts |
| `data/equipment.json` | Prices and stats, in the format `mole_gear` reads |

Units are metres and seconds. y is up, the lawn is y = 0, and south (+z) is the front of the house.

## Using it

- `campaign()` loads everything.
- `House::parts(&rules)` turns a house into boxes: footings, posts, floors, walls, roof sections and chimneys.
- `House::blocked()` lists what guards walk around.
- `Ground::soil_at(point)` says which soil is there.
- `Rules::payout(house, share, best)` is the money for a win. Call it on replays too.

## Changing a level

Edit the JSON, then run:

```
cargo test -p mole_levels
cargo run -p mole_levels --example report
cargo run -p mole_levels --example preview
```

The report is a table of all levels. The preview redraws `preview.html`, which shows every house and garden; open it in a browser.

The tests fail with a sentence that names the house and the mistake. They catch overlapping boxes, a house that falls before anyone digs, pipes through foundations, guards inside walls, patrols through houses, gaps too narrow for guards, a cheapest route that is mostly out of the guards' reach, and claws that cost more than a player has earned.

A house `id` is stored in saved games. Never change one after release.

## What the checks cannot tell you

`Support` and `plan` are a quick, rough model: loads run straight down, and nothing holds sideways. They catch a house that cannot stand or cannot be won, and compare how large the houses are. They do not tell which footings bring a house down. The physics in `mole_sim` decides that, and there a house falls when its weight is no longer above the footings that are left:

- A house on separate pads needs more digging than `plan` says.
- A brick or stone house can fall from fewer footings, because a break spreads. The `safety` of a material in `rules.json` controls how far. Test each change of it in `mole_sim`.

Only playing shows whether a level is fun. `dig_seconds` leaves out guards, wrong turns and looking around.
