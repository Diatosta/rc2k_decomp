# Module: rc2k_core and rc2k_derive

*Category: [Module reference](Modules)*

`rc2k_core/` is the game's logic as plain Rust: formulas, table lookups, file layouts, the
order of steps in a flow. It has no state of its own, does not know about the window, sound or
files on disk, and contains no unsafe code (the crate forbids it). Because of that its tests
run anywhere, without the game's files, and most of the project's unit tests are here.

## How `src/` uses it

A function in `src/` typically gathers values from an owner, calls a function in `rc2k_core`
to decide something, and stores the result. Where the logic is a longer sequence that needs
to call back into the game (run a screen, play a sound, read a file), `rc2k_core` defines a
trait for what it needs and `src/` implements it. For example the event flows are written in
`rc2k_core::menu::flow` against a trait (`Game`), and `src/menu/flow_game.rs` (`Game`) is the game's
side of it; the screens' layout rules in `rc2k_core::screens` draw through the traits
implemented in `src/screens/game_screen.rs`.

When a comment in `src/` says "Logic in `rc2k_core::...`", the rule itself is there.

## Its folders

Most folders mirror `src/`'s: the logic of `src/physics/` is in `rc2k_core/src/physics/`, and
so on.

| Folder | Holds |
| --- | --- |
| `mods`, `stage_edit`, `content` | The rules of mods; a stage's course file and the changes mods make to it; the registry of the game's and the mods' tables. |
| `audio`, `sound` | Voice and mixer rules, levels, command layouts; the race's sound decisions. |
| `draw_calls`, `scene`, `hud`, `effects` | Geometry, lighting, fog, texture levels, HUD shapes, particle and weather rules. |
| `drive`, `physics`, `race` | The simulation's steps, the car model's formulas, replay block sizes and packing (`drive/replay_frames.rs`, `drive/rle.rs`), course records, pace notes. |
| `files` | Path rules, wildcards, the packed-file format (`packed.rs`), settings lines. |
| `gfx` | PCX and PNG decoding (`pcx.rs`, `png.rs`) and writing, pixel conversion, glyph cutting, screen-mode choice, the scaled frame's plan (`scaled_frame.rs`), the frame limit. |
| `film` | The films' decoders: MPEG-1 video and MP2 sound, Indeo 4 video, and the pacing of a film's frames. |
| `input` | Key tables, device and force-feedback rules. |
| `install` | The installer's pages, script and record rules. |
| `math` | Vectors, the random generator, portable sine / cosine. |
| `menu`, `screens`, `service` | The event flows, championship points, list menus, the launch switches (`menu/launch.rs`), screen layouts, repair and set-up rules. |
| `net` | Message layouts, the inbox, the lobby's lists. |
| `options`, `saves` | The options model and its two file forms (`options/toml_file.rs`, `options/old_file.rs`); best times, scores and the saved game's layout. |
| `programs` | What a mod's sandboxed program returns, checked (`course.rs`, `output.rs`), the limits of a run (`limits.rs`) and the cache key (`key.rs`); see [Mod programs](Mod-programs). |
| `strings` | Text handling, the language file and lexicon. |
| `system`, `threading`, `memory`, `fatal` | Command line, time packing, machine facts, and small rules of those areas. |
| `cli.rs`, `discord.rs`, `words.rs`, `checksum.rs` | The table of every command-line switch, what the Discord status says, numbers kept as "may be none" words, and the checksum the tests freeze records with. |

## rc2k_derive

`rc2k_derive/` is a small procedural-macro crate with four derives used on the game's
records in `src/` and `rc2k_base`:

| Derive | What it gives a struct |
| --- | --- |
| `Cells` | Copying, merging and visiting its cells field by field. |
| `ByteView` | For a struct with a fixed layout: finding its cells by byte offset, and the field paths the debug window shows. |
| `ZeroCells` | A way to make it with every cell zero. |
| `PlainRecord` | For a record of plain values (numbers, arrays, records of them): merging and walking it field by field. |

The traits they implement are in `rc2k_base/src/memory/` (`cells.rs`, `plain_record.rs`).

## rc2k_program

`rc2k_program/` holds what a mod's program and the game say to each other: the block format, the kinds of
program, the API's names and codes. It has no dependencies, and without its `guest` feature (on by default: the program's side) no std beyond alloc, so a program's own crate uses
it too; `rc2k_core::programs` is the game's side. See [Mod programs](Mod-programs).

## Running its tests

```sh
cargo test -p rc2k_core
```

## Related pages

[State and memory](State-and-memory), [Code conventions](Code-conventions),
[Testing](Testing), [Building from source](Building-from-source).
