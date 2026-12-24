# Preview of the fight display

The real menus and the real display over a toy garden. Use it to look at the interface without the rest of the game.

```sh
cargo xtask web wars_ui_viewer
cargo xtask serve wars_ui_viewer
```

| Key | What it does |
|---|---|
| W, A, S, D and the mouse | Walk and look |
| Right mouse button | The arsenal: every tool you carry, and what it does |
| Left mouse button | Hold for more power, let go to throw. With the phone: call the plane |
| 1, 2 | Rocks, phone |
| E | Use the catapult, take planks, repair |

To look at one moment for as long as you like, add its name to the address, such as `#phone`. The names are in `src/samples.rs`. `#won`, `#perfect`, `#lost` and `#building` show the screens around a fight.

`preview.html` is one built copy in a single file. Open it in a browser, no build needed. It does not update by itself.
