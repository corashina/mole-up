---
name: real-time-lighting
description: Implement, tune and diagnose real-time 3D lighting across engines. Use for direct and indirect light, shadows, lightmaps, exposure, HDR glare, bloom, lens flare, material highlights, reflections, refraction, leaks, shimmer and GPU costs.
---

# Real-time lighting

Start with the intended view. Identify what should be readable, what should stay dark, the scene scale, supported renderers and frame budget. Work within the existing material and camera pipeline. For a defect, reproduce it from a fixed pose and along a short camera path before changing anything.

## Find the contribution

Lock exposure, time, animation and noise. Save linear high dynamic range (HDR) color and the displayed frame. Disable post effects and inspect individual passes.

| Symptom | First comparison |
|---|---|
| Bright patch behind a wall | Direct light alone, then indirect light and probes separately |
| Glow survives occlusion | HDR source pixels versus flare overlay and bloom input |
| Highlight slides as the camera moves | Direct specular versus reflected scene color |
| Dark seams appear at distance | Lightmap base level versus lower mip levels |
| Brightness pulses in motion | Locked exposure versus automatic exposure, then temporal history off |

Switch off all contributions, including environment, emission, baked data and cached lighting. In a black reference scene, the world buffer should approach zero. Mask the interface. Restore one contribution at a time. A baked source needs a separate map or a comparison bake to isolate it.

In Three.js these are the switches, all before tone mapping:

| Contribution | Off |
|---|---|
| Runtime lights | `light.intensity = 0`, or `light.visible = false` |
| Ambient and hemisphere fill | Remove the light, or set its intensity to 0 |
| Image-based light | `scene.environment = null`, or `scene.environmentIntensity = 0`; `material.envMapIntensity` only scales a material's own `envMap` |
| Background | `scene.background = new Color(0)` |
| Fog | `scene.fog = null`; fog colour shows with every light off |
| Unlit materials | `MeshBasicMaterial` and unlit shaders ignore lights and show full colour in the dark; use a lit material or make them emissive on a switch |
| Baked light | `material.lightMapIntensity = 0` |
| Emission | `material.emissiveIntensity = 0`; it glows but lights nothing else |
| Shadows | `light.castShadow` and `mesh.castShadow`/`receiveShadow` |
| Post effects | Render without the composer, or capture before it |

Judge darkness by the brightest linear pixel, not the average: a small leak hides in a mean. Read linear light from a float render target (`type: FloatType`) with `readRenderTargetPixels`; Three.js applies exposure and tone mapping only when drawing to the screen. Then check additivity: with exposure fixed, each source captured alone should sum to the capture with all of them on. A mismatch means a contribution is counted twice, missed, or isn't tied to its switch.

Give each source one switch for its emitter, its spill, its bounce and its shadow. A lamp whose lens goes dark while its pool stays lit, or the reverse, is a leak waiting to be reported.

## Get materials right before lighting them

- Colour textures (base colour, emissive) use `SRGBColorSpace`; data maps (normal, roughness, metalness, AO) use `NoColorSpace`. Decoded twice, sRGB 0.5 becomes 0.04: too dark, with crushed colour. Not decoded, it stays 0.5: washed out. Decoded once, it's 0.21.
- Keep linear albedo between about 0.04 and 0.8. Pure white or black hides exposure and bounce faults. Non-metals have metalness 0; fractional metalness is for blends, not tuning.
- An emissive surface glows but lights nothing. Pair it with a light or a baked contribution on the same switch.
- Lightmaps on a second UV set need `lightMap.channel = 1`; every map defaults to channel 0.
- A black emissive lens still reflects other lights through its specular. Expect a trace, not zero, when a neighbour is on.

## Build light and shadow together

Use a directional light for distant illumination, a point or spot for a compact source and an area light for broad highlights or soft shadows. Match the visible emitter to its lighting proxy. Check whether emissive materials contribute through baking or dynamic global illumination before adding a proxy. Count each path once.

Prefer native attenuation and physically based shading. For a custom finite-range spot, use this scene-relative irradiance approximation. Let L point from surface to source, A point down the beam and N be the surface normal, all normalized in the same space. Use positive range R and softening radius r in scene units. Guard zero distance before normalizing.

```text
window = max(0, 1 - (distance / R)^4)^2
cone = smoothstep(cos(outerHalfAngle), cos(innerHalfAngle), dot(A, -L))
E = intensityRGB * visibility * cone * window * max(dot(N,L), 0)
    / (distance^2 + r^2)
```

Use a smaller inner angle than outer. Set cone to one for an omnidirectional source. For Lambertian diffuse multiply E by linear diffuse reflectance divided by π. If the engine already applies the cosine or falloff, omit the duplicate factor. Check near clipping, midrange detail and far reach separately. Double intensity at fixed range before adjusting reach.

For opaque blockers, compare receiver depth in light space with the nearest caster depth. Tighten the shadow frustum, start with small slope-aware bias and increase only until self-shadow speckles clear. If contact shadows detach, reduce bias or improve texel density. Filter neighboring comparison results for softer edges. Preserve gaps in proxy geometry and test moving casters across shadow boundaries. Check light and blocker list capacity under load.

## Bake and export indirect light

Separate static receivers from moving objects. Bake indirect light alone when runtime lights supply direct illumination. Give static surfaces non-overlapping lightmap UVs with padding that survives mip reduction. Use irradiance probes for moving receivers and sample both sides of thin partitions to detect leakage.

Run a low-sample bake before committing the full budget. Inspect atlas occupancy, seams and clipped regions. Compare decoded compressed maps against a lossless reference in shadowed crops. Check texture color spaces, UV channels, material bindings, block alignment and actual uploads on each backend. Remove temporary bake nodes. Invalidate stale probes and maps when lights or geometry change.

Bake each switchable source to its own map, or leave it out of the bake and light it at runtime. A lamp baked into the shared map can't be switched off, so it fails the darkness check. In Three.js, check the lightmap's colour space against how the baker wrote it (8-bit PNG is usually sRGB-encoded; HDR or EXR is linear), and calibrate `lightMapIntensity` once against a runtime light of known strength rather than by eye. Re-run the darkness and additivity checks after every rebake.

## Implement glare and exposure

1. **Bloom from visible radiance.** Use the depth-tested HDR scene including bright reflections, before tone mapping and UI. For linear sRGB compute luminance Y with weights (0.2126, 0.7152, 0.0722). In other working spaces use their luminance coefficients. For threshold T and knee k between zero and T, extract a smooth excess.

   ```text
   q = clamp(Y - T + k, 0, 2*k)
   excess = max(Y - T, q*q / (4*k))
   bright = rgb * excess / max(Y, epsilon)
   ```

   Use positive k or take max(Y - T, 0) for a hard cutoff. Express T and k in the same exposure space as the input. Downsample with normalized filters, blur at several scales and upsample with weights summing to one. Combine a controlled fraction with HDR color before tone mapping once. Start at half resolution. Tune spread separately from gain. A broad, faint blur can simulate veiling glare.
2. **Lens flare from a visible source.** Project its center, reject points behind the camera and compare several samples across its apparent disc with scene depth in matching units. Account for reversed depth. Multiply flare strength by the visible fraction and, for a beam, its angular response toward the camera. Place optional ghosts along the line through the optical center. Fade at frame edges and clear stale visibility on cuts. A fully hidden source should lose its direct flare even when a real reflected highlight still blooms.
3. **Exposure over time.** Meter scene luminance before glare and UI. Trim extreme histogram tails, bound the target in stops and approach it using `EV += (targetEV - EV) * (1 - exp(-dt/tau))`. Use seconds and positive time constants. Tune response to bright and dark transitions independently. Log exposure at entry, during recovery and after settling. Offer reduced glare for comfort.

   Exposure as a multiplier is `2 ** EV`: positive EV brightens. Cap the highest EV, so a scene with every source off stays dark instead of being lifted into grey. Exposure scales what's lit and can't create light: doubling it brightens a lit midtone on screen while the linear capture stays the same. Read the meter from a small, downsampled target every few frames; reading the full frame back each frame stalls the GPU.

## Implement reflections and refraction

Use the material's specular response for direct highlights. For reflected scenery, choose the cheapest source that preserves the required motion and visibility.

- **Local probes** provide a stable baseline. Capture linear HDR surroundings without the receiver, prefilter cubemap levels by roughness and sample along `reflect(-V,N)`, where V points toward the camera. Apply the engine's specular BRDF integration once. For interiors intersect the reflected ray with the probe box and sample from capture center toward that hit. Blend overlapping probes within compatible spaces.
- **Screen-space reflections** add moving detail. Offset the ray origin from the surface, march in view space, project each step and compare with linearized scene depth. Refine a depth crossing and reject excessive thickness, backfaces and off-screen samples. Sample scene color before reflection composition. Fade confidence near edges and on uncertain hits. Blend with the probe using `mix(probe, hit, confidence)`. Reject reprojected history where depth or normals change.
- **Planar reflections** suit a flat mirror or water surface. Mirror the camera across the plane, correct winding, clip geometry on the wrong side and exclude the reflector to prevent recursion. Project the capture onto the surface. For custom materials filter the capture by roughness explicitly. Bound normal distortion at silhouettes. Reduce capture resolution or update rate only after checking motion.
- **Traced reflections** can include off-screen moving geometry. Limit ray count and bounce depth, denoise with motion-aware history and provide a probe fallback for unsupported hardware.

For transparent surfaces, sample transmitted color separately along a refracted direction. Reject foreground depth leaks, attenuate by path length and blend reflection and transmission with Fresnel weighting. Use reflection alone for total internal reflection. Inspect grazing views, frame edges and occlusion with the camera moving. A reflected object may remain visible after its direct image leaves the frame.

## Fit the frame budget

Measure before and after each lighting change on the slowest target, with the same camera path. In Three.js, `renderer.info.render.calls` and `.triangles` include shadow passes, but reset on every `render` call, so with bloom or other passes they count only the last. Set `renderer.info.autoReset = false` and call `renderer.info.reset()` once at the start of each frame.

| Cost | What to do |
|---|---|
| Shadowed lights | Each spot or directional shadow redraws its casters; a point light's shadow redraws them six times. Shadow few lights; bake or fake the rest |
| Static shadows | Set `renderer.shadowMap.autoUpdate = false` and `needsUpdate = true` only when a caster or light moves |
| Shadow map size | Start at 1024; raise only where texel size shows, and tighten the shadow camera first |
| Light count changes | Toggling `light.visible` or `castShadow` changes the shader's light count and compiles new programs on first use: a hitch. Prewarm with `renderer.compile` in each state, or set intensity 0 instead |
| Resolution | Cap pixel ratio at 2; render bloom at half resolution or lower |
| Draw calls | Merge static receivers by material; instance repeated fixtures |

Time CPU and GPU separately, and frame pacing apart from both. A software renderer in headless tests measures correctness, not speed. For a hitch blamed on lighting, follow [the frame-hitch method](references/frame-hitch.md) before changing a light.

## Verify and report

Compare matched crops with one variable changed. Measure linear brightness changes in a lit region and a protected control. Check clipping in the displayed image. Restore normal camera motion, adaptation and post effects. Move an object behind a blocker, pan across reflections and vary roughness. Check for flicker, doubled edges, trails and sudden cutoffs.

Record build, assets, camera path, backend and hardware. Compare frame intervals and per-pass GPU timings separately. Match samples by rendered frame ID, distinguish missed presents from simulation stalls and repeat runs without profiling overhead. Report the visible result, cost, tradeoffs and untested cases.

## Mistakes to avoid

- **Changing reach to fix brightness** also changes which surfaces receive light. Hold range and exposure fixed, sweep intensity and compare a distant control.
- **Hiding a leak by dimming the source** weakens the intended light too. Inspect the shadow pass for omitted wall edges. Restoring one missing blocker reduced a measured red increase from 4.8 to zero on an 8-bit capture.
- **Lighting the dark with fill.** An ambient or environment term with no visible source lifts every shadow and hides leaks. Light the dark with sources the player can see.
- **Fixing a missing light with exposure.** Exposure scales what's there. An unlit area stays unlit, and everything already lit clips first.
- **Tying the emitter and its spill to separate switches.** The lens goes dark and the pool stays, or the reverse. Drive both from one level.
- **Compressing all textures alike** cost 26–67% of shadow detail in one bake. Keep PNG lightmaps as a reference. Try KTX2 on direction maps first. For BC7 on WebGPU, pad base dimensions to multiples of four, correct the UV scale and verify the upload. A misaligned map rendered black in one test.
