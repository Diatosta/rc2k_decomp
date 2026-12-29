# Testing

*Category: [Building and running](Building-and-running)*

The game has no specification except the 1999 program, so the tests are built around one
question: does it still behave exactly as it did?

## Unit tests

```sh
cargo test -p rc2k_core -p rc2k_base -p rc2k_platform
CARGO_TARGET_DIR=target/linux cargo test --target x86_64-unknown-linux-gnu -p rc2k_decomp
```

- **`rc2k_core`** holds the game's rules with no platform and no unsafe code, and most of the
  unit tests. They need no game files and run anywhere. They must also pass on Windows:

  ```sh
  cargo xwin test -p rc2k_core --xwin-arch x86 --target i686-pc-windows-msvc    # run under Wine
  ```

  Some of the core's tests build whole stages and are slow without optimisation. To run the
  core's tests on optimised code, use the `release-tests` profile: the release's code without its
  whole-program link, so it builds on every core (about two minutes from nothing on eight, where
  `--release` links on one):

  ```sh
  cargo test --profile release-tests -p rc2k_core
  ```

- **`rc2k_base`** (errors, maths, memory, strings, the program's log) and **`rc2k_platform`** (the
  platform layer) have their own tests, and the shared test parts (the lock for tests that write
  process-wide state, the frozen results, the recorded vectors) live in `rc2k_base`'s
  `test_support`.
- **`rc2k_decomp`** (the game crate) has tests for the code that holds state.

A few tests of `rc2k_core` read the game's own files when a variable says where they are. Without
the variable each is skipped, or is marked ignored and run with `-- --ignored`:

| Variable | Names | The test |
| --- | --- | --- |
| `RC2K_GAME_FILES` | the installed game's `files` folder (the one that holds `levels`) | every stage's course passes the checks a program's built course must pass (`programs::course`, ignored) |
| `RC2K_PCX_FILES` | the game's `files` folder | every 24-bit PCX decodes the same as a texture, as a screen and into a buffer of its own rows (`gfx::pcx`) |
| `RC2K_GAME_DIR` | the game's folder | the characters the fonts do not draw are the listed ones (`strings::font_coverage`) |
| `RC2K_SAVEDATA` | the `savedata` folder | every saved game goes through the save code's QR pictures and back (`saves::code`) |
| `RC2K_OLD_OPTIONS` | a `ral.dat` of the original | the old options file is read and written back unchanged (`options::old_file`) |
| `RC2K_FILM_FILES`, `RC2K_FILM_DUMPS` | `files/fmv`, a folder of FFmpeg's frames | the Indeo 4 decoder against FFmpeg over the whole of `ALLOGO.AVI` (below) |

The film test needs FFmpeg's frames made first:

```sh
ffmpeg -i files/fmv/ALLOGO.AVI -fps_mode passthrough -f rawvideo dumps/allogo_frames.yuv
ffmpeg -i files/fmv/ALLOGO.AVI -f rawvideo dumps/allogo_shown.yuv
RC2K_FILM_FILES=files/fmv RC2K_FILM_DUMPS=dumps cargo test -p rc2k_core --release film::
```

Many tests of numeric code compare against recorded results rather than a second
implementation:

| Kind | Where | What it is |
| --- | --- | --- |
| Recorded vectors | `data/vectors/*.bin` | For a function's test inputs (made again from a seed each run), the results the original arithmetic gave, recorded once and compared on every system. |
| Frozen results | hash tables in the tests | One hash per named set of cases; a test checks its results still hash the same. |

If a change is *meant* to alter results, the tables are made again deliberately (the test
support code in `rc2k_base/src/test_support/` says how: `RC2K_FREEZE_OUT=<file>` writes the frozen hashes as table lines); a table that changes by accident is a bug
found.

The tests are built lightly optimised (`[profile.test]` in `Cargo.toml`), which makes them
several times faster.

## Lints and formatting

```sh
cargo fmt
cargo clippy --target i686-pc-windows-msvc
cargo clippy --target i686-pc-windows-msvc --tests -p rc2k_decomp
CARGO_TARGET_DIR=target/linux cargo clippy --target x86_64-unknown-linux-gnu -p rc2k_decomp --tests --features remote
```

Clippy must give no warnings (`--features remote` also lints the test driver's code, which only that
feature builds). The handheld's code is checked in its container:

```sh
tools/anbernic/run.sh cargo clippy --target aarch64-unknown-linux-gnu -p rc2k_decomp --features remote --tests
```

## Replays as a physics test

A [replay file](Replay-files) holds, for every second of a race, the cars' complete state and
the players' inputs. Playing it back runs the real physics on the recorded inputs. So every
replay is a test: if the physics has changed in any way, the played-back race drifts from the
recorded one.

The program checks this itself while a replay plays. Before each second's stored state is
loaded, it is compared with the state the physics reached, and differences are written to
`rc2k.log` (lines beginning `replay check`). A replay recorded by the original 1999 program
checks the physics against the original. The fields the viewer or the sound set themselves are
left out, and the car's lights (whether they are switched on, and the entry of the look's light
table under it, which only the drawing and the particles' tint read) are counted apart: a build
that changes the look at a place
plays a replay made before it the same, and the summary line says how many of the frames the
same as recorded had the cars lit otherwise.

Each differing value falls in a group, and the log names the groups of every frame that differs
(`apart (dwords): ...`); the summary line counts the frames each group differed in: the players'
cars (place, speeds, wheels, damage, wear, gearbox, inputs), the computers' cars, the computer
driver's state, the parts still on the cars, the cars' messages (the queue of damage warnings
waiting for the banner, which the drawing empties, so it goes by the frames drawn), the loose
parts (those that came off) and the look. The first four are the race itself; a replay made before parts broke off by the steps alone
(see [Fixed bugs](Fixed-bugs-in-detail#a-damaged-part-broke-off-when-a-frame-was-drawn-not-by-the-steps))
may differ in the loose parts' places only.

The same line names the cars apart and by how many values (`by car: car 0 42, car 1 (states) 76`),
and the first differing values are given for each car (up to 40 lines a car). A car marked
`(states)` is one a network race recorded by its states: driven on another machine (another
player, or a computer car), it is put where the replay keeps it at each step, not driven, and the
replay keeps its floats to 13 bits of their mantissa. Such a car differs from the state stored at
each second's start in the bits the states drop, in every frame; that is the format, not the race
going apart.

## Driving the game from a script: `tools/remote.py`

A build made with the cargo feature `remote` can be driven from outside: key presses, gamepad
buttons, a stand-in joystick, screenshots, and questions about its state. Ordinary builds do
not contain this code.

```sh
tools/remote.py build                       # builds rc2k with --features remote
tools/remote.py start -- --stage langton    # starts it; words after -- go to the game
tools/remote.py start -- --replay 0 --then quit   # or: plays a saved replay and ends
tools/remote.py wait race=1 60              # waits until a race is running
tools/remote.py down Up                     # holds a key (SDL's key names)
tools/remote.py shot first_corner           # saves the next frame as a PNG
tools/remote.py state                       # frames drawn, menu, speed, time, place ...
tools/remote.py stop
```

Other commands: `key`, `up`, `press` (a key, then wait for the screen to change), `pad`, `joy`,
`pilot` and `drive` (the game's computer driver takes the player's car; the same switch as the debug window's, and its race does not count for the records), `speed` (the game's clock at 1 to 16 times the wall clock, at any moment), `teleport` (the first player's car put on a checkpoint at its last step before the next replay frame; the debug window's teleport), `debugui` and `mouse` (the debug window shown, the mouse button pressed or let go in it), `chat`, `time`, `log`.
The comment at the top of the script lists them all.

On a PC the script runs the game on a **copy** of an installed game's `var` and `savedata`, so
a test run does not touch your options and saves. The copy is silent, with no window (unless
`SDL_VIDEODRIVER` names one) and blind to the machine's controllers, so no sound or rumble
reaches whoever is using the machine; `RC2K_REMOTE_LOUD=1` keeps the calling shell's own
settings, for a test about sound or controllers. The installed game is looked for in
`~/.local/share/rally-championship` (`~/rally` on a Mac), or the folder named in
`RC2K_REMOTE_INSTALLED`; the working copy is in `~/.cache/rc2k_remote`, or `RC2K_REMOTE_HOME`.
`RC2K_DAY_LIGHT=1` (passed on to the game) lights every scene with the plain day colours, whatever the
stage's own: a switch for review pictures of night stages, never the game's look.

With `--handheld`, or `RC2K_REMOTE_HOST=root@address`, the same commands drive the handheld
over SSH. The script holds no address or key of its own: it reads `RC2K_REMOTE_HOST` and
`RC2K_REMOTE_KEY`, else `ANBERNIC_HOST` and `ANBERNIC_KEY` from `deploy.local`
([Building from source](Building-from-source)), and stops with a message when one is
missing. There the game's real folder is used, so the script sets `var` and `savedata` aside
at start and puts them back at stop. The game runs silent there too (unless
`RC2K_REMOTE_LOUD=1`). `start` refuses while a copy is already running there (stop it first:
a second copy would end at once on the single-copy lock, and the first would go on being driven).

`tools/remote_to_race.sh [rally] [stage]` starts the remote build straight into a stage (both
numbers counted from 0, in the stage screen's order) and returns once the race is running.
`PLAYERS=2` in the environment makes it a split-screen race.

## Held races

A "held race" is a race made repeatable: the same stage, car and random numbers, driven by the
game's computer driver, with the game's clock stepped by a fixed amount each frame instead of
read from the wall clock. Two runs of a held race must then be identical tick for tick.

With a `remote` build:

- `RC2K_HELD_RACE` holds the clock, starts the random numbers from a fixed state and puts
  the game's computer driver at the wheel; with `RC2K_HELD_SHOTS` (frame numbers, comma-separated)
  the frame after each of those frames of the race is saved as `held_<number>.raw`, the same
  picture in every run, so that two builds' pictures can be compared;
- `RC2K_SIM_HASH` logs a running hash of the simulation's state, so two runs can be compared
  line by line. `RC2K_FAN_HASH` and `RC2K_SOUND_HASH` do the same for the drawing commands and
  the sound commands.

A change that should not alter behaviour is checked by running the same held race before and
after and comparing the logs. It is also how builds for different systems are shown to
simulate alike.

## Testing mods

What a mod's author checks (the mods page, the log, replays, a network game) is on
[Testing a mod](Testing-a-mod). The parts below need a build from source.

### Headless runs with a mod

`tools/remote.py` (above) starts the game
on a copy of `var` and `savedata`, with no window (SDL's `offscreen` video driver unless `SDL_VIDEODRIVER` names
another) and no sound, takes key presses and screenshots, and prints the log with `tools/remote.py log 50`.

```sh
tools/remote.py build                       # a build with the feature `remote`
tools/remote.py start                       # runs the game in the copy's folder `game`, beside its `var`
tools/remote.py log 50                      # the last lines of rc2k.log: the `mods:` lines
```

Put the mod in the copy's `mods` folder before `start`, or add it through the page with `RC2K_PICK_MOD`:

- `RC2K_PICK_MOD` is only read by builds with the feature `remote`. It names a text file; the file holds the path of
  the zip (for "add a mod") or the folder (for "add a mod folder") that the page's row then adds, with no dialog. An
  empty file means "nothing picked". It is read each time the row is chosen, so a script can change the file between two
  adds. The checks and the question of a replaced id are the page's own.
- Drive the page with the keys: `remote.py press` / `key` to go to the row and choose it.

A build with the feature `remote` does not show the game's message boxes (a script waits for no key): a
notice, a program's `ShowMessage` among them, is only the log line `notice: <text>`. Start it with
`RC2K_ERROR_DIALOG=1` to have the boxes drawn (a key then closes each).

`RC2K_REMOTE_HOME` moves the copy's folder. A held race (`RC2K_HELD_RACE`, [Held races](#held-races)) makes a race
repeatable, so two runs with a mod on and off can be compared.

### The tests of mods

- `cargo test -p rc2k_core mods` runs the rules of mods: manifests, settings, the checks of files, zips, stages,
  rallies, cars, edit lists, dependencies, replays and fingerprints (`rc2k_core/src/mods/`).
- `cargo test -p rc2k_core --test wiki_examples` reads every example file of the wiki with the game's own readers. An
  example marked on the line before its fence (`<!-- example: manifest -->`, `rally`, `stage`, `sections`, `edits`,
  `assets`, `car`, `values`, `records`, `toml`, `part`) must be accepted. Run it after changing a page with a file in it.
- `cargo test -p rc2k_core --test wiki_links` checks the wiki against itself and the code: every link names a page
  and a heading that are there, every page is in the sidebar, every command-line switch the program reads is on
  [Running and options](Running-and-options), and an example whose first line names a file of the sample mods
  (`# mods/sample_car/cars/07.toml`) is that file, comments apart. Run it after changing a heading, a page's name, a
  switch or a sample mod.
- `src/mods/` has tests of the folder scan, zip reading, installing and the set of mods in force; `src/programs/` of
  the programs' hosts.

## The installer tests

```sh
RC2K_DOWNLOAD=/home/sam/rally_cd timeout 900 bash tools/instest.sh
RC2K_DOWNLOAD=/home/sam/rally_cd timeout 1500 bash tools/winstest.sh
```

`RC2K_DOWNLOAD` names a folder with the CD's files. `instest.sh` runs the Linux installer from
a throwaway copy of that folder into a throwaway home, accepting every page, and prints
`INSTALL_OK` when every file is installed and the record written. `winstest.sh` does the same
for the Windows build under Wine, in a throwaway Wine prefix. Neither touches your real home
or installation. Run both after changing anything in `src/install/`.

`tools/uninstest.sh` does the same for the uninstaller: for each build named in `BINS` and each
choice of the removal page ("remove all", "keep savedata", "cancel") it installs into a throwaway home, adds marker files
(a saved game, a file of the player's own, a neighbouring folder), runs the uninstaller (`rc2k -u`)
from the installed copy, and lists what is left; with two builds the lists must be identical. It
prints `UNINSTALL_OK` or `UNINSTALL_FAILED <reason>`.
It works in `target/sandbox/uninstest`, which it empties first; `RC2K_SANDBOX` names another
sandbox folder and `ROOT` another folder inside it. It refuses a sandbox that holds your home, the repository or
your installation, and never empties a folder it did not make.

## Fuzzing

```sh
tools/fuzz.sh [seconds per target] [targets]
```

Fuzzes `rc2k_core`'s readers of outside data: packed files, PNG and PCX pictures, run-length
data, the text tables, language files, network messages (a player's inbox, and the frames, requests, changes and messages another machine can send a session), the Tailscale peer listing, MPEG-1 video and layer II sound
streams, and Indeo 4 video. The targets are in `fuzz/fuzz_targets/`. It needs a nightly toolchain and
`cargo-fuzz`.

## The film decoders' test

```sh
tools/film_reference/make.sh /home/sam/rally/files/fmv /home/sam/film_dumps
RC2K_FILM_FILES=/home/sam/rally/files/fmv RC2K_FILM_DUMPS=/home/sam/film_dumps \
    cargo test --release -p rc2k_core film:: -- --nocapture
```

`rc2k_core/src/film/` holds the film player's decoders in plain Rust (Indeo 4, MPEG-1 video,
layer II sound), written to give exactly what FFmpeg's decoders give. `make.sh` decodes
`INTRO.MPG` and `MFLOGO.MPG` with a reference FFmpeg (built once by
`tools/film_reference/build_ffmpeg.sh`: the pinned version with only these decoders, used by
nothing but this test) into a folder of dumps (about 400 MB, never committed); the test then decodes the films
with the Rust decoders and compares every packet's size, every picture and every sample, and
prints how fast it decoded. Without the two variables the test does nothing.

## Other tools

| Tool | What it does |
| --- | --- |
| `tools/count_unsafe.py` | Counts the unsafe blocks and functions outside tests, to keep an eye on the total. |
| `tools/vanilla_bench.py` | The script used to compare this program's speed with the original's ([Performance](Performance)). |

## Before sending a change

1. `cargo fmt`, and clippy with no warnings on the targets above.
2. `cargo test -p rc2k_core` and the game crate's tests.
3. If the change could touch the simulation: play a replay and look for `replay check`
   differences in `rc2k.log`, or compare a held race before and after.
4. If it could touch drawing: compare screenshots of the same held race or replay.
5. If it touches `src/install/`: the installer tests and the uninstaller test.
6. If it changes anything the wiki describes (a switch, a file format, a module's job), change
   the wiki page in the same commit.
