# Modules

*Category: Module reference*

The game's source is the folder `src/`, one folder per area of the game. This page lists them
all, with one line each and a link to a short page per module. Smaller crates sit beside it (all are in the table at the end of this page), four of them the game's own base:
`rc2k_core/` (the game's rules without state or platform), `rc2k_base/` (the foundation: typed cells,
exact arithmetic, texts, errors, the log), `rc2k_platform/` (everything between the game and the
system) and `rc2k_derive/` (derive macros). The game uses `rc2k_base`'s modules as `crate::memory`,
`crate::math`, `crate::strings`, `crate::errors` and `crate::program_log`, and `rc2k_platform` as
`crate::platform`.

Two habits hold everywhere and make the folders easy to read:

- Most files hold **one function**, named after the file: `drive::race_loop` is the function
  `race_loop` in `src/drive/race_loop.rs`. A comment at the top of the file says what it does.
- A module's variables live in its **owner** (a struct in the module's `owner.rs`) or in
  `..._store.rs` files that define the owner's parts. See [State and memory](State-and-memory)
  and the [Glossary](Glossary).

For how the modules work together, start at [How the game runs](How-the-game-runs). Which modules may use which: [Code layers](Code-layers).

## The game

| Module | What it is |
| --- | --- |
| [`menu`](Module-menu) | The front end: every menu screen, the event flows (championship, single rally, time trial, arcade), the launch switches. |
| [`screens`](Module-screens) | The routines that lay out and draw the parts of menu screens. |
| [`service`](Module-service) | The service area between stages: repairs and car set-up. |
| [`game_data`](Module-small-modules) | The game's data the menus edit and the simulation reads: the cars and drivers, the four players and their names, the cheats, the service state (see [`menu`](Module-menu)). |
| [`race`](Module-race) | A stage from loading to tidying up: course data, replays and the viewer, the race's drawing, pace notes, mud, the map. |
| [`drive`](Module-drive) | The race while it runs: the race loop, the simulation step, inputs, the computer driver, recording and playing replays. |
| [`physics`](Module-physics) | The car model: forces, grip, gearbox, engine, contacts, damage, and the chase cameras. |
| [`scene`](Module-scene) | The game's own 3D: objects, textures, lighting, clipping, projection. |
| [`effects`](Module-effects) | Weather, spray, dust, mud particles, windscreen drops, lens flare, shadows. |
| [`hud`](Module-hud) | The in-race display: dials, times, signs, stage bars. |
| [`sound`](Module-sound) | The game's side of the sound: what to play, sent as commands. |
| [`audio`](Module-audio) | The audio thread: carries the commands out, voices, samples, music streams, mixing. |
| [`input`](Module-input) | Keys, controllers, force feedback, the input thread. |
| [`net`](Module-net) | Network play: lobby screens, sessions, the race's messages. |
| [`saves`](Module-saves) | Options, best times, saved games, the replay slots, and the auto-saves of replays and progress. |
| [`save_code`](Module-small-modules) | The save code: the player's state as text and a QR code, and its page on the options menu. |
| [`install`](Module-install) | The installer and uninstaller (one listed plan of folders and files), and the installation's record. |

## Drawing and the platform

| Module | What it is |
| --- | --- |
| [`gfx`](Module-gfx) | 2D graphics: the screen surface, pictures (PCX, PNG), fonts and glyphs, screen modes, screenshots. |
| [`text`](Module-text) | Drawing and measuring text with the game's fonts. |
| [`draw_calls`](Module-draw-calls) | The thin 3D drawing layer the scene hands finished triangles to. |
| [`render`](Module-render) | The renderers: the command list and the three backends (GPU, OpenGL ES, software). |
| [`shell`](Module-small-modules) | The game-facing half of the platform: SDL's events into the game's input, the films, the touch menu, the log's timing line. |
| [`platform`](Module-platform) | The crate `rc2k_platform`: everything between the game and the computer, with no game type in it: sound output, controllers, events, frame pacing, timing, threads, the operating system, the wrappers of the C libraries. |
| [`debug`](Module-debug) | The developers' debug window. |
| [`video`](Module-small-modules) | A replay rendered to a video file (`--render-replay`), and its encoder. |

## Support

| Module | What it is |
| --- | --- |
| [`files`](Module-files) | Paths, file reading and writing, packed files, buffered streams. |
| [`strings`](Module-strings) | The language's texts, the lexicon, number and time formatting (the crate `rc2k_base`). |
| [`language`](Module-small-modules) | Loading the language's files and compiling its lexicon. |
| [`clock`](Module-clock) | The game's millisecond clock, sleeping, the packed local time. |
| [`system`](Module-system) | The main loop, the command line, clocks, facts about the machine. |
| [`memory`](Module-memory) | The typed cells and containers the game's data lives in (the crate `rc2k_base`). |
| [`mods`, `programs`](Module-mods) | Mods and their sandboxed programs: the folders, and the code behind each modding page. |
| [Small modules](Module-small-modules) | `errors` and `math` (in `rc2k_base`), `fatal`, `logfile`, `records`, `settings`, `threading`, `language`, `save_code`, `game_data`, `owners.rs`, `standalone.rs`, `platform_link.rs`, `remote/`, `first_run.rs`, `single_copy.rs`, `error_dialog`, `notices.rs`, `measure.rs`, `video`, `lib.rs`, `bin/`, `test_support`. |

## The other crates

| Crate | What it is |
| --- | --- |
| [`rc2k_core`](Module-rc2k-core) | The game's logic as plain functions and types: no state of its own, no platform, no unsafe code. Most unit tests are here. |
| [`rc2k_base`](Code-layers#crates) | The foundation of `src/`: `memory`, `math`, `strings`, `errors` and the program's log. |
| [`rc2k_platform`](Module-platform) | The platform layer (see above). |
| [`rc2k_program`](Program-API) | The API of the programs that mods bring: what a program and the game say to each other. A mod's program is written with it; the game reads the same blocks with it. |
| [`rc2k_roadkit`](Code-layers#crates) | Course reading and road laying shared by the game and by course builders: a stage's road looks, walls and land, the map picture, pace notes. |
| [`rc2k_joined`](Connected-rally-internals) | The connected rally's builder, wrapped by the mod's course builder program (`tools/programs/connected_builder`). |
| [`rc2k_derive`](Module-rc2k-core) | The derive macros `Cells`, `ByteView`, `ZeroCells` and `PlainRecord` for the game's records. |
