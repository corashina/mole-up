# Art direction

A harmless cartoon in a sunny, slightly wrong suburb. Tomasz asked for a style similar to Hello Neighbor. We take these general qualities from it and nothing else: bold saturated colour, exaggerated lines, crooked buildings and big simple shapes.

**Keep it original.** Do not copy the Neighbor (moustache, argyle jumper, long gloves), his house, its red basement door, the crow-man, or any logo, name or layout.

![The cottage](../../docs/art/cottage.jpg)

More pictures: [the first fight](../../docs/art/first-fight.jpg), [characters](../../docs/art/characters.jpg), [falling cottage](../../docs/art/collapse.jpg). They come from `mole_art_viewer`: run `cargo xtask web mole_art_viewer`, then `cargo xtask serve mole_art_viewer`.

## Rules

| Topic | Rule |
|---|---|
| Shape | Big, chunky, few. Nothing is perfectly square: walls lean 1 to 4 degrees, tops are wider or narrower than bottoms, roofs are oversized and sag. |
| Edges | Always soft. Use `Mesh::hexa` and `Mesh::block` with a visible bevel: 2 to 4 cm on furniture and trim, 4 to 8 cm on beams and stones. |
| Detail | Put it where players look: faces, hands, doors, windows, tools. Large walls get theirs from a [surface](#surfaces), never from triangles. Nothing comes from image files. |
| Colour | Only from `palette.rs`. One leading wall colour per house, cream trim, one red accent. Vary planks and tiles by `shade(0.9..1.1)`. |
| Value | It must still read in black and white. People are the darkest or brightest thing near them. |
| Light | One sun per house, coloured shade, never black (see "The ten houses"). Tunnels have a warm lamp and cool gloom, never pure black. |
| Danger | `HAZARD` orange and `ALERT` red are for warnings and alarms only. |
| Motion | Snappy and elastic: anticipate, overshoot, settle. Nobody is ever hurt, only dizzy, dusty or running in pyjamas. |

## The ten houses

![All ten houses](../../docs/art/houses.jpg)

The garden shed and the brick cottage are now 10 x 8 m with two floors and ten rooms each. They keep their colours and marks:

![Both houses of the first fight, their rooms, and one after two pianos](../../docs/art/two-houses.jpg)

Each house must be recognisable from its outline and from its main colour alone. `mole_homes::home` describes the look of a level and `mole_render` draws it.

| House | Outline | Colours | Garden | Light |
|---|---|---|---|---|
| Garden shed | crooked box, weather cock | teal, rust red | vegetables, scarecrow | fresh morning |
| Holiday cabin | log ends, deep eaves, stilts | honey, moss green | pines, canoe, campfire | golden afternoon |
| Brick cottage | big chimney, dormers | brick, plum | well, rose arch, beehives | golden afternoon |
| Bungalow | long and low, flat garage with a star | mint, coral | flamingos, paddling pool | hot noon |
| Beach house | high stilts, balcony | sky blue, sea green | sand, palms, boat, sea all around | pink sunset |
| Garden villa | three dormers, glasshouse | lilac, slate | clipped hedges, pond, hedge snail | spring morning |
| Town house | tall and narrow, bay windows | navy, plum, cream | iron fence, lamps, tall neighbours | dusk |
| Farmhouse | thatched house beside a barn | cream stone, barn red | hay, tractor, wind pump, pumpkins | autumn gold |
| Glass villa | flat slabs, wooden slats | white, dark metal | long pool, sculpture, light globes | violet twilight |
| Grand mansion | four towers, two wings | grey stone, rose, slate | fountain, statues, lamps | moonlight |

- The simulation knows only straight walls. `Crook` bends the drawn house, and the bend fades out while a piece moves away, so rubble lies where the simulation has it.
- Roof edges, dormers, towers and furniture are fixed to the nearest piece of the house and fall with it. A new part of a house must do the same.
- Furniture is decoration and pays nothing. It is drawn only when the house is broken or the player is inside. Rooms farther than 4.5 m from the eye show a copy without small things (`mole_render/src/rooms.rs`), and rooms outside of the picture are left out. Skirting boards, door frames and curtains come from `mole_homes/src/trimmings.rs` in short lengths, each held by the wall behind it. [All furniture](../../docs/art/furniture.jpg), [rooms](../../docs/art/rooms.jpg), [broken houses](../../docs/art/houses-broken.jpg).
- Garden things stay clear of the start, the viewpoints and the walks of both neighbours. `cargo test -p mole_homes` checks this.
- A house without a look of its own gets a plain one.

## Characters

Pear bodies, tiny legs, huge hands and feet, big noses, wide-apart eyes, heads about a third of the height. Each neighbour must be recognisable from its outline alone.

- **Homeowner:** wide and top-heavy, dressing gown, one slipper missing, shovel.
- **Dog:** barrel chest on short legs, enormous nose, ears that swing.
- **Gardener:** tall and thin, huge straw hat, hose coiled over one shoulder.
- **Pest controller:** round hazard-orange suit, tank on the back, glowing scanner.
- **Residents:** pyjamas and nightcaps.

## Surfaces

![Before and after](../../docs/art/surfaces.jpg)

Each `Material` has a layer of close-up detail with relief that catches the light. It is made in code (`detail.rs`), costs no triangles and stays in place when a wall breaks. So choose the material first, and model only what changes the outline.

| Material | Use it for |
|---|---|
| `Bricks`, `Stone`, `Boards`, `Plaster` | walls, chimneys, floors, ceilings |
| `Paper` | wallpaper: stripes with small flowers, in a lighter tone of the colour |
| `Tiles` | roofs |
| `Wood` | furniture, doors, handles; grain runs along the vertex's axis |
| `Cloth`, `Fur` | clothes, sofas, curtains, rugs; hair, animals, thatch |
| `Leaves`, `Grass` | trees, hedges; lawns |
| `Grit`, `Soft` | soil and rough stone; sand, petals |
| `Paint`, `Shiny`, `Glow` | skin and paint; metal and glass; lamps |

- The colour of a vertex stays the main colour. A layer makes it lighter and darker by equal parts.
- A layer covers 0.4 to 4.6 m and then repeats. Broad stains from the other pattern hide the repeats.
- A test checks that all layers tile and keep the brightness.

## Tools

![Tools](../../docs/art/tools.jpg)

- `tools` has the things that the neighbours use. All sizes are in metres and all of them are built once.
- Tools are home-made. Show what each part was before: bicycle wheels, a washtub, bed springs.
- `catapult`, `plane` and `hands` have joints. Their `pose` function returns the matrices, as for characters.
- The other tools do not have joints. The origin of a load is its middle, because it turns when it falls.
- A rock in the hand is smaller than in flight. If not, it hides the target.
- The hands stay in the lower half of the picture. Only a throw and a hammer blow go higher.
- The test `models_stay_small` has a triangle limit for each tool.

## Limits

These are ceilings for the whole screen, chosen for a 2018 laptop without a graphics card. They are targets until measured on one.

| Item | Limit |
|---|---|
| Triangles on screen | 150,000 |
| Draw calls | 100 |
| Small house / big house | 15,000 / 45,000 triangles, furniture not counted |
| One piece of furniture | up to 1,200 triangles, a large set such as a laid table more; `mole_homes` tests the limit of each |
| Character | 4,000 triangles, 16 joints, one draw call |
| Textures | made at start-up: one 128 x 128 pattern and 16 layers of 256 x 256 with close-up detail; one 1024 shadow map and a kept copy of its still parts |
| Sprites (dust, dirt, sparks) | 256 |
| Downloaded art files | none |

The kept copy holds soil, garden and a standing house. A frame copies it and adds only what moves. While someone digs, it is drawn again at most ten times a second. Such a single frame may pass 150,000 triangles: the mansion then has about 200,000. A piece must move 4 mm before its shadow is drawn again, and thin pieces throw their shadow with one side only.

People have a coarse copy (about a third of the triangles) for shadows and from 22 m on. Everybody but the nearest two gets it from 7 m on, because up to ten people can be in sight at once.

### In the garden

A change of action takes 0.15 s. The renderer does this by itself.

Things in the garden fall into a hole when the soil under their foot goes, and then lean a little. The renderer does this by itself from `set_soil`.

People far away are drawn with fewer triangles, and in a crowd already from 7 m. Their heads keep more of them, because faces matter most.

Dust closer than about 1.5 m fades out, so that it never hides the whole picture.

Not allowed: post-processing passes, real-time reflections, shadow maps for more than one light, image textures, per-frame changes to static models. If a PC is slow, lower the resolution first, then stop redrawing the shadow map.
