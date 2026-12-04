# Module: platform

*Category: [Module reference](Modules)*

Everything between the game and the computer. It is the crate `rc2k_platform/` (the game uses it as
`crate::platform`). The game's own code never calls SDL or the
operating system directly; it calls this crate, which keeps the meaning each service had for
the original game (what a call leaves behind, what it answers) and does the work with SDL3
or the standard library. If you are porting to a new system, this is the folder to read.

## State

Its own statics, not an owner: the sound device and its buffers (`rc2k_platform/src/sound.rs`),
the frames' pace and timing counters, the controllers' backend. The window and the screen's
pixels (`Screen` in `src/shell/screen.rs`) and the list of drawing commands being built
(`src/draw_calls/fans/noted.rs`) belong to the program's side, since they need the game's types.

## Main entry points

| Item | File | What it does |
| --- | --- | --- |
| `choose_screen_modes`, `set_mode_now` | `src/shell/screen.rs` | Screen modes: which exist, and switching to one. |
| `lock_surface`, `unlock_surface`, `show_frame_now` | `src/shell/screen.rs`, `src/shell/frame.rs` | Access to the screen's pixels (`shell::screen`), and putting the finished picture on the window (`shell::frame`, which calls the platform's window and renderer wrappers) (a frame of another size than the window's, the menus' 800 x 600, is fitted by `rc2k_core::gfx::screen_fit`). |
| `frame_shown`, `set_display` | `rc2k_platform/src/pacing.rs` | The frames' pace: after a frame is shown, the wait until the next one is due, on the display's refresh or by the graphics page's frame limit. |
| `pump` | `src/shell/events.rs` | Handles the window's and the devices' events (the game-facing half: see [`shell`](Module-small-modules)). |
| `flush`, `take_noted` | `src/draw_calls/fans/noted.rs` | Where the 3D layer's calls become drawing commands for a renderer (see [`draw_calls`](Module-draw-calls)). |
| `open_device`, `create_buffer`, `play`, `set_volume` ... | `rc2k_platform/src/sound.rs` | Sound buffers (handles of type `Buffer`; a failed call answers with a `SoundError`) and their mixing into SDL's stereo output. |
| `SdlBackend` | `rc2k_platform/src/input.rs` | Controllers, wheels and force feedback through SDL (gamepads opened and closed as SDL reports them). |
| `Backend`, `DeviceInfo`, `Reading`, `Effect` | `rc2k_platform/src/pad_backend.rs` | What a controller gives and takes, as values; `input::pad` asks the backend that `SdlBackend` registers. |
| `play_film` | `src/shell/film.rs` | Plays a film: reads the file's container, decodes with `rc2k_core::film`, shows the frames and plays the sound. |
| `spawn`, `Event`, `wait` | `rc2k_platform/src/sync.rs` | Threads and the events they wait on. |
| `ticks`, `local_time`, `message_box` | `rc2k_platform/src/os/mod.rs` | Operating-system facts, with `os/windows.rs` and `os/unix.rs` behind them. |
| `caps`, `pointer` | `rc2k_platform/src/caps.rs`, `pointer.rs` | What the build can do (`NETWORK`, `STEAM`, `FOLDERS`, `CAMERA`, ...) and how the player points (mouse or finger), asked by the pages instead of a `cfg`. |
| `Handlers` | `rc2k_platform/src/ffi/process.rs` | What the platform asks of the program (ending on a refusal, the fault report), registered once at start. |
| `open_screen`, `present`, `pad_mapping` | `rc2k_platform/src/handheld.rs` | The Anbernic handheld's screen and built-in pad. |
| `note_span`, `note_frame_shown`, `start_sampler` | `rc2k_platform/src/timing.rs` | The frames' timing counters and the optional sampler; `shell::timing_report::report_timing` writes them to the log. |

## How it is laid out

One file per service, as in the table. `os/` holds what differs between Windows and the
Unix-like systems. `ffi/` holds the safe wrappers over C libraries, one module each, and all the
unsafe code that talks to them: `sdl.rs`, `sdl_gpu.rs` (the GPU renderer's API), `sdl_input.rs`,
`sdl_camera.rs`, `sdl_clipboard.rs`, `gl.rs`, `imgui.rs` (the debug window), `steam.rs`, `mdns.rs` and
`dns_sd.rs` (finding network games), `win32.rs`, `unix.rs`, and the phone and handheld parts
(`android.rs`, `android_java.rs`, `phone_vibrator.rs`, `vibrate.rs`, `photo_library.rs`,
`linux_handheld.rs`). `ffi/web.rs` and `web_pads.rs` (the browser's gamepads copied into SDL's
virtual joysticks) are the browser build's part, `ffi/arch.rs` holds the few processor-specific
pieces, `ffi/process.rs` the handlers for ending the program and reporting a fault, and `event.rs`
SDL's events decoded into the few kinds the game looks at. Beside them: `touch.rs` (the touch
screen's virtual gamepad), `safe_area.rs` (a phone's notch and corners), `window_mode.rs` (window,
full screen, borderless), `discord.rs` (the Discord status), `icon.rs`, `android.rs` (the Android
build's start) and `pool.rs` (blocks of bytes made at run time).

## Calls and callers

It hands drawing to [`render`](Module-render) and takes pixel formats from [`gfx`](Module-gfx).
It is called by [`shell`](Module-small-modules) (which joins it to the game), [`audio`](Module-audio),
[`system`](Module-system), [`menu`](Module-menu), [`render`](Module-render), [`net`](Module-net),
[`input`](Module-input) and `threading`.

## Related pages

[Porting to a new platform](Porting-to-a-new-platform), [Drawing a frame](Drawing-a-frame),
[Films](Films), [Controllers](Controllers), [Building from source](Building-from-source).
