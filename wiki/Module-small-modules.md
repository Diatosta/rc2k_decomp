# Module: the small modules

*Category: [Module reference](Modules)*

The small folders and the single files at the top of `src/`, together on one page.

## `errors.rs`: how functions fail

`src/errors.rs` defines the two ways a function of the game refuses to go on, and `Refused`,
which is either of them. Most functions return `Result<_, Refused>`.

| Type | Meaning |
| --- | --- |
| `FatalError` | A condition the game itself treats as fatal, with its error code and message. |
| `BadInput` | The code met a value it cannot handle sensibly (an index outside a table, a damaged file). The program ends with the reason in its log rather than carry on with wrong data. |

## `fatal`: the fatal-error report

Ends the program when an error reaches the top, and shows the game's error report.

| Item | File | What it does |
| --- | --- | --- |
| `raise`, `refused`, `end` | `src/fatal/raise.rs` | Raise a fatal error; turn a `Refused` into the program's end; the one way to stop. |
| `report` | `src/fatal/report.rs` | Builds the report's text. |
| `show_report_at_exit` | `src/fatal/show_report_at_exit.rs` | Shows it as the program leaves. |

## `logfile`: the two logs

The game's own log, `var/logfile.txt`, written as the 1999 program wrote it, and the
program's log, `rc2k.log`.

| Item | File | What it does |
| --- | --- | --- |
| `start_log` | `src/logfile/start_log.rs` | Starts the game's log with its heading lines. |
| `log_text` | `src/logfile/write_line.rs` | Writes a text to the game's log, under its lock and at its level. |
| `log_int`, `log_float`, `log_hex8` | files of the same names | Numbers into the game's log. |
| `log` | `src/program_log.rs` | Writes a line to `rc2k.log`. |

See [Log files](Log-files).

## `math`: vectors, random numbers and exact floats

Small vector helpers (`normalise_vector`, `rotate_point_about_y`), the game's random number
streams (`src/math/next_random.rs`, `seed_random.rs`), and the arithmetic that reproduces the
original's floating point. The 1999 program computed on the x87 unit, whose rounding differs
from ordinary `f32` / `f64` arithmetic; replays depend on every result matching to the last
bit. `X` in `src/math/x87_float.rs` is a float that rounds as that unit did, and
`src/math/x87.rs` holds the operations built on it. Used heavily by
[`physics`](Module-physics), [`effects`](Module-effects) and [`scene`](Module-scene). The
portable sine and cosine are in `rc2k_core::math`.

## `records`: the stage tables

The stages' built-in records: which stages make up which rally, their names' text numbers,
lengths and record holders. `src/records/stages_store.rs` holds the tables
(`StageTables`, `Record`); `find_stage_record` and `find_record_in` look a stage up;
`seal_time` scrambles a time so that a stored record is tied to its entry. Used by
[`menu`](Module-menu) and [`screens`](Module-screens). See [Built-in tables](Built-in-tables).

## `settings`: `var/ral.cfg`

Reads the settings files: lines of `key=value`. `read_settings` (`src/settings/read_settings.rs`)
reads the file and `apply_settings` stores each known key; `read_driver_names` reads the optional file of
computer drivers' names. See [Settings files](Settings-files).

## `shell`: the platform joined to the game

`src/shell/` (layer 5, beside `standalone`) is the code that knows both the platform and the game's
owners, so that `platform/` itself names no game type.

| Item | File | What it does |
| --- | --- | --- |
| `show_frame_now`, `run_frame_now`, `pump_messages_now` | `src/shell/frame.rs` | The frame's end: the game's drawing handed to the renderer, the video's and screenshots' copies, the touch controls and debug window over it, the display's pace. |
| `pump` | `src/shell/events.rs` | The window's, pads', keys' and fingers' events (decoded by `platform::event`) as the quit switch, focus, the pending key, the menus' keys and typed text. |
| `main` | `src/shell/android.rs` | The Android activity's entry: prepares the folder (`platform::android::prepare`) and runs the game. |
| `play_film` | `src/shell/film.rs` | Plays a film (the AVI and MPEG readers, the picture, the sound). |
| `finger`, `tick`, `take_installer_tap` | `src/shell/touch_menu.rs` | A touch screen's gestures as the keys the menus take (touch builds). |
| `follow`, `note_resize` | `src/shell/window_follow.rs` | A window the player resized is taken as the race's size (a running race's frame is made again at it). |
| `report_timing` | `src/shell/timing_report.rs` | The log's line every five seconds on where the time went. |

What `platform/` still reaches up to: the screen-mode and renderer-switching code in `mod.rs` (`choose_screen_modes`,
`set_screen_mode`, the renderer swaps: they read the game's graphics owner and the renderers) and a few single uses
(`input::pad`, `gfx::notice_text`, `install::mac_bundle`). The program's ending and fault report are
reached from below through handlers registered at start (`platform::ffi::process`), and the 3D layer's recorder is
`draw_calls::fans::noted`.

## `threading`: the game's threads

Starts and ends the worker threads the original design has (input, audio, network).

| Item | File | What it does |
| --- | --- | --- |
| `SlotThread`, `ThreadSlot` | `src/threading/thread_slot.rs` | The four threads by name, what each runs, how one is started, and a thread's record. |
| `start_workers` | `src/threading/thread_slot.rs` | Starts the three workers together at start-up. |
| `request_quit_with` | `src/threading/request_quit.rs` | Asks the threads to end. |
| `shutdown_thread` | `src/threading/shutdown_thread.rs` | Waits for them at the game's end. |

See [Threads and shared state](Threads-and-shared-state).

## The single files

| File | What it is |
| --- | --- |
| `src/owners.rs` | `Owners`: one reference to each module's owner, built once by `Owners::build` and passed down the call chain. |
| `src/standalone.rs` | Start-up and shutdown: `run` sets up the platform, builds the owners and walks the start-up steps to `system::main_loop`. |
| `src/bin/rc2k.rs` | `main`: picks the log's name and calls `standalone::run`. |
| `src/lib.rs` | The list of modules, and the crate-wide rule that unsafe code is denied outside the places that allow it one by one. |
| `src/first_run.rs` | The first run: when the program's folder holds no game data, a page asks for the folder or zip it is in (or `--game-data` names it), then goes on in it as an installed game, the installer's source, or an unpacked zip. |
| `src/single_copy.rs` | One copy of the program per game folder (a lock on `rc2k.lock`), unless `--allow-another`. |
| `src/error_dialog.rs`, `src/error_dialog/` | The error dialog: a panel with the message and the ways on, in the game's fonts, where the program would otherwise end with only a log line. |
| `src/video.rs`, `src/video/` | A replay rendered to a video (`--render-replay`), on a clock of its own, and the encoder. |
| `src/remote/` | The test driver's door, always compiled (`mod.rs`): with the `remote` feature `driver.rs` lets `tools/remote.py` drive the game (keys, pad, screenshots, held races) for automated runs; without it `off.rs` holds constants and no-ops with the same signatures. |
| `src/test_support/` | Only in tests: owners for a test thread, snapshots of the game's state, recorded vectors to compare against. |

## Related pages

[How the game runs](How-the-game-runs), [State and memory](State-and-memory),
[Code conventions](Code-conventions), [Testing](Testing).
