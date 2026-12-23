# The program of the mod `{{id}}`

A Rust project that builds the program of the mod "{{title}}". The mod itself (its `mod.toml` and
what the game loads) is the folder `mods/{{id}}/` in the game's folder. This project can be
anywhere: keep it here, move it, put it under git.

## What you need

Rust, installed with [rustup](https://rustup.rs). Nothing else: the first build installs the Rust
version and the WebAssembly target this project names (`rust-toolchain.toml`). A program needs no
C compiler and no Visual Studio Build Tools.

## Build

**Build with the script, not with `cargo build`.** Cargo only compiles; the script also copies the
program into the mod and has the game check it.

| System | Command, in this folder |
| --- | --- |
| Windows | `build.cmd` |
| Linux, macOS, Steam Deck | `./build.sh` |

In an editor (RustRover, VS Code), make the script the project's build action: a run configuration
of the kind "Shell Script" for `build.sh`, or a task whose command is `build.cmd`. The editor's own
"Build" runs `cargo build`, which leaves the mod as it was.

The script does three things:

1. `cargo build --release` makes `target/wasm32-unknown-unknown/release/{{program}}.wasm`.
2. It copies that file to `mods/{{id}}/programs/{{program}}.wasm` in the game's folder.
3. It runs the game with `--check-mod {{id}}`. The game reads the mod, starts the program and
   prints what it found, without opening its window. A line with `refused` or `stopped` says what
   is wrong.

Then start the game, switch the mod on at options, mods, and start a race: the line `SPEED` and a
number is at the top of the screen.

## Changing the program and seeing it

Start the game with `--mod-dev --only-mod {{id}}` and leave it running. After each change run the
build script again: the game loads the new program about a second later, with no restart.

What the program writes with `guest::log` is in `rc2k.log` in the game's folder, as
`program of {{id}} [info]: ...`. If the program stops, the reason is there and on the Mods page.

## The files

The mod has two halves: what the game loads, in `mods/{{id}}/` in the game's folder, and the program's source, in this
folder.

| File | What it is for |
| --- | --- |
| `mods/{{id}}/mod.toml` | the manifest: the mod's name, its program, and the piece of HUD `id = "speed_line"` that `SPEED_LINE_PIECE` in `src/lib.rs` names |
| `mods/{{id}}/programs/{{program}}.wasm` | the built program: the build script copies it there |
| `mods/{{id}}/README.md` | the mod's notes for the people who read it; the game does not look at it |
| `src/lib.rs` | the program: its handlers (`init`) and the function that draws the piece (`draw_speed_line`) |
| `Cargo.toml` | the project: its name and its one dependency, the game's API crate `rc2k_program` |
| `rust-toolchain.toml` | the Rust version and the WebAssembly target; rustup installs them by itself |
| `.cargo/config.toml` | builds for WebAssembly by default, so editors check the code as the game runs it |
| `build.cmd`, `build.sh` | the build script |
| `rc2k_mods_folder.txt` | where this machine's game keeps its mods (one line; git ignores it) |

The program's texts are plain words. A text that begins with `text:` would be a key of the mod's language files,
`mods/{{id}}/lang/<language>.toml` (the wiki's page "Mod texts").

The API's pages: `cargo doc --open` in this folder. The wiki's pages "Mod programs" and
"Interface programs" describe what a program can do, and "Why a mod is refused" every message.

## If the game or this project is moved

- **This project moved:** nothing to do. The script finds the game through `rc2k_mods_folder.txt`.
- **The game moved, or this project was copied to another machine:** write the path of the game's
  `mods` folder as the one line of `rc2k_mods_folder.txt` (make the file if it is not there).
  For one run, the variable `RC2K_MOD_DIR` does the same:
  `RC2K_MOD_DIR=/path/to/game/mods ./build.sh`, or on Windows `set RC2K_MOD_DIR=C:\path\to\game\mods`
  before `build.cmd`.

## Tests of your own

`cargo test` here would build for WebAssembly, which cannot run tests. To test your own rules on
this machine, run `cargo test --target <your machine's target>` (`rustc -vV` prints it as `host`).
That needs a C linker (`gcc`, or the Visual Studio Build Tools on Windows); building the program
does not.
