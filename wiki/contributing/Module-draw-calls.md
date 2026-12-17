# Module: draw_calls

*Category: [Module reference](Modules)*

The thin 3D drawing layer. The original game used Direct3D only to fill triangles: every vertex
arrived already transformed, lit and clipped. This module keeps that boundary. The scene code
calls it to draw a fan of screen-space vertices, set a render state or a texture, or lock a
texture to write its pixels, and it notes the call as a drawing command for a
renderer ([`render`](Module-render)). Every texture is 32-bit.

## State

`DrawCalls` (`src/draw_calls/owner.rs`), a field of the graphics owner (`Gfx::draw_calls`). It holds the 3D
settings (`DrawSettings`, `src/draw_calls/settings_store.rs`). Each drawing thread keeps its own cache of
render states (`states/render_cache.rs`), its noted drawing (`fans/noted.rs`) and its vertex scratch
(`fans/vertices_store.rs`).

## Main entry points

| Item | File | What it does |
| --- | --- | --- |
| `Vertex` | `src/draw_calls/fans/mod.rs` | The vertex the layer takes: screen position, depth, colours, texture coordinates. |
| `draw_fan` | `src/draw_calls/fans/draw_fan.rs` | Draws a triangle fan, clipped to the screen. |
| `set_render_state` | `src/draw_calls/states/set_render_state.rs` | Sets one render state (blending, depth test, fog ...), skipping repeats. |
| `set_texture` | `src/draw_calls/states/set_texture.rs` | Chooses the texture for what is drawn next. |
| `lock_texture_in` | `src/draw_calls/texture_store/lock_texture.rs` | Gives access to a texture's pixels (for uploads and the mud). |
| `draw_hud_batch` | `src/draw_calls/fans/draw_hud_batch.rs` | Draws the HUD's gathered triangles in one call per texture. |
| `copy_screen_to_texture` | `src/draw_calls/texture_store/copy_screen_to_texture.rs` | Copies the drawn picture into a texture. |
| `Cache` | `src/draw_calls/states/render_cache.rs` | The states and texture currently set, per drawing thread. |
| `flush`, `take_noted`, `put_noted` | `src/draw_calls/fans/noted.rs` | Hands the noted drawing to the renderer, or moves it between drawing parts. |
| `Call`, `note` | `src/draw_calls/fans/recorder.rs` | A record of the calls made, for tests. |

## How it is laid out

Three folders under `src/draw_calls/`, one function per game call, plus the shared stores:

- `states/`: the render states and the current texture each drawing part keeps, the runs of states
  carried between parts, and the scene's beginning and end (`scene_layer.rs`).
- `fans/`: fans, strips and triangle lists, the vertex scratch, and the noted drawing (`noted.rs`,
  `note_fan.rs`).
- `texture_store/`: the texture records' formats, the levels' memory, allocating and releasing,
  locking, loading a video texture and the mirror's copy.
- `handles.rs`: the few tables the drawing threads and the platform's callbacks read (the texture
  records and descriptions, the presented picture's place); everything else of the graphics owner is the
  game's thread's alone.

## Calls and callers

Called by [`scene`](Module-scene), [`effects`](Module-effects), [`race`](Module-race) and
[`hud`](Module-hud). It calls `fans::noted`, which builds the command list that
[`render`](Module-render) draws.

## Related pages

[Drawing a frame](Drawing-a-frame).
