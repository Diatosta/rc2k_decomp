# The debug window

*Category: [Getting started](Getting-started)*

The 1999 game's developers had debug pages inside the game: screens of figures drawn over a
race. The code for them was still in the shipped program, switched off. This program brings
them back as one resizable, semi-transparent window with tabs, drawn over the game with Dear
ImGui, and adds a few pages of its own.

## Opening it

| Keys | Effect |
| --- | --- |
| Ctrl+F11 | shows or hides the window, in a race and in the menus |
| Ctrl+F12 | freezes the race (the simulation stops, the picture is still drawn) or lets it go |
| Ctrl+F9 | puts the computer driver at the players' wheels, or gives them back (the Driving tab) |
| Ctrl+F10 | doubles the game's speed (1x, 2x, 4x, 8x, 16x, then 1x again) |

The freeze is also a tick box in the window. A race that was frozen, even for a moment, does not count ([Races that do not count](#races-that-do-not-count)). While the window has the keyboard (a filter box
is being typed in, for example) the game does not see those keys.

The window's size, place and open tabs are remembered in `var/imgui.ini`.

## Which builds have it

| Build | Debug window |
| --- | --- |
| Windows 64-bit, Linux, macOS | yes |
| Windows 32-bit | no (the window's library has no 32-bit Windows version) |
| Anbernic handheld | no (its picture goes straight to the screen, with no window to draw over) |
| Android, iOS | no |
| Web | no (the window's library is not built for it) |

## The tabs

| Tab | What it shows |
| --- | --- |
| Display | The developers' main page: the figures about the car and the race (speeds, forces, wheel and surface values, wear), named and grouped, bars shown as bars. A box filters by name. |
| Watch list | The developers' list of watched variables, grouped by car and area. |
| Dumps | Tables the developers' pages dumped in hexadecimal (league tables and the like). |
| Profiler | Where a frame's time goes: the developers' own timed items, and this program's timings of the frame's stages. Costs nothing while the window is closed. |
| GPU | Tick boxes that each remove one kind of GPU work from the next frames (fog, alpha test, texture lookups, blending ...), to see what it costs in frame rate. The picture is wrong while a box is ticked; that is the point. |
| Kstar modes | The developers' special display modes, one section each: the car's faces by group, the camera's record, a car's light places, the road's height around the car, the sun's place on the screen, the course seen from above. The car's place can be kept there and gone back to with "Go", after which the race does not count. |
| Switches | The variables the developers cycled with the numeric keypad, as controls, each with a note on what reads it; also the light switch the developers held the O key for (objects of light kind 2 lit without their strength), which the key no longer does in a race. |
| Driving | Two switches for any moment of a race: **computer drives** (the game's own computer driver takes the players' cars; off gives the keys back at once) and **game speed** (1x to 16x in whole steps). See below. |
| Teleport | The line of checkpoints drawn on the plan with the car on it: a click puts the player's car on the nearest checkpoint, at rest and facing along the line (at its last step before the replay's next second). Also a checkpoint number with a Go button and the start of the stage. The race then does not count. See below. |
| Sections | How far the player's car is from the start line in kilometres and its checkpoint, the section of the stage it is in, whether a saved `sections.toml` is read again (or why it could not be), and the figures of the look drawn now, named as `[section.settings]` names them ([Course sections](Course-sections)). |
| Rivals | The table of the other drivers that ended the display page. |
| Effects | The effects code's own debug page (rain, snow, spray, windscreen). |
| Dyno | A graph of the current car: drive force by speed for each gear, the drag, the gearbox's shift points and an acceleration test. Measured once per car; the car's state is put back afterwards. |
| Players | Buttons that write each player's record and each car's state to the game's log, as two of the developers' dumps did. |
| Network | A network game's connection (TCP/IP with its host and port, or Steam with the lobby; hosting or joined) and a table with a row for each player: the round trip to their machine (latest, average and worst, in ms), the messages that come each second by kind (`JGSM`, `PGSM`, `XGSM`, `DGSM`, others), how long ago the last came, the longest gap, bytes, messages refused, how far the shown car was from the place the last position message gave (metres), the jumps and glides that corrected it, and the share by which their game clock runs fast or slow against this machine's. Two graphs show the round trips and the gaps of the last 30 seconds. A button holds this machine's race messages back for 3 seconds, to see how the others take a player going quiet; this machine's race then does not count. See below. |
| Screens | Screens of the game that no menu leads to (the best times of each section of a stage), opened at the next menu frame. |
| Console | The mods found at start (state, what each holds, its fingerprint, the reason a refused one was refused) and the last 400 lines of the program's log: [Mods](Mods). |
| Developers | The settings and races of the developers' own front end, a quick menu that came before the real menus: a test course, the finish sequence, the credits, the last replay. |


Next to the tabs is a "Probe points" box: ticked, it marks in the race where the physics asks
for the height of the ground under the car.

## Races that do not count

A race in which one of the window's tools drove, moved or stopped the player's car is no fair race, so
nothing is kept from it:

- **computer drives** (Ctrl+F9), at any moment;
- a **teleport**, or "Go" to a kept place on the Kstar tab;
- the **freeze** (Ctrl+F12);
- in a network race, **holding the race messages back**.

The player gets no time (as one who did not finish, in a championship too), no splits, no record figure and no
arcade points from the race: no best time, stage record or best score comes from it, the game's or a mod's. The
replay can still be saved. When the menus are back the game says so, once in each run of the program. Looking at the
tabs, the game's speed and the pictures' switches change nothing.

## Driving: the computer at the wheel and the game's speed

**Computer drives** puts the game's computer driver, the one that drives the rivals, at the
wheel of every player's car in a race. It can be switched on and off at any moment; off, the
player's keys, pad or wheel have the car again at once. A car the computer cannot free is reset
as a player would reset it, with the reset key; if it stalls again in the same place (a boulder
or a wall that the computer's line hits however the car is put back, as at checkpoint 929 of the
first Wales stage in a time trial), the car is put on 20 checkpoints on, as a teleport would
(the race does not count either way; its replay keeps the jump, as a teleport's).

The inputs the computer gives are recorded in the race's replay as a player's would be, so a race
driven this way, with the switch toggled as often as you like, plays back as it was driven. At a
player's wheel the driver keeps a memory of its own (when it last checked whether the car is
stuck, and where, and its reversing), apart from the one the rivals' driver shares, so the rivals
drive as they would against a player and the replay goes through the race's states exactly.

**A race the computer drove at any moment does not count.** The car's stage time is dropped as
if the player had not finished (the results show no time), and its record figure and the times
at its splits are kept out of it, so no best time, stage record or best line comes from it. The
replay of the race can still be saved. Rivals' own races in the same event are not changed.
The tab says which cars the computer has driven in the race.

**Game speed** runs the game's clock faster, from 1x (the default) to 16x, changed at any moment.
The simulation is the same: the same ticks, only more of them each second, and the game's clock
goes on from where it was, with no jump. The waits between frames shorten too. Sound plays at its own
pace. A race played at a faster speed counts as any other.

## Teleport: the car put on the line

The Teleport tab draws the checkpoints of the stage on a plan and
the car as a white dot. Clicking the
plan, or giving a checkpoint number, or pressing the stage's start button, puts the
player's car (this machine's own in a network race) on that checkpoint at its last step before the
replay's next second, at most a second later: on the road, facing along it, at rest, the same way
the game's own reset key puts a car back on the road. The stage's time, splits, the
co-driver's calls and the progress bars go on from the new place (the car counts as having passed
the splits before it: its next split is the one at the end of its stretch). The last two checkpoints of a
line are not used (the car stands between a checkpoint and the next).

A teleported race is not a fair one, as with the computer at the wheel: the player gets no time,
no record figure and no split times from it. Its replay is saved as any other's and plays the race
as it was driven: the replay keeps each second's whole state and the inputs between, and the
teleport waits for the second's last step so that the next second's state holds the car where it
was put; the file also keeps where the car was put and on which step (a section of the game's own
replay format, so such a replay is not also saved in the original's format), and the viewer puts
it there on the same step. A replay saved before teleports waited has none of this: it plays as it
did (the car jumps at the next second). In a network race the other machines see the jump through
the car's messages. Nothing happens while a replay plays.

## Network: the players' messages

The Network tab reads what `net::health` counts during a network race (it counts in every
build; only the tab is the debug window's). Round trips are the host's measure: the host pings
every machine each second and tells all of them the figures, so a joined machine sees the
host's players' round trip as none (they are on the host) and the others' as measured from the
host. Messages lost or sent again are not shown: both transports (TCP, and Steam's relay) are
reliable streams that do that themselves, so a bad link shows as a longer gap, not as a loss.
"Refused" counts the messages whose values no car could hold (see [Network
play](Network-play)); under the table each refusal is listed by player, kind of message and
field with how often it came, the limit it broke and the last value (as the message's raw
dword). "Clock" compares how many input messages a second a player sends with
this machine's: a machine whose game runs slow or fast sends fewer or more.

The same figures put lines in `rc2k.log` when they turn to trouble, written as they happen
for the first three of each kind for each player and then once in ten seconds with the count of
those left out: no message from a player for over a second (and when they are heard again), a
round trip over 250 ms, a shown car over 5 m from its received place for over 2 seconds, a
refused message, a car jumped to its received place, a player leaving, and clocks more than a
quarter apart for three seconds. Each line has the player's number and name and the figures. A
race's end writes one line for each player with the totals.

## Things to know

- Several tabs **write** the game's variables (Kstar modes, Switches, Developers). What they
  change lasts until the stage is loaded again or the game's own code puts it back. This is a
  developers' tool; a race played with changed switches is not a fair time.
- Some names on the Watch list and Effects tabs are the 1999 developers' own labels, kept as
  they were; where a label ends in `?` the developers were not sure either.
- The code is in `src/debug/` ([Modules](Modules)).
