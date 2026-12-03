# Mod programs

*Category: Getting started*

A mod can bring a program: a WebAssembly module the game runs in a sandbox, to make something the mod's
files alone cannot, first a course built from several stages (a joined rally). **The runtime, the sandbox and
the program's API exist; the game does not call a program anywhere yet** (a rally that names one comes next), so
a mod with a program is accepted and its module is hashed into the mod's fingerprint, and nothing more happens.

## The rule: nothing a program returns is trusted

A program is attacker-supplied code as far as the game is concerned. It cannot read the player's files, use the
network or the clock, start anything, or hold more than its share of time and memory; and every byte it returns is
read as strictly as a file from the internet. The limits are named constants in `rc2k_core::programs::limits`.

What stops it:

- **No operating system.** The game gives a program five functions and nothing else: no WASI, no files, sockets,
  clock, random numbers, threads or processes. A module that imports anything else is refused when it is
  loaded, naming the import (`wasi_snapshot_preview1::fd_write`, `rc2k::exec`, a `read` with the wrong parameters).
- **A fixed feature set.** The core WebAssembly plus sign extension, saturating float-to-integer, multi-value, bulk
  memory and the default reference types. SIMD, threads (shared memory), memory64, tail calls, a second memory and
  a start function are refused. At most 10 000 functions, and the interpreter's other strict counts (globals,
  tables, segments, parameters).
- **Memory.** One memory, 768 MB at most; `memory.grow` past that answers -1 to the module. Tables of at most 10 000
  elements. A module that declares more than it may have is refused.
- **Time.** Every call has 200 000 million instructions (counted, so the same on every machine) and 120 seconds by
  the clock, whichever ends first; the instructions are given in slices of 50 million and the clock and the player's
  cancel are looked at between slices. A runaway recursion traps at 4096 calls deep.
- **Reads.** `read` and `size` take a game path, not a file name of the system: the path is checked the way every
  mod file's name is (no drive, absolute path, `..`, empty part or odd character; `var` and `savedata` are never
  game paths), then looked up the way the game looks up a file (a mod's file first, then the game's own), and only in the
  folders the kind of program needs: for a course builder `files/levels`, `srclvls`, `files/maps`, `files/a`,
  `files/s`, and the mod's own `rallies`, `stages` and `programs`. Not the options file, not saves, not sounds.
  One read copies at most 64 MB; a call reads at most 512 MB in 4096 calls. The game keeps the files a program reads
  in a small cache, so reading one file again is cheap.
- **Log.** `log` writes a line to `rc2k.log` with the mod's name in front: control characters turned into `?`,
  at most 512 bytes a line, 1000 lines a call.
- **Everything is checked on the way in and out.** Pointers and lengths against the module's memory (no sum wraps),
  the output's place and length against the memory and the most a call may give, and then the output's own checks
  (`rc2k_core::programs::output`).
- **A thread of its own.** A call runs on a worker thread with a cancel: the loading screen keeps its bar, the
  player can cancel, and a panic in the host stays in the thread and comes back as a refusal.

A program never runs on its own, and never during a race: the game calls it at moments the kind of program fixes.

## The API, version 1

The module imports from `rc2k` and exports what the game calls. At the raw boundary there are only numbers
(WebAssembly 1.0 core, no component model); the `rc2k_program` crate gives both sides the typed version, so
a mod author never sees a code.

Imports, each answering a count or a negative number from a closed list of errors:

| Import | What it does |
| --- | --- |
| `read(path_ptr, path_len, offset: u64, dst_ptr, dst_len) -> i32` | Copies up to `dst_len` bytes of a game file from `offset`; the count, 0 at the end of the file. |
| `size(path_ptr, path_len) -> i64` | The file's size. |
| `log(level, ptr, len) -> i32` | A line for the log (0 error, 1 warning, 2 info, 3 debug). |
| `progress(done, total) -> i32` | Tells the loading bar; answers 1 when the player cancelled (return soon). |
| `fail(ptr, len) -> i32` | The reason the program is about to give up with. |

Errors the functions give, and what a Rust program sees: `BadRange`, `BadPath`, `NotFound`, `NotAllowed`, `TooBig`,
`QuotaUsed`, `BadArgument`, and `Cancelled` from `progress`.

Exports: `memory`; `rc2k_api() -> u32` (the version it was built for, which must be the manifest's `api`);
`rc2k_alloc(len) -> ptr` and `rc2k_free(ptr, len)` (room for what the game gives, and for what it takes back);
`rc2k_init(in_ptr, in_len, out_ptr_ptr) -> status`, called once when the instance is made, which answers with the
handlers the program registers; and `rc2k_call(handler, in_ptr, in_len, out_ptr_ptr) -> status`, which runs one handler.
Both write the output's pointer and length (two little-endian `u32`) where `out_ptr_ptr` says; the game copies the
output at once and frees it. A status of 0 is success; a negative one is a failure, shown with the reason given by `fail`.

**The instance lives for the session.** It is made once, `rc2k_init` runs once, and the handlers are called as
often as the game has a moment for them; what the module keeps in its memory stays between calls. Each call has
its own budget of instructions and time and its own counts of reads and log lines. The handler numbers are the
game's: `1` is the course builder.

Input and output are blocks (`RC2P`, version 1): a `u32` magic and version, then records of a `u16` tag, a `u32`
length and the bytes; integers are little-endian and floats their IEEE bits; a reader skips tags it does not know.

## In the manifest

```toml
[[programs]]
file = "programs/builder.wasm"   # in the mod; the name ends with .wasm
api = 1                          # the version of the API it was built for
```

The file counts as play data: it is part of the mod's fingerprint, so a replay made with another module is another
game; but it does not make the mod one that changes the game's own stages. The game refuses the mod, naming the file, if
the module is not a file of the mod or is over 64 MB. The mods page shows "1 programs" among what the mod holds
and the log line of a mod that holds one; the module's SHA-256 is what replays and the cache will know it by.

## A program in Rust

`tools/programs/flat_report/` is the whole example: a crate of type `cdylib` that depends on `rc2k_program` with the `guest`
feature and is built with `cargo build --release --target wasm32-unknown-unknown` (and `panic = "abort"`).

```rust
use rc2k_program::guest::{self, Failure, Level};
use rc2k_program::{block::BlockWriter, kind::Kind, tags::course_builder::OUT_REPORT};

fn init() -> Result<Vec<Kind>, Failure> {
    Ok(vec![Kind::CourseBuilder])               // the handlers this program has
}

fn call(_handler: Kind, _input: &[u8]) -> Result<Vec<u8>, Failure> {
    guest::log(Level::Info, "reading the stage's settings");
    guest::progress(0, 2)?;                     // Err(Cancelled) when the player cancelled
    let settings = guest::read_file("files/levels/level41/localdat")?;   // Err(NotAllowed) outside the folders
    let mut block = BlockWriter::new();
    block.record(OUT_REPORT, format!("{} bytes\n", settings.len()).as_bytes()).map_err(|e| Failure(format!("{e:?}")))?;
    Ok(block.finish())
}

rc2k_program::program!(init, call);             // exports rc2k_api, rc2k_alloc, rc2k_free, rc2k_init, rc2k_call
```

A program uses `deny(unsafe_code)`, not `forbid`, for the macro's exports (and its own `unsafe` is none). The same
file is built and run by the game's tests.

## API v2 (in progress)

The interface kind of program (menus, pages, the HUD) is being built on the same sandbox. **So far its types and
checks exist and the game can start such a program and call it; nothing draws or adds an entry from what it
returns yet.** Nothing about version 1 changes: a version only adds. Version 2 adds the `query` function to the five
of version 1; a module of kind `interface` is built for api 2, a course builder may stay at api 1.

- **Events, not hooks.** The game names a closed list of events (`menu.entries`, `menu.pick`, `page.build`,
  `page.event`, `hud.frame`, progress notices such as `race.finished`, and the course build). Each has a class:
  *presentation* events run on one instance that lives as long as the mod set, may keep state and can only
  return presentation (entries, pages, drawings, one verb after a player's pick); the *play* event (the course
  build) runs on a fresh instance each time and is the only code a replay depends on. A tag of the other class in
  an output is refused, not skipped.
- **Queries** are read-only snapshots (rallies, stages, cars, modes, settings, menu state, the player's progress):
  each record starts with its own version and a newer version only appends fields. A play handler may ask only
  the static topics.
- **Menus.** A program may add, hide and replace entries of the game's lists (single rally, time trial, arcade,
  the main modes, the options pages). The Mods page and the switch that turns every mod off cannot be hidden or
  replaced.
- **Pages** are data (text, list, choice, toggle, number, button), laid out by the game in its own style under
  the mod's name; no text input.
- **Verbs** are a closed list (a message, open or close a page, the mod's own settings, start a race). A race is
  described, not scripted: mode, course (a rally, a stage, a list of stages or a program's own course), cars,
  setup, modifiers, start state, weather, opponents, rules, a records key and a token echoed in the results.
  The description is checked here and again against the mode's allowed set when the race starts.
- **Drawing** is a list of commands (rectangles, lines, convex polygons, arcs, sprites from a list of pictures
  given at start-up, text, clips) in HUD units against an anchor of the view; the whole list is checked before
  anything is drawn: finite numbers within 4096, at most 256 commands and 512 vertices.
- **Unlock conditions** for a mod without code are a closed grammar in the manifest (`all`, `any`, `not`,
  `rally_finished`, `stage_time_under`, `flag`, `mod_installed`), read by `rc2k_core::content::conditions`.

What the queries are answered from is in place, still unused by any program:

- **The registry** (`rc2k_core::content::registry`) is the game's own rallies, stages, cars and modes with the mods' rows
  after them, one list each, in the order the menus show them. A game row is `game:N` (its place in the game's table,
  from 0); a mod's is `modid:name`. A stage's `place` is the game's course number, or 1000 and up for a mod's stage. With no
  mod it is exactly the game's tables. Lengths are metres, power bhp, mass kilograms; a car's class is `class0` to
  `class3`; the modes' bounds are the interface's outer ones until a race can be started by a program.
- **The race snapshot** (`rc2k_core::race::snapshot`, version 1) is what a HUD piece may see of a race, per car: place,
  checkpoint, the speed digits and the dial the game's own HUD shows, gear, steering and pedals (0 to 1), the stage time
  and splits in milliseconds (0 before the start), and the 51 damage gauges as whole numbers with a table naming each
  one's part and wheel. A program is given only the parts it asked for. A game started with `RC2K_SNAPSHOT_CHECK` set
  compares the snapshot with the numbers the HUD's panel holds every frame and logs a difference.
- **The answers** (`rc2k_core::programs::answers`) turn a query into its records from the registry, the mod's own
  settings, the menus' place and the progress, charged against the call's budget (8 queries and 256 KB a call, 64 and
  4 MB at start-up). A topic the game does not keep (the progress topics, today) is refused, never answered empty.

### The interface program's host

- **Manifest.** `[[programs]]` takes `kind = "interface"` (or `"course_builder"`, the default); an interface program
  is `api = 2` and a mod has at most one. One file may be listed for both kinds. The mod's row shows its programs
  ("interface", "course builder") in the debug window's mods table; a stopped one says why.
- **One instance per mod**, made the first time the game needs it (the module read from the mod and compared with the
  hash it was accepted with, 64 MB of memory at most), kept for the session and dropped with the mod set. Its
  `rc2k_init` is told the API and content versions, may `query`, and answers with its registrations (event, its own
  handler number, a place or a HUD piece); a registration for an event of another class, or a number or event twice,
  stops the program at its start.
- **Per call** a program has its own allowance: the start-up 200 million instructions and 5 s; a menu or page call
  20 million and 0.5 s; a HUD frame 400 000 and 0.1 s with 16 KB of output; its queries 8 and 256 KB a call (64 and
  4 MB at start-up). A `query` that is refused gives the program a code (`-8` for what the game does not keep) and a
  warning in the log, never a trap.
- **Stopping.** A trap, memory that runs out, a start-up that fails or a reply the checks refuse stops the program at
  once; a HUD frame that runs over or draws wrongly is skipped (nothing is drawn for it), and the third such frame
  in 120 stops it. A stopped program is off for the mod until the mods are read again (the rescan on the mods page,
  or a change of the mods in force); the player sees a notice that names the mod (over the race for a few seconds;
  always in the log and in the mods table) and nothing takes its place.
- **Reading the mods again** keeps an instance whose module and world (the mods and values in force) are the same
  and makes the others again at their next call, a stopped program too.
- **Developing.** `--mod-dev` watches the program files of the mods in folders: a file that changes is read and
  hashed, its instance dropped (its memory is lost, the mod's store is not) and made again from the new file at the
  next call, in a menu or in a race; a build that does not load or start shows its own notice and the mod's programs
  stay off until the file changes again.
- **Not yet:** the HUD's rate limits and the 1.5 ms average cap, drawing the notice in the menus, and the hash of a
  program that only presents leaving the mod's fingerprint (it counts as play data today).

Every check lives in `rc2k_core::programs::interface` (one decoder per reply) with the fuzz targets
`program_registration`, `program_entries`, `program_action`, `program_page`, `program_draw`, `program_query` and
`program_conditions`; the types, limits and encoders are in `rc2k_program`.

## What exists, and what comes next

- `rc2k_program`: the block, the kinds, the API names and signatures, the typed errors and the `guest` side.
- `rc2k_core::programs`: the limits, the checks of everything a program returns (`validate_course`,
  `decode_course_result`), the cache key (SHA-256 of the kind, the API, the module, the game's host revision, the
  input, and the files read with their hashes), the allow-list of reads, the answers to the five calls.
- `rc2k_decomp::programs`: the `ProgramRuntime` trait, the interpreter (wasmi, pure Rust, no JIT), the game's files
  as the program reads them, and the worker thread.
- The check round runs `cargo audit` and the fuzz targets `program_block`, `program_course`, `program_result` and
  `program_host` (the calls' pointers, lengths and paths against a lent memory).

Next: calling a program while a race of a rally that names one loads (behind the loading bar), the cache on disk,
and the replays' record of the module's hash.
