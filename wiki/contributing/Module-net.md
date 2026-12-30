# Module: net

*Category: [Module reference](Modules)*

Network play. It has two halves. The game's half is as in the original: the messages a race
sends each step, and how a remote player's car is moved. Underneath, where the original used
DirectPlay, is this project's own session layer (`dp_session/`) over TCP or Steam's relay (`steam/`),
reached through one typed `Transport` (`transport.rs`), so a network game is played between copies
of this program only. The lobby screens (choosing a connection,
hosting or joining a session, chat, settings) are front-end code, in
[`menu`](Module-menu)'s `src/menu/net_screens/`; they drive this module.

## State

The owner is `Net` (`src/net/owner.rs`): the link's state, the players, each player's inbox of
received messages, the lobby screens' variables. Parts are in `src/net/store.rs`,
`src/net/tables.rs` and `src/net/types.rs`.

## Main entry points

| Item | File | What it does |
| --- | --- | --- |
| `set_up` | `src/net/set_up.rs` | Network set-up at the program's start. |
| `lobby_loop` | `src/menu/net_screens/lobby_loop.rs` | The lobby screen. |
| `player_sync` | `src/net/player_sync.rs` | The players' states and the sync between the machines, for the lobby and the race's wait. |
| `password` | `src/net/password.rs` | The host's password (typed on the settings screen, kept in `rc2k.toml`) and the joiner's answer (this join only), with `menu::net_screens::password_prompt`, the question a joiner is asked; `rc2k_core/src/net/password.rs` makes the salted key and the proofs. |
| `health` | `src/net/health.rs`, `rc2k_core/src/net/health.rs` | A network race's health: messages by kind and player, gaps, round trips (the host's pings, with the latest as well as the average), refusals, jumps and glides; the trouble they make goes to the log, rate limited; the debug window's Network tab shows them. |
| `car_names` | `src/net/car_names.rs`, `rc2k_core/src/net/car_names.rs` | The names over the other players' cars: worked out from the race's view once it is drawn, written at the frame's end. |
| `progress` | `src/net/progress.rs` | Each racing player's progress through the stage in percent: sent from the race's step, shown in the lobby's table. |
| `loading` | `src/net/loading.rs` | Each player's stage-load percentage: sent from the loading bar, listed on the loading screen. |
| `host_session`, `join_session` | files of the same names | Starting or joining a game. |
| `receive_thread` | `src/net/receive_thread.rs` | The thread that waits for messages and files them. |
| `send_message` | `src/net/send_message.rs` | Sends one message to the other players. |
| `race_step` | `src/net/race_step.rs` | Each simulation step of the own car: sends inputs, place and motion, wear and damage at their intervals. |
| `copy_received`, `apply_received` | files of the same names | Takes the received messages under the lock and applies them to the remote cars. |
| `follow_remote` | `src/net/follow_remote.rs` | A remote car's step: the correction its smoothing still owes the place and axes. |
| `smoothing` | `src/net/smoothing.rs`, `rc2k_core/src/net/smooth.rs` | The remote cars' smoothing: each position message's age, the place and heading carried forward, the spring that corrects the shown car. |
| `shut_down` | `src/net/shut_down.rs` | Ends the network at the game's end. |
| `Transport` | `src/net/transport.rs` | What the lobby and the race ask of a connection, as plain calls with typed ids and results: choose a connection, host or join a session, players and groups, `send`, `receive`, `close`. |
| `Session` | `src/net/dp_session/mod.rs` | A session: its host, players and groups. |
| `find_sessions` | `src/net/dp_session/discovery.rs` | Finds games on the local network (a probe, to a given address or by broadcast; `bonjour.rs` also finds them by mDNS where a broadcast does not reach). |
| `protocol.rs` | `rc2k_core/src/net/protocol.rs` | How this project's messages are written and read. |

## How it is laid out

Flat, one function per file, with `dp_session/` (`host.rs`, `peer.rs`, `link.rs`, `wire.rs`, `discovery.rs`) for the session layer
(its wire protocol is `rc2k_core/src/net/protocol.rs`). Groups: `send_*` (messages), `*_found.rs` (what a search reports),
`transport.rs` (the typed calls the game's code makes of the session layer), `steam/` (sessions as Steam lobbies, where the build has Steam) and `bots.rs` (the lobby's computer drivers).

## Calls and callers

It draws with [`gfx`](Module-gfx) and [`text`](Module-text) and uses [`race`](Module-race)'s
car state. [`drive`](Module-drive) calls it each step of a network race; start-up and
`threading` start it.

## Related pages

[Network internals](Network-internals), [Network play](Network-play),
[Network messages](Network-messages).
