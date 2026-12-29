# The program API

*Category: [Modding](Modding)*

What a mod's program and the game say to each other at the raw boundary: the functions the game gives, the
functions a module exports, the format of what goes in and out, the error codes and every limit. A program
written in Rust with the `rc2k_program` crate never sees a code or a pointer; this page is what the crate
does for it, and what a program in another language must do itself. A first program is on
[Mod programs](Mod-programs).

## Version

The game runs one version of the API, `api = 1`. The `api` of the mod's `[[programs]]` table must be what the
module's `rc2k_api` export answers. A larger number refuses the mod: `api 2 is newer than this game runs (it
runs 1): the mod needs a newer game`. So does a smaller one: `api 0 is not the one this game runs (it runs 1)`. A mod built for a later game says so with `game = ">= x.y"` as well.

## What the game gives: the imports

A module imports from the module name `rc2k`: fifteen functions in all. Each answers a count, or a negative number from
the closed list of errors below. A module that imports anything else, or one of these with other
parameters, is refused when it is loaded, naming the import.

| Import | Answers | What it does |
| --- | --- | --- |
| `read(path_ptr: i32, path_len: i32, offset: i64, dst_ptr: i32, dst_len: i32) -> i32` | the bytes copied; 0 at the end of the file | Copies up to `dst_len` bytes of a game file, from `offset`, into the module's memory. |
| `size(path_ptr: i32, path_len: i32) -> i64` | the file's size | |
| `log(level: i32, ptr: i32, len: i32) -> i32` | 0 (a line past the call's limit is dropped and answers `Quota`) | A line for `rc2k.log`, with the mod's name in front. Levels: 0 error, 1 warning, 2 info, 3 debug. |
| `progress(done: i32, total: i32) -> i32` | 0, or 1 when the player cancelled (`BadArgument` when `done` is more than `total`) | Moves the loading bar. On 1 the module should return soon. |
| `fail(ptr: i32, len: i32) -> i32` | 0 | The reason the module is about to give up with; the game shows it when the call answers a failure. |
| `query(topic: i32, version: i32, args_ptr: i32, args_len: i32, dst_ptr: i32, dst_len: i32) -> i32` | the answer's length | A read-only answer from the game, copied into the module's memory as a block. The topics are on [Interface programs](Program-interface) and [Editor modes](Program-editor-modes). |
| `store_get(key_ptr: i32, key_len: i32, dst_ptr: i32, dst_len: i32) -> i32` | the value's length | A key of the mod's own store, copied to `dst`; `NotFound` for a key that is not there. See [the store](Program-interface#the-programs-own-store). |
| `store_put(key_ptr: i32, key_len: i32, value_ptr: i32, value_len: i32) -> i32` | 0 | Sets a key of the store; the write stays only if the handler ends well. |
| `store_delete(key_ptr: i32, key_len: i32) -> i32` | 0 | Takes a key away (one that is not there is fine). |
| `set_handlers(block_ptr: i32, block_len: i32) -> i32` | 0 | Gives the game an interface program's new list of handlers while the program runs: the block is the registrations block `rc2k_init` answers with. The tenth function. See [changing the handlers](Program-interface#changing-the-handlers-while-the-program-runs). |
| `picture_read(path_ptr: i32, path_len: i32, dst_ptr: i32, dst_len: i32) -> i32` | the answer's length in bytes | Decodes a PNG of the mod's `programs/` folder into `dst`: its pixels (four bytes each: red, green, blue, alpha; rows from the top) and then its width and height, two little-endian `u32`. The answer is `width * height * 4 + 8` bytes; when `dst_len` is less nothing is written and the length says how much room to give (a call with `dst_len` 0 asks the size). Interface programs only. The eleventh function. |
| `text_pixels(font_ptr: i32, font_len: i32, text_ptr: i32, text_len: i32, height: i32, dst_ptr: i32, dst_len: i32) -> i32` | the answer's length | One line of text in a font file of the mod (`.ttf`, `.otf` in `programs/`), `height` pixels to the line, as a picture in the form of `picture_read`: white pixels whose alpha is the letters' cover. |
| `picture_put(id: i32, width: i32, height: i32, ptr: i32, len: i32) -> i32` | the picture's id | Hands the game a picture of the program's making: `width * height * 4` bytes of pixels at `ptr`. `id` -1 makes a new picture; the id of one the program holds replaces its pixels and answers the same id. |
| `picture_drop(id: i32) -> i32` | 0 | The game lets go of a picture the program made; its room is free at once. |
| `text_box(font_ptr: i32, font_len: i32, text_ptr: i32, text_len: i32, dst_ptr: i32, dst_len: i32) -> i32` | the answer's length, 20 | Measures one line of text in a font file of the mod (`.ttf`, `.otf` in `programs/`): five little-endian `f32` written to `dst`, the line's width and then the left, top, right and bottom of the box round the letters' ink, in line heights from the line's left end and top edge. With `dst_len` under 20 nothing is written. Refused as `text_pixels` refuses a font and a text. An interface program only. |

In Rust (`rc2k_program::guest`):

| Function | Does |
| --- | --- |
| `guest::read_file(path) -> Result<Vec<u8>, Error>` | a whole file |
| `guest::read_at(path, offset, &mut buf) -> Result<usize, Error>` | a part of one |
| `guest::file_size(path) -> Result<u64, Error>` | its size |
| `guest::log(Level::Info, "text")` | a log line |
| `guest::progress(done, total) -> Result<(), Error>` | the loading bar; `Err(Error::Cancelled)` when the player cancelled |
| `guest::query::<Record>(&args, room) -> Result<Vec<Record>, Error>` | a query: the records of the topic the record type names (`query::Answer`) |
| `guest::editor_query(&query, room)` | a query of the stage editor, its answer read as the query's records (`EditorAnswer<T>`) |
| `guest::store_get(key) -> Result<Option<Vec<u8>>, Error>`, `guest::store_put(key, &value)`, `guest::store_delete(key)` | the store; `None` for a key that is not there |
| `guest::read_picture(path)`, `guest::text_pixels(font, text, height)` | a PNG or a line of text as `Pixels` |
| `guest::text_box(font, text) -> Result<TextBox, Error>` | a line of text measured: its width and the box round its letters ([Measuring a text](Program-hud#measuring-a-text)) |
| `guest::make_picture(&pixels)`, `guest::replace_picture(id, &pixels)`, `guest::drop_picture(id)` | pictures the program makes, drawn by `PictureRef::Made(id)` ([Pictures](Program-hud#pictures)) |
| `guest::change_handlers(\|handlers\| ...)` | changes the program's handlers while it runs; the crate tells the game with `set_handlers` when the handler returns |
| returning `Err(Failure("why".into()))` from `init` or a handler | `fail`, and a failure status |

### The errors

| Code | Raw name | In Rust | Meaning |
| --- | --- | --- | --- |
| -1 | `BadRange` | `Error::BadRange` | A pointer and length not inside the module's memory. |
| -2 | `BadPath` | `Error::BadPath` | Not a game path: empty, absolute, with `..`, too long, not text. |
| -3 | `NotFound` | `Error::NotFound` | No file answers to the path. |
| -4 | `NotAllowed` | `Error::NotAllowed` | A file this kind of program may not read; a query outside the call it belongs to; the store of a program that has none (a course builder). |
| -5 | `TooBig` | `Error::TooBig` | A read or a size past what one call may take. |
| -6 | `Quota` | `Error::QuotaUsed` | More calls than the run may make: reads, log lines, queries. |
| -7 | `BadArgument` | `Error::BadArgument` | An argument the function does not take: a log level, a query's arguments, a store key that is not one. |
| -8 | `NotKept` | `Error::NotKept` | Something the game does not keep now. |
| 1 from `progress` | | `Error::Cancelled` | The player cancelled. |

A code a later game might add is `Error::Unexpected` to a program built today. `Error::NoGame` is what every
function answers when the program runs outside the game, in its own tests on the machine it is written on.

The lists and records of the crate grow with the game. A later version of the crate may add members to its enums
(events, verbs, widgets, topics, ...) and fields to its records, so in a program:

- a `match` on one of the crate's enums needs a `_ =>` arm;
- a record is made with its constructor and its fields are then set one by one, not written whole:

```rust
let mut entry = Entry::new("career", "Career");   // not: Entry { key: .., label: .., .. }
entry.order = Order::After("rally.time_trial".into());
```

A few enums are complete (`HAnchor`, `VAnchor`, `TextAlign`, `Races` among them), and a few small records can be
written whole (`Point`, `RectF`, `Anchor`, `Circle`, `Key` among them): the crate's documentation says which.

`NotFound` is only for a path no file answers to. A file that is there and cannot be read (a link or
an oversized file in the mod's `programs/` folder, the player's saved copy that fails to read, a
damaged zip entry or packed file) gives no code: `read` and `size` do not return, the call ends, and
the game refuses it with `was stopped: <path> could not be read: <reason>`
([Mod refusals](Mod-refusals)). A program may therefore take `NotFound` to mean "there is none".

### What a program may read

`read` and `size` take a **game path**: `files/levels/level41/localdat`, with `/`. The path is checked the
way every file name of a mod is (no drive, no absolute path, no `..`, no empty part, no odd character;
`var` and `savedata` are never game paths, and it is at most 260 bytes), then looked up the way the game
looks up a file: a mod's file first, then the game's own.

| Kind | May read |
| --- | --- |
| Every program | its own mod's `programs/` folder: `programs/data.bin`. Never another mod's. For a mod whose editor document is kept in the player's store, the store's copy is what it reads. |
| Course builder | `srclvls/levelNN/cdat00c` and `localdat` (the game's packed course is unpacked for it when no raw one is there); `files/levels/levelNN/localdat`; `files/maps/mapNN.sq`; the texture info files `files/a/textinfo`, `files/b/textinfo`, `files/m/markinfo`; the models `objNNNN.ro3` in `files/a`, `files/b`, `files/g/frnt`, `files/s/extr`; the stages of mods, `stages/<name>/cdat00c`, `localdat`, `map.sq` and `pacenotes.toml`. |
| Interface program | nothing else. |

Nothing may be read during `rc2k_init`: a read or a size there answers `NotAllowed`.

Not the options, not saves, not sounds, music or films. The game keeps the files a program reads in a small
cache, so reading one file again is cheap.

## What a module gives: the exports

| Export | What it is |
| --- | --- |
| `memory` | The module's one linear memory. |
| `rc2k_api() -> i32` | The API version it was built for. |
| `rc2k_alloc(len: i32) -> i32` | Room for the game to put an input in; 0 when there is none. |
| `rc2k_free(ptr: i32, len: i32)` | Gives back room the game was handed: the input, the output. |
| `rc2k_init(in_ptr: i32, in_len: i32, out_ptr_ptr: i32) -> i32` | Called once, when the instance is made. Answers what the program registers. |
| `rc2k_call(handler: i32, in_ptr: i32, in_len: i32, out_ptr_ptr: i32) -> i32` | Runs one handler. |

- `rc2k_init` and `rc2k_call` answer a **status**: 0 is success; any other number is a failure, shown
  with the reason the module gave by `fail`.
- Both write the output's pointer and length, two little-endian `u32`, where `out_ptr_ptr` says. The game
  copies the output at once and frees it with `rc2k_free`.
- A course builder's `rc2k_init` answers one `OUT_HANDLER` record (tag `0x0081`, a `u32`): its one job, the
  course builder's, whose number is 1. An answer without it, or with any other job in it, refuses the program.
  No bytes at all are an empty block. An interface program answers its registrations: each is an
  event, a handler number and a parameter ([Interface programs](Program-interface)). In Rust the numbers are the
  crate's: it gives each handler the next number and finds the function when the game calls `rc2k_call` with it.
- The macros `rc2k_program::course_builder!(build_course)` and `rc2k_program::interface_program!(init)` make all six
  exports, and read the input and write the output as typed records. `rc2k_program::program!(init, call)` is the hidden raw
  form of the course builder's, for a program that handles its blocks itself (`tools/programs/flat_report`); a program
  in another language does what it does.
- An interface program's `set_handlers` takes the block `rc2k_init` answers with, its registrations. The game takes the
  last list given during a call when the call returns, checks it exactly as it checked `rc2k_init`'s and calls only what
  it holds from then on. A list it refuses stops the program, as a refused `rc2k_init` does. Editor modes are given at
  `rc2k_init` only. It answers `NotAllowed` outside a call of an interface program's handler and `TooBig` for a block
  larger than an answer may be.

**The instance lives for the session.** It is made once, `rc2k_init` runs once, and the handlers are called
as often as the game has a moment for them. What the module keeps in its memory stays between calls. The
one exception is a course build: it runs on a fresh instance each time, so a build depends on its input
and the files it reads and on nothing else.

## Blocks

Every input and every output is a block.

| Part | Bytes |
| --- | --- |
| Magic | `RC2P` |
| Version | `u32`, 1 |
| Records | each a `u16` tag, a `u32` length, then that many bytes |

- Integers are little-endian; floats are their IEEE bits; nothing is text but what a record says is text.
- A tag is `0xKKNN`: the kind's code in the high byte (`00` every program, `01` course builder, `02`
  interface), the record's number in the low. Inputs are below `0x80`, outputs `0x80` and up.
- A reader skips the tags it does not know, so a later version can add records.
- A block holds at most 1 048 576 records.

In Rust, `rc2k_program::block::BlockWriter` writes one and `Block` reads one; the typed records
(`rc2k_program::draw`, `menu`, `hud`, `built`, `editor`) are built on them. A program written with the
crate's handlers never handles a block or a tag itself.

## Limits

The game counts and enforces every limit; a program cannot ask for more. Each number is a constant of
`rc2k_program::limits`, whose docs say for each what happens when it is passed.

### The module

| Limit | Value | Past it |
| --- | --- | --- |
| The module's file | 64 MB | the mod is refused |
| Memories | 1 | refused at load |
| Memory declared | 1 GB | refused at load |
| Memory used, a course builder | 768 MB | `memory.grow` answers -1 |
| Memory used, an interface program | 64 MB | `memory.grow` answers -1 |
| Tables, and elements of one | 4, and 10 000 | refused at load; `table.grow` past it answers -1 |
| Functions | 10 000 | refused at load |
| Depth of calls | 4096 | the call traps (the interpreter; the compiled engine of the 64-bit desktops traps when the calls have used 1 MB of stack) |
| Features | core WebAssembly, sign extension, saturating float-to-integer, multi-value, bulk memory, reference types | SIMD, threads, memory64, tail calls, a start function: refused at load |

### A call

| Call | Instructions | Time | Output |
| --- | --- | --- | --- |
| A course build | 2 000 000 million, in slices of 50 million | 300 s | 64 MB of course, 64 KB of report, 16 MB of tables |
| An interface program's `rc2k_init` | 200 million | 5 s | 256 KB |
| A menu or page call | 20 million | 0.5 s | 256 KB |
| A HUD frame | 400 000 | 0.1 s | 16 KB |
| An editor overlay | 40 million | 20 ms | 1 MB |
| Another editor event | 100 million | 1 s | 1 MB |
| The editor's own edits turned into entries (`editor.translate`) | 2 000 million | 5 s | 1 MB |

The instructions are counted, so a call is the same on every machine of a kind; the clock is a stop for a call that
has run away. The game has two engines that count in different units: the 64-bit desktop builds (Windows, Linux,
macOS, the Steam Deck) compile a program and count its WebAssembly operators (and each byte, page or element a bulk
instruction such as `memory.fill` or `memory.copy` touches); the others (32-bit Windows, the handheld, the phones, the
browser) interpret it and count their own instructions. The allowances above are in the interpreter's units; the
compiled engine takes 0.8 of them for each of its own (an allowance of 400 000 is 500 000 operators there) and
reports a call's cost in them the same way. That rate is the lowest measured on the game's own programs, so a
program has at least as much room on a desktop as elsewhere, usually much more (most code runs two to four of the
interpreter's instructions for one operator, painting with bulk memory instructions about one): test a program near
an allowance on a build of the other kind (`RC2K_PROGRAM_ENGINE=interpreter` on a desktop build; the variable takes `interpreter` or `compiled`, and another word refuses every program). Between a course build's slices the game looks at the clock and at the player's cancel.
Making a program's instance copies its data into its memory, and that is counted too, as `memory.init` would be, on
every system and either engine, against an allowance of at least 50 million: far more than any module's data takes (a
megabyte of it takes less than 2 million).

### Reads, log, queries, input

| Limit | Value |
| --- | --- |
| One `read` | 64 MB |
| All reads of a call | 512 MB |
| `read` and `size` calls of a call | 4096 |
| A file read at all | 256 MB |
| A game path | 260 bytes |
| Log lines of a call, and bytes of one | 1000, and 512 (control characters become `?`); an interface program writes 1000 lines in its whole session |
| Queries of a call, and bytes of their answers | 8, and 256 KB |
| Queries of `rc2k_init` | 64, and 4 MB |
| A query's arguments | 8 ids and 8 numbers, 1024 bytes in all |
| An input block | 1 MB (an editor's second phase: with the first phase's output) |

### A course result

| Limit | Value |
| --- | --- |
| Textures of the course's table | 1024 |
| Banks (a look: preferences and sky) | 64 |
| Sections | 4096 |
| Timed places | 256 |
| Extra object slots | 256 |
| Extra pictures | 192 |
| Fade sheets (one a sheet picture, 2000 to 2047) | 48 |
| Map tiles along a side | 1023 |

The limits of what an interface program answers (entries, pages, drawing commands) are on
[Interface programs](Program-interface), and an editor mode's on [Editor modes](Program-editor-modes).

## What stops a program

| What happens | What the game does |
| --- | --- |
| The module cannot be loaded: an import the game does not give, a feature it does not run, too much declared | The program is not started; the reason is in the log and on the mod's row of the debug window's Console tab. A feature that is off comes with the hint "(built with a newer Rust than the game takes? Use the version in the project's rust-toolchain.toml)": it is the usual cause. |
| A course build fails, runs over or answers what the checks refuse | The race does not start: a message gives the reason. Nothing is put in its place. |
| An interface program traps, runs out of memory, fails its start or answers what the checks refuse | The program is stopped at once, with a notice naming the mod. |
| A HUD frame runs over, draws wrongly or its handler returns `Err` | That frame is skipped. The piece is switched off when 3 of its last 120 calls failed, when its reserve of instructions runs dry twice, or at once when its handler traps; the program goes on ([HUD pieces at the limit](Program-limits#hud-pieces-at-the-limit)). |

A stopped program is off for its mod until the mods are read again.
