# Module: the small modules

*Category: [Module reference](Modules)*

The small folders and the single files at the top of `src/`, together on one page.

## `errors.rs`: how functions fail

`rc2k_base/src/errors.rs` (used as `crate::errors`) defines the ways a function of the game
refuses to go on, and `Refused`, which is any of them. Most functions return `Result<_, Refused>`.

| Type | Meaning |
| --- | --- |
| `FatalError` | A condition the game itself treats as fatal, with its error code and message. |
| `BadInput` | The code met a value it cannot handle sensibly (an index outside a table, a damaged file). The program ends with the reason in its log rather than carry on with wrong data. |
| `Recover` | A trouble the game can go back from, such as a player's file or a stage's data that cannot be used. The player is told, and the game goes on in the main menu (`error_dialog::recover`). |

## `fatal`: the fatal-error report

Ends the program when an error reaches the top, and shows the game's error report.

| Item | File | What it does |
| --- | --- | --- |
| `raise`, `refused`, `end` | `src/fatal/raise.rs` | Raise a fatal error; turn a `Refused` into the program's end; the one way to stop. |
| `report` | `src/fatal/report.rs` | Builds the report's text. |
| `missing::told` | `src/fatal/missing.rs` | The plain words shown in the report's place when a file of the game is missing: which one and what to do (which codes mean that: `rc2k_core/src/fatal/missing_file.rs`). `or_missing` gives the same words for a file whose loss only ends the race. |
| `show_report_at_exit` | `src/fatal/show_report_at_exit.rs` | Shows it as the program leaves. |

## `logfile`: the two logs

The game's own log, `var/logfile.txt`, written as the 1999 program wrote it, and the
program's log, `rc2k.log`.

| Item | File | What it does |
| --- | --- | --- |
| `start_log` | `src/logfile/start_log.rs` | Starts the game's log with its heading lines. |
| `log_text` | `src/logfile/write_line.rs` | Writes a text to the game's log, under its lock and at its level. |
| `log_int`, `log_float`, `log_hex8` | files of the same names | Numbers into the game's log. |
| `log` | `rc2k_base/src/program_log.rs` | Writes a line to `rc2k.log`. |

See [Log files](Log-files).

## `math`: vectors, random numbers and exact floats

The crate `rc2k_base` holds it (`rc2k_base/src/math/`, used as `crate::math`). Small vector helpers (`normalise_vector`, `rotate_point_about_y`), the game's random number
streams (`next_random.rs`, `seed_random.rs`), and the arithmetic that reproduces the
original's floating point. The 1999 program computed on the x87 unit, whose rounding differs
from ordinary `f32` / `f64` arithmetic; replays depend on every result matching to the last
bit. `X` in `x87_float.rs` is a float that rounds as that unit did, and
`x87.rs` holds the operations built on it. Used heavily by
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
owners, so that the crate `rc2k_platform` itself names no game type.

| Item | File | What it does |
| --- | --- | --- |
| `show_frame_now`, `run_frame_now`, `pump_messages_now` | `src/shell/frame.rs` | The frame's end: the game's drawing handed to the renderer, the video's and screenshots' copies, the touch controls and debug window over it, the display's pace. |
| `pump` | `src/shell/events.rs` | The window's, pads', keys' and fingers' events (decoded by `platform::event`) as the quit switch, focus, the pending key, the menus' keys and typed text. |
| `main` | `src/shell/android.rs` | The Android activity's entry: prepares the folder (`platform::android::prepare`) and runs the game. |
| `play_film_now` | `src/shell/film.rs` | Plays a film (the AVI and MPEG readers, the picture, the sound). |
| `finger`, `tick`, `take_installer_tap` | `src/shell/touch_menu.rs`, `src/input/touch_pages.rs` | A touch screen's gestures as the keys the menus take (touch builds). |
| `follow`, `note_resize` | `src/shell/window_follow.rs` | A window the player resized is taken as the race's size (a running race's frame is made again at it). |
| `report_timing` | `src/shell/timing_report.rs` | The log's line every five seconds on where the time went. |
| `choose_screen_modes`, `set_mode_now`, `lock_surface`, `unlock_surface` | `src/shell/screen.rs` | The screen's modes, its pixels and its window, with `window_system.rs` (the renderer the window runs, swapped while the game runs; `window_system_panel.rs` is the handheld's version, whose panel has none of that). |
| `tick` | `src/shell/discord.rs` | The Discord status from the game's state, handed to `platform::discord`. |

The platform crate reaches the program only through handlers registered at start
(`platform::ffi::process::Handlers`, built in `src/platform_link.rs`): how to end on a refusal and
report a fault, and the test driver's stand-ins for the display's rate, the clock's speed and the
sound's peak. The 3D layer's recorder is `draw_calls::fans::noted`.

## `threading`: the game's threads

Starts and ends the worker threads the original design has (input, audio, network).

| Item | File | What it does |
| --- | --- | --- |
| `SlotThread`, `ThreadSlot` | `src/threading/thread_slot.rs` | The four threads by name, what each runs, how one is started, and a thread's record. |
| `start_workers` | `src/threading/thread_slot.rs` | Starts the three workers together at start-up. |
| `request_quit_in`, `request_quit_logged` | `src/threading/request_quit.rs` | Asks the threads to end. |
| `shutdown_thread` | `src/threading/shutdown_thread.rs` | Waits for them at the game's end. |

See [Threads and shared state](Threads-and-shared-state).

## `language`: the language's files

Loads the game's language: `compile_lexicon` builds the lexicon from the language file,
`load_language` reads the locale and keyboard files, `own_texts` picks the built-in texts of the
pages the program adds. The loaded state lives in [`strings`](Module-strings).

## `save_code`: the save code page

The player's state as text and a QR code (the rules are in `rc2k_core::saves::code`), and the
page on the options menu that shows it, copies it, and takes one in from the clipboard or a
camera. `gather` reads the state out of the game, `apply` writes one back the way the game saves
it, `page` and `page_draw` are what the player sees, `scan` reads a code from a camera.

## `game_data`: the menus' data

The cars and drivers, the four players and their names, the cheats and the car lists, each in its
`..._store.rs`, with the owner `GameData` in `owner.rs`. The menus edit it and the simulation
reads it.

## The single files

| File | What it is |
| --- | --- |
| `src/owners.rs` | `Owners`: one reference to each module's owner, built once by `Owners::build` and passed down the call chain. |
| `src/standalone.rs` | Start-up and shutdown: `run` sets up the platform, builds the owners and walks the start-up steps to `system::main_loop`. |
| `src/bin/rc2k.rs` | `main`: picks the log's name and calls `standalone::run`. |
| `src/platform_link.rs` | The handlers the program gives the platform crate (see `shell` above). |
| `src/lib.rs` | The list of modules, and the crate-wide rule that unsafe code is denied outside the places that allow it one by one. |
| `src/first_run.rs` | The first run: when the program's folder holds no game data, a page asks for the folder or zip it is in (or `--game-data` names it), then goes on in it as an installed game, the installer's source, or an unpacked zip. |
| `src/single_copy.rs` | One copy of the program per game folder (a lock on `rc2k.lock`), unless `--allow-another`. |
| `src/error_dialog.rs`, `src/error_dialog/` | The error dialog: a panel with the message and the ways on, in the game's fonts, where the program would otherwise end with only a log line. |
| `src/notices.rs` | The notices service: what the game tells the player of a trouble it has recovered from. Any layer posts a notice; it is logged at once and shown by the error dialog, at once on the game's thread or at the next menu frame. |
| `src/measure.rs` | A stage measured with the game's computer driver (`--measure-stage`): the game's own race with nothing drawn or heard, on a clock of one tick a frame, so the times are the same every run. |
| `src/video.rs`, `src/video/` | A replay rendered to a video (`--render-replay`), on a clock of its own, and the encoder. |
| `src/remote/` | The test driver's door, always compiled (`mod.rs`): with the `remote` feature `driver.rs` lets `tools/remote.py` drive the game (keys, pad, screenshots, held races) for automated runs; without it `off.rs` holds constants and no-ops with the same signatures. |
| `src/test_support/` | Only in tests: owners for a test thread, snapshots of the game's state, recorded vectors to compare against (the parts that need no owner, the frozen results and the vectors' files, are in `rc2k_base/src/test_support/`). |

## Related pages

[How the game runs](How-the-game-runs), [State and memory](State-and-memory),
[Code conventions](Code-conventions), [Testing](Testing).
