# Code layers

*Category: [Module reference](Modules)*

The modules of `src/` sit in layers. The rule is one line: **a module may use its own layer and
the layers below it, never one above.** The code does not hold the map everywhere: the
script `tools/check_boundaries.py` counts every use the wrong way and fails when the count rises
above a figure given with `--max`. The script holds the same table as this page (`LAYERS`):
change both together.

## Crates

| Crate | Holds | May use |
| --- | --- | --- |
| `rc2k_core` | The game's logic as pure functions over values and slices: formats, rules, arithmetic, film decoding. No unsafe (forbidden), no files, clock, threads, sockets, environment, process. | std's pure parts; of our crates only `rc2k_program` (the blocks a program and the game exchange) and `rc2k_roadkit` (course reading, the replay cameras' rule, pace notes) |
| `rc2k_program` | What a mod's program and the game say to each other (block format, kinds, API codes). No std beyond alloc, no dependencies, no unsafe. | alloc only |
| `rc2k_roadkit` | What reads a stage's course and the look of its road and lays road, walls and land over a course; the stage's map picture; a mod stage's pace notes. No files, nothing of the game. | `libm`, `serde`, `toml`: no crate of ours |
| `rc2k_joined` | The connected rally's builder: a rally's stages built into one course, joined by generated road. No files, nothing of the game: the mod's program in `tools/programs/connected_builder` wraps it. | `rc2k_roadkit`, `rc2k_program` |
| `rc2k_derive` | Derive macros for typed cells and byte views. | proc-macro crates |
| `rc2k_base` | The foundation of `src/`'s layers (layer 0 below), standing on `rc2k_core`: the typed cells and stores (`memory`), the x87-exact arithmetic and the random streams (`math`), text building and lookup (`strings`), the refusal types (`errors`) and the program's log (`program_log`). The tests' shared parts (the lock of the process-wide statics, the frozen results, the recorded vectors) are its `test-support` feature. | `rc2k_core`, `rc2k_derive` |
| `rc2k_platform` | The platform (layer 1 below): SDL3 and the system's services with no game type in them: sound output, joysticks and wheels, events, frame pacing, timing, threads and events, system facts, the C libraries' wrappers (`ffi`), the handheld's framebuffer. All the program's `unsafe` for the system lives here and in `rc2k_base`. What it asks of the program (ending on a refusal, the test driver's stand-in clock, display and sound) it asks through `ffi::process::Handlers`, which the program registers as it starts. | `rc2k_base`, `rc2k_core`, the system crates |
| `rc2k_decomp` (`src/`) | The program: state (the owners), drawing, the flow. | `rc2k_platform`, `rc2k_base`, `rc2k_core`, `rc2k_derive`; the system crates not at all |

The crates in order, each using only those before it: `rc2k_program`, `rc2k_roadkit` and `rc2k_derive`
(none uses another), `rc2k_core`, then `rc2k_base`, `rc2k_platform`, and the program. `rc2k_joined` stands
beside them: the game's tests and the connected rally's programs use it, the game itself does not. So a helper both `rc2k_core` and
`rc2k_base` need goes in `rc2k_core` (as `math::round_even` does), never in `rc2k_base`.

`rc2k_base` is its own crate so that the compiler, not the script, keeps the foundation from looking
up: it cannot name an owner, a screen or the platform. `src/lib.rs` brings its modules
(`errors`, `math`, `memory`, `program_log`, `strings`) in under the same names, so `crate::memory::...`
reads as if they were folders of `src/`; `rc2k_platform` is `crate::platform` the same way. What the foundation cannot hold stays above it: the methods that read the
game's own tables through a generic table (`race::work_store::RaceWorkReads`,
`race::car_parts_store::CarPartsReads`: extension traits, since a crate cannot add methods to another's
type), `owners::Owners::string_owners` (the strings take the owners they read, not the whole set), and
the tests that build the game's owners (`made_text_tests`).

Why `rc2k_core` is strict: it is what the Linux and the Windows unit tests run without a window, what
the fuzzers feed, and what a new port gets for free. Anything in it that opens a file or reads a clock
makes a test depend on the machine.

## Layers inside `src/` (lower may not use higher)

| # | Layer | Modules | What it is | Why it sits here |
| --- | --- | --- | --- | --- |
| 0 | foundation | `errors`, `memory`, `math`, `strings`, `program_log` (the crate `rc2k_base`) | Typed cells and stores, the x87-exact arithmetic, text building. | Everything stands on these; they must know nothing of the game's objects, or every module depends on every other through them. The compiler enforces it: the crate has no way to name what is above. |
| 1 | platform | `platform` (the crate `rc2k_platform`, with `platform::ffi`, `platform::os`), `platform_link`, `threading`, `logfile`, `files`, `clock`, `language` | The only code that talks to the system: SDL, libc, Win32, Android / iOS glue, files, threads, the clock, the log, the loading of the language's files. | A port touches this layer and nothing else. `platform::ffi` is its leaf: wrappers over one foreign API each, using nothing of `platform` above them. |
| 2 | engine | `render`, `gfx`, `text`, `draw_calls`, `video`, `audio`, `sound`, `input`, `net`, `notices` | Services over the platform that a game needs: drawing back ends, pictures and fonts, the mixer and its command queue, devices, the wire protocol, the notices service (any layer posts a notice; the error dialog, up in the front end, shows it). | They serve any screen or race; they must not know which one is running. |
| 3 | simulation | `physics`, `scene`, `effects`, `hud`, `drive`, `race`, `records`, `saves`, `settings`, `service`, `game_data`, `mods`, `programs` | The race: the car, the course, the 3D scene, weather and marks, the replay, saved state; the mods that change the game's data and the host of their programs (courses, race hooks, the HUD). | Held races and replays are decided here; it must run the same whatever front end started it. |
| 4 | front end | `menu`, `screens`, `save_code`, `install`, `first_run`, `error_dialog`, `single_copy` | What the player navigates: menus, pages, the installer, dialogs. | Uses the simulation (starts races, shows results); the simulation never asks the menus anything. |
| 5 | root | `owners`, `system`, `fatal`, `standalone`, `shell`, `bin`, `lib` | Builds the owners, starts the threads, runs the main loop, ends the program. | The one place that knows every module. |
| 6 | tools | `debug`, `remote`, `measure` | The debug window, the test driver and the measuring run (a stage driven by the computer on a clock of its own). | May read anything; the game reaches them only through named doors, so a build without them is the same game. |

## Doors (the allowed exceptions, kept short)

- `crate::owners::*` from any layer: the owner types are how state is passed down.
- `crate::fatal::raise` from any layer: ending the program with a reason.
- `crate::system::pause` from any layer: a pause pumps the window's events and ends on a key, so
  it needs the owners; it stays in `system` and is reached from below by name.
- `crate::shell::frame::*`: showing a frame and pumping the window's events (`show_frame_now`, `run_frame_now`, `pump_messages_now`) need every owner and are called by the menus, the screens and the race loops.
- `crate::debug::{timing, imgui_sdl, switches}` and `crate::remote::*`: the tools' doors.
  `remote` is always compiled and is one door: `src/remote/mod.rs` picks `driver.rs` (the test
  driver, with the `remote` feature) or `off.rs` (constants and no-ops with the same signatures),
  so game code calls `crate::remote::*` with no `cfg`. `TOOL_DOORS` in `tools/check_boundaries.py`
  lists its functions.
- `crate::measure::{active, begin, clock, frame, note_place, paced, race_loop_begins, stalled}`: the
  measuring run's doors, what the race loop, the clock and the computer driver ask it.

## Further rules the script checks

1. **System crates** (`sdl3_sys`, `libc`, `windows_sys`, `dear_imgui_*`, `mdns_sd`) are named only
   in the crate `rc2k_platform` (SDL's events are decoded in `platform::event`). Every C call goes through
   a safe wrapper in `platform::ffi`, a module per library: the SDL GPU API in `ffi::sdl_gpu` (the
   renderer names its formats, usages, blend factors and so on through the wrapper's own types),
   Dear ImGui's SDL side and its safe API (`ffi::imgui`, `ffi::imgui::ui`), Valve's Steam library
   (`ffi::steam`, with the byte readers of its callbacks in `rc2k_core::net::steam_callbacks`),
   Bonjour (`ffi::mdns`).
2. **`platform::ffi` looks at nothing above it.** `web`, `arch`, `vibrate` and `process` live in `ffi`; the program's `finish` and fault report reach the signal handlers through `ffi::process::set_handlers` (`src/platform_link.rs` builds the set).
3. **`rc2k_core` does no I/O**: no files, sockets, threads, clock reads, environment or process.
   Value types under those paths (`std::time::Duration`, `std::net::Ipv4Addr`) are allowed.
4. An upward use that only **names an owner type** (`crate::menu::owner::Menus` as a parameter) is
   counted apart (`up-owner`) from one that calls code (`up`): the first is cured by passing
   a narrower value, the second by moving code.

5. **Game code does not name a target.** What a system can do is a constant in `platform::caps`
   (`NETWORK`, `STEAM`, `FOLDERS`, `CAMERA`, `SHARE_SHEET`, `BUILDS_PROGRAMS`, `OPENGL_CHOICE`) and how the player points is
   `platform::pointer` (`is_touch()`, `by_style(pointer, touch)`); pages ask those, and the branch of a
   missing capability folds away. A `cfg` stays only where the code needs a library that only some
   builds have (the touch menu, Steam's library, the camera, mdns discovery).

## What is deliberately not a rule

- Same-layer uses (race <-> drive, menu <-> screens, physics <-> scene): allowed. Cycles inside a
  layer do not fail the check.
- Test code: `#[cfg(test)]` items, `tests.rs`, `*_tests.rs`, `test_support` are skipped.

## Using the script

    tools/check_boundaries.py            # summary: counts per pair of modules, worst files
    tools/check_boundaries.py --list     # every violation as file:line: [kind] from -> to::item
    tools/check_boundaries.py --matrix   # every module-to-module count, allowed ones too
    tools/check_boundaries.py --max N    # exit 1 above N violations

It reads `src/`, `rc2k_core/src/`, `rc2k_base/src/` and `rc2k_platform/src/`: the layer rule for `src/`, no system crate
(`libc`, `sdl3_sys`, ...) outside `rc2k_platform/src/` in any of them, no I/O in `rc2k_core`, and inside
`rc2k_platform/src/` no `ffi` module using a sibling module. (The crates' own layers are the compiler's.)
It finds the repository from its own place (or takes one as its argument). Known limits: it reads
text, not the compiler's view (a glob import or a re-export hides a use; a `crate::x` inside a
string or macro body counts), and a `#[cfg(test)]` on a single `use` line is skipped only when it
sits directly above the item.
