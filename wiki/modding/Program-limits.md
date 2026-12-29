# Interface programs: limits

*Category: [Modding](Modding)*

What the game allows an [interface program](Program-interface): how much a call may cost, what stops a program, and every limit in one table.

## Calls, allowances and what stops a program

| Call | Instructions | Processor time | Output |
| --- | --- | --- | --- |
| Start-up (`rc2k_init`) | 200 million | 5 s | 256 KB |
| A menu, page or debug call, a race's news | 20 million | 0.5 s | 256 KB |
| A HUD frame | 400 000, and the piece's reserve of 8 million ([HUD pieces at the limit](#hud-pieces-at-the-limit)) | 0.1 s | 16 KB |

The time of a call is the processor time of the game's thread while it runs the call: the call itself, and the game's
work for it (the files it reads, the texts it measures). The time the system gives other programs while the game waits
is not counted, so a busy machine slows a call down by the clock but never stops it; a call that runs on (a loop that
does not end) is stopped once it has run its time. In the browser, which gives no thread's processor time, the time is
the clock's (the program log says so at the first call).

The instance may grow to 64 MB. A program reads these numbers, and the store's, from `rc2k_program::limits`
(`INIT_FUEL`, `INTERFACE_FUEL_PER_CALL`, `HUD_FUEL_PER_CALL`, `INTERFACE_MEMORY_BYTES`, `MAX_STORE_VALUE_BYTES`, ...). Queries: 8 and 256 KB a call; 64 and 4 MB at start-up.

**How instructions are counted.** The game counts one for each WebAssembly instruction, but the interpreter (the
handheld's, the phones', the browser's, 32-bit Windows') counts them a stretch at a time: on entering a function it
charges the whole of the function's straight-line code, and each time round a loop the whole of the loop's body, the
branches not taken with them. The compiled engine of the 64-bit desktops counts what runs, and each byte a bulk
instruction touches, in units of its own turned into the interpreter's ([Program API](Program-API#limits)). So in a
HUD handler that is drawn every frame:

- Keep a loop's body small: put the work done for one item (a place, a rectangle) in a function of its own
  (`#[inline(never)]`), so a big `match` or a rarely taken branch is not paid for each time round.
- Allocate seldom. One allocation costs about 1 500 instructions and a block or a `Vec` that grows a little at a time
  pays it again and again: give it its room at once (`Vec::with_capacity`, `BlockWriter::reserve`).
- Work out once what does not change from call to call (a thread-local kept between calls) and keep it, written, where
  that is most of the drawing.
- Keep work done once in a while (a picture painted for the car in use) under what a program made again has in its
  reserve (`HUD_FUEL_RESERVE_AFTER_RESTART`): a piece whose first call needs more fails again after every restart and
  is switched off. Look only at the pixels a shape may touch (the run of a row it crosses, not the square round it).
  The sample `dash_hud` paints its dial in about 1.4 million instructions, and its test `src/programs/dash_hud_cost.rs`
  shows how to count a piece's calls on either of the game's engines (`RC2K_PROGRAM_ENGINE`).

### What stops a program

- A call of a menu, a page, a race's news or the debug window that fails in any way (a trap, memory that runs out, a
  handler that returns `Err(Failure)`, a call over its allowance, a reply the checks refuse), or a start-up that fails,
  stops the program at once.
- The game's calls of a *piece* (a HUD piece: what it calls again and again on its own)
  count against that piece alone. A piece that fails too often, or traps, is switched off until its program is
  made again; its program and the rest of it (menus, pages, other pieces) go on. For a HUD piece see
  [HUD pieces at the limit](#hud-pieces-at-the-limit).
- A call that is abandoned in the middle of a function (it ran out of instructions or of time) leaves the program's
  memory half changed, so the instance is thrown away: a fresh instance of the same program is made for the next call
  and what the program held in memory is lost (its `init` runs again). The player is told once per program per run
  ("The mod *name*'s program *file* took too long in its *event* call and was stopped. It was restarted and lost what
  it held in memory.") and the log says it every time. The restart does not clear the count: the pieces'
  failures, their reserves and the pieces switched off go on across instances. A piece's trap throws the instance away
  in the same way (its memory cannot be trusted), without that notice: the piece's own says it was switched off.
- A program that opens what it has no handler for is stopped: `opened a page but registered no page.build
  handler` (or `page.event`), `showed a game screen but registered no screen.closed handler`, `opened a car choice
  but registered no car.picked handler`, `added a menu entry but registered no menu.pick handler`.
- A stopped program is off for the mod until the mods are read again (the rescan on the Mods page, or a change of the
  mods in force). The player sees a notice that names the mod and the reason, over the race for a few seconds; the log
  and the debug window's mods table keep it.
- Reading the mods again keeps an instance whose module and world (the mods and values in force) are the same, and
  makes the others again at their next call; a stopped program too.
- `--mod-dev` watches the program files of mods in folders. A file that changes is read, its instance dropped (its
  memory is lost) and made again from the new file at the next call, in a menu or in a race. A build that does not
  load shows a notice, and the mod's programs stay off until the file changes again.

### HUD pieces at the limit

Each HUD piece has its own reserve of instructions, and its own count of failures:

| Rule | Number | In `rc2k_program::limits` |
| --- | --- | --- |
| A call's own allowance | 400 000 instructions | `HUD_FUEL_PER_CALL` |
| The reserve, full when the program starts | 8 000 000 | `HUD_FUEL_RESERVE` |
| The reserve after the program is made again, at least | 2 000 000 | `HUD_FUEL_RESERVE_AFTER_RESTART` |
| Runs dry that switch the piece off (before the reserve has filled again) | 2 | `HUD_RESERVE_RUNS_DRY_TO_STOP` |
| Failed calls that switch the piece off | 3 of its last 120 | `HUD_FAILURES_TO_STOP`, `HUD_FAILURE_WINDOW_CALLS` |

- **The reserve fills again.** A call that runs under the allowance puts back what it left, up to the full reserve. So
  a piece whose calls average under the allowance never runs out, whatever its larger jobs once in a while.
- **A call that needs more than the allowance and the reserve together** is stopped there: the frame is not drawn, the
  reserve is dry, and the program is made again for its next call (it loses what it held in memory). Each piece's
  reserve then holds at least 2 000 000, room for the once-only work the fresh instance does again (measuring its texts,
  painting its pictures). A reserve that fills up again forgets that it ran dry.
- **The piece is switched off** when its reserve runs dry a second time before it has filled again (its calls cost more
  than the allowance on average, or one of them needs more than any reserve, every time), when 3 of its last 120 calls
  failed (ran out of instructions or of time, its handler returned `Err`, its drawing was refused), or at once when
  its handler traps or panics or the program runs out of memory. The program goes on: its menus, pages and other pieces.
  The game's own piece that it replaced comes back. The piece stays off until the mods are
  read again (the Mods page does it; so does any change of the mods or settings in force): it is then called once
  more, with its record begun anew.
- **The player** reads a notice when a piece is switched off: "The mod *name*'s HUD piece \`*piece*\` was switched
  off: *reason*. It stays off until the mods are read again; the rest of the mod goes on." The Mods page and the debug
  window's mods table show "interface; HUD piece \`*piece*\` off: *reason*".
- **The mod's author** reads a warning in the log (`rc2k.log`, the debug window's console) while a piece is steadily
  over the allowance, before its reserve runs dry: when 45 of the piece's last 60 calls ran over it, and then once every
  3600 calls of the piece (about a minute) while it stays so, 8 times at the most in a run of the program:

  ```
  mods: connected: its HUD piece `route` is steadily over a call's allowance of 400000 instructions: 60 of its last
  60 calls ran over it, 405580 on average (101%), the last 405580; its reserve holds 7665200 of 8000000 and runs dry
  in about 1373 calls at this rate; a piece whose reserve runs dry 2 times before it fills again is switched off
  ```

  The program's first 8 long calls are in the log too: "*mod*: a hud.frame call of the piece \`*piece*\` ran *n*
  instructions, past a call's own 400000: the rest came from the piece's reserve, which now holds *left*".
  A piece that is warned is one to make cheaper: see [How instructions are
  counted](#calls-allowances-and-what-stops-a-program) above.

### What a call costs

The game's own side of a HUD call: the call itself, the checks of the list and its shapes, with a program that draws
nothing itself (measured with a stub on a laptop with an Intel i5-1335U).

| List | Call and checks | Shapes |
| --- | --- | --- |
| 1 rectangle | 0.5 us | 0.1 us |
| 40 rectangles | 1.4 us | 3.6 us |
| 120 rectangles (480 vertices) | 3.4 us | 10.8 us |
| 40 rectangles, the program spending 20 000 loop turns | 45 us | 3.6 us |
| the same, 40 000 turns (near the instruction allowance) | 89 us | 3.5 us |

A piece that uses its whole allowance costs about 0.1 ms a call; four views of the heaviest piece stay under the soft
cap of 1.5 ms.

## Limits

| Limit | Value |
| --- | --- |
| The program's store | 256 keys; a key 64 bytes, a value 16 KiB, 64 KiB in all; 64 writes a call |
| Registrations | 256 |
| Entries added in one call | 64 |
| Entry key, id | 48 bytes, 80 bytes |
| Label | 64 characters |
| Lock reason | 128 characters |
| Tooltip (`State::tip`) | 240 characters (`MAX_TIP_CHARS`) |
| Message text | 512 characters |
| Setting name | 48 bytes |
| HUD piece id | 32 bytes |
| HUD pieces of a mod | 12 |
| Page widgets, list items, text characters | 64, 512, 4096 |
| Pages open at once | 16 |
| Entries of all mods in the rally modes menu | 250 (the ring's 256 places less the game's) |
| Entries of all mods on the load screen's Mods pages | 100 (`MAX_SAVED_GAME_ENTRIES`) |
| Different models on the rally modes menu | 3 (entries that name the same model share it) |
| Items of a program's ring, rallies of its stage choice | 64, 64 |
| Options of a choice | 64 |
| Query arguments, argument bytes | 8 of each kind, 1024 |
| Queries a call, bytes a call | 8, 256 KB |
| Queries at start-up, bytes | 64, 4 MB |
| Output of a handler, of a HUD call | 256 KB, 16 KB |
| Draw commands, vertices a view | 256, 512 |
| Polygon points, clip depth | 3 to 16, 4 |
| Drawn text | 64 characters, 6 to 200 units high |
| Pictures, fonts, the reserve | [The limits of pictures](Program-hud#the-limits-of-pictures) |
| Coordinate | within 65536 either way |
| `Frames`, rate divisor | 1 to 3600, 1 to 8 |
| Cars a HUD call is told of | 8 |
| Timed places told, damage gauges, splits | 256, 51, 64 |
| Debug buttons, marks | 128, 128 |
| Debug title, label | 32 characters, 40 characters |
| Race players, opponents, stages in a list | 4, 7, 6 |
| Records key | 64 bytes |
| Game screen title, question | 32 characters, 64 characters |
| Rows of a program's results table, a driver's name | 256 (`MAX_RESULTS_ROWS`), 31 characters (`MAX_RESULT_NAME_CHARS`) |
| A result page's top speed, a banner's words | 5000 tenths of a mile an hour (`MAX_TOP_SPEED`), 64 characters (`MAX_BANNER_CHARS`) |
| A row's points (players' results, results table), a column's head | 99999 (`MAX_RESULT_POINTS`), 16 characters (`MAX_COLUMN_HEADING_CHARS`) |
| Rows of a program's best times | 10 (`MAX_BEST_TIMES`) |
| Rows of a program's best scores, a score | 10 (`MAX_BEST_SCORE_ROWS`), 9999999 (`MAX_BEST_SCORE`) |
| A review's next and leaving items | 32 characters (`MAX_REVIEW_ITEM_CHARS`) |
| Memory of the instance | 64 MB |

The sandbox's own limits (memory, tables, instructions, reads) are on [Program API](Program-API).
