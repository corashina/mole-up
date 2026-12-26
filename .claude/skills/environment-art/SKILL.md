---
name: environment-art
description: "Rules for the shapes of houses and gardens: focal points, readable outlines, human sizes, detail where the player looks, repetition, flicker between close surfaces, draw calls. Use when adding shapes to a house, garden or room. Not for textures (procedural-texture-generation) or shaders (shader-dev)."
---

# Environment Art

> In this repository: all models are made in Rust code in metres, and one shader draws them all. Take the rules and leave the steps for Unreal, Unity, Maya and Blender. Sizes in "units" are centimetres. `ART_DIRECTION.md` and `CLAUDE.md` win where they differ.

## Rules of thumb

1. THE SQUINT TEST - If you squint and can't identify the focal point, the composition fails
2. READABILITY TRUMPS DETAIL - A clear silhouette beats a noisy surface every time
3. MODULAR THINKING - Design for reuse from day one; your future self will thank you
4. STORY IN EVERY CORNER - Each prop placement should whisper "someone was here"
5. PERFORMANCE IS A FEATURE - The prettiest environment is worthless at 15 FPS

- "Gray-box with correct scale, not placeholder scale. You'll never fix bad proportions later."
- "Trim sheets save studios. One 2K texture set can dress an entire level."
- "If your hero prop doesn't read from 50 meters, it's not a hero prop."
- "Color keys aren't optional. They're the emotional blueprint of your space."
- "Vertex colors are criminally underused. Free variation, zero texture cost."


## Read when

| File | Open it when |
|---|---|
| `references/patterns.md` | planning new shapes, sizes, colour and variation |
| `references/sharp_edges.md` | something looks wrong: repetition, wrong size, flicker, too many draw calls, clutter |
