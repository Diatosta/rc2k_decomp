# Network messages

*Category: [Data formats](Data-formats)*

A network game of Rally Championship 2000 was built on Microsoft's DirectPlay. This project
replaces DirectPlay with a small protocol of its own, so a game here is played between copies
of this program and not with the 1999 one. The game's own messages, the bytes the cars send
each other, are the original's and travel inside it unchanged.

There are two layers: the **session** layer (finding a game, joining, players and
groups, delivering messages) and the **game** layer (what the lobby and the race say).

Numbers are little-endian. "Step" is one step of the simulation, a hundredth of a second (see
the [Glossary](Glossary)).

## Overview

- One machine **hosts** a session. Every other machine holds one TCP connection to the host.
  Machines never talk to each other directly: the host passes messages on.
- A session is found with a UDP probe sent to the same port number.
- The default port is `0xBA08` (47624). The options can name another.
- The host owns the session's state: its description, the list of players, the list of
  groups. Other machines ask the host for changes, and the host tells every machine each
  change it makes.
- If the host's connection ends, the session is lost for everyone.

## Building blocks

These appear in several messages.

| Name | Layout |
| --- | --- |
| bytes | A u32 length, then that many bytes. |
| text | A "bytes" holding UTF-8 text. |
| GUID | 16 bytes. |
| description | The session's description: u32 flags; GUID of this session; GUID of the application (the game's fixed one); u32 most players; u32 players now; text name; four u32 of the game's own (a fixed mark: `0x17`, 1, 0, 0; bit 0 of the second says the session is this game's, and a session without it is not listed). |
| player | text name; bytes data; u32 machine number. |
| group | text name; bytes data; u32 machine number; u32 count; that many u32 player ids. |

Flags of the description that the session layer looks at: bit 0 (`0x01`) "no new players",
bit 5 (`0x20`) "joining off". The host sets both to close the session to newcomers and clears
them to open it again.

Machines are numbered by the host: the host is machine 1, each machine that joins gets the
next number. Players and groups have ids the host hands out.

Limits, there so that another machine cannot make this one hold unbounded data:

| What | Most |
| --- | --- |
| A frame | `0x2_0000` (128 KiB); its bytes are held only as they arrive |
| A game message | `0x100` (256) bytes |
| Players, groups, connections | `0x40` (64) each |
| A name | `0x100` bytes |
| A player's or group's data | `0x80` bytes |

The game itself allows eight players in a session.

## Finding a session (UDP)

The searching machine sends one datagram of 24 bytes to the port, either to the address the
player typed or, with no address, to the network's broadcast address and to its own machine:

| Offset | Size | Content |
| --- | --- | --- |
| 0 | 8 | The text `RC2KNETA`. |
| 8 | 16 | The application's GUID. |

A host with a session of that application answers the sender with:

| Size | Content |
| --- | --- |
| 8 | `RC2KNETA`. |
| 4 | u32: the TCP port to connect to. |
| varies | The session's description. |

With no address typed the searcher also sends it to every session heard by Bonjour (mDNS): a host
announces a `_rc2k._udp` service at the probe's port while it answers probes (the device's name on
iOS, `Rally Championship <8 hex digits>` elsewhere; no text record), and the searcher probes the
IPv4 addresses and port each service resolves to. The answer is the same.

The searcher keeps each answer for 4 seconds and probes again each time the game asks for
the list, so the sessions screen fills in over a moment and a session that has gone drops
out.

## The connection (TCP)

Everything on the TCP connection is a **frame**: a u32 length, then that many bytes. The
first byte of a frame says what it is.

| First byte | Name | Direction | Rest of the frame |
| --- | --- | --- | --- |
| `01` | join | machine → host | `RC2KNETA`. Must be the first frame. The last character of the text is the protocol's version (`A`, after `9`); a join that starts `RC2KNET` with another version is answered with a refuse (reason `0x887700E0`, not a DirectPlay number) and a host that ends the connection on the join is taken for an older version. |
| `02` | welcome | host → machine | u32 your machine number; description; u32 count and that many (u32 id, player); u32 count and that many (u32 id, group). |
| `03` | refuse | host → machine | u32 reason (a DirectPlay error number). Sent in place of the welcome when joining is off. |
| `04` | request | machine → host | u32 request number; one operation (below). |
| `05` | reply | host → machine | u32 request number; u32 result (0 = done, else a DirectPlay error number); u32 the new id, for a request that made a player or group. |
| `06` | change | host → every machine | One change (below). |
| `07` | send | machine → host | u32 from (the sender's player id); u32 to; bytes: a game message. |
| `08` | deliver | host → machine | u32 from; u32 to (the player it is for); bytes: the game message. |
| `09` | bye | host → every machine | Nothing. The host is closing the session. |
| `0B` | challenge | host → machine | Only in a locked session (its description has the flag `0x400`), in answer to the join: 16 bytes of the host's salt, 16 bytes of a fresh challenge. |
| `0C` | proof | machine → host | 32 bytes: the answer to the challenge (below). |
| `0D` | ping | host → machine | u32 the host's clock in ms. Sent to each machine every second. |
| `0E` | pong | machine → host | u32 the same stamp, given back. |
| `0F` | pings | host → every machine | u32 count, then that many (u32 machine number, u32 round trip in ms): the host's moving average for each machine. |
| `10` to `13` | mods | both | The host's play set of mods and the sending of the ones a machine lacks: [Network internals](Network-internals). |
| `14` | stage | host → machine | u32 length and the text of the stage of a mod the session races on (`modid:name`), empty when the stage is one of the game's (then it is the number in the host's record); then u32 length and the order of a course a mod's program builds, empty for none (at most 32 KB; below). Sent right after the host's mods when a machine joins, and again each time the host's choice changes, so that every machine races the course the host chose. |
| `0A` | kicked | host → machine | Nothing. The host has put this machine out; the host ends its connection after it, and the machine's players go as when a machine leaves. |

A **locked session** is joined in two more steps. After the join the host sends a challenge; the
joiner works out `key` from the salt and its password (SHA-256 of the salt and the password,
then 4095 more rounds of SHA-256 of the result and the salt) and answers with `proof` =
SHA-256(challenge, key). The host keeps only the salt and the key, never the password, checks
the proof in a time that does not depend on where it differs, and a new challenge each join
makes a recorded proof useless. A wrong or missing password is answered, after a second, with
a refuse (reason `0x887700E1`, not a DirectPlay number). The password is never sent.

"To" in a send frame is a player's id, a group's id (every member gets it), or 0 for everyone.
The sender never gets its own message back. The host checks that "from" is a player of the
machine that sent the frame, and drops messages longer than `0x100` bytes.

### Operations a machine asks for

| Code | Operation | Fields |
| --- | --- | --- |
| `00` | Make a player | text name; bytes data. |
| `01` | Make a group | text name; bytes data. |
| `02` | Add a player to a group | u32 group; u32 player. |
| `03` | Take a player out of a group | u32 group; u32 player. |
| `04` | Remove a player | u32 player. |
| `05` | Set a player's data | u32 player; bytes data. |
| `06` | Set the session's description | description. Only the host's own machine may. |

A machine may only remove or change its own players.

### Changes the host announces

| Code | Change | Fields |
| --- | --- | --- |
| `00` | Player added | u32 id; player. |
| `01` | Player removed | u32 id. |
| `02` | Group added | u32 id; group. |
| `04` | Player joined a group | u32 group; u32 player. |
| `05` | Player left a group | u32 group; u32 player. |
| `06` | Player's data set | u32 player; bytes data. |
| `07` | Description changed | description. |

(There is no code `03`.) When a machine's connection ends, the host removes that machine's
players and announces it.

Each machine applies every change to its own copy of the session. For a change that another
machine caused, the game is also handed a "system message" laid out as DirectPlay's were
(player made or gone, added to or removed from a group, data set), because the game's lobby
code still reads those.

## The game's messages

These are the bytes carried in send and deliver frames, and the data attached to players.

### A player's data: 20 bytes

Each machine keeps its player's state in the session as the player's data, and sets it again
whenever it changes. Everyone therefore sees everyone's choice of car, readiness and results
without separate messages.

| Offset | Size | Meaning |
| --- | --- | --- |
| 0 | 1 | State bits: `0x01` ready, `0x02` in the race and waiting for the others, `0x04` race done, `0x10` this player is the host, `0x80` not counted when the game asks "is everyone ...". |
| 1 | 1 | In the host's record: its settings of the computer drivers' cars. Bits 0 and 1: how many different cars they drive, less 3 (0 to 2). Bits 2 and 3: which cars (0 as the original chooses them, 3 any car; 1 and 2 are kept for choices to come). 0 is the original's. A byte that names no settings (a count of 6, another choice, a higher bit set) is read as 0. The original's record had the car here, in a byte. |
| 2 | 1 | The car's colours. |
| 3 | 1 | Nationality. |
| 4 | 1 | Stage. |
| 5 | 1 | Bit 0: the stage's direction. Bits 1 to 3, in the host's record: the number of computer drivers the host asks for (0 = none; see `0x62`). Bit 4, in the host's record: ghost mode (the race's cars pass through each other). The bots always start spread on the course like the arcade's opponents. Programs before `RC2KNETA` read bit 4 as the way the bots start; the mark keeps them out. |
| 6 | 1 | Race number. |
| 7 | 1 | A random byte. |
| 8 | 4 | u32: this player's time in the race. |
| `0x0C` | 4 | u32: this player's running total. |
| `0x10` | 4 | u32: the car, its number among the cars in force (the game's 34, then those the mods add: more than a byte holds). A record naming a car past those in force is read as car 0. |

### Messages by first byte

| First byte | Message | Rest |
| --- | --- | --- |
| `0x22` (`"`) | A chat line, joiner to host only. The host takes it, adds it to its chat and orders it (see `0x23`); other machines drop it. | The text, with no ending zero. |
| `0x23` | A chat line in the host's order, host to every other machine (the line's author too). The receiver finds the author by id and shows the line when it comes; so every machine shows the lines in the order the host took them, and a joiner's own line shows when it comes back. | The host's number for the line (4 bytes), the author's player id (4 bytes), the text with no ending zero. |
| `0x40` | The host asks: is everyone ready to race? | One byte: the round number. |
| `0x60` | A machine's stage load's progress. | One byte: the percentage (0 to 100). |
| `0x61` | How far through the stage a machine's race is: its car's checkpoint over the stage's checkpoints. Sent when the figure changes and again every 128th step of the car; a copy that does not know the byte drops the message. | One byte: the percentage (0 to 100). |
| `0x62` | A computer driver's race message, from the bots' authority to every other machine (the host while its car races, then the lowest-numbered player not done): its copy of the bot's car (see below). | The car's number (1 byte), then a race message's bytes: its sequence byte (top bit set, counted by the sender for all bots together) and the tag and values. Only `PGSM` and `XGSM` are sent this way; a machine takes it only from the authority (for 1 s after a change also from the one before) and only for a car that is a bot's in this race. |
| `0x63` | The course a machine built for a race on a course a mod's program builds, to every other machine, once its load is done. A copy that does not know the byte drops the message. | The course's SHA-256 (32 bytes); all zeros when the machine could not build the host's course. |
| `0x64` | The host calls the race off before it starts: a machine built another course (or none). Host only; every machine goes back to the lobby and shows the reason. | The reason: one byte, `1` the host could not build, `2` a player could not, `3` a player built another course; for `2` and `3` a byte of the name's length and the name (UTF-8, at most 64 bytes); for `3` the player's course hash and the host's (32 bytes each); `4` the course reaches past what the race messages carry. Each machine words it in its own language. |
| `0x41` | Answer to `0x40`. | One byte: the same round number. |
| `0x50` | The host asks, once every machine has loaded the race: start now? | One byte: the round number. |
| `0x51` | Answer to `0x50`. | One byte: the round number. |
| `0x80` .. `0xFF` | A race message. | Below. |

The round number lets late answers from an earlier race be told from this one's: calls and
answers with another round's number are ignored. Only machines that are not the host answer,
and only the host counts the answers.

### Race messages

During a race each machine sends what its own car is doing. A race message is:

| Offset | Size | Content |
| --- | --- | --- |
| 0 | 1 | A sequence byte: one more than this machine's last, always with the top bit set. After `0xFF` comes `0x80`. |
| 1 | 4 | A tag: four characters. |
| 5 | 4 × n | n values of 32 bits. |

The receiver keeps up to `0x40` (64) messages from each player in sequence order and hands
them to the simulation at its next step.

There are four kinds:

| Tag (as bytes) | Values | Sent when the car's step count ... | That is |
| --- | --- | --- | --- |
| `JGSM` | 4 | is a multiple of 4 | 25 times a second |
| `PGSM` | 40 | ends in the bits `00010` (step mod 32 = 2) | about 3 times a second |
| `XGSM` | 9 | step mod 256 = 1 | every 2.56 seconds |
| `DGSM` | 53 | step mod 128 = 18 | every 1.28 seconds |

**`JGSM`: the inputs.** Four values: throttle, keys and buttons, steering, brake, as the
car's input code holds them. Between position messages the receiving machine drives the
remote car with these through its own physics.

**`PGSM`: where the car is.** Forty values:

| Values | Content | Type |
| --- | --- | --- |
| 0 .. 2 | Position x, y, z, in 1/65536ths of a metre. | i32 |
| 3 .. 14 | Orientation: the first twelve numbers of the car's matrix. | f32 |
| 15 .. 17 | Velocity. | f32 |
| 18 .. 20 | Velocity in the car's own axes. | f32 |
| 21 .. 23 | Spin. | f32 |
| 24, 25 | The checkpoint the car is at, and the one a reset would return it to. | u32 |
| 26 | Gear: −1 reverse, 0 neutral, 1 .. 7. | i32 |
| 27 | Engine speed. | f32 |
| 28, 29 | Speed of the driven wheels. | f32 |
| 30 .. 33 | How far each wheel's spring is pressed. | f32 |
| 34 .. 38 | Throttle, brake, handbrake, steering, and the steering before smoothing. | i32 |
| 39 | A word of the car's own state. | u32 |

**Computer drivers.** With bots on (the host's button in the lobby), the race has the players' cars and then the bots' cars after them, up to eight in all. Every machine drives a bot's car with the game's computer driver, from the same start, so no inputs are sent for it; the bots' authority (the host, until its car is out of the race) sends the `PGSM` and `XGSM` of each bot car as `0x62` messages, and the others glide the car to the position as they do a player's. A bot's car does not wear, so it has no `DGSM`.

**`XGSM`: the rest.** Nine values: eight impact figures, one for each of the car's eight
corner regions (f32, 0 to about 1), and whether the lights are on.

**`DGSM`: wear and damage.** Fifty-three values. This one is the project's own, not the original's; a
program that does not know the tag drops the message and goes on as before.

| Values | Content | Type |
| --- | --- | --- |
| 0 .. 5 | What comes and goes: brake fade, the two dampers' and the two brakes' heat, the engine's heat. | f32, 0 to 100 |
| 6 .. 11 | Wear of the engine, exhaust, turbo, cooling, clutch, differential. | f32, 0 to 100 |
| 12 .. 20 | The gears (reverse, neutral, 1 to 7). | f32, 0 to 100 |
| 21 .. 26 | Hits at each wheel, hits on the body, the electrics. | f32, 0 to 100 |
| 27 .. 33 | The six lights, the steering. | f32, 0 to 100 |
| 34 .. 43 | The four wheels' suspension, the front and rear brakes, the four tyres (256 for one just lost). | f32, 0 to 256 |
| 44 .. 51 | The eight impact figures of `XGSM`, so that dents and parts agree. | f32, 0 to about 1 |
| 52 | The parts still on the car, a bit for each. | u32 |

The gauges the game works out from these (the gearbox's, the body's, the lights' as a whole) are not sent:
every machine works them out again at each step.

### What a receiver does with them

A race message is only used if every value in it is something a car could hold: the gear in
range, the floats finite and not huge, the pedals within bounds, a gauge from 0 to 256. A message that fails is
dropped whole. Unknown tags and messages that are too short are dropped too.

When a position arrives the receiver carries it forward by the message's age, then compares it
with where its own copy of that car is:

- 10 metres or more away, after the car's first 1000 steps: the car is put there at once;
- otherwise: a spring corrects the place and the orientation a little each step.

The speeds (carried forward too), the gear, the wear and damage and the other values are taken over directly. See
[Network internals](Network-internals#how-the-other-cars-move).

## A made-up example

A machine joins a session called "Friday" that has one player, the host's.

Machine → host, the join frame (length 9):

```
09 00 00 00  01  52 43 32 4B 4E 45 54 41
```

Host → machine, the welcome (shown in parts):

```
02                          welcome
02 00 00 00                 you are machine 2
00 00 00 00                 flags
<16 bytes> <16 bytes>       session GUID, application GUID
08 00 00 00  01 00 00 00    at most 8 players, 1 now
06 00 00 00  46 72 69 64 61 79          name "Friday"
17 00 00 00  01 00 00 00  00 00 00 00  00 00 00 00    the game's four values
01 00 00 00                 one player:
  01 00 00 00                 id 1
  04 00 00 00  41 6E 6E 61    name "Anna"
  14 00 00 00  <20 bytes>     its data: the 20-byte record
  01 00 00 00                 on machine 1
00 00 00 00                 no groups
```

Later, in a race, the joined machine's player (id 2) sends its inputs to everyone:

```
22 00 00 00                 frame length 34
07                          send
02 00 00 00                 from player 2
00 00 00 00                 to everyone
15 00 00 00                 21 bytes of message:
  93                          sequence
  4A 47 53 4D                 "JGSM"
  00 01 00 00  00 00 00 00  E0 FF FF FF  00 00 00 00      four input values
```

## Things to know

- Nothing is encrypted or signed, and a session's password only decides who may join: what is
  sent afterwards is not hidden. A session without a password lets anyone who can reach the
  host's port join. The protocol is meant for a home network or a trusted link.
- The host does not pass to another machine when it leaves.
- The host's port must be reachable over both TCP and UDP for others to find and join it.

## Code

`src/net/dp_session/` (the session layer: `host.rs`, `peer.rs`, `discovery.rs`,
`tests.rs`; the frames and changes are `rc2k_core/src/net/protocol.rs`), `src/net/transport.rs` (the typed
interface the game's code calls), `rc2k_core/src/net/message.rs` and `messages.rs` (the
game's messages by first byte), `rc2k_core/src/net/race.rs` (race message kinds, timing,
arrival), `src/net/send_inputs.rs` (which of the car's values each kind carries),
`rc2k_core/src/net/record.rs` (the player's 20 bytes), `rc2k_core/src/net/inbox.rs`,
`src/net/frozen_formats.rs` (tests that pin these bytes).

### The order of a course a program builds

The second field of the `14` frame (`rc2k_core::net::course::Order`), all numbers little-endian:

| Bytes | What |
| --- | --- |
| 1 | The order's version (1); an order of another is not read. |
| 4 | Which stage of the rally (from 0) the course is. |
| 8 | The building mod's fingerprint as it is in force on the host: its files that change play and the values of its settings that do. |
| 4 | The length of the record that follows. |
| ... | The program's record, as a replay's `PROG` section holds it ([Replay files](Replay-files)): the mod, the rally, the program's SHA-256, its API, the game's host revision, the arguments, the stages with their ways, the document, the course's hash (zeros: not known before the host builds) and the rules of play. |

Every machine puts the order in force at the race's set-up (refusing, with its reason in the log, when its mod's
fingerprint or its program is not the host's: it then tells zeros as its course), builds the course as a single race
does, and sends `0x63`. The host starts the race (its `0x50` call) only when every player's hash is its own; a
difference, or zeros, or a course whose farthest point is past the race messages' reach (a coordinate of more than
`0x7800_0000`, 30720 m), makes it send `0x64` and leave the wait, and every machine is back in the lobby.
