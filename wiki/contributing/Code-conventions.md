# Code conventions

*Category: [Building and running](Building-and-running)*

How the code is laid out and the rules it follows. The code is a function-by-function port of
a 1999 program, and its shape shows that in places; the conventions below are what new and
reworked code is held to.

## Layout

| Path | What it holds |
| --- | --- |
| `src/` | The game crate, `rc2k_decomp`: state, flow, drawing, sound, input. |
| `rc2k_core/` | The game's rules as plain functions: no state of their own, no platform, no unsafe code. Most unit tests are here. |
| `rc2k_base/` | The foundation `src/` stands on: the typed cells (`memory`), the exact arithmetic (`math`), texts (`strings`), the error types and the program's log. |
| `rc2k_platform/` | The platform layer: SDL3 and the system's services (sound output, controllers, events, threads, the C libraries' wrappers). No game type in it. |
| `rc2k_derive/` | Derive macros for the typed records the state is made of. |
| `rc2k_roadkit/` | The road kit: reads the look of a stage's road and lays road, walls and land over a course. It reads and writes no file and calls nothing of the game. |
| `rc2k_joined/` | The connected rally's builder: a rally's stages made into one course, on the road kit. No files, nothing of the game. |
| `rc2k_program/` | The API that mods' programs are written with ([Mod programs](Mod-programs)); published as a crate of its own. |

Inside `src/` there is one folder per area of the game ([Modules](Modules)); which may use which is in [Code layers](Code-layers).

**One function per file.** Most files hold one function of the game, named after the file:
`src/physics/car_physics_step.rs` holds `car_physics_step`. The comment at the top of the file
says what the function does. To find something, search for file names.

**Rules in `rc2k_core`, state in `src`.** A function in `src/` typically gathers values from
the game's state, calls a function in `rc2k_core` to decide something, and stores the result.
New logic that can be written without the game's state belongs in `rc2k_core`, with tests.

## State: owners and cells

The game has no global variables. Its state lives in thirteen structs called **owners**, one per
area (`Race`, `Menus`, `Scene`, `Gfx`, `Sound`, `Audio`, `Input`, `Net`, `Saves`, `Strings`,
`System`, `Install`, `GameData`), each defined in its module's `owner.rs`. They are built once at start-up
and handed down the call chain; `Owners` (`src/owners.rs`) is a small struct of references to
all thirteen. A function takes the owners, or the parts of one, that it needs.

Inside an owner, values are held in **cells**: small typed containers that can be read and
written through a shared reference, atomic where more than one thread reaches them
(`rc2k_base/src/memory/`). So state is passed as `&`, not `&mut`, and which thread may touch what is
said by the cell's type.

More in [State and memory](State-and-memory) and
[Threads and shared state](Threads-and-shared-state).

## Errors

There are no hidden fallbacks. A function that cannot do its job says so, and the program ends
with the reason rather than carry on with wrong data. The types are in `rc2k_base/src/errors.rs`:

| Type | Meaning |
| --- | --- |
| `FatalError { code, message }` | A condition the original game treated as fatal, with its error number. The game's error report is shown. |
| `BadInput(reason)` | A value the code cannot handle sensibly: an index outside a table, a damaged file, a case the original itself went wrong on. The reason goes to `rc2k.log`. |
| `Recover(reason)` | A trouble the game can go back from: a player's file or a stage's data that cannot be used. The player is told and the game goes on in the main menu. |
| `Refused` | Any of the three, for functions that can meet more than one. |

Most functions return `Result<_, Refused>` (or `Result<_, BadInput>`) and pass errors up with
`?`. Do not swallow an error, substitute a default, or `unwrap` on data that comes from a file
or the network.

## Unsafe code

- `rc2k_core` forbids unsafe code outright.
- `rc2k_base`, `rc2k_platform` and the game crate deny it by default. A file may allow it only by
  saying so at its top, and only two kinds of file do: the wrappers around C libraries and the
  system (`rc2k_platform/src/ffi/` and a few more files of that crate) and the handful of memory
  primitives the cells stand on (`rc2k_base/src/memory/`). The game crate itself has only a few
  such files (the software renderer, the screen's pixels, the texture levels).
- Every unsafe block has a `// SAFETY:` comment saying why it is sound; every unsafe function
  has a `# Safety` section saying what its callers must promise. Clippy enforces both.
- Unsafe code is acceptable when it is proven sound and documented at the spot. Speed alone is
  not a reason to add it.

`tools/count_unsafe.py` counts what there is.

## Arithmetic that must match everywhere

Replays and network games only work if every machine computes the same numbers. Two rules
follow:

- Do not call the standard library's `sin`, `cos`, `atan2`, `powf` and their kind: the
  system's maths library may differ in the last bit between machines. Use
  `rc2k_core::math::portable` instead. `clippy.toml` lists these methods as disallowed, so
  clippy catches a slip.
- The physics keeps the floating-point behaviour of the original program (which values are
  held at higher precision, where they are rounded). Do not "simplify" an expression in the
  physics without checking a replay still plays back exactly ([Testing](Testing)).

## Comments

- A comment says what the code does and why, for someone reading the Rust code.
- No addresses, processor registers or disassembler names, and no history of how the code got
  here. Git has the history.
- The top-of-file comment describes the function: what it takes, what it gives or changes,
  when it refuses.
- Where the code deliberately keeps an oddity of the original game, say that it is deliberate.

## Style and lints

- `cargo fmt` formats everything.
- Clippy must give no warnings. The workspace turns on a few extra lints (`Cargo.toml`,
  `[workspace.lints.clippy]`).
- An `allow` goes on the one item that needs it, with its reason, never on a whole module.
- Names are explicit: prefer a long clear name to a short internal one.

## The game's behaviour

- The game is meant to play exactly as it did in 1999. A change to behaviour is either a fix
  of one of the original's bugs, recorded in [Fixed bugs](Fixed-bugs), or a deliberate
  difference, recorded in [Differences from the original](Differences-from-the-original).
- File formats stay compatible: old replays and saves must keep working
  ([Data formats](Data-formats)). New options go in the program's own file, not the
  original's.
- Platform code is not a copy of the 1999 platform: it uses today's libraries where they
  behave the same for the game.

## Keeping the wiki current

A change that alters something the wiki describes (a switch, a build step, a file format, a
module's job) updates the wiki page in the same commit. The wiki's source is the `wiki/`
folder of the repository: `Home.md` and `_Sidebar.md` at its top, the pages in
`playing/`, `modding/` and `contributing/` by reader. The published wiki is one set of pages, so a
link names a page without its folder (`[Car files](Car-files)`), a page's name is in one folder
only, and a page moves between folders with no change to its links. Two tests read the wiki
(`cargo test -p rc2k_core --test wiki_examples --test wiki_links`): its example files with the game's
readers, and its links, sidebar and switches ([Testing](Testing#the-tests-of-mods)).

Where a change is written up:

| The change | Goes to |
| --- | --- |
| Something a player meets | the topic's section of [Differences from the original](Differences-from-the-original); its Highlights hold at most fifteen entries, so one enters only in the place of another |
| A bug of the original put right | a full entry at the top of [Fixed bugs in detail](Fixed-bugs-in-detail), and one row under the same name in its group on [Fixed bugs](Fixed-bugs) |
| Something for people who make mods (a format, a key, the programs' API) | the page of the feature, and a line on [Changes for mod makers](Mod-changes) |
