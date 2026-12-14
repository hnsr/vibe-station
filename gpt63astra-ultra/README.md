# Switchyard

A native Rust and Vulkan renderer for a procedural industrial rail district. Fly from the tracks to the station roof, change the fog and exposure, or generate another yard. The scene, lights and materials are built from code. The PNGs below are captures from the renderer. The executable needs no external models, textures or reference images.

![View from the tracks at seed 42](renders/approach.png)

## Run

Use a recent stable Rust toolchain, Cargo, a Vulkan loader and a Vulkan driver. The windowed viewer also needs a desktop session. On Linux it supports Wayland and X11. The renderer uses only the Vulkan backend of `wgpu`. A Vulkan software driver such as Mesa Lavapipe works for offline rendering.

```sh
cargo run --locked --release
```

The title shows the current seed, samples per pixel (spp), exposure and haze. The image refines continuously when the camera is still. The first few samples can be grainy, especially on the tracks and under the canopy. Let the view settle for 128–256 spp before saving. Changing exposure preserves accumulated lighting.

| Control | Action |
| --- | --- |
| Hold left mouse and drag, or use arrow keys | Look around |
| W A S D | Fly forward, left, back and right |
| Q / E | Descend / ascend |
| Shift | Fly faster |
| Mouse wheel | Change field of view |
| 1 / 2 / 3 / 4 | Station exterior, platform, track level, aerial |
| Home | Restore the launch camera and lens settings |
| R | Generate the next seed |
| [ / ] | Decrease / increase fog density |
| − / = | Adjust exposure by a quarter stop |
| Space | Pause or resume progressive refinement |
| M | Toggle a cheaper preview while navigating |
| P | Save a timestamped PNG to `captures/` |
| F11 / Esc | Toggle fullscreen / quit |

Hardware GPUs default to the full integrator during motion. Software adapters default to a coarse navigation preview. Once motion stops, both use full-resolution accumulation. Preview pixels never enter the accumulated image.

## Render without a window

These commands reproduce the included views. They overwrite the named PNGs.

```sh
cargo run --locked --release -- --render renders/approach.png --width 2560 --height 1440 --samples 256
cargo run --locked --release -- --render renders/platform.png --view 2 --width 1600 --height 900 --samples 192
```

![Platform and wet concrete under the canopy](renders/platform.png)

For a different district and a clearer view of the factories, try an aerial frame with less haze.

```sh
cargo run --locked --release -- --render captures/yard.png --seed 731 --view 4 --fog 0.45 --width 1920 --height 1080 --samples 128
```

Use `--camera X,Y,Z,YAW,PITCH` for a custom view. Coordinates are in metres with Y up. Yaw zero looks along negative Z, positive yaw turns right and positive pitch looks up. Angles and vertical `--fov` are in degrees. The lens takes a focus distance and aperture radius in metres. Set `--aperture 0` for a pinhole. Run with `--help` for all options.

Output is an sRGB PNG. The accumulation buffer supports up to 8,388,608 pixels and a maximum side of 8192, including 3840 × 2160. Larger window surfaces display a scaled image. Headless output rejects dimensions beyond the limit.

## Rendering and generation

- [Scene generation](src/scene.rs) uses separate deterministic random streams for the [station](src/station.rs), [railway](src/rail.rs) and [industrial district](src/district.rs). The default seed keeps the station at the centre of a roughly 190 × 225 metre district. Seeds change the lots, plant equipment, cladding, fixtures, track wear, ballast and vegetation. The track alignment and main station silhouette stay consistent.
- [BVH construction](src/bvh.rs) partitions the generated triangles on the CPU using a binned surface-area heuristic. The Vulkan compute shader traverses this hierarchy directly, so hardware ray-tracing extensions are optional.
- [Light transport](src/trace.wgsl) combines sampled tube lights, shadow rays, a GGX microfacet model, one diffuse and one glossy secondary ray, procedural skylight, height-dependent haze and shadowed single scattering. It samples a thin lens and jitters primary rays for depth of field and antialiasing.
- [Reconstruction](src/display.wgsl) uses per-pixel radiance moments, geometric normals and depth to reduce noise without blurring across most surface boundaries. A multiscale HDR bloom pyramid, vignette and filmic curve finish the frame.
- [Vulkan orchestration](src/render.rs) serves both the [interactive viewer](src/viewer.rs) and headless captures. WGSL shaders compile through wgpu to SPIR-V at runtime.

The world is finite and static. The camera can fly through geometry. Building shells have exterior detail, with no furnished interiors. Light transport is deliberately bounded, with approximations for sky fill, wet surfaces, bright reflections and haze. Different drivers can produce small pixel differences.

## Checks

```sh
cargo fmt --check
cargo clippy --locked --release --all-targets -- -D warnings
cargo test --locked --release
cargo test --locked --release -- --include-ignored
```

The last command includes a headless Vulkan test for accumulation, exposure, seed changes, resize and PNG readback. The other tests cover deterministic geometry, BVH coverage and clearance around the track and platform.
