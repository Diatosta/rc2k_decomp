# Network play

*Category: [Getting started](Getting-started)*

Several machines can race each other over a local network or the internet. The game's
network screens are the 1999 game's; what carries the messages underneath is this program's own.

## What differs from the 1999 game

- The original used DirectPlay. This program has **its own protocol** in its place, so it
  plays against other copies of this program only, not against the original `RAL.EXE`.
- Two kinds of connection are offered: TCP/IP and, when Valve's library is beside the program,
  Steam ([Playing through Steam](#playing-through-steam)). The modem, serial and IPX connections
  of 1999 are not there.
- One machine hosts and the others join it directly (over Steam, through a Steam lobby).
- The protocol is the same on every system the program runs on, so builds for different
  systems are meant to play each other. Use the same version of the program on all machines: a machine of another protocol version
  is refused (an older host does not show up in the session list, and ending the connection
  at a join is read as an older host; both end up in `rc2k.log`).
- **Mods**: the session is played with the host's mods that change play, which a machine that lacks them may take from the
  host if the player agrees ([Mods](Mods-in-play#network-games)); the lobby shows them.
- Other players' cars are shown where they are now, not where their last message left them
  (dead reckoning on the message's age, then a smooth correction): [Differences](Differences-from-the-original#network-play).
- Several of the original's network bugs are fixed, among them remote cars that jerked and
  jumped back along the road ([Fixed bugs](Fixed-bugs)).

## Before you start

- Every machine needs the program and the game's files, ideally the same build.
- The machines must reach the host on **port 47624**, both TCP and UDP. On a home
  network that usually just works; a firewall on the host may need the port opened. To host
  over the internet, forward that port (TCP and UDP) to the hosting machine.
- A different port can be set on the network settings page (the "port" row below the host's
  address: Enter, type the number, Enter), for hosting and for joining; it is kept in
  `var/rc2k.toml` (`port` in the `network` table, which can also be edited by hand); `0` means
  the default. All machines must use the same one.

## Playing through Steam

Every desktop build (Windows, Linux, macOS) can use Steam, loading Valve's library, `libsteam_api.so`,
`steam_api64.dll` / `steam_api.dll` or `libsteam_api.dylib`, while it runs: from the program's folder, or from
the system's library path (a release made with `RC2K_STEAM=1 ./build.sh <target>` carries it). With the library
there, the program lists **Steam** as a second connection, after TCP/IP, when the Steam client is running and
you are signed in. It is not there on the handheld, and without the library or without Steam running
only TCP/IP is listed: a line under the list of connections says why ("Steam is not running", the
library's file missing beside the game, or the library's own reason), and the program's log says
it too (`net: steam: not available: ...`). The game looks for Steam each time the network pages
open, until it has started: Steam started after the game is listed the next time you choose host,
join or the connection. No port needs opening: Steam's relay carries the connection, between
Steam accounts.

What a player needs:
1. The Steam client installed, running and signed in (any account: no purchase is needed).
2. Valve's Steam library in the game program's folder, beside `rc2k` / `rc2k.exe` (the installer copies it into the
   installed folder with the program when the copy you start has it). A release that
   offers Steam carries it; otherwise download the one file for your system (no sign-in needed) and
   put it there:

   | System | File to download |
   | --- | --- |
   | Linux | [libsteam_api.so](https://raw.githubusercontent.com/Noxime/steamworks-rs/v0.13.0/steamworks-sys/lib/steam/redistributable_bin/linux64/libsteam_api.so) |
   | Windows (64-bit, the usual build) | [steam_api64.dll](https://raw.githubusercontent.com/Noxime/steamworks-rs/v0.13.0/steamworks-sys/lib/steam/redistributable_bin/win64/steam_api64.dll) |
   | Windows (32-bit build) | [steam_api.dll](https://raw.githubusercontent.com/Noxime/steamworks-rs/v0.13.0/steamworks-sys/lib/steam/redistributable_bin/steam_api.dll) |
   | macOS | [libsteam_api.dylib](https://raw.githubusercontent.com/Noxime/steamworks-rs/v0.13.0/steamworks-sys/lib/steam/redistributable_bin/osx/libsteam_api.dylib) |

   Use these rather than a newer copy: they are the version the game is written for (a newer one
   lacks an interface it asks for). They come from the `steamworks-rs` project's copy of the
   Steamworks SDK's `redistributable_bin`, release 0.13.0 ([the folder](https://github.com/Noxime/steamworks-rs/tree/v0.13.0/steamworks-sys/lib/steam/redistributable_bin)); the same files are
   in Valve's [Steamworks SDK](https://partner.steamgames.com/downloads/list) (free, with a Steam account).
3. Start the game, open the network page and choose **Steam** as the connection. If it is not listed, the
   line under the list of connections says why, as does the game's log (`rc2k.log`,
   `net: steam: not available: ...`); start Steam and open the list again.

- Until the game has an application number of its own it runs as Valve's test application,
  **Spacewar** (480), which every Steam account has: friends see you playing "Spacewar".
- Choose the Steam connection, then host or join as with TCP/IP. **Hosting** makes a public
  Steam lobby that carries the session's name, its limit and whether it has a password.
  **Joining** lists the lobbies of the same program version that Steam finds (strangers'
  included, as Spacewar's list is shared with other test games), friends' lobbies and a lobby you
  were invited to; choosing one joins the lobby and connects to its host. The password question and
  the lobby are as over TCP/IP.
- **Invites.** "Join game" in Steam's friends list, or accepting an invitation, takes you straight
  into that lobby from any menu: the game goes to the network flow with the Steam connection and
  joins the lobby as picking it from the list would (your name as the network page has it; the
  password question when the lobby has one, with Escape going back to the list of sessions). In a
  race, a replay, a film or the installer the invitation waits and is followed when you are next
  in the menus. An invitation accepted while you are in a network game is ignored. A game started by the
  invitation takes the lobby from the launch argument `+connect_lobby <id>`, followed once the
  menus are reached. While in a lobby the status line shown to friends says you are in a network race.
- **Large transfers** (the host's mods a joiner takes) go over Steam as over TCP/IP: Steam holds at
  most half a megabyte not yet sent on a connection, and the sender waits for room as the line
  carries it, so a slow line takes longer but is not cut. A connection that takes nothing for
  15 seconds is ended. While a machine takes the mods, the host keeps it in the session whatever
  the time (the joiner gives up after 20 minutes). What was taken is kept: joining the same host again, in
  the same lobby or a new one, asks only for mods that are new or changed.
- **Why a Steam connection ended** is in both machines' logs (`net: steam: connection N ended:
  Steam end reason R (...): text`, or `closed here: ...` on the machine that ended it), and a
  joiner that loses the host while it takes the mods is told Steam's reason in the notice.
- The Steam list and the TCP/IP list are separate: a Steam host is not found by a TCP/IP join.
- Two Steam accounts are needed to try a game: one machine cannot join its own lobby.

## Setting up a game

In the main menu choose the network game, then host or join.

**The network settings screen** comes first:

| Item | What it is |
| --- | --- |
| Connection | The kind of connection: TCP/IP, or Steam when the library is there and the Steam client is running. |
| Player's name | Your name in the lobby, over your car and in the results. A letter the other player's font lacks shows there without its mark (Ł as L). |
| Most players | The host's limit on how many may join: 8 at most. |
| Host's address | For joining: the host's address, the one the question on joining starts with. Leave it empty to look for games on the local network. |
| Port | The port, as described above. |
| Host password | For hosting only: the session needs this password to join (leave it empty for none). Shown as stars; choosing the row clears it for typing a new one (Escape keeps the old one). Kept in `var/rc2k.toml` (`[network] password`, readable text) so that it is there at the next start. |

### Hosting

The host makes the session and waits in the lobby. Its machine must stay in the game: when the host leaves, the
session ends for everybody (it is not handed to another machine).

### Joining

Over TCP/IP the game first asks for the host's address, with the one used last already there: Enter goes on, Escape
goes back. **Ctrl+V** pastes an address you copied (its first line), here and in every other field where you type. From a
pad the question opens the on-screen keyboard. Over Steam nothing is asked.

The program then lists the sessions it finds. Choose a session to join it.

- **With no address given** it asks the whole local network (and this machine itself), and also every game Bonjour
  (mDNS) has heard of on the local network. A hosted game announces itself that way. So a phone on a network that
  drops broadcasts, and an iPhone (iOS keeps apps from sending or hearing broadcasts), still finds and is found.
- **With an address** it asks that machine only.
- Full or closed sessions are not listed.
- **A session with a password** shows a lock mark before its name. Choosing it asks for the password there and then,
  typed as stars (on the on-screen keyboard from a pad; the question and the stars stand high on the screen so the
  keyboard, below them, covers neither). A wrong one asks again; Escape goes back to the list of sessions. Nothing
  about the right password is revealed to a joiner, and the joiner's answer is not kept.
- **A refusal is told.** A wrong password, a full session or a closed one is said on the joiner's screen.
- A session without a password is joined at once.

### The lobby

![The lobby with one player: the mods in force at the top (none here), the stage's name at the top left, the player's row with a car and two times, and two rows of buttons at the bottom](images/network-lobby.png)

*The buttons, left to right: "fantasma: não" (ghost: off), "bots: não" (bots: off), "definições" (settings); under them "conversação" (chat), "escolha etapa" (choose stage), "escolha carro" (choose car), "começar" (start). The picture is of the game in Portuguese; the pages look the same in every language.*

Everyone chooses a car. The host chooses the stage, and its name is shown at the top left of everybody's lobby.

- **Ready.** When every player is ready the host starts the race. Pressing **ready** again takes the ready back: the
  button reads "not ready" while you are ready, and left and right move between it and the chat. A player who takes
  the ready back before the start stops it, and a machine that is no longer ready does not answer the host's start
  call.
- **Ping.** Each joined player's ping is shown after the name: the round trip to the host in milliseconds, a moving
  average of the host's once-a-second measurement. The host's own row has none.
- **Chat.** There is a chat line under the last six chat lines. Older ones are kept but not shown, so that no line runs
  under the buttons, and a long message is cut into lines as wide as the screen. The host puts the lines in order, so
  everyone sees the same order: a line you type shows when the host sends it back. The chat starts closed each time
  the lobby is entered, also on coming back from a race (a key still held from the race's last screen does not open
  it).
- **The second row of buttons**, above the bottom row. Up and down change between the two rows, left and right move
  along one.
  - **bots** and **ghost** are the host's switches for computer drivers and for ghost mode
    ([below](#bots-computer-drivers)). The other players do not have them: they read the labels instead.
  - **settings** (always shown) opens the options of the menu after a stage (audio, display, advanced, and the
    players' details) and returns to the lobby. The cars' specifications are left out, as the lobby has its own car
    button. What the race fixes is not changed there.
- **While the stage loads**, the loading screen lists every player's progress in per cent (names in a column, the
  percentages after it) in a framed box half way down the left of its picture, clear of the car. On a screen wider
  than 4:3 the box stays inside the picture's 4:3 middle. A machine whose load is done keeps the screen up, its list
  following the others until the race starts.
- **Putting a player out.** The host types `/kick <name>` in the chat line (the first other player of that name, case
  ignored). The line is not sent to the others; the host sees an answer line in its chat. The player is told and
  leaves the lobby as if the host had gone, and may join again.

### Bots (computer drivers)

The host's second row has a button that reads "bots: off", "bots: 1" .. "bots: 7", between "ghost" and "settings".

- The host presses it to change the number (Enter). It cannot be changed while the host is ready.
- Every player, the host and the joiners, reads the number in a label on the line of the table's headings, between
  the stage's name and "stage time": "bots: 3", "bots: off". The players' table lists the players only.
- The race then has that many computer-driven cars after the players' cars, as many as there are free places among
  the race's eight cars: with five players, "bots: 7" gives three.
- They drive as the arcade's opponents do. The race ends for you when your own car has finished.
- The bots are not shown on the map disc or the stage bar (players only).

**Where the bots start.** The bots start spread on the course as the arcade's opponents are, half a sector of the
stage bar apart: ahead of the players and, where there is road behind them, alternately behind.

- The first bot is half a sector ahead of the grid. When the road ahead is too short for them all, they stand closer
  together.
- Players whose places are within 40 checkpoints of each other share their bots: the bots are dealt out to the groups
  one after another. At the start every player is on the grid, so all share and the bots stand ahead of the grid.
- The bots do not move to follow the players during the race.

**The bots' cars.** Every bot drives a different car, taken from those the arcade could choose for the host's car. The
host's "opponents" row of the advanced page changes that for the session
([Running and options](Running-and-options#the-opponents-cars)):

| The host's row | The bots' cars |
| --- | --- |
| as the original | the game's own cars near the host's in its order of cars |
| same category | cars of the class or category of the host's car, then those nearest to it in speed |
| similar pace | cars about as fast as the host's |
| any car | any of them |

The last three draw from the game's ordinary cars and the session's mods' cars, which every machine has (a cheat's car is
one machine's alone and is not drawn). The lobby then says the choice at its top left, "bots: any car", for every player
to read.

The row "different opponent cars" is the arcade's alone, and the joiners' own settings count for nothing in the session.

**Pausing.** In a race with bots, a pause (the quit question, or the window losing focus) does not stop the race on
that machine: the bots keep driving everywhere, in step with the host, so they do not jump when you come back. Your
own car is held still (full brake and handbrake) until you answer. A race without bots is stopped by a pause.

### Names over the cars

In a race every other player's car has the player's name over it, in the colour of its marker on the map, and after
the name the player's ping, as the lobby shows it. Over the host's car it is your own ping, as that is the one to the host.

- A far car's name is smaller. Names that would cover each other are piled up, the race's leader on top.
- Bots have no name, and neither has your own car.
- **A key shows and hides them**: "names (online)", the last row of the keyboard page. At first it is the key right of
  L: `;` on an English keyboard, Ç on a Portuguese one. A controller has the same row on its buttons
  page, with no button at first ([Controllers](Controllers#the-buttons-page)). The choice is kept for the next start.
- The replay of a network race shows the names too, without the pings, and so do
  [several replays played together](Running-and-options#several-replays-together).
- **In the replay viewer** the first player's key and controller button work too, on the still picture and while the
  replay plays (the play goes on). A key or button the viewer itself uses on the still picture, such as F1 or the
  controller's enter button, keeps its use there and shows or hides the names only during the play.
- A picture or a video made from the viewer has the names if they are shown when you ask for it.

### Ghost mode

The button left of "bots" (host only) reads "ghost: off" (the default) or "ghost: on". With it on, the race's cars pass
through each other, players and bots alike: no contact, no push, no contact sound or damage between cars.

- Walls, objects and the ground stay solid.
- All players start on the same spot, in the middle of the road, so no one starts behind another. (Without ghost mode they
  line up two abreast, each pair behind the one before.) The bots start spread on the course as always.
- A car near your own is drawn see-through, the more the nearer (solid from 14 m), so you see the road through it. You
  see its outside only, not the parts inside or on the far side, and its shadow is as faint as the car. One
  that is on yours, as at the start, is not drawn until the two are a metre apart.
- Every player reads "ghost: on" at the top left of the lobby, and a line under the top of the screen says so as
  the race starts.
- The replay of such a race plays the same way.

### The race

Each machine simulates its own car and sends its inputs and position; the others show it.

- The stage bar along the top shows every car as a marker, each in its own colour, the own car's in white.
- The HUD's map disc shows the other cars as small markers, each in the colour of its marker on the stage bar
  (players first, then the computer drivers), turned with the map and left out where they fall outside the disc.
- Afterwards the results come up and the lobby returns for the next stage.
- A player who finishes goes back to the lobby while the others are still racing. There the table shows, in place of
  the stage time of each player still racing, how far through the stage that player is: a percentage that rises while
  the lobby is shown (nothing is shown until the first figure arrives). A finished player's own time replaces it.

### The other cars' damage

How worn and damaged another player's car is comes from that player's own machine, a little less than once a second:
its smoke, its missing parts and what the debug window shows of it follow its driver's own within a second or two.
With a player on a version older than this one, that player's car is worked out by your machine alone, as before, and
can look more or less damaged than it is.

### Leaving a race

A player who leaves a race before finishing (Escape, then quit, or a lost connection) has their car taken out of the
race on every other machine: it is no longer drawn, collides with nothing, makes no sound and no longer shows on the
stage bar or the map.

- The others see "<NAME> LEFT THE RACE" (in Portuguese "<name> saiu da corrida"), blinking for five seconds like the
  game's own race warnings, several leavers one after another. It is in the race's big message font with its dark
  outline and no box, near the top of the screen under the car warnings' place.
- A player who had already finished keeps their car and their time.
- A player who leaves while the race loads is not waited for: the race starts without them and their car is taken out
  at the start, with the same message.
- Computer drivers are not players and stay.
- **When the host leaves, the session ends for everybody**, in a race as in the lobby. Each joiner's race ends as if
  they had quit it: they are back in the menus and told ("The host <name> left: the session has ended"), every time it
  happens in a run. The view and the controls never move to another car. A joiner in the lobby is told the same and
  is back in the menus, with no error panel.
- A joiner leaving only takes its own row from the host's lobby.

### The replay

A network race is recorded as a single race is, every car included, in this program's own replay format
([Replay files](Replay-files), "The own format").

- The car of the machine that recorded is kept by its inputs and its state at the start of each second. Every other
  car (the other players' and the computer's, up to eight cars in all) is kept by its motion at each step, **as this
  machine showed it**. So a remote car's position corrections are in the recording and the replay shows each car
  where it was, with no drift.
- Each machine records its own view, so the replays of one race differ a little between players.
- The replay's cars are listed in its header with their names. The viewer's car item goes through the players only
  (never a computer car), though the computer's cars are drawn and drive in the replay.
- Once the race is over the lobby shows a **save replay** button in the second row of buttons (reached with the up
  key, then the left key). It asks for a slot as the single-player results screen does, and the replay can then be
  watched from the replays menu. Backing out of the slot screen leaves the lobby as it was.
- A replay that cannot be saved (its recording cannot be read, or the slot's file cannot be written) gives a message
  and the lobby stays; it never ends the program.
- A network replay is saved only in the own format (`replayNN.rc2r`): the original's format cannot hold it.

### A course a mod's program builds

A rally whose course a mod's program builds can be raced over the network:

- The host chooses it as any stage. The lobby names it as the stage page does: the rally's name, then its drive's ("Connected Wales").
  Every machine has the host's mods for the session, so every machine has the program.
- When the race loads, **every machine builds the course itself** (a kept build of the same course is read at
  once). Building can take from a few seconds to a minute on a slower computer; the loading screen shows each
  player's progress meanwhile (a machine that is done keeps its loading screen up, the others' figures still
  rising in its list), and nobody is dropped for being slow. Escape while building leaves the session,
  as during any load; the others go on without that player.
- Each machine then tells the others the hash of the course it built. The race starts only when every player's
  course is the host's. If one differs (or a machine could not build it), the race is **called off** on every
  machine: everyone is back in the lobby, not ready, with the reason on the screen in each player's own language
  ("The race was called off: Sam built another course than the host's") and, with the courses' hashes, in
  `rc2k.log`.
- A course that reaches farther than 30 km from its centre is called off the same way: a car's place past that
  does not fit the race's messages, and the other cars would stop being seen there.
- The rules of play on the course (how the car wears over the stages, the tyres changing with each stage) are
  the host's, from its mod settings, so every car runs under the same ones.
- The network replay records the course as a single race's does: watching it builds the course again (or reads
  the kept build) and checks it is the same.

If the host's choice cannot be raced (its mod's program cannot be read), the lobby says why and keeps the
stage it had.

## From the command line

`rc2k --host` and `rc2k --join <address>` go straight to the lobby, with `--name` and `--port`
for this run: see [Running and options](Running-and-options).

## Two copies on one machine

For trying it out, two copies can run on the same computer: host in one, and in the other join
with the address left empty (this machine is always asked) or set to `127.0.0.1`. Give each
copy its own game folder, or they will share `var` and `savedata` (see "Two copies in one
folder" on [Running and options](Running-and-options)). Each copy keeps the last race's replay
in a file of its own.

## Different editions of the game

Players with different editions of the game's files can race each other. The Renault Clio came with the game's update
disc, and some editions (the Polish one, for example) lack it: such a game shows another player's Clio as a Renault
Megane. It drives the same, and its own player sees the Clio.

## If it does not work

- The controller stops working once Steam has started (the keyboard still does): Steam Input is on
  for Spacewar, the application the game runs as when it uses Steam, so the Steam client takes the
  controller over, even when Steam Input for Xbox controllers is off in Steam's global settings. The
  game tells you once, in a notice, when the controller changes just after Steam starts. In Steam:
  Library, right-click **Spacewar**, **Properties**, **Controller**, set **Override for Spacewar**
  to **Disable Steam Input**, then start the game again. The program's log (`rc2k.log`) lists the
  controllers after "net: steam: started" and says which device the menus read.
- The menu flickers between the network menu and Join or Configure: a confirm (Enter, the pad's
  A or START) held down repeats like a held key. The network screens wait, for up to a second,
  until the confirm that opened them is let go, and a message needs a new press, so this should
  not happen; if it does, send `rc2k.log`: it says when a
  network screen opens and ends and when a pad button is held and repeating.
- A car that warps or jumps: look in `rc2k.log` for `net: player N (name) sends 72 input messages a second
  against our 60: the clocks run +20% apart`. The two machines' games run at different speeds.
- No session listed: check the firewall and the port on the host; over the internet, give the
  host's address rather than leaving it empty (a broadcast does not leave the local network).
  With the address left empty the search also asks every peer of your Tailscale network (when the
  `tailscale` command works on this machine; it is asked once in 30 seconds, and when it is
  absent nothing changes) and the last host you joined (kept in `var/rc2k.toml`, `last_host`),
  so a host over Tailscale is found with no address typed.
- "The port N is in use by another program." when hosting: another program (often a second copy
  of this game) already holds that port, TCP or UDP. Close it, or set another port on the network
  settings page.
- "Could not start the session" when hosting for another reason: `rc2k.log` says "the session could not be hosted on port N" with the
  system's reason; every other way the network start ends in a failure message is logged too.
- The session disappears: the host left or lost its connection.
- A race that goes wrong (cars warping, one player frozen on the others' screens): both
  machines' `rc2k.log` have `net:` lines for it, as it happens: "no message from player N" with
  the seconds, "round trip to player N is .. ms", "car is .. m from its received place",
  "a message no car could hold was refused", "left the race", and at the race's end a line of
  totals for each player. The debug window's Network tab (Ctrl+F11, in the 64-bit desktop
  builds) shows the same live, with each player's round trip and message rates
  ([The debug window](The-debug-window)).
- Anything else: both machines' `rc2k.log` say what the network layer saw
  ([Running and options](Running-and-options)).

The messages themselves are described on [Network messages](Network-messages), and the code
on [Network internals](Network-internals).
