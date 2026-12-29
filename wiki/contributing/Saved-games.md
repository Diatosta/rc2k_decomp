# Saved games

*Category: [Data formats](Data-formats)*

A saved game holds a championship in progress: where the event stands, the four players with
their cars, and all the computer drivers with their times and points. It is written from the
"save game" screen between stages and read back by "load game".

All numbers are little-endian. "u32" is an unsigned 32-bit number, "i32" a signed one.

## Where the files are

| File | What it is |
| --- | --- |
| `savedata/savegame/svgameNN` | A saved game, `NN` = slot `00` .. `99`. |
| `savedata/savegame/autoN` | An auto-saved game (the advanced page's "auto-saving progress"), `N` = `0` .. `9`: the same format and version as a slot's, written after each stage of a championship where the review screen offers saving. The next goes to the file after the newest (an empty one first), so the oldest is replaced. The load list shows them as its last page, "Auto", newest first, by the time stamp in each head (to the minute; files of one minute are told apart by the order they are written in). |
| `savedata/savegame/svgameNN.rc2s` | The same game in this project's own format (below); the one read back. |

The original's files have no extension and are exactly `0x8000` (32768) bytes; the `.rc2s` file is as long as its sections. At start-up the game reads
all hundred slots and the ten auto files to list their names.

After the Auto page the load list may have a page "Mods" (more than ten entries: "Mods 1/2", ...): the states the
programs of the mods in force keep to go on from, asked for each time the load screen opens. They are not saved games
and have no file here; each mod keeps its own in `var/mods/<id>/` ([Interface programs](Program-interface#the-load-screens-mods-pages)).

## Overall layout

| Part | Offset | Size | Notes |
| --- | --- | --- | --- |
| Head | `0x0000` | `0x30` | Marker, version, time, name. |
| Event | `0x0030` | `0x1C` | Seven u32s: where the event stands. |
| Players | `0x004C` | 4 × `0x28C` | The four player records. |
| Drivers | `0x0A7C` | 180 × `0x94` | The computer drivers' records. |
| Rest | `0x728C` | `0xD74` | Not used. Whatever the game's buffer held; usually zeros. |

## The head

| Offset | Size | Type | Meaning |
| --- | --- | --- | --- |
| `0x00` | 4 | text | `R5SG` |
| `0x04` | 4 | u32 | 0 |
| `0x08` | 4 | u32 | Version, `0x00051122`. A file with any other value is damaged (see reading, below). |
| `0x0C` | 4 | u32 | Date and time the file was written, in the form described under [Car setups](Car-setups). |
| `0x10` | `0x20` | text | The saved game's name, padded with zero bytes. |

## The event

| Offset | Meaning |
| --- | --- |
| `0x30` | Number of players. |
| `0x34` | Stages done so far. |
| `0x38` | The stage's number within its section. |
| `0x3C` | The section (a rally of the championship). |
| `0x40` | The kind of event. |
| `0x44` | The event's mode. |
| `0x48` | The class mode. |

When a game is loaded, the game looks up the entry of the championship's table that these
numbers point at to decide where to carry on: at the next stage, at the first stage of the next
rally, or (after the last stage) nowhere. If the entry is of no kind it knows, it stops with the
error "Corrupt SaveGame".

## The player record

`0x28C` (652) bytes for each of the four players, whether or not they take part. The same
record is used in the [options files](Options-files), which keep each player's own settings
between sessions. Every field is a u32 unless the table says otherwise.

| Offset | Size | Meaning |
| --- | --- | --- |
| `0x000` | 4 | Not used. |
| `0x004` | 4 | Nationality (a number into the game's list of countries). |
| `0x008` | 4 | Car (model number, 0 .. 33). |
| `0x00C` | 4 | View. |
| `0x010` | 4 | Second view. |
| `0x014` | 4 | In player 0's record: the section the event started at. |
| `0x018` | 4 | A reference to the player's name that only means something while the game runs. Ignored on reading; the name is at `0x124`. |
| `0x01C` | `0xC` | Twelve key codes: the player's keyboard controls. |
| `0x028` | 4 | Race number (the number on the car), 1 .. 90. |
| `0x02C` | 4 | Controller: 0 the keyboard, n the n-th input device. |
| `0x030` | 4 | Gearbox, 0 .. 2. |
| `0x034` | 4 | Controller sensitivity level, 0 .. 3. |
| `0x038` | 4 | Four bytes: the axes learned for the pedals. |
| `0x03C` | 4 | Controller mode. |
| `0x040` | 4 | The stick's end zone, in percent. |
| `0x044` | 4 | The stick's centre dead zone, in percent. |
| `0x048` | 4 | Force feedback strength, 0 .. 100. |
| `0x04C` | 4 | Not used. |
| `0x050` | `0x2C` | The controller's bindings, eleven u32s. |
| `0x07C` | `0xC` | Not used. |
| `0x088` | 4 | The last stage's time, in hundredths of a second. |
| `0x08C` | 4 | The event's total time. |
| `0x090` | 4 | The car's class, 0 .. 3; in a championship 4 .. 7 for a car whose category has drivers of its own ([below](#categories)). |
| `0x094` | 4 | The stage's figure (used by the time trial). |
| `0x098` | `0x1C` | Stage points: one u32 for each of six rallies, then their total. |
| `0x0B4` | `0x1C` | Overall points, the same way. |
| `0x0D0` | 4 | How the player stands in the event: 1 taking part, 6 out. |
| `0x0D4` | `0x38` | Damage to the car's fourteen parts, a u32 each. |
| `0x10C` | 4 | Set-up: tyres. |
| `0x110` | 4 | Set-up: brake balance. |
| `0x114` | 4 | Set-up: ride height. |
| `0x118` | 4 | Set-up: suspension stiffness. |
| `0x11C` | 4 | Set-up: steering sensitivity. |
| `0x120` | 4 | Set-up: gear ratios. |
| `0x124` | `0x20` | The player's name (text, padded with zero bytes). |
| `0x144` | `0x10` | Four u32s: the player's places in the standings. |
| `0x154` | 4 | Co-driver's voice: 0 male, 1 female. |
| `0x158` | `0x24` | Nine display choices, 0 or 1 each: local map, rear mirror, rev counter, car information, message bar, progress bar, driver information, pace notes, metric units. |
| `0x17C` | `0x7C` | Wear of the car's parts, 31 u32s. |
| `0x1F8` | `0x14` | Wear of the tyres, 5 u32s. |
| `0x20C` | `0x40` | The player's best line: sixteen checkpoint times. |
| `0x24C` | `0x20` | Eight f32s, 0 .. 1: marks of hits on the body, by direction. |
| `0x26C` | 8 | Not used. |
| `0x274` | 4 | In player 0's record: a second start section (one of the championship kinds uses it). |
| `0x278` | 4 | The car's state bits. |
| `0x27C` | 4 | A word left by the last race. |
| `0x280` | 4 | Steering sensitivity of the controller, 0 .. 100. |
| `0x284` | 4 | i32: the in-race display's bits; −1 at an event's start. |
| `0x288` | 4 | Money spent in the service area, times 100. |

When a saved game is loaded, each player's keys (`0x01C`), controller settings and bindings
(`0x02C` up to `0x07C`) and units choice (`0x178`) are taken from the player's current settings
and not from the file, unless `usesavegamekeys` is set in
`var/ral.cfg` (see [Settings files](Settings-files)). The advanced page's "controls from saved games" row (on its second part, the "more" button) sets it; a change counts from the next load.

## A computer driver's record

`0x94` (148) bytes, 37 u32s. There are always 180.

| Offset | Size | Meaning |
| --- | --- | --- |
| `0x00` | 4 | The driver's number, which picks the name. |
| `0x04` | 4 | 1. |
| `0x08` | 4 | Class, 0 .. 3; 4 .. 7: lent to a category of the mods' cars ([below](#categories)). |
| `0x0C` | 4 | The last stage's time, in hundredths of a second. |
| `0x10` | 4 | The event's total time. |
| `0x14` | 4 | Nationality. |
| `0x18` | 4 | Car. |
| `0x1C` | 8 | 0. |
| `0x24` | 4 | 1 while the driver is in the event, 4 once dropped out. |
| `0x28` | 4 | 0. |
| `0x2C` | `0x30` | Twelve figures for the car's condition; 100 each at an event's start. |
| `0x5C` | `0x1C` | Overall points: six rallies, then their total. `0xFFFFFFFF` for a rally not driven yet. |
| `0x78` | `0x1C` | Stage points, the same way. |

## How the game reads and writes one

Writing: the head is made with the current time and the name typed in, the event's seven
numbers, the four players and the 180 drivers are copied after it, and the whole `0x8000` bytes
are written.

Reading: up to `0x8000` bytes are read. The file is accepted if it has all `0x8000` bytes, begins
with `R5SG` and has the version at `0x08`; the name goes into the slot list. A file that is there and is not
accepted is damaged: a notice names the slot, `rc2k.log` says why, and the slot is shown empty. The rest is only looked at when the
slot is previewed or loaded.

To make a file by hand, fill everything from `0x728C` on with zeros and write 0 at `0x018` of
each player record.

## A made-up example

The start of a saved game named "after wales", written on 3 May 2027 at 14:07, for one player
in the second rally:

| Offset | Bytes | Meaning |
| --- | --- | --- |
| `0x00` | `52 35 53 47` | `R5SG` |
| `0x08` | `22 11 05 00` | version `0x00051122` |
| `0x0C` | `87 1B B5 7E` | 2027, month 5, day 3, 14:07 |
| `0x10` | `61 66 74 65 72 20 77 61 6C 65 73 00 ...` | `after wales` |
| `0x30` | `01 00 00 00` | 1 player |
| `0x34` | `07 00 00 00` | 7 stages done |
| `0x38` | `01 00 00 00` | stage 1 of its section |
| `0x3C` | `01 00 00 00` | section 1 |
| `0x4C` | 652 bytes | player 1's record; its name at `0x4C` + `0x124` = `0x170` |

## The own format

Every saved game is written in this project's own format as well, beside the original's file, and the own file is the
one read back (a slot with only the original's file, one saved by an older version or copied in, loads that as it
was; when both exist and the original's was written in a later minute, by a program that does not know the own
format, the original's is the game). The own file is a head and sections, so that what a game needs besides the
state has a place:

| Part | Offset | Notes |
| --- | --- | --- |
| Head | `0x00` | `0x30` bytes as the original's: `RC2S`, 0, version (`0x00010000`, or `0x00010001` for a game played with a mod that changes how the game plays), the time written, the name. |
| Sections | `0x30` | Each `tag` (4 letters), `length` (u32) and the bytes padded to a dword; a reader skips a tag it does not know. `GAME`: the state, the `0x725C` bytes the original holds from `0x30`. `REST`: the original's last `0xD74` bytes, only when any is not zero. `MODS`: the mods in force when it was saved, as in a [replay](Replay-files) (only when there were any; with the values of their settings that change play). `RALY`: the content id of the mod's rally, as in a replay (the format has room for it; the championship's events are the game's own). |

Moving between the two is lossless: the original's file made from an own file of a game with no mod is byte for byte
the file the original format would have held, and a file read from the original's turns into an own file that gives it
back. A game played with a mod that changes play (course files, car models, scenery models, data files) does not fit
the original's file: only the own file is written and the slot's original file is taken away, so no program that does
not know mods loads it with the wrong content. Loading such a game, or any game while a mod that changes play is on
that it was made without, is refused with the reason, as for a replay.

Code: `src/saves/write_savegame_slot.rs`, `src/saves/gather_savegame.rs`,
`src/saves/read_savegame_slot.rs`, `src/menu/load_savegame.rs`,
`rc2k_core/src/saves/savegame.rs`, `rc2k_core/src/saves/own_savegame.rs` (the own format), `rc2k_core/src/menu/player.rs` (the player record),
`src/game_data/drivers_store.rs` (the driver record).

## Categories

The first championship with a car of a mod's own category lends each such category 20 of the 180 drivers, from the class
that championship does not show: drivers 0 .. 79. (The A8 championship takes A8 cars only, and the first none of them: a
game saved with one, which older versions let in, is refused.) Categories are numbered 4 to 7 in the order of the players who first need them. The file has those numbers in
the class fields of the players and drivers and nothing else of them; what a number stands for is worked out from the
players' cars when the file is loaded, and a file that does not agree with them is refused with the reason. With the
game's own cars the file is as it always was.
