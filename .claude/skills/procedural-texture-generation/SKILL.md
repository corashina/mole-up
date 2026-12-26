---
name: procedural-texture-generation
description: "Method for textures made in code: real sizes first, tileable noise, cells, cracks, normal and shine from one height, wear and dirt masks, seam checks. Use when changing detail.rs or texture.rs, or for visible seams, repetition, blurry or sparkling surfaces. Not for effects (shader-dev)."
license: MIT
metadata:
  author: cbevss
  version: "1.0.0"
  collection: cinematic-production-skills
  category: advanced-visual-effects
---

# Procedural texture generation

> In this repository: the surfaces are written in Rust, in `crates/wars_art/src/detail.rs` and `texture.rs`. Take the method and the numbers from this skill. Its Python and Blender scripts, presets and examples were not copied, so read every mention of one as "do the same in Rust". Green is up, as in WebGL.

Make texture sets from functions: deterministic, tileable, at any resolution, with every map derived from one height field so they agree. Core principle: **decide real sizes first** (metres per tile, metres of relief), build height, derive the rest, and test the tile instead of trusting it.

## Settle first

Read the project before asking: existing texture folders and naming, the renderer or engine, its normal-map convention, target resolution. Then ask only what is missing:

1. What surface, and how large is one tile in real units?
2. Closest view: how many output pixels cross one tile? (sets resolution)
3. Consumer: Blender, glTF, Three.js, Unity (all OpenGL +Y normals) or a DirectX-convention tool?
4. Does it need to tile? (almost always yes) How many repeats will be visible at once?

## Choose the approach

| Need | Use | Avoid |
|---|---|---|
| Soft organic variation | fBm of Perlin or simplex | value noise (blocky, visible grid) |
| Cells: stone, leather, hammer marks | Worley F1 or `edge` | `F2 - F1` when line width must be even |
| Cracks, grout of constant width | Worley `edge` (bisector distance) | thresholding F1 |
| Veins, flow, erosion, to hide the lattice | domain warp | more octaves |
| Brushed, grain, strata | unequal cells, e.g. `[3, 128]` | stretching a square texture |
| Manufactured shapes: panels, rivets, weave | distance fields with wrapped coordinates | noise |
| Fractional feature count must tile | `torus_perlin` (4D) | lattice wrapping, which needs whole cells |
| Look exists only as Blender nodes | bake with 4D textures on a torus | baking 2D or 3D procedurals and hoping they tile |
| Effect moves over time | hand over to `procedural-vfx` | baking image sequences here |

## Workflow

1. **Size it.** Fix `tile_size_m`, `height_amplitude_m`, resolution. Texels per metre = size / tile. Cells = tile size / feature size, whole numbers. *Check:* the smallest feature spans at least 4 texels (hard floor 2).
2. **Build height** from 2 to 5 layers, large shapes first. Copy a preset from `templates/presets/` or call `scripts/noise.py`. *Check:* values stay in 0..1 (`height_clipped_share` near 0).
3. **Colour and roughness from the same layers**, so dirt sits in creases and polish on crests. Metallic is 0 or 1 except in transitions. *Check:* no preset warnings about albedo range.
4. **Derive** normal and AO from height, never paint them separately.
5. **Export** with the right depth and colour space (table below). Use `--normal-bits 16` when the script warns about few normal levels. *Check:* `manifest.json` lists the maps, and its `measured` block is inside the limits in `references/quality-control.md`.
6. **Test tiling.** `scripts/seam_test.py` on every map, then look at a repeat. *Check:* all PASS.
7. **Look at it lit**, at grazing angle, at the closest and farthest shot distance (`scripts/blender_preview.py`). *Check:* relief reads the right way up; no obvious repeating landmark.
8. **Hand over** with tile size and normal convention stated; wiring is `photorealistic-materials`.

## Maps and colour space

| Map | Bits | Data | Notes |
|---|---|---|---|
| Base colour | 8 | sRGB | no lighting, shadows or AO painted in; dielectrics 30..240, metals brightest channel 170..255 |
| Normal | 8 or 16 | linear | +X right, +Y up (OpenGL); 16-bit for gentle relief |
| Roughness, metallic, AO | 8 | linear | |
| Height | 16 | linear | 8-bit height produces terraces |
| ORM | 8 | linear | R occlusion, G roughness, B metallic (glTF) |

## Rules and reasons

- **Sample pixel centres**, `(i + 0.5) / n`. `linspace(0, 1, n)` includes both ends and repeats a column at the seam.
- **Tiling is periodicity, not matching edges.** The last and first columns should differ by one ordinary texel step. Equal edges or mirrored quarters are defects.
- **Whole-number cells and lacunarity.** A lacunarity of 2.01, a common anti-grid trick, breaks the tile; give each octave its own seed instead.
- **Stop octaves at about 2 to 4 texels per cell.** Beyond that they alias into grain that changes with resolution.
- **Every neighbourhood operation must wrap**: blur, derivatives, AO, dilation. One clamped filter reintroduces the seam.
- **Green up or green down is decided by the consumer.** glTF, Blender, Unity, Godot: up. Flip green for DirectX-style tools; never flip red.
- **Normal strength comes from units**: slope = height difference x amplitude / texel size. A "strength" slider changes meaning with resolution.
- **Write data maps with no colour profile** and load them as Non-Color / `NoColorSpace`.
- **Keep the recipe, not only the pixels.** Commit preset and seed; regenerate at any size.

## Failure, cause, fix

| Failure | Cause | Fix |
|---|---|---|
| Line at every repeat | non-periodic noise, fractional cells, clamped filter | periodic lattice; `np.roll`-style wrapping |
| Doubled row or mirrored look | endpoint included; mirroring | pixel centres; true periodicity |
| Bumps look like dents | wrong green convention | flip green once, label the file `_dx` or `_gl` |
| Stair-stepped normals | 8-bit height | keep height 16-bit or float to the last step |
| Flat or banded normal map | tiny relief in 8 bits | `--normal-bits 16` |
| Material too contrasty or washed | data map read as sRGB, or colour read as linear | set colour space per map |
| Sparkle at distance | normal detail smaller than a pixel | fewer octaves; `maps.toksvig_roughness` for mips |
| Obvious repetition | one large landmark per tile | remove low-frequency outliers; larger tile; macro variation in the shader |
| Cell borders of uneven width | `F2 - F1` | the `edge` feature |

## Acceptance criteria

- `seam_test.py` exits 0 on every map.
- A second run with the same preset, seed and size gives identical file hashes on the same machine.
- Height is 16-bit with under 0.1 % of texels clipped; base colour is the only map tagged sRGB.
- Preset validation reports no warnings, or each one is explained.
- Normal convention, tile size and amplitude are recorded next to the files.
- A lit render shows relief with the correct orientation.

## Read when

| File | Open it when |
|---|---|
| `references/fundamentals.md` | writing or judging noise code, choosing cells, octaves, bit depth or units |
| `references/advanced-techniques.md` | warping, wear masks, mip roughness, anti-repetition, material recipes |
| `references/troubleshooting.md` | something looks wrong or a script fails |
| `references/quality-control.md` | signing off a set |
| `references/sources.md` | a claim needs checking |
