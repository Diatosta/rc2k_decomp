# Mod programs

*Category: [Modding](Modding)*

A mod can bring a program: a WebAssembly module the game runs in a sandbox, to make what the mod's files
alone cannot. The API is the crate [`rc2k_program`](https://docs.rs/rc2k_program) (`cargo doc --open` in a program's
project shows the same pages offline). The other pages of the section are the reference:

| Page | Holds |
| --- | --- |
| [The API](Program-API) | the fifteen functions, the exports, the blocks, every limit |
| [Course builders](Program-course-builders) | a rally whose course a program builds from stages' files; the kept build; replays |
| [Interface programs](Program-interface) | events, menu entries, the program's store, the debug window's section; [starting races](Program-races), [pages and the game's screens](Program-pages), [drawing and HUD pieces](Program-hud), [limits](Program-limits) |
| [Editor modes](Program-editor-modes) | what is left of the modes of the stage editor the game used to have: a mode's documents, read for a race |
| [The connected rally, internals](Connected-rally-internals) | how the largest program is made |

## The two kinds

| Kind | `kind` in `mod.toml` | `api` | The game calls it | It answers |
| --- | --- | --- | --- | --- |
| Course builder | `"course_builder"` (when left out) | 1 | when a race starts on a rally that names it | a whole course: faces, textures, objects, sections, timed places |
| Interface program | `"interface"` | 1 | for each HUD frame, when the mod's page of the mods list opens, when the player picks one of its entries | drawing commands, menu entries, one action after a pick |

A course builder is a program that builds the course a race is driven on, from stages' files. A mod has at most
one course builder and at most one interface program. One module may be both.

A course builder is **play**: what it builds is raced, so its module is in the mod's fingerprint, and a
replay names the module it was made with. An interface program is **presentation**: it only shows and
offers. It is not in the fingerprint, a replay made with it plays without it, and it does not change who
can play together.

A program never runs on its own. The game calls it at the moments its kind fixes, and each call has a
budget of instructions and time.

## The sandbox

A program is code from a stranger as far as the game is concerned. Nothing it returns is trusted.

| Rule | What it means |
| --- | --- |
| No operating system | The game gives a module fifteen functions (`read`, `size`, `log`, `progress`, `fail`, `query`, `store_get`, `store_put`, `store_delete`, `set_handlers`, and for pictures and texts `picture_read`, `text_pixels`, `picture_put`, `picture_drop` and `text_box`) and nothing else: no WASI, no files of the system, no sockets, no clock, no random numbers, no threads. A course builder has only `read`, `size`, `log`, `progress` and `fail`: the others answer `NotAllowed` to it. A module that imports anything else is refused when it is loaded, naming the import. |
| A fixed feature set | Core WebAssembly with sign extension, saturating float-to-integer, multi-value, bulk memory and reference types. SIMD, threads, memory64, tail calls, a second memory and a start function are refused. |
| Memory | One memory. A module may declare up to 1 GB and use up to 768 MB as a course builder, 64 MB as an interface program; `memory.grow` past that answers -1. |
| Time | Every call has a count of instructions (the same on every machine) and a time; whichever ends first stops the call. The time is processor time: what the thread that runs the call (the game's, or a course build's own) ran for it. A machine busy with other programs (a build, a download) makes a call take longer by the clock, never past its time; only a call that runs too long itself is stopped. The browser gives no thread's processor time: there the time is the clock's, and the program log says so. |
| Reads | `read` takes a game path, never a path of the system, and only the files the kind needs. An interface program reads only its own mod's `programs/` folder. Nothing of the player's `var` or `savedata`, ever. |
| Output | Every byte a program returns is checked as a file from the internet would be, before anything is drawn, raced or saved. |
| A thread of its own | A course build runs on a worker thread: the loading bar keeps moving and the player can cancel. |

The numbers are on [The API](Program-API#limits).

## A first program

A piece of HUD that writes the car's speed at the top of the screen. The game makes it, with the project that
builds it.

### What you need

Rust, installed with [rustup](https://rustup.rs). Nothing else: the first build installs the Rust version and the
WebAssembly target the project names. A program needs no C compiler and no Visual Studio Build Tools.

### Making the mod

In the game's folder:

```text
rc2k --new-mod speed_line --mod-name "Speed line" --program
```

`--mod-author "Your name"` gives the manifest's `author` (left out: `author = "Unknown"`). The program takes the
id's name as Rust takes a name: a `-` becomes `_`, and an id that does not begin with a letter gets `mod_` in front,
so the built file of the mod `4x4-pack` is `programs/mod_4x4_pack.wasm`.

The mods page's "new mod" row (with "with a program") makes the same
([Making a mod](Making-a-mod#a-mod-with-a-program)):

```
mods/speed_line/
  mod.toml                  the manifest: the program and its piece of HUD
  README.md                 your notes on the mod
mod_sources/speed_line/     the project (--project-dir <folder> puts it elsewhere)
  src/lib.rs                the program
  Cargo.toml                one dependency, the game's API crate rc2k_program
  rust-toolchain.toml       the Rust version and the WebAssembly target
  .cargo/config.toml        builds for WebAssembly by default
  build.sh, build.cmd       the build script
  rc2k_mods_folder.txt      the path of this machine's mods folder
  README.md, .gitignore
```

### `mod.toml`

<!-- example: manifest -->
```toml
id = "speed_line"
name = "Speed line"
version = "0.1.0"
author = "Unknown"
description = "A new mod."

[[programs]]
file = "programs/speed_line.wasm"   # the module, in the mod; the build script puts it there
api = 1                             # the API version the module is built for
kind = "interface"

[[hud_pieces]]
id = "speed_line"                   # the name the program registers its handler for
name = "Speed line"                 # what the mod's HUD page calls the piece
per_player = true                   # drawn in each player's view
default_on = true                   # on until the player switches it off
```

The piece's `id` and the name the program gives `hud_frame` must be the same word: 1 to 32 lower-case letters, digits and
`_ . : / -`, one rule for the manifest and the program. A piece with no handler, or a handler for a piece the manifest
does not list, stops the program at its start. Every key is on [mod.toml](Mod-manifest).

### `Cargo.toml`

<!-- example: toml -->
```toml
[package]
name = "speed_line"
version = "0.1.0"
edition = "2024"
publish = false

[lib]
crate-type = ["cdylib"]             # a WebAssembly module, not a Rust library

[dependencies]
rc2k_program = "0.1.0"              # the game's API for programs

[profile.release]
opt-level = "s"
lto = true
panic = "abort"                     # a panic ends the call; there is nothing to unwind into

[workspace]                         # the project is its own workspace, wherever its folder is
```

- `cdylib` makes the `.wasm` file.
- [`rc2k_program`](https://docs.rs/rc2k_program) is the program's side by default: the dependency line needs nothing
  else. A crate added here must build for `wasm32-unknown-unknown`.
- `panic = "abort"` keeps the module small and free of imports the game would refuse.
- The empty `[workspace]` keeps cargo from looking for a workspace above the folder.

### `src/lib.rs`

```rust
#![deny(unsafe_code)]

use rc2k_program::draw::{
    Anchor, DrawCmd, Font, HAnchor, Point, Rgba, TextAlign, VAnchor, Valid,
};
use rc2k_program::guest::{self, Failure, Level};
use rc2k_program::handlers::Handlers;
use rc2k_program::hud::{HudFrameIn, HudInput, HudInputs};
use rc2k_program::registration::InitIn;

/// The piece of HUD this program draws: the `id` under `[[hud_pieces]]` in `mod.toml`.
const SPEED_LINE_PIECE: &str = "speed_line";

/// Called once by the game when the mod is switched on. The answer is the list of what the
/// program handles.
fn init(_game: InitIn) -> Result<Handlers, Failure> {
    // A line in the game's log (rc2k.log in the game's folder): the way to see what a program does.
    guest::log(Level::Info, "the speed line is ready");

    let mut handlers = Handlers::new();
    // "While a race is on the screen, call `draw_speed_line` to draw the piece speed_line, and
    // tell it the speed of each car." A piece is told only the inputs it lists here.
    handlers.hud_frame(SPEED_LINE_PIECE, &[HudInput::Speed], draw_speed_line);
    Ok(handlers)
}

/// The colour of the line: red, green, blue and how solid it is, each 0 to 255.
const WHITE: Rgba = [235, 235, 235, 255];

/// The handler of `Event::HudFrame` for the piece `speed_line`. `frame` is what the game tells
/// about the frame (the view on the screen and the cars of the race); the answer is the list of
/// what to draw.
fn draw_speed_line(frame: HudFrameIn) -> Result<Vec<DrawCmd>, Failure> {
    let mut drawing = vec![
        // The drawing stays good until a car's speed changes: the game asks again only then.
        DrawCmd::Meta {
            valid: Valid::UntilChange(HudInputs::of(&[HudInput::Speed])),
            rate_divisor: 1,
        },
        // What follows is measured from the middle of the view's top edge. A view is 600 units
        // high whatever the screen's size.
        DrawCmd::Anchor(Anchor {
            h: HAnchor::Centre,
            v: VAnchor::Top,
        }),
    ];

    // The car the view follows (in a replay or a split screen it is not always car 0).
    if let Some(car) = frame.viewed_car() {
        // The game's HUD fonts have capital letters, digits and punctuation.
        let speed = car.speed.max(0.0) as u32;
        drawing.push(DrawCmd::Text {
            font: Font::Game(1),
            text: format!("SPEED {speed}"),
            at: Point { x: 0.0, y: 90.0 },
            size: 24.0,
            align: TextAlign::Centre,
            color: WHITE,
        });
    }

    Ok(drawing)
}

// Connects `init` to the game.
rc2k_program::interface_program!(init);
```

(The made file starts with a few lines of comment on how the game and the program work together.)

Every interface program has this shape:

- [`init`](https://docs.rs/rc2k_program/latest/rc2k_program/macro.interface_program.html) is called once and answers
  the program's [`Handlers`](https://docs.rs/rc2k_program/latest/rc2k_program/handlers/struct.Handlers.html): which
  function the game calls for which event.
- Each handler is one function. It is given the event's record and answers the event's answer: here
  [`HudFrameIn`](https://docs.rs/rc2k_program/latest/rc2k_program/hud/struct.HudFrameIn.html) in, a list of
  [`DrawCmd`](https://docs.rs/rc2k_program/latest/rc2k_program/draw/enum.DrawCmd.html) out.
- `interface_program!` makes the exports the game calls. The crate numbers the handlers and reads and writes the
  game's blocks, so the program never sees them.

The registration and the function are connected by name: the piece `speed_line` of `mod.toml` and
`hud_frame(SPEED_LINE_PIECE, ...)`. `&[HudInput::Speed]` says the piece is told the cars' speeds and nothing else of
the race ([Interface programs](Program-hud#what-a-frame-is-told)). A handler may also change the list while the
program runs ([Interface programs](Program-interface#changing-the-handlers-while-the-program-runs)). The instance lives
for the session, so a `static` keeps what the program wants to remember between calls.

The macro's exports are `unsafe` code, so a program says `#![deny(unsafe_code)]` and not `forbid`.

### Building

In the project's folder:

| System | Command |
| --- | --- |
| Windows | `build.cmd` |
| Linux, macOS, Steam Deck | `./build.sh` |

Build with the script, not with `cargo build`: cargo only compiles. The script

1. runs `cargo build --release`, which makes `target/wasm32-unknown-unknown/release/speed_line.wasm`;
2. copies it to `mods/speed_line/programs/speed_line.wasm`, in the mods folder `rc2k_mods_folder.txt` names (or the
   variable `RC2K_MOD_DIR`, when it is set);
3. runs `rc2k --check-mod speed_line`, which reads the mod as the game does and says whether the game takes it
   ([Testing a mod](Testing-a-mod#check-a-mod-from-the-command-line)):

```text
mods: speed_line 0.1.0 on: 1 interface programs; fingerprint cbf29ce484222325
mods: speed_line program programs/speed_line.wasm fc246fbc (50 KB, api 1, interface)
program of speed_line [info]: the speed line is ready
mods: speed_line: interface program programs/speed_line.wasm fc246fbc registered 1 handlers (22488 instructions, 1152 KB)
The game takes the mod speed_line.
```

- The first line is the mod as it was found: an interface program gives it no fingerprint.
- The second is the module, with the start of its hash.
- The third is the program's own `guest::log` line, with the mod's name in front.
- The fourth is the start: what it registered and what `init` cost.

Words after the script's name go on to cargo (`./build.sh --offline`). In an editor, make the script the project's build
action: the editor's own "Build" runs `cargo build`, which leaves the mod as it was.

Until the first build the mods page says the mod is `refused`: `its program is not built: run build.sh or build.cmd in its
project`.

### Running it

Switch the mod on at the options' **mods** page and start any race: `SPEED` and a number are at the top of the view.
The same lines as above are in `rc2k.log`, in the game's folder. On the mod's page of the mods list, the row
"HUD pieces" opens the page where the player chooses who sees the piece, its size and its place.

### When it goes wrong

| What is seen | Why |
| --- | --- |
| `build.sh: the game's mods folder is not known`, or `there is no mod speed_line in ...` | The game or the project was moved. Write the path of the game's `mods` folder as the one line of `rc2k_mods_folder.txt`, or set `RC2K_MOD_DIR` to it. |
| `the game's program was not found in ..., so the mod was not checked` | The program was built and copied; the script did not find `rc2k` beside the mods folder. Start the game and look at the mods page. |
| `... is there already: a new mod is never written over another` | `--new-mod` was given an id whose mod folder, or project folder, exists. Choose another id, or remove that mod first. |
| A line with `refused` | The manifest or the module is wrong: the line says why ([Why a mod is refused](Mod-refusals)). |
| The mod is on and nothing is drawn | The piece was switched off (the program goes on), or the program was stopped. A notice names the mod, and `rc2k.log` has the reason: a trap, a call over its budget, an answer the checks refused. |

A stopped program stays off until the mods are read again: "look in the mods folder again" on the mods
page, or a change of the mods in force.

### Tests of your own

`cargo test` in the project would build for WebAssembly, which cannot run tests. To test your own rules on your
computer, run `cargo test --target <your machine's target>` (`rustc -vV` prints it as `host`); that needs a C linker
(`gcc`, or the Visual Studio Build Tools on Windows). No game runs there: `guest::log` writes to the standard error
stream and every other function of the game answers `Error::NoGame`, so a test is for the program's own rules, not
for what the game answers.

### Working faster: `--mod-dev`

Start the game with `--mod-dev --only-mod speed_line` (that mod and the mods it needs, and no other, in force for the run, whatever the mods
page says) and leave it running. It watches the `.wasm` files of the interface programs of the mods in folders, about
once a second. One that changes is read again: its instance is dropped and made again from the new file at the next
call, in a menu or in a race. After a change, run the build script again and look at the game.

- Only interface programs are watched. A changed course builder, `mod.toml`, picture or rally needs "look
  in the mods folder again": a course builder's file must be the one the mod was accepted with, or its
  build is refused.
- A mod in a `.zip` is not watched.
- The program's memory is lost with the old instance; what the mod has saved in the player's store is not.
- A build that does not load or start shows its notice, and the mod's programs stay off until the file
  changes again.

## The samples to read

| Source | What it is |
| --- | --- |
| `tools/programs/widgets_gallery` | pages: every widget once |
| `tools/programs/damage_hud` | a HUD piece that reads the cars' damage and is called only when it changes |
| `tools/programs/dash_hud` | pieces that replace the game's rev counter, gear and map: pictures, a picture the program paints, a font of the mod |
| `tools/programs/race_probe` | a program that starts a race and shows how it ended |
| `tools/programs/career_test` | a store, pages, races with upgrades and damage, the service between stages |
| `tools/programs/championship_sample` | a championship of the mod's own rallies on the game's championship screens (a series) |
| `tools/programs/markers` | a course builder that stands a pole at each marker of a document of entries; an interface program that registers the mode whose document it is (the mode's tool, commands, panel section and overlay are no longer called) |
| `tools/programs/rebuild_test` | a course builder in two phases and the mode whose document's entries it applies: two programs that share a crate |
| `tools/programs/connected_builder`, `connected_hud` | the connected rally: its road builder and its HUD piece |
| `tools/programs/flat_report` | the game's test program, in the raw form: `read_file`, `progress`, `log`, a report, with the blocks written by hand |

Each of these folders has a `README.md` that walks through the program's files and its code, function by function.
The mod's own `README.md` (`mods/<id>/`) says what the mod does and how to try it.

## Working against the game's source

The samples live in the game's repository and name `rc2k_program` by its path. To read them with the crate beside
them, or to try a change of the crate itself:

- Rust by rustup; the repository's `rust-toolchain.toml` names the version and the WebAssembly target, and rustup
  installs them the first time cargo runs there.
- `tools/programs/` is one cargo workspace. `tools/programs/build_mods.sh` builds every program in it and copies each
  into its mod (`mods/<id>/programs/`);
  `tools/programs/build_mods.sh -p <name>` builds one. `./build.sh <target>` runs it before it copies `mods/` into the
  build.
- Open `tools/programs` in an editor: its `.cargo/config.toml` builds for WebAssembly, so the editor checks the code as
  the game runs it.
- A project of your own can take the crate from a clone instead of by its version:
  `rc2k_program = { path = "<the clone>/rc2k_program" }`. The crate takes its lint settings from the repository's own
  `Cargo.toml`, so the path must be inside a whole clone; a build error about `workspace.lints` means it is not.
  The game's own side of the crate is the feature `host` (`default-features = false, features = ["host"]`), which is
  not for programs.

## A course builder's skeleton

A course builder is a program that builds the course a race is driven on, from stages' files. It is one function and one
macro:

```rust
use rc2k_program::builder::{BuildIn, Course};
use rc2k_program::guest::{self, Failure};

fn build_course(job: BuildIn) -> Result<Course, Failure> {
    let first_stage = job.stages.first().ok_or("the rally has no stage")?;
    let course_file = guest::read_file(&first_stage.course_file())?;
    guest::progress(1, 2)?; // an error when the player cancelled
    Ok(Course::new(course_file))
}

rc2k_program::course_builder!(build_course);
```

This one is not a complete builder: a course also needs its banks, sections and timed lines, which the game refuses it
without. [Course builders](Program-course-builders) ends with a whole one, from its `mod.toml` and rally file to the race.
`tools/programs/flat_report`, which the game's tests build and run, is the raw form of the same thing (`program!`, with
the blocks written by hand): it answers a report and no course, so a race on it is refused.
