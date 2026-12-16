# Mod programs

*Category: [Modding](Modding)*

A mod can bring a program: a WebAssembly module the game runs in a sandbox, to make what the mod's files
alone cannot. This page says what a program can be, what the sandbox allows, and how to write, build and
run a first one **outside the game's repository**. The other pages of the section are the reference:

| Page | Holds |
| --- | --- |
| [The API](Program-API) | the nine functions, the exports, the blocks, every limit |
| [Course builders](Program-course-builders) | a rally whose course a program builds; the kept build; replays |
| [Interface programs](Program-interface) | HUD pieces, menu entries, the debug window's section |
| [Editor modes](Program-editor-modes) | a mode of the stage editor with its own document |
| [The connected rally, internals](Connected-rally-internals) | how the largest program is made |

## The two kinds

| Kind | `kind` in `mod.toml` | `api` | The game calls it | It answers |
| --- | --- | --- | --- | --- |
| Course builder | `"course_builder"` (when left out) | 1 or 2 | when a race starts on a rally that names it, and when an editor mode opens on its course | a whole course: faces, textures, objects, sections, timed places |
| Interface program | `"interface"` | 2 | for each HUD frame, when the mod's page of the mods list opens, when the player picks one of its entries, in the stage editor | drawing commands, menu entries, one action after a pick, an editor mode's work |

A mod has any number of course builders and at most one interface program. One module may be both.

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
| No operating system | The game gives a module nine functions (`read`, `size`, `log`, `progress`, `fail`, `query`, `store_get`, `store_put` and `store_delete`) and nothing else: no WASI, no files of the system, no sockets, no clock, no random numbers, no threads. A module that imports anything else is refused when it is loaded, naming the import. |
| A fixed feature set | Core WebAssembly with sign extension, saturating float-to-integer, multi-value, bulk memory and reference types. SIMD, threads, memory64, tail calls, a second memory and a start function are refused. |
| Memory | One memory. A module may declare up to 1 GB and use up to 768 MB as a course builder, 64 MB as an interface program; `memory.grow` past that answers -1. |
| Time | Every call has a count of instructions (the same on every machine) and a time by the clock; whichever ends first stops the call. |
| Reads | `read` takes a game path, never a path of the system, and only the files the kind needs. An interface program reads only its own mod's `programs/` folder. Nothing of the player's `var` or `savedata`, ever. |
| Output | Every byte a program returns is checked as a file from the internet would be, before anything is drawn, raced or saved. |
| A thread of its own | A course build runs on a worker thread: the loading bar keeps moving and the player can cancel. |

The numbers are on [The API](Program-API#limits).

## A first program

The quickest start is to let the game make the mod and its project: `rc2k --new-mod <id> --program`, or the mods
page's "new mod" row ([Making a mod](Making-a-mod#a-mod-with-a-program)). The project has a build script and a
first program that draws the car's speed. The rest of this section builds the same kind of program by hand.

A piece of HUD that writes a line of text at the top of the screen. It is the smallest program whose
result can be seen.

### What you need

- Rust, by `rustup`, with the toolchain the game is built with and its WebAssembly target:
  ```
  rustup toolchain install 1.100.0 --target wasm32-unknown-unknown
  ```
- A clone of the game's repository, for the crate `rc2k_program`: the types and the functions a program
  uses. It is not published elsewhere; a program names it by its path.

Put your program beside the clone:

```
work/
  rc2k_decomp/            the clone (its folder rc2k_program is the crate)
  hello_hud/              your program
    Cargo.toml
    src/lib.rs
```

### `Cargo.toml`

<!-- example: toml -->
```toml
[package]
name = "hello_hud"
version = "0.1.0"
edition = "2024"
publish = false

[lib]
crate-type = ["cdylib"]             # a WebAssembly module, not a Rust library

[dependencies]
# The game's crate for programs, from a clone of the game's repository beside this folder.
rc2k_program = { path = "../rc2k_decomp/rc2k_program", features = ["guest"] }

[profile.release]
opt-level = "s"
lto = true
panic = "abort"                     # a panic ends the call; there is nothing to unwind into

[workspace]                         # this crate is its own workspace
```

Every line is needed:

- `cdylib` makes the `.wasm` file.
- The `guest` feature is the program's side of the crate: `guest::log`, `guest::read_file`, the macros.
- `panic = "abort"` keeps the module small and free of imports the game would refuse.
- The empty `[workspace]` keeps cargo from looking for a workspace above your folder.

### `src/lib.rs`

```rust
//! A piece of HUD that writes a line of text at the top of each player's view.
#![deny(unsafe_code)]

use rc2k_program::block::BlockWriter;
use rc2k_program::draw::{
    Anchor, DrawCmd, HAnchor, Point, RectF, TextAlign, VAnchor, Valid, write_draw_list,
};
use rc2k_program::event::Event;
use rc2k_program::guest::{self, Failure, Level};
use rc2k_program::registration::{InitIn, InitOut, Param};

/// The number this program gives its one handler: the game hands it back in every call.
const HELLO: u32 = 1;

/// Called once, when the game starts the program: what the program wants to be called for.
fn init(_game: InitIn) -> Result<InitOut, Failure> {
    guest::log(Level::Info, "hello from the program");
    // The game calls HELLO to draw the HUD piece that mod.toml names "hello".
    Ok(InitOut::new().on(Event::HudFrame, HELLO, Param::Piece("hello".into())))
}

/// Called for the piece: the answer is a list of drawing commands.
fn frame() -> Result<Vec<u8>, Failure> {
    let list = [
        // The list is good until the view's size, the player's choices or the mods change.
        DrawCmd::Meta {
            valid: Valid::Static,
            rate_divisor: 1,
        },
        // What follows is measured from the middle of the view's top edge, in HUD units.
        DrawCmd::Anchor(Anchor {
            h: HAnchor::Centre,
            v: VAnchor::Top,
        }),
        DrawCmd::Rect {
            rect: RectF {
                x: -110.0,
                y: 40.0,
                w: 220.0,
                h: 30.0,
            },
            color: [0, 0, 0, 140],
        },
        DrawCmd::Text {
            font: 1,
            text: "HELLO, RALLY".into(),
            at: Point { x: 0.0, y: 45.0 },
            size: 20.0,
            align: TextAlign::Centre,
            color: [255, 220, 60, 255],
        },
    ];
    let mut block = BlockWriter::new();
    write_draw_list(&list, &mut block)?;
    Ok(block.finish())
}

/// Every call of the game comes here, with the handler's number and the call's input.
fn call(handler: u32, _input: &[u8]) -> Result<Vec<u8>, Failure> {
    match handler {
        HELLO => frame(),
        other => Err(Failure(format!("no handler {other}"))),
    }
}

// Exports what the game calls: rc2k_api, rc2k_alloc, rc2k_free, rc2k_init, rc2k_call.
rc2k_program::interface_program!(init, call);
```

The shape is every program's: `init` says what the program has, `call` is one handler (an input block in,
an output block out), and the macro makes the exports. The instance lives for the session, so a `static`
keeps what the program wants to remember between calls.

The macro's exports are `unsafe` code, so a program says `#![deny(unsafe_code)]` and not `forbid`.

### Building

In `hello_hud/`:

```
cargo +1.100.0 build --release --target wasm32-unknown-unknown
```

The module is `target/wasm32-unknown-unknown/release/hello_hud.wasm`, some 30 KB.

The crate also builds for the machine it is written on, so the program can have tests of its own, run with plain
`cargo test`. No game runs there: `guest::log` writes to the standard error stream and every other function of the game
answers `Error::NoGame`, so a test is for the program's own rules, not for what the game answers.

### The mod

```
mods/hello_hud/
  mod.toml
  programs/hello_hud.wasm         the built module, copied here
```

<!-- example: manifest -->
```toml
id = "hello_hud"
name = "Hello HUD"
version = "1.0.0"
author = "Your name"
description = "A line of text at the top of the screen, drawn by a program."
game = ">= 0.1"

[[programs]]
file = "programs/hello_hud.wasm"    # the module, in the mod
api = 1                             # the API version the module was built for
kind = "interface"

[[hud_pieces]]
id = "hello"                        # the name the program registers its handler for
name = "Hello"                      # what the mod's HUD page calls the piece
per_player = true                   # drawn in each player's view
```

The piece's `id` and the program's `Param::Piece` must be the same word. A piece with no handler, or a
handler for a piece the manifest does not list, stops the program at its start.

### Running it

Switch the mod on at the options' **mods** page and start any race. The text is at the top of the view.
The program's log, `rc2k.log` in the game's folder, tells the story:

```
mods: hello_hud 1.0.0 on: 1 interface programs; fingerprint cbf29ce484222325
mods: hello_hud program programs/hello_hud.wasm e099dccc (33 KB, api 1, interface)
program of hello_hud [info]: hello from the program
mods: hello_hud: interface program programs/hello_hud.wasm e099dccc registered 1 handlers, 0 pictures (21619 instructions, 1152 KB)
```

- The first line is the mod as it was found: an interface program gives it no fingerprint.
- The second is the module, with the start of its hash.
- The third is the program's own `guest::log` line, with the mod's name in front.
- The fourth is the start: what it registered and what `init` cost.

On the mod's page of the mods list, the row "HUD pieces" opens the page where the player chooses who sees
the piece, its size and its place.

### When it goes wrong

| What is seen | Why |
| --- | --- |
| The mod is `refused` on the mods page | The manifest or the module is wrong: the reason is under the rows ([Why a mod is refused](Mod-refusals)). |
| The mod is on and nothing is drawn | The program was stopped. A notice names the mod, and `rc2k.log` has the reason: a trap, a call over its budget, an answer the checks refused. |
| A build error about `workspace.lints` | `rc2k_program` is not inside a clone of the whole repository: it takes its lint settings from the repository's own `Cargo.toml`. |
| `can't find crate for core` (or `std`) | The WebAssembly target is not installed for the toolchain 1.100.0. |

A stopped program stays off until the mods are read again: "look in the mods folder again" on the mods
page, or a change of the mods in force.

### Working faster: `--mod-dev`

Start the game with `--mod-dev`. It watches the `.wasm` files of the interface programs of the mods in
folders, about once a second. One that changes is read again: its instance is dropped and made again from
the new file at the next call, in a menu or in a race. Copy the new build over the old file and look at the
game.

- Only interface programs are watched. A changed course builder, `mod.toml`, picture or rally needs "look
  in the mods folder again": a course builder's file must be the one the mod was accepted with, or its
  build is refused.
- A mod in a `.zip` is not watched.
- The program's memory is lost with the old instance; what the mod has saved in the player's store is not.
- A build that does not load or start shows its notice, and the mod's programs stay off until the file
  changes again.

## The samples to read

| Source | What it shows |
| --- | --- |
| `tools/programs/flat_report` | the smallest course builder: `program!`, `read_file`, `progress`, `log`, a report |
| `tools/programs/damage_hud` | a HUD piece that reads the cars' damage and is called only when it changes |
| `tools/programs/markers` | an editor mode with a document |
| `tools/programs/rebuild_test` | an editor mode on a course a program builds |
| `tools/programs/connected_builder`, `connected_editor` | the connected rally |

Each has a `build.sh`; `tools/programs/build_mods.sh` builds the programs of the sample mods into
`mods/<id>/programs/`, and `./build.sh <target>` runs it before it copies `mods/` into the build.

## A course builder's skeleton

A course builder uses the other macro, `program!`, and answers which kinds it has:

```rust
#![deny(unsafe_code)]

use rc2k_program::block::BlockWriter;
use rc2k_program::guest::{self, Failure, Level};
use rc2k_program::kind::Kind;
use rc2k_program::tags::course_builder::OUT_REPORT;

fn init() -> Result<Vec<Kind>, Failure> {
    Ok(vec![Kind::CourseBuilder])
}

fn call(_handler: Kind, _input: &[u8]) -> Result<Vec<u8>, Failure> {
    guest::log(Level::Info, "reading the stage's settings");
    guest::progress(0, 2)?; // an error when the player cancelled
    let settings = guest::read_file("files/levels/level41/localdat")?;
    guest::progress(1, 2)?;
    let mut block = BlockWriter::new();
    block.record(OUT_REPORT, format!("{} bytes\n", settings.len()).as_bytes())?;
    Ok(block.finish())
}

rc2k_program::program!(init, call);
```

This is `tools/programs/flat_report`, which the game's tests build and run. It answers a report and no
course, so a race on it is refused; a real builder answers the course's records
([Course builders](Program-course-builders)).
