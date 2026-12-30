# Replay files

*Category: [Data formats](Data-formats)*

A replay is a recording of one race: which stage and cars, and what every car did. The game
writes one while you drive and plays it back in the replay viewer. The file is described
here byte by byte, closely enough for a tool to read one, cut one, or list what a folder of replays holds.

All numbers in the file are little-endian. Offsets and sizes are written in hexadecimal
(`0x430`) with the decimal value where it helps. "u32" is an unsigned 32-bit number, "i32" a
signed one, "f32" a 32-bit float.

## Where the files are

Paths are relative to the game's folder (the one that holds `files` and `var`).

| File | What it is |
| --- | --- |
| `var/tmprpl` | The last race's replay. Written during every race, overwritten by the next. In the own format (see "The own format"). |
| `var/tmptogether` | The replay last made of several (`--replay` given more than once, [below](#a-replay-made-of-several)). In the own format. |
| `savedata/replay/replayNN.rc2r` | A saved replay, in the own format, `NN` = slot `00` .. `99`. Made from the last race's replay or from the viewer. |
| `savedata/replay/replayNN` | The same slot's replay in the original's format, written beside it only when that format can hold the race (below) and deleted when it cannot. A replay opened from an original's file alone is saved as this file alone. |
| `savedata/replay/autoN` (and `.rc2r`) | An auto-saved replay (the advanced page's "auto-saving replays"), `N` = `0` .. `19` (twenty, as many as a page of the replay list holds): written like a slot's, after each stage the player's car finished, into the file after the newest (an empty one first), so the oldest is replaced. The replay load list shows them as its last page, "Auto", newest first by the time stamp in each header. The viewer knows them as slots from 512 (512 + N). |
| `files/replay/replayNN` (and `.rc2r`) | Replays shipped with the game (the viewer knows them as slots 100 and up). The folder may be empty. |

The original's files and the own format's share the layout of the header, the blocks' packing and the index; the
own format adds what is described under "The own format" below. Everything before that section describes
the original's format (which this program still reads and, for races it can hold, writes). (A video the viewer renders from a replay goes to `savedata/videos`; see Running-and-options.) The original's files have no extension. The game names them with
backslashes and looks names up without regard to case, as Windows does; on Linux and macOS the
program does that matching itself.

## How a replay works

The game's physics runs in fixed steps, 100 a second, and gives the same result every time for
the same inputs. So a replay does not store where the car is at every moment. It stores, for
every second of the race:

- the complete state of the cars at the start of that second, and
- the players' inputs (steering, pedals, buttons) for each of that second's 100 steps.

To play a second, the viewer loads the state and then runs the real physics with the recorded
inputs. Because every second starts from a stored state, the viewer can jump to any second, and
seconds can be cut out or reordered.

One second of recording is one **block**, and one hundredth of a second of simulation is one
**step** (see the [Glossary](Glossary)). In the source the 16 bytes of inputs recorded for a
step are called a "frame".

## Overall layout

| Part | Offset | Size | Notes |
| --- | --- | --- | --- |
| Header | `0` | `0x430` (1072) | Fixed size. |
| Blocks | `0x430` | varies | One after another, each stored plain (`0x2810` bytes) or packed (smaller). |
| Index | end − `0x3850` | `0x3850` (14416) | Fixed size, always the last bytes of the file. Says where each block is. |

To read a replay: read the header, read the last `0x3850` bytes as the index, then use the index
to find each block.

## The header

| Offset | Size | Type | Meaning |
| --- | --- | --- | --- |
| `0x000` | 4 | text | `REPL` |
| `0x004` | 4 | u32 | 0 |
| `0x008` | 4 | u32 | Version, `0x00050400`; `0x00050401` for a race of more than two players (see "The extra tape"). The original refuses any other value; this game also reads the own format's (below). |
| `0x00C` | 4 | u32 | Date and time the file was made (see below). |
| `0x010` | `0x20` | text | The replay's name, padded with zero bytes. `tmpreplay` in `var/tmprpl`; the name typed in when a replay is saved. |
| `0x030` | `0x40` | 16 × u32 | The race's settings (next table). |
| `0x070` | `0x100` | bytes | The sealed part (see "The sealed part"). |
| `0x170` | 4 | u32 | 6 when the physics switches that follow are present. |
| `0x174` | `0x34` | 13 × u32 | The physics switches the race was recorded with, in the order of their keys in `var/ral.cfg`: `fizpatch`, `patchmaxdrawdistance`, `patchstickygrass`, `patchgravity`, `patchdamages`, `patchbrakegrip`, `patchaccelgrip`, `patchslidegrip`, `patchgripgrass`, `patchgriptarmac`, `patchgripsnow`, `patchgripmud`, `patchgripgravel` (see [Settings files](Settings-files) and "Compatibility"). |
| `0x1A8` | 1 | u8 | The first car's race number (the number on its door). |
| `0x1A9` | `0x287` | bytes | Not used; zero. |

The date and time is one number, to the minute:

| Bits | Field |
| --- | --- |
| 0 .. 5 | minute |
| 6 .. 10 | hour |
| 11 .. 15 | day |
| 16 .. 19 | month |
| 20 and up | year (in full, e.g. 2026) |

The race's settings, each a u32:

| Offset | Meaning |
| --- | --- |
| `0x030` | Stage number. |
| `0x034` | Game mode (0 .. 3). |
| `0x038` | Number of players (1 or 2; 3 or 4 in a replay with the extra tape). |
| `0x03C` | Number of cars in the race. |
| `0x040`, `0x044`, `0x048`, `0x04C` | Car model of cars 0 .. 3 (0 .. 33). Only as many as there are cars mean anything. |
| `0x050` | The players on the recording machine, 1 .. 4. |
| `0x054`, `0x058` | The co-driver's voice for car 0 and car 1 (0 or 1). |
| `0x05C` | Arcade mode: the start place. |
| `0x060` | Arcade mode: the number of arcade cars. |
| `0x064` | Arcade mode: the random seed. The viewer does not play the race's own numbers back from it: a viewing's random choices (which roadside objects light up, camera cuts, mud, particles) start from this seed mixed with a constant, so the same replay looks the same at every viewing. |
| `0x068`, `0x06C` | Game-over flag of player 1 and player 2. |

When the viewer opens a replay it copies these settings into the race's own variables and loads
the stage from them, exactly as a race would.

### The sealed part

The `0x100` bytes at `0x070` are enciphered. They hold a checksum, the player's name, the date
and the car's set-up at the time of the race. Playback deciphers them for one thing only: the
direction a file without a `DIRN` section (below) drove its stage in, taken from `0x34` when the
stage number at `0x33` is the header's stage (a network race's joiner had chosen some other
stage, and such a file is refused with the reason, as is one whose part does not decipher to the
checksum and the `6`). A reader that only wants the race can otherwise skip them. The checksum doubles as the key that scrambles the stage time in the index, which ties a
time to the replay it was driven in.

The plain bytes, before enciphering (offsets from the start of the sealed part):

| Offset | Size | Meaning |
| --- | --- | --- |
| `0x00` | 4 | u32: the checksum of the `0xFC` bytes that follow (below). |
| `0x04` | 1 | `6`. |
| `0x05` | 4 | u32: the date and time of the race, in the header's form. A saved replay keeps the race's date here while the header at `0x00C` gets the date of saving. |
| `0x09` | 4 | u32: the `seasoncode` setting of `var/ral.cfg` (see [Settings files](Settings-files)); 0 unless set. |
| `0x0D` | `0x20` | The player's name, padded with zero bytes. |
| `0x2D` | 1 | A number from the language file in use. |
| `0x2E` | 4 | u32: the cheats in use, one bit each; 0 for none. |
| `0x32` | 1 | The player's car model. |
| `0x33` | 1 | The stage number. |
| `0x34` | 1 | The direction the stage is driven in. |
| `0x35` | 1 | The kind of run (which event the race is part of). |
| `0x36` | 1 | The car's race number. |
| `0x37` | 1 | The view the player started with. |
| `0x38` | 8 | Not written; whatever was there before. |
| `0x40` | 1 | Gearbox. |
| `0x41` | 1 | Gear ratios. |
| `0x42` | 1 | Tyres. |
| `0x43` | 1 | Brake balance. |
| `0x44` | 1 | Steering sensitivity. |
| `0x45` | 1 | Ride height. |
| `0x46` | 1 | Suspension stiffness. |
| `0x47` | 1 | The first of the thirteen physics switches (the header's u32 at `0x174`), as one byte. |
| `0x48` | `0x18` | The other twelve physics switches in the header's order, cut down to: two of 1 byte, one of 2 bytes, one of 4 bytes, then eight of 2 bytes. |
| `0x60` | `0xA0` | Not written; zero in practice. |

The set-up bytes are the values of the service area's set-up screen (see
[Car setups](Car-setups)).

**The checksum.** Read the plain bytes from `0x04` to the end as 63 u32s. Start with 0; for each
one in turn, add it (wrapping at 32 bits), then rotate the sum left by 5 bits. The result goes
at `0x00`.

**The cipher** is DES, used with its own way of numbering bits, on 8 bytes at a time, each 8
bytes mixed with the 8 before (cipher block chaining). The key is the 8 ASCII bytes
`halfmoon`. To encipher the `0x100` bytes: take them 8 at a time, in order; xor each 8 with the
enciphered 8 bytes before it (the first with zeros); encipher; the result replaces them. To
decipher: decipher each 8 bytes, then xor with the *enciphered* 8 bytes before it.

To work on 8 bytes, read them as two u32s, `a` then `b`, and form the 64-bit number
`N = a × 2^32 + b`. Bit 0 is the lowest bit of `N`. The cipher is described with *pick tables*:
to apply one to a number, go through its entries in order; each entry is a bit number, and that
bit of the number becomes the next bit of the result, the first entry's bit ending up highest.

The key's sixteen subkeys:

1. Form `N` from the key's 8 bytes. `C` = `N` through PC1-C, `D` = `N` through PC1-D (28 bits
   each).
2. For each of the sixteen rounds, rotate `C` and `D` left within their 28 bits, by 1 place in
   rounds 1, 2, 9 and 16 and by 2 places in the others. The round's subkey is the number
   `C × 2^32 + D` through PC2 (48 bits).

Enciphering 8 bytes:

1. Form `N`, and put it through IP. The upper 32 bits of the result are `L`, the lower `R`.
2. For each subkey in turn: put `R` through E (48 bits) and xor with the subkey. Cut the 48
   bits into eight groups of 6, from the top. The first group goes through S-box 1, the second
   through S-box 2, and so on; each gives 4 bits. Join the eight results, first on top, into
   32 bits, and put them through P. Xor that with `L`. The new `L` is the old `R`; the new `R`
   is the xor's result.
3. Put `R × 2^32 + L` (the halves the other way round) through FP. The upper 32 bits are the
   new `a`, the lower the new `b`.

Deciphering is the same with the subkeys in the opposite order.

The S-boxes are the eight standard S-boxes of DES. Within a group of 6 bits, the top and bottom
bits together choose the row (0 .. 3) and the middle four bits the column (0 .. 15), as in the
standard.

The pick tables:

| Table | Entries |
| --- | --- |
| PC1-C | 6 14 22 30 38 46 54 62 5 13 21 29 37 45 53 61 4 12 20 28 36 44 52 60 3 11 19 27 |
| PC1-D | 0 8 16 24 32 40 48 56 1 9 17 25 33 41 49 57 2 10 18 26 34 42 50 58 35 43 51 59 |
| PC2 | 46 43 49 36 59 55 57 32 45 54 39 50 37 41 48 56 34 52 44 53 33 40 47 58 15 4 25 19 9 1 26 16 5 11 23 8 12 7 17 0 22 3 10 14 6 20 27 24 |
| IP | 6 14 22 30 38 46 54 62 4 12 20 28 36 44 52 60 2 10 18 26 34 42 50 58 0 8 16 24 32 40 48 56 7 15 23 31 39 47 55 63 5 13 21 29 37 45 53 61 3 11 19 27 35 43 51 59 1 9 17 25 33 41 49 57 |
| E | 0 31 30 29 28 27 28 27 26 25 24 23 24 23 22 21 20 19 20 19 18 17 16 15 16 15 14 13 12 11 12 11 10 9 8 7 8 7 6 5 4 3 4 3 2 1 0 31 |
| P | 16 25 12 11 3 20 4 15 31 17 9 6 27 14 1 22 30 24 8 18 0 5 29 23 13 19 2 26 10 21 28 7 |
| FP | 24 56 16 48 8 40 0 32 25 57 17 49 9 41 1 33 26 58 18 50 10 42 2 34 27 59 19 51 11 43 3 35 28 60 20 52 12 44 4 36 29 61 21 53 13 45 5 37 30 62 22 54 14 46 6 38 31 63 23 55 15 47 7 39 |

In PC2, entries of 32 and more pick from `C` (bit number less 32) and the others from `D`.

### The scrambled stage time

The u32 at `0x04` of the index holds the first car's stage time, in steps, at the moment the
recording was closed. A time above `0x22550FF` is stored as `0x22550FF`. If the race was left
before the car finished, the value stored is `0xFFFFFFFF` in place of a time.

To scramble: xor the value with the sealed part's checksum, then rotate the result right by
the number in the checksum's lowest 5 bits. To read it back: rotate left by that number, then
xor with the checksum. The checksum is the first u32 of the deciphered sealed part.

A tool that changes anything in the sealed part must work out the checksum again, encipher the
part again, and scramble the time again with the new checksum.

## The index

The last `0x3850` bytes of the file.

| Offset in index | Size | Type | Meaning |
| --- | --- | --- | --- |
| `0x00` | 4 | text | `RCIB` |
| `0x04` | 4 | u32 | The first car's stage time, scrambled with the sealed part's checksum (see "The scrambled stage time"). |
| `0x08` | 4 | u32 | Number of blocks, 1 .. 1800 (5400 in the own format, more with the long index below). |
| `0x0C` | 4 | u32 | Number of steps recorded. In a recording it is 100 × the number of blocks: the last block is filled up to 100 steps when the file is closed. |
| `0x10` | `0x3840` | 1800 × (u32, i32) | For each block: its offset from the start of the file, and its size. |

A block's size is positive when the block is stored plain (then it is `0x2810`) and **negative**
when it is stored packed: the size is then minus the number of bytes it takes in the file.
Entries past the block count are zero.

1800 blocks is the most the original's file holds: 30 minutes. The original program closed a
recording there; this one records on in the own format and cuts only the original's twin.

The blocks are played in the index's order. In a file the game has written they also lie in
that order, the first at `0x430`, each starting where the one before ends, the last ending
where the index begins.

## Packed blocks

A packed block is a run-length coding of the block's `0x2810` bytes. Read one count byte at a
time:

| Count byte `c` | What follows | Result |
| --- | --- | --- |
| `0x01` .. `0x7F` | one byte | that byte, `c` + 1 times |
| `0x80` .. `0xFF` | 256 − `c` bytes | those bytes as they are |
| `0x00` | nothing | the end |

After the end byte the block is padded with zero bytes to a multiple of 4. The size in the
index includes the end byte and the padding.

The game packs every block and keeps the packed form when it is smaller than the plain one,
which in practice is always (a block usually packs to between a tenth and a third of its plain
size).

## A block

A block is `0x2810` (10256) bytes once unpacked.

| Offset | Size | Meaning |
| --- | --- | --- |
| `0x0000` | 4 × `0x684` | The state of cars 0 .. 3 at the start of this second, `0x684` (1668) bytes each. |
| `0x1A10` | 8 × `0x78` | Eight loose parts (pieces that have come off a car), `0x78` (120) bytes each. |
| `0x1DD0` | `0x400` | The computer driver's state. |
| `0x21D0` | 100 × `0x10` | The inputs: one entry of 16 bytes for each of the 100 steps. |

### A car's state

The `0x684` bytes are the first part of the game's record of a car: everything the physics
needs to carry on from this moment. There are about 170 fields; the full list, with the offset
of each, is in `src/drive/replay_state.rs` (`car_fields`), and their meanings in
`src/physics/car_store.rs`. The ones a tool is most likely to want:

| Offset | Type | Meaning |
| --- | --- | --- |
| `0x000` | 8 bytes | The block's camera bytes (car 0's record only; see below). |
| `0x008` | u32 | The car's step clock: steps since the stage was loaded. In car 0 it is 100 × the block's number in a recorded race. |
| `0x014` | u32 | Steps since the run began. |
| `0x024` | u32 | Car model. |
| `0x02C` | i32 | Tyres, 0 .. 5. |
| `0x088` | u32 | Stage time so far, in steps (hundredths of a second), counted from the start signal. |
| `0x098` | u32 | The checkpoint the car is at. |
| `0x0A8` | u32 | Not 0 once the car has finished. |
| `0x0B4` | 16 × f32 | The car's orientation, a 4 × 4 matrix. |
| `0x134` | 3 × i32 | Position x, y, z, in 1/65536ths of a unit. |
| `0x140` | 16 × u32 | Split times. |
| `0x198` | 3 × f32 | Velocity. |
| `0x1C4` | f32 | Speed (the length of the velocity). |
| `0x1D4` | i32 | Gear: −1 reverse, 0 neutral, 1 and up. |
| `0x1D8` | f32 | Engine revs. |

The camera bytes are the first 8 bytes of car 0's record. Bytes 0 and 1 choose the replay
camera for car 0 and car 1 during this second; bytes 2 .. 5 are view switches (2 and 3: whether the first and the second car's HUD shows; 4: the replay's speed, 0 normal, 1 half, 2 a quarter; 5: the layout, below). A recording
leaves them 0 (byte 5 is 2 in a two-player race, the split layout 10, 13, 14 or 15 in a local race of three or
four, and in a network race the layout of the recording machine's player: 0, 1, or 4 .. 9); the viewer's camera editing fills them in when a replay is saved.
Byte 5 is the layout: 0 the first car alone, 1 the second alone, 2 and 3 both cars (side by side, or
one above the other); in a replay with the extra tape also 4 the third car alone and 5 the fourth. In the own
format the layouts name players (see "The own format"), and 10 to 18 split the screen between players (see below).
Bytes 6 and 7 choose the camera of the third and the fourth car, as bytes 0 and 1 do for the first
two; they are 0 in every other replay. Old files read as before. The blocks hold no camera byte for the fifth to
the eighth car: the viewer's camera choice for them is kept only while the replay is open,
not in the file; until one is made they have the camera of an unedited block's byte (0), as the first four cars
start, so every car of a replay played from the list starts on the same camera.

### A loose part

| Offset | Type | Meaning |
| --- | --- | --- |
| `0x00` | u32 | Which part; 0 = this slot is empty. |
| `0x04` | 3 × i32 | Its place. |
| `0x10` | 16 × f32 | Its orientation. |
| `0x50` | 3 × f32 | Its motion. |
| `0x5C` | u32 | A height offset used when drawing. |
| `0x60` | u32 | A word copied from the car it came off. |
| `0x64` | u32 | The car's step clock when it came off. |
| `0x68` | 3 × f32, f32 | Its spin, and the spin's length. |

### The computer driver's state

`0x400` bytes that the computer-driven cars' steering works from (where it is aiming, its
wanted speed, its progress along the stage). The fields and their offsets are listed in
`src/drive/replay_state.rs` (`extra_fields`).

### The inputs

100 entries of 16 bytes, one per step. Each entry holds 8 bytes for car 0, then 8 bytes for
car 1. Only these two cars have recorded inputs: they are the players' cars. Any other cars are
computer-driven, and what their driver needs to carry on is the state described above. (A race of
more than two players adds the inputs of cars 2 and 3 after the block: see "The extra tape".)

| Offset in a car's 8 bytes | Type | Meaning |
| --- | --- | --- |
| 0 | u32 | Key and button bits. |
| 4 | u32 | The three analogue inputs packed into one number (below). |

| Bits of the packed number | Meaning |
| --- | --- |
| 0 .. 3 | not used, 0 |
| 4 .. 12 | throttle, 0 (released) .. 256 (fully pressed) |
| 13 .. 21 | brake, 0 .. 256 |
| 22 .. 31 | steering, signed, −256 .. 256 |

### The extra tape

A single rally of three or four players racing together has more human cars than the block's
inputs hold. A replay of such a race made by an earlier build has the version `0x00050401` in the
header; the game reads it and saves it again as it was, and records a new race of three or four
players in the own format only. In such a file each block is
`0x2E50` (11856) bytes once unpacked: the plain block above, then the **extra tape**, `0x640`
(1600) bytes laid out as the inputs: 100 entries of 16 bytes, 8 bytes for car 2 and then 8 bytes
for car 3, each as in the table above. A race of three players leaves car 3's bytes zero. The
index is as before; a block's size is minus its packed bytes, or, plain, `0x2E50`. The packing,
the cutting, pasting and saving of blocks are the same, as the tape lies inside the block. The
header's player count (`0x038`) is 3 or 4. The state of all four cars was already part of every
block.

Replays of one and two players, and those the original wrote, are written and read exactly as
before with the version `0x00050400`. A program that does not know the extra tape refuses a file
of the new version, since it checks the version; the viewer's saving writes the version of the
file it was opened from. A network race's replay keeps its two cars (the other machines' cars are
kept by their state alone), as before.

## How the game writes one

1. At the start of a race the header is written to `var/tmprpl` (if replays are on and the disc
   has about 30 MB free).
2. At the first step of each second the cars' state is copied into the block being built; at
   every step the two players' inputs are added to it.
3. At the last step of each second the block is packed and appended to the file, and its place
   is noted in the index (kept in memory).
4. When the race ends, the index is written after the last block and the file is closed.

Saving a replay copies `var/tmprpl` into a slot: a new header with the name typed in, each block
read, given its camera bytes and written again, then a new index. Opening a saved replay in the
viewer copies it over `var/tmprpl` first, so viewing a saved replay replaces the last race's. A replay file named on the command line
(`--replay`, [Running and options](Running-and-options)) is opened where it lies, as the
shipped ones are.

Code: `src/race/replay.rs` (open, write, close), `src/drive/replay_state.rs` (what goes into a
block), `src/race/open_viewed_replay.rs` and `src/race/save_viewed_replay.rs` (the viewer's
side; `src/race/viewer_tip.rs` and `rc2k_core/src/race/viewer_tip.rs` the names it shows for the highlighted button), `rc2k_core/src/drive/replay_frames.rs` and `rc2k_core/src/race/replay.rs` (the format's
sizes and rules, with tests).

### Unfinished recordings

The index is only written when a race ends. If the program is stopped in the middle of a race,
`var/tmprpl` is left as a header followed by blocks, with no index, and the game will not open
it. Its blocks can still be read: they start at `0x430` plus the extension's length (the u32 at
`0x1B0`) and each packed block ends at its end
byte, rounded up to a multiple of 4.

## The own format

Races of more than two players, races with computer cars beyond the fourth car, and network races hold more
than the original's file can: its blocks keep four cars' states and the inputs of two cars (four with the extra
tape), and a network race's other machines' cars could not be recorded at all (they drifted in playback).
This project's own format (version `0x00020000`, magic `RC2R`) records **every car of the race, up to eight**.
Every race is recorded in it (`var/tmprpl`), and a replay saved from the viewer is written in it; when the
original's format can hold the race (one or two players, all on this machine, no mod kept in the file, no stage or built course of
a mod, no teleport, the original's rules) the same replay is also written in the original's format beside it, as before.
The code is `rc2k_core/src/race/replay_v2.rs` (the format, with its tests) and `src/race/replay_v2_*.rs`,
`src/drive/replay_v2_step.rs` (recording and playback).

### The file

| Part | Offset | Notes |
| --- | --- | --- |
| Header | `0` | The original's `0x430` header with its own magic `RC2R` at `0x000` and version `0x00020000` at `0x008`. Everything else is as described above (name, settings, sealed part, physics switches). The dword at `0x1B0` (zero in the original) is the length of the extension. |
| Extension | `0x430` | `EXT_LEN` bytes of sections (below). |
| Blocks | after the extension | One second each, packed as the original's are. Each block is the original's block with the extra tape (`0x2E50` bytes), then the **tail** (`0xCAA4` bytes): `0xF8F4` in all. |
| Index | the file's last `0xA8D0` (43216) bytes, or longer for a replay of more than 5400 blocks (see "A replay of any length") | The original's index with room for 5400 blocks (90 minutes): `RCIB`, the sealed time, the block count, the steps, then 5400 (offset, size) pairs, the unused ones zero. |

Because the blocks and the index are the original's in kind (the index only longer), the viewer's cutting, pasting, camera editing and
saving work on a replay of either format.

**The extension** is a list of sections, each `tag` (4 letters), `length` (u32, the section's bytes without
padding) and the bytes, padded to a dword. A reader skips a section it does not know, so later versions can add
sections. The sections of this version:

| Tag | Bytes | Meaning |
| --- | --- | --- |
| `CARS` | `4 + 0x30` a car | A u32 count (up to 8), then for each car: u32 car model, u32 flags, `0x20` bytes of the driver's name (zero padded), then `0x10` reserved zero bytes. The flags: 1 a human player's car, 2 a computer car, 4 driven on the machine that recorded (its inputs and its driver's state are in the file), 8 not driven there: its motion is recorded at each step, 16 the car of the machine that recorded. |
| `BLKS` | 24 | u32s: the block's size when unpacked, the cars whose state the original's part of a block holds (4), the steps in a block (100), a mask of the cars recorded by their motion, the room the motion has in a block (`42000`), the blocks the usual index holds (5400; a longer replay's index is as the next paragraphs say). A reader checks them and refuses a file made for another layout. |
| `NEXT` | text | A note for readers: what the sound and the split-screen layout use (see "Sound and the split screen"). |
| `MODS` | `4 + 0x38` a mod | Only in a race made with [mods](Mods): a u32 count (up to 64), then for each mod the race needed (in a file without `MNED`, each mod in force), in their order: `0x20` bytes of the mod's id (zero padded), u32 major, minor and patch of its version, u64 fingerprint of its behaviour files, u32 set of the areas it has files in (bit 0 course files, 1 car models, 2 scenery models, 3 menu models, 4 unused files, 5 pictures, 6 sounds, 7 tunes, 8 films, 9 maps, 10 language files, 11 data files, 12 programs that build courses, 13 interface programs, 14 added pictures). After the records, only when a mod has settings that change play: UTF-8 text, a line `<mod id> <setting id>=<value>\n` for each (the value as `true`, a number or a choice's id; at most 16 KiB), which are the values the race was made with. A damaged section makes the file unreadable. A race made with no mod has no such section and its bytes are as ever. |
| `MNED` | 0 | Only with `MODS`: present when `MODS` holds only the mods the race needed ([Mods in play](Mods-in-play#replays-and-saved-games)), whose files or settings decided it; a file without it (written before) keeps every mod that was in force, and its mods are weighed at viewing. |
| `RALY` | the text | Only in a race in a rally a [mod](Mods) adds: its content id as text, `modid:rally` (a damaged one makes the file unreadable). |
| `STGE` | the text | Only in a race on a stage a mod adds: its content id as text, `modid:stage` (a damaged one makes the file unreadable). The file has the modded version number. |
| `CARX` | 4 + 100 for each car | Only in a race with cars a mod adds: a u32 count (up to 8), then for each the car's place in the race (u32, 0 .. 7) and its content id in 96 bytes, zero padded. Another length makes the file unreadable. |
| `LGCL` | 0 | Only with `LEAG`: present when the league table was compared by car class. |
| `PROG` | the record | Only in a race on a course a mod's program built ([Course builders](Program-course-builders#replays)): version `u16` (1), the mod id and the rally id (length byte, text), the module's SHA-256, the API version and host revision (`u32` each), the arguments (count `u32`, each a name and an `i64`), the stages (count `u32`, each the course number `u32`, a direction byte plus a text (length byte, text): the mod's stage name, empty for a game stage), the SHA-256 of the program's output, a damage byte (0 as the stage, 1 full, 2 a third, 3 a half), a tyres byte (0 or 1) and a text (length byte, text): the drive's document, empty for none. The file has the modded version number; a damaged record makes the file unreadable. |
| `RIVL` | 4 + 12 n | The rivals a car's time at a checkpoint is ranked against in a championship (n, at most 90): a u32 count, then for each a u32 name (numbered as in the best-times files), car and time (hundredths). Playback ranks against them; a file without the section (written before it was kept, or damaged) is ranked against the rivals the game holds when it plays. |
| `LEAG` | 680 | The league table a car's time at a checkpoint is compared against in a time trial: ten u32 names, then for each of the sixteen splits the ten drivers' times there (u32, hundredths). Playback compares against it; a file without the section is compared against the table the game holds. |
| `DIRN` | 4 | The direction the race drove its stage in, u32: 0 forward, 1 reverse (the race's own setting, before the few stages that run their course the other way turn it). Playback loads the stage that way. A file without it (written before it was kept, or damaged) takes the direction from the sealed part (above). |
| `ARCD` | 28 | Only in an arcade race: what its set-up reads besides the header, seven u32s: the game's arcade level whose tables it reads (0 .. 5), the stage of that level (from 0), how far past the stage it reads the table of the best place (a [mod](Mods)'s level of fewer than six stages), then what a mod's level sets: its rivals, the pace share of the first and of the last start place and its share of the clock (thousandths; each 0 when the level leaves it to the game's tables). Playback sets the race up with them, whatever race was run before or is in force. A file without it (written before it was kept) is played with the game's tables at the level and stage of the last race; a damaged one makes the file unreadable. |
| `TELE` | 44 a teleport | Only in a race with a car teleported by the [debug window](The-debug-window#teleport-the-car-put-on-the-line) or the computer driver's jump past a place it stalls at: for each, in order, eleven dwords: the car's step clock (always the last step of a second, `clock % 100 == 99`: a teleport waits for it, so the next block's state holds the car where it was put), the car, the kind (0 a checkpoint, 1 a place), then a checkpoint and seven zeros, or the place's x, y, z (metres) and heading (degrees) as four f64s. Playback puts the car there on the same step, before its controls are read, so the frames match the recording. The recording's `var/tmprpl` gets the section when the race ends (its blocks move after it). A replay with the section is not also saved in the original's format. A file without it (written before teleports waited) plays as it did: the car jumps at the next block; a damaged one makes the file unreadable, and so does a teleport the race cannot have had (the log says which): a car past the race's, another step than a second's last or one past the most blocks a replay holds, a checkpoint past the most a stage has (24576), or a place that is no number or past the 32 km each way the course's numbers hold. A checkpoint the stage does not have as it is now is left out with a line in the log, and the next block's state puts the car. |
| `RULE` | 12 | Only in a race played by rules the original game does not have: three u32s. How many different cars the computer drivers of an arcade race drive (3 to 5; 3 in any other race), which cars they are (0 as the original chooses them, 3 any car; 0 in any other race), and ghost mode (1: the race's cars pass through each other; else 0). A section that names rules this program does not know is refused, not skipped: the race would be another one. A race played by the original's rules has no section. |
| `RUNS` | 8 a car | Only in a replay made of several ([below](#a-replay-made-of-several)): for each car two u32s, the steps its own replay lasted (from there on the car is not driven: it stands as the blocks' states have it) and the number on its doors. A section of another length makes the file unreadable. |
| `PLAY` | the record | Only in a race a mod's [program](Program-races#start-state-modifiers-and-opponents) started with something that changes how the cars drive or how the race looks: the record [below](#the-play-section). A record this game cannot read makes it refuse the file with the reason (it would otherwise play the race with other figures). |

#### The `PLAY` section

What a program changed of a race's play, so that the replay plays as the race was driven whether or not the program
is there. A race with nothing changed has no `PLAY` section at all, and its file is byte for byte what it always
was. Every number is little-endian. The record written today is version 2:

| Offset | Size | Field |
| --- | --- | --- |
| `0x00` | u32 | The record's version, 2. |
| `0x04` | u32 | `n`, the number of cars the record names (the race's players, in the order of the cars; up to 8). |
| `0x08` | 8 a car | For each car four u16 multipliers in thousandths (1000 is the car as it is): the engine's torque, the grip, the brakes' force, and the durability (the car's wear and hits count `1000 / durability`; 1 to 65535, never 0). |
| after the cars | 1 or more | The look the race ran in, by a first byte: `0` none (the stage's own; nothing follows); `1` another stage's, followed by the stage's number (u32); `2` a look file of a mod, followed by the mod's id and the file's path in the mod (each a u16 length and that many bytes of text; at most 80 and 260 bytes) and a u64 fingerprint of the file's bytes. |
| after the look | 3 | The rain or snow the race ran in: a byte `1` when it has one of its own, then its kind (`0` rain, `1` snow) and its amount (0 to 255, the same all along the stage); three zero bytes when it has none. |

The record ends there: bytes left over, a look or a fall of another kind, or a durability of 0 make the file
refused.

The look and the fall are the [conditions](Program-races#conditions-a-look-and-a-rain-or-snow) a program gave
the race. The game plays the replay in them: when the file is opened (with the replay's own mods in force) it reads the
look again, a stage's preferences as a race of it reads them or the mod's look file, and lays the look and then the
fall over the race's look as the race did. Neither changes how the cars drive (the rain or snow is drawn and heard
only), so the state the replay checker compares is the same in any look; the replay keeps them so that it looks as the
race did, and is refused, with the reason, when its look is a stage that is not there (a mod's stage is numbered among the mods in force, which are the
replay's own), a mod's file that is not there, or a file whose fingerprint (64-bit FNV-1a over the file's length, as
eight little-endian bytes, and then its bytes) is not the one recorded: "its race's look, the file programs/dusk.look
of the mod demo, has changed since the race was run".

Version 1, written before a car's durability could be changed, is still read: the same first eight bytes (with the
version 1), then 6 bytes a car (the torque, the grip and the brakes; no durability, so the car's own) and nothing
after the cars. A record of any other version is refused by its number ("... is of version 3, and this game reads
versions 1 and 2: it was made by a newer game").

A file with a `PLAY` section has the version `0x00020001` (below).

**The version** is `0x00020000`. A race made with a mod that changes how the game plays (course files, car
models, scenery models, data files, course programs, pictures a mod adds, or a setting that changes play; not
replaced pictures, sounds, tunes, films, maps or language files), or with a `STGE` or `PROG` section or a `PLAY`
section that changes play, is written with the
version `0x00020001`, so that a program that does not know mods refuses the file instead of playing it with the
wrong content; one made with mods of looks only keeps `0x00020000` and an older program plays it with the original's
looks. A replay that keeps any mod is never also written in the original's format.

A file with a `RULE` section has the version `0x00020002`, with or without mods, so that a program that does not
know the rules refuses the file instead of playing another race (cars that pass through each other would collide,
five different opponents would be three).

### A replay made of several

`--replay` given more than once makes one file of the replays (`rc2k_core::race::replays_together`,
`menu::replay_viewer::together`), written to `var/tmptogether`. Each replay is played by itself, unseen, with its own mods,
and its car is noted; the cars are never driven together. The file is an ordinary one of the own format:

- Every car is a player's, recorded by its motion (flags 1 and 8): at each step it is put where its own replay had it.
  The whole state at each second's start (damage, splits, lights, clocks) and the inputs are its own replay's too, so
  what the motion does not hold (dust, skid marks, the brake lights) follows from them as in its own replay.
- `RULE` has ghost mode, `DIRN` the way, `RUNS` each car's length and number, `MODS` every replay's mods.
- The header (stage, seed, physics switches, sealed part), the course, the look and the rivals are the first replay's; the race
  is of the kind a network race is (mode 0, one player, as many cars).
- The loose parts of all the cars share the block's eight places; past eight the ones that came off last are kept.
- The motion of eight fast cars may need more than a block's room. Then the words that say how a car moves, and if
  need be how it is turned, change only every few steps in that second; the places, the wheels' turn and the steering stay
  those of every step. The log says in how many seconds.

### Mods and the replay checker

When a replay is opened, the mods it keeps are compared to the mods installed now, by id, version and
fingerprint (`rc2k_core/src/mods/record.rs`), and it is played with exactly those (the player's others switched
out). It is refused, with the reason shown, when a mod that changes play is missing here or has other behaviour
files (another version with the same files plays the same). Differences in looks never refuse. A file without
`MNED` keeps every mod that was in force: a mod of it that is installed and whose files now decide nothing its race
named (`rc2k_core/src/mods/race_uses.rs`) is passed over, and one that is missing makes the viewer ask whether to
watch it anyway. In the viewer, the **mods** button at
the right of the render button (the down arrow reaches the row, the right arrow goes to it, Enter opens it) opens a
window: "Unmodified" for a replay made with no mod, else each mod with its version, whether it changes looks only
or play (and in which areas) and whether this install has the same, and what is missing or different.

**A block** is, in order: the original's block with the extra tape (cars 0 .. 3: state at the second's start,
the loose parts, the computer driver's state, the inputs of cars 0 .. 3 for the hundred steps); then the tail:

| Offset in the tail | Size | Meaning |
| --- | --- | --- |
| `0x0000` | 4 x `0x684` | The state of cars 4 .. 7 at the second's start, as a car's state in the original's block. |
| `0x1A10` | 100 x 4 x 8 | The inputs of cars 4 .. 7, as the original's tape (8 bytes a car and step). |
| `0x2690` | 4 + up to `42000` | The **motion** of the cars recorded by it: a u32 length, then a count byte (the steps that follow, up to 100) and for each step, each car of the `BLKS` mask in order (car number ascending), 40 numbers each. Each number is a difference (modulo 2^32), coded by its kind (the table under this one), as a zigzag varint (7 bits at a time, low bits first, a set top bit meaning more). The 40 numbers, as the dwords of the car's state in the block (offset / 4): `0x134` (position, 3), `0xB4` (orientation, 16), `0x198` (velocity, 3), `0x1A4` (velocity along the car, 3), `0x1C4` (speed), `0x1D4` (gear), `0x1D8` (engine revs), `0x1E4` (the revs the sound follows), `0x1F8` (the driven wheels' turn, 2), `0x288` (slip and the sound's levels, 4), `0x64C` (steering angle, and as drawn), `0x184` (spin, 3). A second that needs more than the room is cut after the last step that fits; the car then stays where the last step put it until the next second's state. The rest of the tail is zero. |

How a number of the motion is coded:

| Kind | The numbers | The difference is |
| --- | --- | --- |
| A float | orientation (16), velocity (3), velocity along the car (3), speed, engine revs, slip and the sound's levels (4), spin (3) | of the float's bits cut to their top 22, rounded (`c = (bits + 512) >> 10`), to the `c` of the step before. Reading gives `c << 10`: the low 10 bits come back 0. |
| A steady whole number | position (3), the driven wheels' turn (2) | to a straight-line guess from the two steps before: `2 x last - before`. |
| A stepping whole number | gear, the revs the sound follows, steering angle and as drawn | to the step before. |

Before the first step, "last" and "before" are both the car's state at the block's start.

**Which cars are recorded how.** A local player's car is replayed by the physics from its state at the start of each second and
its recorded inputs. A computer car on the recording machine (single player, arcade) has its state at the start of each
second recorded, for all eight cars, and the computer driver drives it between; its driver's outputs are not recorded, since the
physics' own noise makes a replay drift in the same way for a car with recorded inputs and one without, and each second's state corrects it. A car driven elsewhere (a network race's other players and the
computer's cars, which each machine saw glided to the host's places) has its motion recorded at each step
as that machine showed it, and the viewer puts that motion into the car after each step: it is where the
recording showed it, with no drift. The head byte `5` of a block (see "A block" above) names a layout by
**player**, never by car: 0 and 1 the first and the second player alone, 2 and 3 the two together (a replay of two
players only), 4 and up the third player and on (4 the third, 5 the fourth, ... 9 the eighth). The `CARS` flags say which cars are players.

**Size.** A one-player race is about 130 KB a minute (the keyframe and the inputs). For eight cars with one
driven on the recording machine, seven are recorded by their motion: about 1.5 to 2 MB a minute at the most (the
room of `42000` bytes a second bounds it at 2.5 MB a minute). A race of eight cars on one machine records
their states once a second, about 0.5 MB a minute. The index holds 5400 blocks (90 minutes), three times the original's, so a long stage is not cut short. The original's twin of a replay longer than 1800 blocks is written cut at its first 1800 blocks (30 minutes), as the original's recording would have ended; the own-format file keeps it whole.

**A replay of any length.** A replay of 5400 blocks or fewer has the usual index above, byte for byte as before. A longer one (the connected rally's race takes about 96 minutes, a 3 hour race 10800 blocks) has an index of exactly its blocks: `RCIB`, the sealed time, the block count, the steps, the (offset, size) pairs of every block, and then the **trailer**, eight bytes: the block count again (a u32) and the text `RCLN`. A reader looks at the file's last four bytes: `RCLN` says the index begins `16 + 8 x blocks + 8` bytes before the end; anything else is the usual index. The extension is the same (`BLKS` still says 5400, the usual index's room), so a program that does not know the long index reads the end of such a file as a usual index, finds no `RCIB` there and calls the file damaged; it plays nothing wrong. The file's offsets and its size stay below 2 GiB (the places are signed 32 bits): a recording that would pass it is closed there, which is about 190 hours of one car and 14 hours of eight cars at the most. The viewer's tables (the places, the cameras of each block, the undo and the clipboard) are as long as the replay needs, 8 bytes a block each: a 3 hour replay holds about half a megabyte of them (the index's and the five tables') in memory beside the block being played; the blocks themselves stay in the file and are read one at a time. A block of one car takes about 3 KB in the file (the connected rally's 97 minute race, 5855 blocks, took 18 MB), so 3 hours take about 34 MB on disk.

**Reading.** The viewer reads both formats: the version at `0x008` tells which (`0x50400` and `0x50401` the
original's; `0x00020000`, `0x00020001` and `0x00020002` this one). The replays list marks a slot "old" (after its name) when it has only the original's
file (a replay copied in by hand), and shows an own-format slot's name alone; a slot with both loads the own-format
file. A replay of the original's format that is viewed and saved is saved as it was (in the original's format
alone).

**Cars and lights in the viewer.** The header names four cars' models; the viewer takes every car's model from the `CARS` section (up to eight), so cars 4 and on are built, textured and drawn as in the race. A replay of a network race is watched as a race of all its players: in one view as split between players (a pair or a group), every player's car of the race lights the road and objects in every view, the cars not shown in a view too, as the players' cars of a split-screen race do where the cars share the road (a network race, the arcade race); in the other run kinds each view has its own car's light alone. The computer's cars light nothing, unless the headlights option is "all cars". Replays of local races keep the race's rule. The viewer draws with the player's graphics options (lens flare, reflections, car shadows, see-through windows, the headlights option), as a race does.

### Sound and the split screen

A replay of the own format that the original's format could not hold, with more than two cars (three or four
players, or cars of other machines), is heard with **every car**: each has a sound object of its own, with its
model's engine, throttle and speed sounds in a voice of its own (the sample records for cars 2 to 7 are copies of
the model's, one block of copies for each pair of cars), its tyres, gear changes and knocks. Each car's gear,
engine revs and speeds come from its recorded state (the motion above for the cars recorded by it; the others
derive them from their physics as it plays). Watched in one view, the sounds are placed from the followed car, so
the cars far from it are quiet; in the split screen each car is heard from its own camera, as in the race. A replay
of one or two cars, or of the original's format, sounds as it always did.

The head byte `5` of a block also has the layouts **10** to **18**, which split the screen between players,
each in a part of the screen with its own HUD. A group of three or four players has a layout for each way a
split-screen race of as many players can be arranged, in the order the race's split key goes through them, the
default first:

| Layout | Shows | Three players | Four players |
| --- | --- | --- | --- |
| 10, 13, 14, 15 | the first group, up to four players from the first | one across the top and two below, rows, columns, quarters (the fourth quarter the course's map) | quarters, rows, columns (15 none) |
| 11, 16, 17, 18 | the players after the first four, when they are three or four | as the first group | as the first group (18 none) |
| 11, 12 | the fifth and sixth player as a pair, when they are two (as the first two are by 2 and 3) | 11 side by side, 12 one above the other | |

A replay of three or four players (a local split-screen race, or any three or four players) has the first group for
all of them; five players have it for the first four (the fifth has no one to share a screen with); six also 11
and 12; seven and eight also the second group. 10 and 11 are the numbers written before a group kept its
arrangement: a block of an older file with 10 or 11 shows its group in the default arrangement (the arrangement chosen for races at the time it is watched). A local split-screen race records the first group in the
arrangement the screen is split in as each block is raced. The viewer's car item offers the layouts after the single
players, each group's arrangements one after the other, its picture showing the split: a pair's the panel's pair
picture of the split (5 and 6 drawn over its 1 and 2), a group's the box divided as the screen is in the layout's
arrangement, each part numbered with its player. Everything in the picture follows the layout's arrangement (the
parts, their HUD, the overview map of three players in quarters, the part notices), never the split chosen for races
(`display.split_layout`), which the viewer leaves as it is. From three players
on the first players are together only as the group: the pair layouts 2 and 3 are a two-player replay's alone (a
replay of the original's format keeps its own layouts, 2 and 3 included, and has no groups). A group (but not a pair)
needs the players to be the first cars of the race, as they are in the own format; a replay of three or more players
that are not shows each player alone only. Each part's HUD follows the viewer's HUD switches as the other layouts'
do (head bytes 2 and 3; the third part follows the first switch, the fourth the second, the sides their camera
buttons lie on), so a replay plays without it until switched on, and the still picture shows none. A part shows its
car's icon (the stage loads the half-size icons of all the cars and the further parts' map pictures when the replay
offers a group), its own map (a map picture is drawn again whenever its part shows a car whose map lies elsewhere,
not only when that car's map scrolls) and the car's place only where the race worked one out (a network race's
replay has none). The HUD of a car the replay holds no HUD pieces for (a player on another machine) is the first
player's. The camera buttons of the viewer's
panel edit the camera of the car each part shows (the first two on the panel's left and right, in a split of three or
four parts also two more, on either side of the render button); a replay of the first format or a layout of one or two
players keeps the first two cars' bytes. The cameras of the first four cars are the replay's camera bytes; the later
cars have the viewer's own camera choice, which starts on the camera of an unedited block (byte 0) as theirs do. The layout is the head byte; the rule of which players a
layout shows (`rc2k_core::race::layouts::shown`) and whose camera each button edits is one function that the car
item, the drawing, the cameras and the HUD ask.

## Compatibility

The format is the 1999 game's; this project adds the extra tape of races of more
than two players and, for every race, an own format (see "The own format"). A replay recorded by the original program
plays in this one; one recorded here of one or two players has the same bytes, so the original
should play it too. There are five version numbers: `0x00050400` (the original's layout), `0x00050401` (the same with the extra
tape: for races of three or four players, still read), and the own format's `0x00020000`, `0x00020001` (with
a mod that changes play) and `0x00020002` (with rules the original has not).

Playback only gives the recorded race if the physics behaves exactly as it did when recording.
Two things in the file serve that:

- The physics switches at `0x174`. The game has a set of tuning switches (gravity and grip
  factors, read from `var/ral.cfg`). A replay carries the values it was recorded with, and the
  viewer puts them in force while the replay plays and restores the player's own afterwards.
- The stored state at every second. If the physics drifts, the error lasts at most one second
  before the next block corrects it. This doubles as a test: during playback the program
  compares the state its physics reached with the state stored in the next block
  (`src/drive/replay_check.rs`), so every old replay is a check that the physics still matches.

## A made-up example

A short replay named "demo", saved on 3 May 2027 at 14:07: one player in car model 5 on stage
12, 2 seconds long.

Header (the fields that are not zero):

| Offset | Bytes | Meaning |
| --- | --- | --- |
| `0x000` | `52 45 50 4C` | `REPL` |
| `0x008` | `00 04 05 00` | version `0x00050400` |
| `0x00C` | `87 1B B5 7E` | `0x7EB51B87`: year 2027, month 5, day 3, hour 14, minute 7 |
| `0x010` | `64 65 6D 6F 00 ...` | `demo` |
| `0x030` | `0C 00 00 00` | stage 12 |
| `0x038` | `01 00 00 00` | 1 player |
| `0x03C` | `01 00 00 00` | 1 car |
| `0x040` | `05 00 00 00` | car model 5 |
| `0x050` | `01 00 00 00` | one-player race |
| `0x070` | 256 bytes | the sealed part |
| `0x170` | `06 00 00 00` | physics switches follow |

Then two packed blocks, say of `0x5A4` and `0x618` bytes, and the index. The file is
`0x430` + `0x5A4` + `0x618` + `0x3850` = `0x483C` bytes long, and the index begins at `0xFEC`:

| Offset in index | Bytes | Meaning |
| --- | --- | --- |
| `0x00` | `52 43 49 42` | `RCIB` |
| `0x08` | `02 00 00 00` | 2 blocks |
| `0x0C` | `C8 00 00 00` | 200 steps |
| `0x10` | `30 04 00 00` `5C FA FF FF` | block 0 at `0x430`, size −`0x5A4` (packed) |
| `0x18` | `D4 09 00 00` `E8 F9 FF FF` | block 1 at `0x9D4`, size −`0x618` (packed) |
| `0x20` .. | zeros | no more blocks |

And a piece of packed data, to show the coding:

```
7F 00  1F 00  FD 12 34 56  02 AA  00  00
```

- `7F 00`: 128 zero bytes;
- `1F 00`: 32 more zero bytes;
- `FD 12 34 56`: 256 − `0xFD` = 3 bytes as they are: `12 34 56`;
- `02 AA`: `AA` three times;
- `00`: the end, followed here by one byte of padding (11 bytes rounded up to 12).

That is 12 bytes in the file for 166 bytes of block. (A real block always unpacks to exactly
`0x2810` bytes.)
