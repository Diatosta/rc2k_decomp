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
- **Time.** Every call has 2 000 000 million instructions (counted, so the same on every machine) and 300 seconds by
  the clock, whichever ends first; the instructions are given in slices of 50 million and the clock and the player's
  cancel are looked at between slices. A runaway recursion traps at 4096 calls deep.
- **Reads.** `read` and `size` take a game path, not a file name of the system: the path is checked the way every
  mod file's name is (no drive, absolute path, `..`, empty part or odd character; `var` and `savedata` are never
  game paths), then looked up the way the game looks up a file (a mod's file first, then the game's own), and only
  the files the kind of program needs: for a course builder the stages' `srclvls/levelNN/cdat00c` (the game's packed
  copy is unpacked for it when no source file is there) and `localdat`, `files/levels/levelNN/localdat`,
  `files/maps/mapNN.sq`, the three texture info files, the object models (`files/a`, `files/b`, `files/g/frnt`,
  `files/s/extr`: `objNNNN.ro3`), a mod's own stages (`stages/<name>/cdat00c` and `localdat`) and the mod's own
  `programs/` files. Not the options file, not saves, not sounds.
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
- **Not yet:** drawing the notice in the menus.
- **Presentation is not play.** A mod whose programs are all `interface` (and that has no other play data) has the
  fingerprint of a mod with its pictures alone: its records, replays and saved games are those of the game, a replay
  made with it plays without it, and it does not change who can play together. A `course_builder` program still counts
  as play data. (The module's hash is still shown on the mods page.)

### The mods' HUD

A mod lists its pieces of HUD in `mod.toml` (`[[hud_pieces]]`, at most three: an `id`, a `name`, `per_player`,
`default_on`) and its interface program registers a `hud.frame` handler for each piece, and for no other: a piece with
no handler, or a handler for a piece the manifest does not list, stops the program at its start. A program's
`[[programs]]` entry says which parts of the race the pieces are told of (`hud_inputs`: `damage`, `speed`, `times`,
`position`, `course`); a part it did not ask for is empty.

- **When.** Each frame of a race or a replay, after the game's own HUD and before the notice strips of the cars, for
  each player's view: a piece with `per_player` is called for each view it is on for, any other piece once, drawn over
  the whole screen. The call is made on the game's thread; the render thread only sees the checked list.
- **Told.** One `IN_HUD_VIEW` record (`rc2k_program::hud::HudView`: the player, the view's size in units, its part and safe
  inset, the aspect, the frame number, the milliseconds since the piece was last called, replay or race, the camera and
  the weather, then the slot of the car the view follows, then `HudScreen`, where the screen lies, then `HudBar`, where the game's progress bar's parts lie, see Where) and one `IN_HUD_CAR` record for each car of the race
  (`CarState`, with the parts the program asked for in `hud_inputs`).
- **Where.** The program never learns the real resolution. Each view (the whole screen, or a player's part of a split
  screen) is 600 units high; its width follows the part's shape inside the HUD box the player chose (800 at 4:3, about
  1067 at 16:9) and inside the area a phone's notch leaves free. A list's `Anchor` command says whether its
  coordinates are measured from the left, centre or right and the top, middle or bottom of that view, so a piece
  keeps to its corner at any width. The view is the HUD box, which may
  be narrower than the screen (a centred 4:3 box on a 32:9 window), so the call is also told where the whole screen
  (the player's part of it) lies in the view's units (`HudScreen`, written after the viewed car in version 2 of the
  record; a version 1 record means the screen is the view): its left and top edge, zero or less, measured from the
  view's left and top (from the left of the view whatever the `Anchor`: with a centre anchor, take the view's half
  width off), and its width and height, which reach at least over the view. A piece that replaces the progress
  bar uses them to fill the top edge as the game's own bar does; a record whose numbers are not finite or leave
  part of the view outside the screen is refused.
  The same record (version 3; an older one means the layout's own bar, from 137 units to 113 short of the view's right
  edge) tells where the game's progress bar's parts lie (`HudBar`: the left edge of its first part and the right edge of
  its last, in units from the view's left edge): the game's bar keeps its end caps (the clocks) at their size and stretches
  its middle over the rest of a wide view, so a replacing bar draws its parts between the same two places, whatever the
  HUD setting, instead of the 550 units of a 4:3 view; a record whose bar is not inside the view is refused. Nothing is drawn outside the player's part. Angles are radians, 0 along +x and
  growing downwards on the screen.
- **What.** Rectangles, lines (with a width), convex polygons and ring segments are drawn, in order, as flat colours
  with alpha (or added to what is behind, with `Blend`), cut to the clips; the vertex budget is 512 a view. **Texts**
  are drawn in the game's own letters: `Text` names a font (0 the race's notice font, 1 the same letters in its brighter
  palette), the point of the line's top the text is aligned to (left, centre or right), the height of the line in units
  (6 to 200) and a colour; the letters take the colour (the outline stays dark) and its alpha. The fonts have capitals,
  digits and punctuation, so a letter is drawn as a capital and any other character than ASCII is refused with the
  list. A text costs 4 vertices a letter of the budget, is cut to the view's part and its clips, and is drawn over
  the shapes of every piece, under the game's own notices. **Pictures** are checked and counted but **not drawn yet**
  (they need texture slots of their own); the log says so once for each piece.
- **How often.** A list says how long it is good for (`Meta`): `Static` (never called again until the view's size, the
  player's choices or the mods change), `UntilChange(parts)` (called when a figure of those parts of the race
  changes), `Frames(n)`, or every frame. A program may ask for a slower rate (`rate_divisor`). Whatever it asks, the game
  keeps the average time of a mod's HUD calls over 60 frames: past 1.5 ms it halves the rate the mod is called at (to
  a least of every 8th frame) and shows a notice once. A frame that is refused is not drawn and the earlier list is not
  put in its place; the third in 120 stops the mod's programs (as above).
- **The player's choices**, on the mod's page (Enter on a mod with pieces; the row "HUD" opens a page of four rows for
  each piece): who sees it (off, all players, or one player), its size (50 to 200 %) and how far it is moved across and
  down (up to 400 units either way). They are kept in `var/rc2k_mod_hud.toml`, a table for each `mod:piece`; nothing
  of them is in a replay.
- **Replays.** The HUD is presentation only: it is not in a replay, and a replay is watched with the HUD of the mods
  the list has on, whether or not it was made with them. `--render-replay` leaves it out unless `--mod-hud` is given, so
  a render is what it was.
- **The course** (`hud_inputs = ["course"]`). A piece told of the course gets, besides the cars, the course's timed
  places in order (`rc2k_program::course::CoursePlace`: the stage a place belongs to, its role (start, split or
  finish), its checkpoint and how many metres along the course it lies; none on a stage of the game that times no
  places) and, for each car, how far along the course it is and the figure it made at each place it crossed (the place in
  the field or among the rivals, as the game's split colours are made). Nothing of it is of any mod: a course a program
  built, a stage of the game and a course of sections give the same. A list that is `UntilChange` of the course is called
  again when a car passes a checkpoint.
- **Replacing a piece of the game's HUD.** A `[[hud_pieces]]` entry may say `replaces = "progress_bar"` (the one
  piece there is so far; more are added to the list in `rc2k_core::programs::hud::replace`, each with an id that stays).
  Where the piece is on for the player, its mod's program has not stopped and the mods' HUD is shown, the game does not
  draw the progress bar (the strip, its parts and the markers on it) and the mod's piece is drawn in its place. A mod has at most one
  piece for each piece of the game; an id that is none of the game's is refused with the list.
  **Where it applies:** only on a race of a course a program builds, of the mod itself or of a mod that `depends` on it
  (however far down the chain, `Mods`); never on the game's own stages and never on the courses of mods that do not
  need it. So a mod that depends on `connected` has `connected`'s rolling bar on its own courses without using anything
  else of it, and the game's plain stage bar stays on every stage of the game with `connected` on. The piece is
  not drawn at all where it does not apply.
- **What a call costs** (a program that draws nothing itself, so the figures are the game's side: the call, the checks of
  the list and its shapes; measured with a stub program, `measure_hud_call_costs` in the host's tests, 2026-12-03):

### The debug window's section

In a build with the debug window, a mod's interface program may register a `debug.section` handler (no parameter). The
Teleport tab asks for it, once for each race and when the mods change, for every mod in force whose say reaches the
course of the race (as for the replacing pieces above), telling it the course's timed places (the `course` input
without cars). The reply (`rc2k_program::debug::DebugSection`, checked in `rc2k_core::programs::interface::debug`) is a
title, at most 128 **buttons** (a label of at most 40 plain characters and a checkpoint) and at most 128 **marks** (a
label, a checkpoint and a colour). A button asks the game to put the first player's car on that checkpoint, as the tab's
own do; a mark is a dot of its colour on the tab's plan, listed under the section. A button or mark at a checkpoint the
race does not have is left out (said in the log). A car put on the line makes the race a teleported one: it
does not count and its replay is not saved by itself. The game adds nothing connected-like to the tab: the connected
mod's section lists the start of each stage and the middle of each join, made from the timed places' roles.

### Menu entries

A mod's interface program may add entries to the game's menus. It registers `menu.entries` for a *place* (a named list the
game fills: `main.modes`, `single.rallies`, `time_trial.rallies`, `arcade.rallies`, `options.pages`, `mods.pages`) and one
`menu.pick`. The game asks `menu.entries` when a menu opens (not every frame): the input (`rc2k_program::menu::EntriesIn`)
is the place, the rows the place already has (the game's own, with the labels the player sees) and where the menus are.
The answer (`EntriesOut`) may **add** entries (a key, a label of at most 64 characters, `Last` or `Before` / `After` another
key, enabled, shown / hidden / locked with a reason), **hide** the game's rows and **replace** them (a replacement shows the
mod's name after its label, so it cannot pass for the game's). The ways to the Mods page (`main.options`, `options.mods`) and
everything of the mods page's own list are never hideable or replaceable: an answer that tries is refused. The final list
of a place is the game's rows with each mod's answer put on in the mods' order (`rc2k_core::menu::places::resolve`); an
answer that cannot be put on (a row that is not there, an ordering key that is not there, an entry twice, too many) is left
out whole and the program is stopped with a notice, as for any reply the checks refuse. With no program, a place is the
game's own list.

When the player picks an entry the game calls `menu.pick` (`PickIn`: the entry's key, the player, the page) and the program
answers one action. The verbs a pick may do today, each checked again by the game when it runs them:

- `ShowMessage(text, kind)`: the game's message box, the mod's name in front of the text (at most 512 characters).
- `OpenModSettings`: the mod's settings page (refused, and the program stopped, if the mod has no settings).
- `SetOwnSetting(name, value)`: the mod's own setting only; the number is a switch's 0 or 1, a slider's value or a
  choice's place in its list, and must be one of the setting's values; it is kept like a step on the settings page.
- `Nothing`. `OpenPage` has a lane of its own; a pick that asks for it now stops the
  program.

Where the entries show: of the places, the one a screen is built for today is `mods.pages`. A mod whose program adds entries
there has a row "menu entries" on its page of the mods list (after its settings and its HUD pieces row), with the number of
entries as its value; Enter opens a page of them, ten to a page (the button under the rows goes on to the next page, Escape
goes back), a locked entry shows its reason in the value column and cannot be picked. The other places' lists are resolved
and their `menu.entries` calls made by the same code, but their screens (the main menu's and the options' carousels, the
rally lists) are still the game's fixed ones. The sample mod `menu_entries` shows each verb.


  | List | Call and checks | Shapes | Machine |
  | --- | --- | --- | --- |
  | 1 rectangle | 0.5 us | 0.1 us | Dell (i5-1335U) |
  | 40 rectangles | 1.4 us | 3.6 us | Dell |
  | 120 rectangles (480 vertices) | 3.4 us | 10.8 us | Dell |
  | 40 rectangles, the program spending 20 000 loop turns | 45 us | 3.6 us | Dell |
  | the same, 40 000 turns (near the 400 000 instruction allowance) | 89 us | 3.5 us | Dell |
  | the same on the PC (Ryzen 7 5800X, busy) | 80 to 160 us | 8 us | PC |

  So a piece that uses its whole allowance costs about 0.1 ms a call and the game's own work for a full list about
  0.02 ms: four views of the heaviest piece stay under the 1.5 ms soft cap with room to spare. The work laptop and the
  handheld could not be reached for this lane.
- **Not drawn:** while the race is waiting on a key (the pause), the game draws no race frame.

Every check lives in `rc2k_core::programs::interface` (one decoder per reply) with the fuzz targets
`program_registration`, `program_entries`, `program_action`, `program_page`, `program_draw`, `program_query` and
`program_conditions`; the types, limits and encoders are in `rc2k_program`.

## The connected rally's builder

`tools/programs/connected_builder/` is the road builder of the connected rally (`rc2k_joined`) as a course builder
program: the input names a rally's stages (the game's course numbers) and the way they are driven, the program reads
their files, the texture info, the object models and the joins file of its mod (`programs/joins.toml`) through `read`,
and answers with one course in which the stages are joined by generated road. It is the same code the game
ran natively: the golden test (`src/programs/connected_golden.rs`) builds all six rallies, both ways, natively and in
the program, and the two output blocks are the same bytes. A build takes 10 to 35 s in the interpreter (up to 191 000 million instructions) and
up to 280 MB of the 768 MB; the module is 1.6 MB.

The builder lays each stage's preferences as the loader does, for what the course's looks are made of: the stage's own file, the source folder's over it, and, for the three stages the game fixes (courses 21, 62 and 54), the cars' headlight colour set to full white (the game does it when it loads those stages; without it the first Isle of Man stage's headlights, whose own file gives none, would light nothing in the joined course).

Besides the course, banks, sections, places and report, the result may carry (all optional, `rc2k_program::built`):
the course's one texture table of up to 1024 entries (`0x0187`), the preferences the race loads (`0x0186`), the object
slots and pictures beyond the stage table's (`0x0188`, `0x0189`), fade sheets (`0x018A`, the game renders
them from its own pictures; the connected rally's builder makes none), the texture info records of the sheets (`0x018B`), the route's map (`0x018C`) and the
timed places with their stages (`0x018D`). Each is checked as strictly as the rest (numbers against what they number,
the texture table against the faces, sheet rows inside the sheet, map places on the route). The tables of checkpoints
(sections, places) name the route that is driven, the forwards one.

The road's land ends at the road's wall: from the ground's edge to the wall's foot it is one row of faces, one face
across (its picture is laid once over the whole face, as over the floor behind the wall; cut into 8 m faces it was repeated
too often and made many needless triangles) while the shoulder is no wider than twice the stages' faces (16 m). Wider than
that, one face would stretch the picture into streaks (a shoulder of 30 m), so it is the fewest equal faces none wider than
16 m (never narrower than the stages' 8 m), the stations not needed meeting at the wall's foot, each as high as the stage's
land is at that distance. After the roads and the cut ends are made, a
land corner of the builder's own that lies at the foot of a wall (the road's own, or the stage's wall or fence it
meets) but up to a metre off its height is laid on the foot's line (`rc2k_joined::foot`; the wall never moves, the stages'
own land is left as the original has it). Without that a thin strip showed between the land and the wall, and the
editor's gaps view marked it in red.

Where the stage's land goes on behind its fence up to a tree wall, the road's land behind its own fence is made in
faces as wide as the stage's (8 m, up to five more stations between the wall and the backdrop), and the backdrop stands
on the height of the stage's tree wall's foot at the join (it eases to the road's own foot as the stage's land does), not
on the road's wall's foot below it. The stations of that floor stay a face's width apart (the stage's own width at the join) as the
backdrop closes on the wall, and the ones it has overtaken meet at its foot with no face: squeezed over the narrowing floor they
were streaks of the picture, a metre across and eight long. Behind a stage's tree wall (one that is no fence's) the floor lies from the
first row, before the road's backdrop that stands behind it from the first metre: it was left out as far as the stage's own wall
stands, and a hole through which the void showed lay behind it. Behind the one backdrop the land rises in two stretches that close the view; there
is no second backdrop (three sets of trees stood beside the road before). After the roads are made the builder's land that the car does not drive on is laid on
the stage's own land (`rc2k_joined::stitch`): land of it that the stage's land covers ends on the stage land's front
edge (a face wholly under it, by the plan and up to 3 m below it, is left out, and a corner under it is moved along the
face's edge to where it enters the stage's land), a point of it that still lies under the stage's land (by the plan, up to 3 m
below it) is raised to 10 cm under its surface, and a strip of faces is laid between each open edge of the stage's such
land (or of its ground at the edge of what the cut left; an edge a wall stands on is open, a level face covers an edge, an upright one does not)
and the builder's open edge that runs along it (up to 16 m off on the plan and 3.5 m in height, in up to three
passes so that a strip's own edge is met in turn; a builder's land that laps over the stage's by up to 2 m, with its edge hanging
above or under the stage's, gets one too, and a strip stopping within a metre of the end of an edge goes on to it; two edges on one place on the plan but 10 cm or more apart in height, where the builder's edge was moved onto the stage's, get an upright strip, seen from both sides and not driven on, and a strip with one end like that is laid as two faces, a flat triangle and an upright one, since the game draws a quad with such an end as a bow-tie and leaves half of it undrawn), with the stage's edge's
own points on one side. The stage's land is never moved. Without that the road's floor ran on below the stage's land
and its edge was a step with the sky showing through at its ends. Last, a point of the builder's that lies within 2 cm of another
point of the course (a stage's, which never moves, else the builder's of the lowest number) is given up for it, except where a face
would fold on itself, and the strips' ends within 2 cm of an end of the edge they lie on are that end: the editor takes points a
millimetre apart as two places, so points a centimetre apart were several places on one spot.

No two drawn faces of the builder's lie on each other (`rc2k_roadkit::twins`): a face with the same corner places as another (in any
order) is a twin, which the game draws on the same pixels and which a face's name (its centre) cannot tell from the other. The
strips are never laid on a face the course already has (a strip that covers no edge, an upright one, met the same open edge in each of the
three passes and was laid three times: Wales forwards had 40 such groups, 71 faces too many, and the other rallies' courses 27 to 99 groups), and after the
walls' shade is cut, of two faces of the builder's with the same corners (the later strip, or a face two welded points made a twin of)
the later is taken away. A face that has collapsed to a line or a point (a merged corner) is drawn as nothing and is no twin. The stages' own twins (the
original's doubled faces: stage 56 has 552 groups, stage 53 a few) are the stages' data and stay.

The ends of the road's walls meet the stages': after the roads are made, an end of the builder's wall (a tall upright face, 4 m or more)
that no other wall ends at, and that lies within 4.5 m on the plan and 3 m in height of an end of a stage's wall that goes on the way back
along it, is moved onto that end (`rc2k_joined::wall_ends`: the wall's points at the end, and a land corner at its foot, go to the stage's
end, at its foot's height). The road's wall stands on the line the stage's measured at the route's end, not where the stage's last face
stands, and the two ends lay a metre or three apart, with the sky showing through between them. The stage's wall never moves.

Where that leaves the road's wall apart from the stage's (the stage's end pieces turn in and stand further in than the road's wall, and a
stage keeps its wall for up to 12 m beyond the route's end, where the road's wall starts), `wall_ends::join_walls` joins them: a road's wall
that starts inside a stage's wall and goes out across it (within 8 m) is cut short at the crossing; the faces of the road's wall that only
double the stage's wall (both ends within 0.8 m of it, or one end on it and the other within 3 m on a face of 5 m or less) are left out; a
free end of the road's wall within 3 m of a stage's wall, or within 10 m where the wall's way turns by less than 60 degrees, is laid on the
nearest point of the stage's wall; and a free end of the road's wall within 14 m of a free end of a stage's wall it goes on from is drawn
out to it; a join that would put the road's wall across the route's line (the road's own or a stage's) is not made. The stage's walls never move.

Where a stage ends in a fence, the fence runs on from the join and angles out to close on the road's tree wall; the fence and the tree wall
each keep their own height. The fence's last face ends at the fence's height, the tree wall's first face begins where the fence closes on
it, upright at its full height (before, the tree wall grew from the fence's height over the whole meeting and its end slanted down into the
fence); the two share their foot corners only. The same where a tree wall ends in a fence at the second end. The backdrop behind keeps its
growth, and its tree-top strip (the crown rows) all along, also where the fence stands in front of it.

A stage keeps its walls and fences for up to 12 m beyond its route's end, where the road's own walls meet them, and its land
there is taken away for the road's land to lie over. Where the road turns away from the end's line its land does not reach the
stage's walls that stay, and they hung in the air over a hole. After the roads are laid (`rc2k_joined::floating`), the walls the cut
left in the strip across a joined end (from 12 m before it to the 12 m beyond) that have no land within 2 m of their foot, from 4 m
under it to 1 m over it, are taken away. The report counts them.

The road's height runs from the first end's to the second's in an eased curve, and the route a stage ends on may be climbing: a
road that began level from the end of a 10 % climb made a crest the car jumped from at speed. The road now leaves the first stage
with the grade the route has over its last four checkpoints and arrives at the second with the grade its first four have (at most
25 %), each easing to the level over 80 m (`road::road_height`), so that the crest is no tighter than a car at about 150 km/h
stays on the road for.

A stage's land is darkened at its corners beside its tree wall (the wall's shadow). Where the road is joined the stage's walls are cut
off and the road's stand elsewhere, so a stage's land near the join could keep dark corners with no wall beside them, a band of
shadow across open land. Corners of the stage's land that are shaded (light below 0x80), that lie within 25 m of one of the road's
walls and have no wall's foot within 3.5 m, are given the light of the brightest corner of their face (`rc2k_joined::shade`); shade
beside a wall stays. The same shade is laid on the road's own land: a stage's land carries it at the corners that are the foot of its walls
and fences (seven in ten of those corners are dark, the rest as open land; the corners a metre or more
off the foot are as bright as the open land, and by four metres or so the shade is gone), so the corner of the road's land at the foot of
every wall of the road's (each side's own: the open land's where the stages have no walls on a side) takes the dark part of the distribution
measured at the feet of the stage's walls (`sides::FootShade`, a fixed place in it, so that no foot is left bright by a draw; blended from
the two stages' by how far along the road the row is, eased from the stage's own light beside a join), and one more station four metres
before the wall's foot lets the shade end where the stage's does.

Last of all, whatever walls the finished course has (the stages' kept ones, the road's, a second row's, those at the joins), the
builder's land at their feet is shaded the way the stages' is, as a band (`rc2k_joined::shade`, `shade_feet`): the builder's land faces
(the ground, or the floor behind a wall) have their corners within 4 m of the foot of a tall tree wall or solid wall (on the plan, at
the foot's level within 1.5 m) darkened: on the foot (0.3 m) to the dark the course has at its feet there (the 35th percentile of the
dark corners standing on feet within about 200 m, the whole course's where none are near), and in between by the distance, from that
dark to the corner's own light at 4 m, where that is darker. The stages' own land is left as it is. A land face that has a corner on
the foot and runs on lit beyond 20 m (open land: a face too wide to have a corner at the fade's end) is cut along the line 4 m from the
foot, the cut's corners given the face's open light, never into a piece narrower than 1 m; narrower land (the ground between two rows of
walls, the strips beside one) stays one face whose corners carry the shade, so the faces a document's entries name by place are not
cut under them; a face a foot crosses with no corner within 3.5 m of it is cut along the foot's line
(faces up to 60 m on a side, at most three cuts to a face, while the course has room for the faces). The build's report says how many
corners were darkened and faces cut.

Four more rules keep the road's look close to the stages': the floor behind the road's walls takes the land's own light (the middle of
the stage's land light at no curvature, eased from the stage's measured light beside a join), where it had the one flat light of the
land beside the road, which is dark where that land is shaded by trees and left a dark field beside a bright one; the last row of the
road, which lies over the second stage's first faces, ends the road's own ground where the stage's ground begins under it (within
half a metre of its surface; none is laid where the stage's lies under all of it), so the two roads do not lie one on the other; a stage's other pictures of its land lie as patches that fade
out (a vertex of the land draws one, and the faces round it show it as their second picture, opaque at that corner and clear at the
others) instead of whole faces with hard edges, and a stage's road that alternates between two pictures (those that a quarter of the
faces under its checkpoints each have) alternates between them on the road too; and the fades of the textures (over the road's middle for 400 m, and from a stage's own pictures at a join, which are those of the last 150 m of its route, for up to 160 m beyond the first metres the road still eases from the stage's width) are a blend along the road with no step in it and no picture made for it: a face of the road, the land or an edge strip that has no second picture of its own shows the nearer stage's picture as its own and the other stage's laid over it as its second picture, with an opacity at each end of the face that follows the road's length (the renderer blends it across the face; the other stage's picture is laid on the face as that stage lays it, so it runs along the road as in its own stage), rising from none to all over the fade; the wheels' surface follows the face's own picture, so it changes at the fade's middle (at a join it is the road's from the first metre). A face that cannot hold two pictures (one of the two styles already has a second picture of its own, which the stage lays as a blend; the far picture has none; or its corners cannot be laid as the far stage lays them) changes at once from one picture to the other, and the build's report counts these faces for each road and `rc2k_joined`'s `time_build` example (`MISSES=1`) lists them with where they are and why. The wall's pieces are not faded: one kind of wall stands at any place, the nearer stage's. Where a stage lays the land beside its edge strip in a cycle of pictures (the places of one picture, a face each, in turn along the route), the land's first face on that side near a join goes on in that cycle in the order the stage has it, the join's row with the picture before the stage's first and each further row with the one before that, with fewer of its faces in the cycle (the rest the fade's) as the fade goes on. A fade at a road's finish begins in the stage's own pictures at the join, as the one at its start does. A row of a wall that has no height at one end (a crown that is gone from one row to the next) has no face there: such a face would be a triangle with a picture cut and out of its shape.

The replay's cameras are the faces of two sets of markers (the game gives each checkpoint the nearest camera of each set, and the
replay's fixed views stand there and look at the car); the stages have them all along their routes and the roads had none, so the
checkpoints of a road took a camera of a stage far off (the picture zoomed in, with the car lost in a blur), and a stage's camera
near a join could stand under the road's land (a slanted ground face across the view). After the roads are made
(`rc2k_joined::camera`) both sets are laid along each road as the stages lay theirs (measured on the six rallies' stages: the first set
every 78 m, 2.5 to 8 m to either side of the route and 1 to 3 m over the land, the second every 118 m on the route and 6 cm over the land),
on the road's ground and off every wall, each seeing the checkpoints it is given (the line to the car is clear of every face, as each
of the views raises the camera by the bias the game gives it). The same holds for the stages' checkpoints within 150 m of a road's end:
a checkpoint whose nearest camera is more than 52 m (the first set) or 78 m (the second) away, or cannot see it, is given a camera of
its own, and a stage's camera that is under the road's land or behind a face the builder made, and for which there is no place for
another, is taken away. The report counts the cameras laid, those taken away and the checkpoints left with none that sees them. Both
sets keep to the game's list of 2048 faces (the game drops the rest without a word, and Kielder's stages alone hold more than that in the first set): a set over it gives up first the cameras no checkpoint looks through, then those the fewest do.

## The editor's queries and world overlays

A mod's editor mode (`rc2k_program::editor`) may ask the open course what it needs, and may draw in the stage editor's view.
Both are answered and checked by the game (`rc2k_core::programs::editor::{queries, overlay3}`).

**Queries** (topics 32 to 41, only in a call of an editor event of the mode, otherwise refused with `-4`): the course's
counts, box and sources (`Info`), a run of faces (up to 2048) or points (up to 4096) by number, the faces with a corner
near a place (`FacesNear`, up to 2048: more is refused, ask a smaller circle), the faces of one source's face
(`FacesOfOrigin`), the selection, the camera and the view of the last frame, the faces a line of sight meets (`Pick`, up to
16, the hidden ones left out), the gaps near a place (`Gaps`; the distances are the editor's own unless the program gives
four, each between 0.02 and 8 m) and a run of a document's entries (up to 512). Each answer starts with a header record: how
many times the course, the document and the selection changed, and how many items there are in all. Lengths in arguments
are whole millimetres. A call may make 64 queries and take 1 MB of answers, and one open editor 4096 and 64 MB; a refused
query gives the program a code (`-6` over the quota, `-7` for arguments, `-8` for what the editor has none of).

**Overlays**: the mode registers overlays (an id, a label, on or off at first, and how long a drawing stays good: until
the course or the document changes, until what a mask names changes, while the camera is within so many metres, or never).
`editor.overlay` returns a list of commands in the course's own space in metres: `Origin` (an `f64` place the offsets after it
are from), `Line` (1 to 8 pixels), `Poly` (3 to 16 corners, outline or filled; a fill is meant for a convex polygon), `Marker`
(cross, square, circle, diamond, 1 to 32 pixels) and `Label` (up to 64 characters). At most 2048 commands and 16 000
vertices; every number must be finite and within 32 768 m of the origin of the course, or the whole drawing is refused. The
editor projects the drawing with its own view (a line or polygon that crosses the near plane is cut there, not dropped),
draws it under its windows, and asks again only when the drawing's validity is over. A `Label` is hidden when the course's faces (the ones not taken away or hidden) stand between it and the camera, looked at a few labels a frame and again when the camera has moved a metre, and fades out between 60 and 240 m from the camera; one within 3 m of the camera is always shown. Blending is alpha only. A handler that fails
3 of its last 20 calls is switched off for the session, with a notice naming the mod.

An editor call has a wall-time limit as well as its instructions (a limit is told in milliseconds when it is passed):

| Call | Instructions | Wall time |
| --- | --- | --- |
| Overlay (`editor.overlay`) | 40 000 000 | 20 ms |
| The other events (commands, menus, the panel, clicks) | 100 000 000 | 1000 ms |
| A document's reading and writing | 400 000 000 | 2000 ms |

Time the game spends answering the program's queries counts. An overlay that runs out of *time* is not held against its handler:
that frame's drawing is skipped (the one before stays) and the next frame asks again; running out of instructions, or any other
failure, still counts toward the switch-off above.

## The editor on a course a program builds

A mod's editor mode may name a course builder of the mod as its source (`ModeSpec::course_handler`, and `edit_handler` for the
second phase). The player opens it from a menu entry of the mod: the entry's pick returns the verb `OpenEditor { mode, target }`
(only from the pick of a menu entry, only a mode of the mod's own, a target that is a key of `a-z 0-9 _ -`, 48 characters at
most). The game builds the course on the programs' worker (the loading bar shows how far the program says it is, and the
window keeps answering the system meanwhile; **Escape** stops the build and goes back to the menu), keeps the
build on disk like a race's, and opens the stage editor on it at the editor's camera. No race, replay or network game is
involved: the menus are the only way in.

**Two phases.** The course builder is called twice over the same program, the editor's records added to its input
(`IN_TARGET`, `IN_HANDLER`, `IN_ENTRY`, and for the second phase `IN_EDIT_BASE`, read by `EditorBuildIn::parse`):

- *The first phase* is the heavy build, from the target and the entries of the document that are inputs of the build (entries
  of kind phase `BeforeBuild`). Its result is kept on disk by the programs' cache (the key holds the target and the entries).
  A result may carry an `Origins` part (`OUT_ORIGINS`): a table of up to 64 sources (stage, road, ...) and, for each face in the
  course's order, its source and number there. The editor shows it in the picked face's facts, and the queries answer with it.
- *The second phase* is given the first phase's whole output and the entries of the document that are applied to the finished
  course (`AfterBuild`), and answers with a full result. It runs again at every change of such an entry, on the worker, 150 ms
  after the last change; a newer change cancels the build that is running. It must keep the first phase's numbers: a face it
  takes away keeps its place and is given a type byte nothing draws (not a marker), a texture or a lift changes the face or
  its points in place, new faces and points stand after the last. The game says what the second phase did as an edit list over
  the first (`rc2k_core::stage_edit::rebuild`): looks, moved points and hidden faces change the scene as it is, with the
  camera and the selection kept; added faces make the scene again at the same camera. When the editor opens, the second phase
  is run once with the document's entries before the stage loads, so the first frame already shows the course the document
  makes (a second phase that fails there leaves the first phase's course, and the editor asks for it again and says why). A second phase that does not keep the
  numbers (or changes the textures past the 256th) is not an edit list: the editor begins again from its course, which costs
  the selection and a scene made again. A second phase the game refuses (a trap, a time out, a result that does not check)
  undoes the document's last step and says why in red; the scene keeps the last course that was good. An entry the program
  cannot apply (it names a face the builder no longer makes, say) is not a refusal: the program leaves it out, applies the
  rest and lists it in a `Skipped` part (`OUT_SKIPPED`: up to 64 entries, each the entry's number from `IN_ENTRY` and a reason of
  one printable line of at most 240 bytes, an entry once; a list that does not fit is refused like any part). The editor shows
  such an entry in red in the Entries list (the reason beside it and in the entry's fields), and its status line says how many
  entries did not apply, so the player can delete or change them. The course is shown again
at once after each change (there is no "load it again" line or button on such a course), and undo and redo take the document's steps and the
stage editor's own one after the other, in the order they were made.

The editor's own tools (moving, taking faces away, new faces, looks) are refused on such a course: the mod's document is what
changes it. What is saved is the document, never the course: each document is a TOML file `<template>` of the mod's folder with
`{target}` replaced by the target's key, written by the game (`kind = <number>` and a key for each field; lengths in thousandths of a
metre, places in course units, a choice by its option's name), read back and compared before the file is written, the old one
kept as `.bak`, the new one moved into place. A mod in an archive is saved to the player's store (`var/mods/<mod id>/<the same file name>`, written the same way; the game puts a document there only under the mod's id and only a plain name of a `.toml`, `.txt` or `.json` file up to 1 MB), and what a build of that mod reads of its own data (`programs/...`) is the store's copy when there is one, else the mod's file: the editor's **Revert to the mod's file** button (in the Entries section) asks, then takes the store copy away (for a mod in a folder: drops the unsaved changes) and reads the documents again. A mod may name an old file of the player's that it reads once (`[[legacy_import]]` with `from = "var/<name>"` and the `targets` it is read for, see [Mods](Mods#modtoml)): the first time the editor opens one of the mod's modes the game reads the file (up to 4 MB), hands its text to the mode's handler as `editor.doc_parse` for each target, checks the entries that come back as it checks any document, keeps them as that target's document unless it already has entries, and notes in the store that the file was read. The program never sees a path. `tools/programs/rebuild_test` is a mod made
to show it (hide a face, change a texture, lift a face, add a quad: keys 4 to 7), and the markers sample has a second mode on the
course of a stage of the game.

## The connected rally's join editor

`tools/programs/connected_editor` is the mode `connected:joins` of the connected rally's mod (`mods/connected`),
the join editor of the old debug window made a mode of the stage editor. It is opened from the mod's page on the mods list (one entry for
each rally and way: "Joins: Wales, forwards"), builds the rally's course with the mod's own builder (`tools/programs/connected_builder`,
10 to 25 s the first time) and opens the stage editor on it. A document is a rally driven one way, `programs/joins/<rally>_<fwd|back>.toml`
(`wales_fwd`, `manx_back`, ...), of the sixteen kinds of entries a rally's joins have:

| Kind | Phase | What it does |
| --- | --- | --- |
| Delete a face (the `[[join.hide]]` table of old files), Move a corner, Lay a face, Take a picture, Merge corners, Light of corners, Texture of faces, Switches of faces, Picture over faces, Opacity of the picture over corners, Face laid by a tool (`[[join.lay]]`), Object put on the course (`[[join.object]]`), Ground sculpted (`[[join.sculpt]]`) | after the build | change the finished course's faces and objects (the second phase) |
| Barrier run, Road's land, Wall of trees, Light of the land | before the build | shape the road and what stands beside it (the first phase; a change takes effect when the editor is opened again) |

**An object put on the course** (`[[join.object]]`: `kind`, `at` x, y, z in metres of the finished course, `turn` in degrees, optional `record`, `skins` and `pictures`; an after-the-build entry now, so the editor puts and takes back an object in a fraction of a second: the second phase puts the objects first, before the document's other entries, taking the slots and pictures it needs from the first phase's tables and handing the changed tables on with the course). The entry's `kind` is any object kind of the game (the model's file number), `at` its place and `turn` the way it is turned; the builder puts a marker there, standing on the ground face under the place (the highest ground not above the place; where no ground lies there, the highest face of any kind), after the course is made and its edits applied. The kind takes the slot the stages' objects of that kind have in the course's table, or, when none stands in the rally, a free one (a slot nothing stands as: the table's 54 and the slots the connected course borrows beyond it, `rc2k_joined::course::EXTRA_SLOTS`); with none free the object is left out with a note in the report, as an object with no face under its place is. `record` is the 64 bytes (128 hexadecimal digits) of the record of an object of that kind in a stage (the editor writes the one it has read); left out, the builder copies the record of an object of the kind that stands in the course, or makes a plain one. `skins` (`[[18, 311], ...]`: a texture kind and a picture) puts pictures in the places of the first stage's picture lists that it leaves empty, so that a model of another stage has pictures where the first stage has none. `pictures` (`[129, 130]`) lists the pictures the model names outright (the faces whose texture word has bit 16 set take the picture of that number, `TXnnnn`); the builder loads those the course does not load already, as extra pictures of the course (at most 192 in all). In the document the entry's fields are `object`, `x`, `y`, `z`, `turn`, `record`, `skins` (words `kind:picture`) and `pictures` (numbers).

**Ground sculpted** (`[[join.sculpt]]`, `data`: the places a stroke of the Sculpt tool moved and how far): the editor's Sculpt tool (the `MOVE_CORNERS` bit takes it, the call `Sculpted` carries each place in course units and how far up it went) makes one or more entries for a stroke (one undo step); each holds the places as hundredths of a metre, each as its distance from the one before, and the distance up or down in course units, as URL-safe base64 (`rc2k_joined::sculpt_edit`, at most 3000 characters an entry, in the fields `data1` .. `data12`). The second phase puts every point of the course at each place up or down by its distance (the faces that meet there stay joined; the objects the editor made follow the ground are places of the entry too), then the faces the builder made are named by their centres as they now are. A place that no point of the course is at leaves the entry out with a note.

**The stage editor's tools in the mode.** All of the stage editor's own tools work in a course the mode builds: what a tool makes is said to the mode (`editor.translate`) and its program writes it as entries of the document, so the document stays the one source of the course and a rebuilt first phase keeps the edits. Besides the bits above (`TEXTURE`, `SWITCHES`, `LIGHT`, `OVER`, `HIDE`, `MOVE_CORNERS`) the mode asks for `ADD_FACES` (any tool that adds faces, whatever it is: New face, the Lines tool (its walls too); the call `Laid` carries each face's corners (course units), its record and the kinds of its two pictures, and the faces of the course the tool took away (the ground a fence cuts), the objects it put (the poles of a line) and the switches the tool changed on faces beside them; the game tells a long plan in calls of 64 and joins their steps into one undo step) and `OBJECTS` (the calls `PutObject`, `ObjectsMoved` and `ObjectsAway`: an object put with its kind, place, turn, record, pictures and skins; objects moved and turned; objects taken away). A face a tool lays is a *Face laid by a tool* entry (`[[join.lay]]`: `corner` x, y, z in metres in the engine's corner order, three or four; `record`, the 64 bytes of the face's record (128 hexadecimal digits) of which the corners and pictures are the builder's to set; `texture` and `over`, the kinds of the table's entries for its two pictures, 0 for none); each corner is a point of the face's own, as a *Lay a face* entry's are. An object is named in the document by where it stands (`centre 3008.577 121.838 1137.978 kind 65534`: the kind 65534 says an object, found within a centimetre of the place, the nearest first), whoever made it (a stage, the builder or an earlier entry): *Delete a face* with such a name takes the object away, and *Move a corner* (corner 0; its optional `turn`, the way the object turns to in degrees) moves and turns it. The object keeps its face number: its record is set on a point of its own, standing on the ground under its new place, so the editor shows the move in the scene as it is, without making the scene again. A model or a picture a mod adds is written in the document file as its id (a `Model` or `Pictures` field of the entry kind), not as the number the game gives it while the mods in force are these. The entries are applied in the order they were made once one of them names an object or lays a face, so that an entry made after another that moved an object names it where it stood then.

A face is named in one text: a stage's face by its stage and number (`stage 41 face 40764`, the picture optional), a face the builder made
by where its centre is (`centre 1524.5 49.9 1375.2 kind 8`) or, as the old editor wrote it, by its place along the road (`at 12.5 left out 5 up 1.2 kind 3`).
Each entry names the join it is filed under by the first stage (`join = 41`: the road between stages 41 and 42).

The commands: **Ctrl+J** merges the picked places (click the first corner in corner mode and Shift+click the second, or drag a box over the corners, Shift adding to the picks; a place is picked once and the picks are dropped when the merge is made; a popup asks At first, At last or At middle; one
entry for each group of corners that meet; up to 12 places at once, since an entry holds 12 corners at most (fields `corner1` .. `corner12`; documents written when it held four read as they were); more picks are refused with that reason), **Ctrl+T** (the editor's own key: the face picked last gives its picture to the other selected faces) and the editor's own **Del** (take away: the picked faces are deleted from the built course, a *Delete a face* entry), the Item panel's coordinates and the arrow keys (move the picked places by a *Move a corner* entry) are the stage editor's own and the mode takes them over (host edit bits `HIDE` and `MOVE_CORNERS`, calls `Hide`, `Merge`, `MergePairs`, `Collapse` and `Move` of `editor.translate`; `MOVE_CORNERS` also takes the merge, Ctrl+J, with the menu's choice as its place). Ctrl+Shift+J (*Merge in pairs*: two rows of picked places, each place of the first row meeting its partner of the other) and the Edit section's *Collapse the faces* (a strip of picked faces, each shorter edge collapsing to its top, bottom or middle) make a *Delete a face* entry for each face left with no area and then the *Merge corners* entries of the faces beyond them, one step of undo; the stage editor's own pairing rule is `rc2k_program::pairing`. The mode has no commands or panel buttons of its own. The editor's Light section (**Set**, **Darken**, **Lighten**) makes a *Light of corners* entry for the corners of the faces at each picked place (a face's own corner: the light 0 dark to 255 full that the corner is drawn with, set `to` a value, or `step`ped by an amount, kept within 0 to 255; the entry is the table `[[join.corner_light]]` with `to` or `step` and a `[[join.corner_light.corner]]` for each corner, up to 12 to an entry); the faces the entry names are marked "lit". In this mode the stage editor's own Light section (Set, Darken and Lighten, with the step labelled "Step for Darken / Lighten") makes the same entries for the picked places, or, with faces picked and no place, for every corner of the faces (the mode takes it over: host edit bit `LIGHT`, calls `LightTo` and `LightStep` of `editor.translate`), and its texture list and the switches of the Item section (solid wall, the car does not drive on it, wet surface) act on all the picked faces and are kept as entries: a texture from the list makes *Texture of faces* entries (`[[join.faces_texture]]` with `texture`, the **kind** of the entry of the course's table, and a `[[join.faces_texture.face]]` for each face; the builder finds the table's first entry of that kind, since the numbers of the entries change when the course is built again, and, as entries always did, gives the face's second picture the same texture when it has one of its own, unless the entry says `first_only = true`, which the editor's texture list always writes now: a click puts the texture on the face's own picture only, as the stage editor does), and a switch makes *Switches of faces* entries (`[[join.faces_switches]]` with `set` and `clear`, the switch bits put on and taken off, and the faces). The same *Texture of faces* entry may also carry `order` and `second_order` (0 to 7: the corner orders of the face's own picture and of the picture over it, the type bytes' low three bits) and a `record` (256 hexadecimal digits: the texture's info record laid another way); the Item panel's Picture section makes them (call `Placed` of `editor.translate`, one entry for each dozen faces laid alike). A texture of the game's list that the course's table lacks makes a *Texture added to the course's table* entry (`[[join.texture_add]]` with `texture`, the kind, and optional `record`; call `TextureAdd`): the builder puts such textures, and those a `record` makes, in the table after the stage's own 256 (the course's output then has them in its table and, for the records, in the part `OUT_TEXTURE_RECORDS`, which the game turns into textures of the extended course with a record of their own; their pictures are loaded with the stage). The texture list's choice **Picture over it** makes *Picture over faces* entries (`[[join.faces_over]]` with `texture`, the kind of the table's entry, and the faces; with no `texture` the picture over the faces' own is taken off): the face's second picture, laid as its own is (the second picture's type byte is the face's own turn), showing whole where it showed none. The Item panel's opacity controls (**Set**, **Fade along the picked corners**) make *Opacity of the picture over corners* entries (`[[join.corner_opacity]]`, the fields of a corner light: `to` or `step`, 0 clear to 255 full, and a `[[join.corner_opacity.corner]]` for each face's own corner; a fade makes one entry for each opacity it gives, 12 corners to an entry): the opacity is where the game keeps a face's second picture's opacity at its four corners, as the builder's own fades set it (the fourth corner's byte also holds the face's direction flags, which stay, so its opacity is within a few of what is asked). The fade runs from 0 at the first place picked to full at the last (`rc2k_program::editor::fade::along`, the rule the stage editor uses too). The faces the entries name are marked "picture over" and "faded". An entry names 12 faces at most, a change of up to 96 faces makes up to eight entries, all one step of undo. An old document reads as it did; a file that has such entries applies all its edits in the file's order, so that an entry made after a texture changed names the face by its new picture. The mode asks for this through the mode's `host_edits` bits (`TEXTURE`, `SWITCHES`, `LIGHT`, `OVER`) and the `editor.translate` call, which gives the program the faces (and the texture's kind or the bits) and takes back ops like any command. A pole and a word mark the faces the entries name. Every edit is one step of undo, saved with Ctrl+S.

The second phase (`rc2k_joined::program::second`) is the old editor's way of applying edits, `join_edit`, to the course the first phase made: it opens the course again from its
own numbers (the origins part names each face's stage and number, the sections the route's stages), applies the entries and, in a race, packs the course for the loader
(hidden faces taken away, faces and points grouped by cell); in the editor it keeps the numbers (hidden faces marked, new faces and points after the last). A race builds both phases
in one call from the rally's document, and a build with the entries equals, byte for byte, a build of the same entries as tables of the joins file (the golden test
`connected_joins_golden`, all twelve targets). On the interpreter the second phase of Wales takes 0.15 to 0.2 s whatever the entry (it was 0.5 to 0.6 s: the faces' own pictures were read for
every stage, the faces were looked through for the made ones before any was named, and the module was compiled again for every call; now the pictures
are read only for the stages an entry names a face of by its picture, the faces a name needs are looked through when it first needs them, and the
interpreter keeps the last modules it compiled). A corner or merge entry gives a face a point of its own: the editor's scene is loaded with room for
2048 such points after the course's own and the second phase's result is shown in place, the faces pointed at the new points included, so a move,
a merge, a picture over a face or a change of light shows within about 0.2 s of the edit, with no new load. A new scene is made only when an entry lays
a face (the scene has no room for a face), when the points added are more than the room, or when a face has moved to another cell of the course. A document that already has entries when the editor is opened is applied to the course the game loads, whose faces are numbered afresh, so the first edit made after opening makes the scene again once (the scene made then has the room).
An entry that cannot apply (it names a face the builder no longer makes, a corner a face does not have, a move past 200 m) does not
fail the build: it is left out, the rest apply, the result lists it (`OUT_SKIPPED`, see above) and the editor shows it red in the Entries
list with the reason on hover and in the entry's fields, and says in the status line how many entries did not apply; the player can
delete or edit them. A merge whose face (named by its centre) is no longer made, or finds a face another corner already named, takes
the corner of a face the builder made, of the same picture, that lies within 0.3 m of the place the merge's other corners are at (the
report says which corners were found so: `entry N: corner1 of the merge found by the corners' places`). The entries are applied in the order of the document, each finding its faces in the course the entries before it left: a face a later entry names by its centre is named as the editor shows it after the earlier merges and moves, so a second merge on faces an earlier one moved still finds them.

## What exists, and what comes next

- `rc2k_program`: the block, the kinds, the API names and signatures, the typed errors and the `guest` side.
- `rc2k_core::programs`: the limits, the checks of everything a program returns (`validate_course`,
  `decode_course_result`), the cache key (SHA-256 of the kind, the API, the module, the game's host revision, the
  input, and the files read with their hashes), the allow-list of reads, the answers to the five calls.
- `rc2k_decomp::programs`: the `ProgramRuntime` trait, the interpreter (wasmi, pure Rust, no JIT), the game's files
  as the program reads them, and the worker thread.
- The check round runs `cargo audit` and the fuzz targets `program_block`, `program_course`, `program_result` and
  `program_host` (the calls' pointers, lengths and paths against a lent memory).

The built courses are kept on disk and recorded in replays (below).

## A rally whose course a program builds

A mod's rally file may name a course builder (`rallies/<id>.toml`, see [Mods](Mods#rallies-whose-course-a-program-builds)).
When the player starts a race on such a rally the game asks the program for the course, with the rally's six stages
(their course numbers and the way they are driven) and its arguments as the input, and drives the answer in place of one
stage's files. Nothing of the game's loaders knows which mod's program it is:

- The build runs on the program's own thread while the loading bar shows how far the program says it is (its `progress`
  calls); a program that fails, runs out of its limits or returns what the game refuses stops the race with the reason
  in a message and the log, and nothing is substituted for it. The program reads the stages' files, the texture info,
  the object models and the files of its own mod under `programs/` (the mod's own, never another mod's).
- The result is checked as every result is (`decode_course_result`), then made ready (`rc2k_core::programs::prepared`):
  the course in the [extended course format](Course-files#the-extended-course-format) with the texture table past the
  first 256 in its container (up to 1024 textures), the preferences in place of the stage's `localdat`, the extra
  object slots and pictures, the fade sheets (the game renders each from its own pictures, `programs::sheets`) and the
  info records of their textures. The course may be longer than a course file's room: it is held in memory (up to
  64 MB) and taken apart as a file is.
- Its sections go to [Course sections](Course-sections) (`race::sections::offer`): each stretch of the result with its
  bank's look, which holds for three quarters of the stretch and changes into the next one's over the rest.
- The race is a single stage on the built course (the game's own stage bar is left to the sections' bars). Its best
  times are the rally's own.

Not yet: the route's map (the minimap shows the first stage's) and the places of the stage bar beyond the game's 63
splits (a race refuses at the 64th place it passes).

### The kept build

A build takes up to half a minute, so the game keeps what a program built in `var/cache/programs`, and the second start
of the same rally reads it instead of running the program. Two files are kept for a build: a list of the game files
the program read (`<inputs key>.deps`: each path with the SHA-256 of what it got, or a mark for a file that was not
there) and the program's output block (`<build key>.bin`). The inputs key is the SHA-256 of the kind, the API version,
the module, the game's host revision and the input block (stages, arguments); the build key adds every file read with its hash.
A start finds the list by the inputs key, hashes the files again, and takes the result only if each is what it was: change
a stage, a model, the mod's own data or the program, and the kept build is not used. The result is checked as a fresh one
is. Each file ends in its own hash and names its key: a short, altered, other-version or misnamed file is a miss (the
reason is in `rc2k.log`), never a crash and never used. The folder holds at most 8 builds and 1 GB (the oldest go first)
and nothing else; files are written whole or not at all, and nothing is written for a run that failed.

### Replays of a built course

A race on a built course is recorded as any race is, with one more section in the replay (`PROG`): the mod, the rally,
the program's module hash, the API version and host revision, the arguments, the stages with their directions and the
SHA-256 of the program's output (the course). A replay holds no course bytes. Playing it builds the course again (or reads
the kept build) and refuses, with the reason shown and logged, when the mod is not switched on, when the program is
another module than the one the race was made with ("was made with another version of the program of ..."), when the game's
program host has another revision, or when the program built another course than the recorded one ("was made on a course
that the program of ... built from other files"). A replay with a `PROG` section has the modded version number, so a game
that does not know it refuses the file; replays without one are unchanged.

### Starting a race from a program

`StartRace(spec)` (an interface program's answer to a pick) is checked again when it arrives: the mode, the rally's id
and the cars' ids are looked up in the content the game has now, the players are counted against the mode's, the records
key must be the rally's own. The race then starts as the command line's `--mode`, `--stage` and `--car` start one
(`menu::launch`), through the menus' own flow, so its description, records and replay come out as any race's. What the
engine cannot apply yet is refused with its reason and the program is told off: a course given as a stage, a stage list
or a program's source, the set-up, modifiers and start state of a car, the weather, time of day, surface and laps, the
opponents and the rules, and the arcade (started from its levels).
