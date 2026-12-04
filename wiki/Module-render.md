# Module: render

*Category: [Module reference](Modules)*

The renderers. By the time drawing reaches this module it is a list of simple commands: draw
this fan of screen-space vertices with this texture and these states, clear the depth buffer.
A **backend** turns the list into pixels. There are three, and they are arranged to give the
same picture.

## State

Its own statics in `src/render/mod.rs` (the spare command lists, whether the GPU holds the frame),
the changed textures in `src/render/textures.rs`, and each backend's own state.

## Main entry points

| Item | File | What it does |
| --- | --- | --- |
| `Backend` | `src/render/mod.rs` | The trait a renderer implements. |
| `Command`, `CommandList` | `src/render/mod.rs` | A frame's drawing as data. |
| `decide`, `Wish`, `wanted` | `src/render/choice.rs` | Chooses the backend (`--renderer` and `RC2K_RENDERER` can force one; the options file's renderer is the weakest source). |
| `Gpu` | `src/render/gpu.rs` | The desktop GPU backend, on SDL's GPU API (Vulkan, Metal). |
| `Gpu` | `src/render/gles.rs` | The OpenGL ES backend of the handheld, and the OpenGL 3.3 one on the desktop. |
| `batched`, `run` | `src/render/gl_batching.rs` | Prepares the OpenGL ES backend's batches on a helper thread. |
| `Software` | `src/render/software.rs` | The software backend: splits the picture into tiles over the processor's cores. |
| `render_scale`, `flush_scale` | `src/render/mod.rs` | The graphics page's share of the screen's size the race's 3D is drawn at; each backend draws the 3D into a smaller or larger frame and brings it back to the screen's size, enlarging it below 100 % (the nearest pixel, or `rc2k_core::gfx::sharp_scaling`'s blend across the pixels' edges when chosen: `gpu/sharp.rs`, the OpenGL one's `SHARP_FS`) and averaging it down above (`small_frame.rs` for the software one; the GPU ones blit between the screen's target and a second one). The sizes, the targets a flush's 3D goes through and the order of the passes are one pure plan for every backend (`rc2k_core::gfx::scaled_frame`): the backends only make the targets and record its steps. |
| `sampling` | `src/render/sampling.rs` | The graphics page's anisotropic filtering, anti-aliasing and sharp scaling choices, what the running renderer takes at most (`Limits`, set by the GPU API and desktop OpenGL backends when they start), and what the choices come to (`anisotropy`, `samples`). The GPU API backend draws a flush's 3D through multisampled targets and resolves into the frame's own (`gpu/multisample.rs`), the OpenGL one likewise (`gles/multisample.rs`); the samplers are made with the anisotropy. |
| `menu_high_percent`, `set_menu_high` | `src/render/mod.rs` | The menus' 3D at the window's size: the percent of the menu frame's size its place in the window has, times the 3D's share (set by the platform when it shows the frame). A GPU backend draws a menu flush's 3D (the plan's `High` frame) into larger targets (`MenuHigh` in `gpu.rs`, `HighTarget` in `gles.rs`) as well as into the frame, keeps a copy of the frame as it was right after that 3D (`kept`), and at the frame's end shows, per pixel, the larger picture where the frame still equals that copy and the frame's own enlarged picture where text or buttons were drawn over the models since (`shaders/merge.frag`, `MERGE_FS`). |
| `draw_fan` | `src/render/rasteriser.rs` | The rasteriser itself: fills a fan's triangles into a tile. |
| `Batches` | `src/render/batches.rs`, `src/render/batches/` | Groups the commands into runs that share a pipeline and texture, the same for every GPU backend. A fan drawn like the one before joins its batch directly; a cut-out and the layer over it can be one draw (on the handheld's OpenGL ES, where the shader may read the target it draws on). |
| `mirror.rs` | `src/render/mirror.rs` | The rear-view mirror's picture kept on the card: where the backend can, it is stretched into its own texture and passed on without being read back to the processor. |
| `background.rs` | `src/render/background.rs` | The 2D picture under and over the 3D when the GPU holds the frame; `bring_up_noted` hands a flush the picture (`Picture`) when the backend's texture does not hold it already. |
| `TextureStore`, `texture_as_bgra` | `src/render/textures.rs` | The textures the game has written or let go of, a noted texture's pixels as bytes of 0xAARRGGBB, and the one rule both GPU backends use for what a flush brings up (a texture not held, written since, or held at another size). |
| `Flusher`, `FlushPlan` | `src/render/flush.rs` | One flush's inputs made once on the game's thread for both GPU backends: the textures to bring up, the canvas's written runs, the 2D quads, the background (`Underlay`) and the 3D's scale. The Vulkan backend draws the plan inline; the OpenGL one's game side sends it down its channel (`Part`). |
| `dump_if_asked`, `hash_if_asked` | `src/render/dev/dump.rs` | Writes or hashes frames for the picture checks. |
| `switches`, `DevSwitches` | `src/render/dev/mod.rs` | The developer switches (`RC2K_DUMP`, `RC2K_FAN_HASH`, `RC2K_SEETHRU_*`, `RC2K_GPU_CUT`, `RC2K_GPU_TIME`, `RC2K_BACKGROUND_CHECK`, `RC2K_CHECK_SAME`, `RC2K_CANVAS_CHECK`), read once; each harness has one entry point that the draw paths call. |

## How it is laid out

`mod.rs` is what every backend agrees on. `gpu.rs` + `gpu/` and `gles.rs` + `gles/` are the
two GPU backends (`quads.rs` / `layer2d.rs` draw the 2D layer as textured quads).
`software.rs`, `rasteriser.rs` and `rasteriser_neon.rs` (the ARM version of its inner loops)
are the software one. `shaders/` holds the shader sources and their compiled forms
(`tools/compile_shaders.sh` rebuilds them). The developer harnesses (`dev/`: `check.rs`, `dump.rs`, `gpu_cut.rs`, `gpu_time.rs`,
`seethru.rs`) are off unless their `RC2K_*` switch is set.

## Calls and callers

It is fed by `draw_calls::fans::noted` and uses [`gfx`](Module-gfx) for pixel formats and the 2D
picture. Nothing in the game's logic calls it directly.

## Related pages

[Drawing a frame](Drawing-a-frame), [Porting to a new platform](Porting-to-a-new-platform),
[Running and options](Running-and-options).
