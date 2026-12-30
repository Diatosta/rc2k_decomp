# Running and options

*Category: [Getting started](Getting-started)*

How to start the program, what can be written on its command line, where its options are
kept, and where to look when something goes wrong.

## Starting it

Start the program **in the game's folder**, the one that holds `files` and `var`. The menu
entries the installer makes do that for you. By hand:

```sh
cd /home/sam/games/rally        # your game's folder
./rc2k                          # Linux; on Windows, rc2k.exe
```

On macOS, open `Rally Championship.app`; it runs in
`~/Library/Application Support/Rally Championship`, or in the folder that holds it when the game's `files` are there.

The program opens its window, plays the opening films and shows the main menu. It starts
quickly: the pauses the 1999 program made while starting (waiting on the sound card, timing
the processor) are gone.

If the program is started among the CD's files and there is no installation there, it runs the
installer instead ([Installing the game](Installing-the-game)).

## The command line

```
rc2k [log file] [switches]
```

The first word that is not a switch, a switch's value or a program's name (`.exe`) names the program's log file; it
may stand before or after the switches. Without one the log is
`rc2k.log` in the current folder.

`rc2k --help` (or `-h`, `-?`, `/?`) prints every switch with a line on what it does, then ends. On Windows
it prints into the terminal the program was started from; started without one, it shows the
list in a message box. A switch starting with `--` that the program does not know ends it at
once with a message naming the switch, before anything loads: a mistyped switch is not passed
over silently.

For scripts, the code the program ends with at its start:

| Code | When |
| --- | --- |
| 0 | `--help`. |
| 2 | A `--` switch the program does not know, or a value it cannot take. |
| 3 | Another copy of the program runs in this folder already. |
| 4 | A video whose card encoder wrote a damaged picture ([below](#rendering-a-replay-to-a-video)). |

`--check-mod` has its own codes (in its row below), and so have [`--service-picture`](#pictures-of-the-service-area) and [`--car-icons`](#a-cars-icons).

### Starting straight into a race

These switches skip the films and the menus and start an event, as if it had been chosen in the
menus: by default a single rally stage, or with `--mode` a time trial, the arcade game or a new
championship. After the race come its results and then the menus, as usual.

```sh
rc2k --stage langton
rc2k --stage "hamiltons folly" --car felicia --gearbox manual --players 2 --seed 42
rc2k --stage 4-5 --stage-set arcade --then quit
rc2k --launch my_race.txt
rc2k --mode time-trial --stage langton --car felicia --then quit
rc2k --mode arcade --level 3 --car puma
rc2k --mode a8 --players 2 --car impreza --car2 cordoba
```

| Switch | What it takes |
| --- | --- |
| `--mode` | The kind of event: `single` (the single rally, the default), `time-trial`, `arcade`, `championship` (the first championship, "Mobil One") or `a8` (the A8 championship). Capitals, dashes and spaces do not matter, and the menus' longer names are taken too (`single-rally`, `mobil-one-championship`, `a8-championship`). Without `--stage` a launch is refused for the single rally and the time trial; the arcade and the championships bring their own stages. |
| `--level` | The arcade's level, counted as the arcade's level screen shows them (`1` unless given): `1` .. `6` are the game's (the screen's start item, then its five level items), `7` on the mods' levels, up to `102`. A level of the game not opened yet by winning the one before it (or by the Unlock Arcade cheat) is refused, as the screen refuses it; so is a mod's level the mods in force do not make. Only with `--mode arcade`. |
| `--stage` | The stage: its name, or `rally-stage` as two numbers in the stage screen's order, both counted from 1 (`4-5` is the fourth rally's fifth stage). A stage a mod adds is found by the name its `stage.toml` gives, not its base stage's; it is there only when a rally of a mod in force names it, as on the stage screen. If two stages have the same name, the first in the stage screen's order is taken: name the other by its numbers. A part of a name that fits several stages is refused, and the message lists them with their numbers. The single rally and the time trial need this one; the others are optional. |
| `--stage-set` | The stage screen's set: `simulation` (the default) or `arcade`, or `1` / `2`. The arcade set runs each stage the other way. |
| `--car` | Player 1's car, by name. Without it, the car the player last chose. |
| `--car2` | Player 2's car. Without it, the same as `--car`. |
| `--car3`, `--car4` | Players 3 and 4's cars (with `--players 3` or `4`). Without them, the same as `--car`. |
| `--gearbox` | `manual`, `semi-automatic` or `automatic`, or `1` .. `3`. |
| `--players` | `1`, or `2` for a split screen (in a championship too), or `3` or `4` for the single rally and the championships (all the players on one screen, as the players menu's "on one screen" entries start it). The arcade has one player. |
| `--seed` | A number (decimal, or hexadecimal with `0x`): the race's random numbers start from it, so two runs with the same seed get the same random events. |
| `--then` | `menus` (the default) or `quit`: with `quit` the program saves and ends when the race is over (the first race of a championship or of the arcade game). |
| `--launch` | A file holding the same settings. Switches typed on the command line as well win over the file's. |

Each switch can also be written as `--name=value`.

**The time trial's tune** (only with `--mode time-trial`; each one not given stays as it is):

| Switch | What it takes |
| --- | --- |
| `--tyres` | `slicks`, `intermediate`, `wets`, `dry-gravel`, `wet-gravel` or `snow`, or `1` .. `6` in that order. |
| `--gear-ratio` | `1` .. `5`: the choices the service area offers, counted from the first. |
| `--ride-height` | `0` .. `100`: the slider's position (the number the set-up files hold). |
| `--suspension` | `0` .. `100`: the suspension stiffness slider's position. |
| `--brake-balance` | `0` .. `100`: the brake balance slider's position. |
| `--steering` | `0` .. `100`: the steering sensitivity slider's position. |

```sh
rc2k --mode time-trial --stage langton --car felicia --tyres dry-gravel --steering 60 --then quit
```

**Names.** Stages, cars, gearboxes and stage sets are named in English, whatever language the
game itself runs in. Names are compared without regard to capitals, spaces or punctuation, so
`hamiltons-folly`, `"Hamilton's Folly"` and `hamiltonsfolly` are the same.

- A name typed in full always wins.
- Otherwise a part of a name is enough when only one name contains it: `--car 106`,
  `--car "evo v"`, `--stage hamiltons`.
- Cars go by name only. A number given to `--car` is taken as a part of a name (`106`),
  because a car's place in the list changes with what is unlocked.
- A mod's car goes by its name with or without its class or category: `"Box Racer"` or `"Box Racer (BR7)"`.
- A car that is not unlocked yet can still be named: it is taken from the list of every car,
  as the game's "Unlock Cars" cheat shows it. The A8 championship takes only the A8 cars of its own list,
  and the first championship no A8 car.

**Events.** Each event runs the menus' own flow for it, with the launch's answers to the car and
stage choices; the rest is the player's, as in the menus.

- Single rally and time trial: `--stage` is needed. Two players (`--players 2`) share a split
  screen; the single rally and the championships take `--players 3` and `4` too (all the players on one screen).
- Time trial: the service area is not shown. The car is left as the player's record has it,
  plus the tune the switches above give (the same for both players). No repairs are made.
  The set-up values are put in as the service area's choices end up: brake balance and steering
  sensitivity are the car's own values; a tyre, gear ratio, ride height or suspension stiffness
  that differs from the car's is chosen and the service area's own work is carried out without
  showing it (new tyres reset the tyre wear). The service time allowance does not limit a
  launch's tune.
- Arcade: `--level` (1 .. 6; 7 on the mods' levels, in the order of the level choice), `--car`, `--gearbox`. The level's six stages come in their order and a
  failed race retries the level, as in the menus. `--stage`, `--stage-set`, `--car2` and
  `--players 2` are refused: the arcade has fixed stages and one player.
- Championship and A8: a new championship, with the car choice answered; its welcome and the
  screens before the first stage are the player's. `--stage`, `--stage-set` and `--level` are
  refused. A launch never starts or overwrites a saved championship: a saved game is written
  only by the save menu, which a launch does not open, and a launch always begins a new
  championship (to go on with a saved one, load it from the menus).
- `--then quit` ends the program after the first race of any event.

**Refusals.** If a name fits nothing, or fits more than one, the program does not guess. It
stops before the race loads, with a message (in a box, and in `rc2k.log`) that lists the names
to choose from. The same happens for a value that cannot be read, such as `--players 5` or
`--mode rally`, and for a switch the event has no use for, such as `--stage` with
`--mode arcade` (the message says why).

**A launch file** holds one `name = value` line per setting, with the switches' names without
the dashes. `#` starts a comment. For example, `my_race.txt`:

```
# an evening's test race
stage     = langton
stage-set = simulation
car       = octavia
car2      = puma
gearbox   = automatic
players   = 2
seed      = 0x2A
then      = menus
mode      = single
```

A line that is not `name = value`, or names a setting that does not exist, stops the program
with the file's name and the line's number.

### Starting straight into the network lobby

`--host` and `--join` skip the films and the menus and go to the network game's lobby, as if the
network menu's host or join item had been chosen (the settings screen and the connection list
are not shown). In the lobby everything goes on as usual: cars, ready, chat, the host chooses
the stage and starts the race. When the lobby is left the menus come up. See
[Network play](Network-play).

```sh
rc2k --host --name Ann
rc2k --join 192.168.1.20 --name Bo
rc2k --join game.example.org:47700 --then quit
rc2k --host --port 47700
```

| Switch | What it takes |
| --- | --- |
| `--host` | Host a session. It takes no value. |
| `--join` | The host to join: its name or its IPv4 number, with `:port` after it if the port is not the usual one. The session found at that address is joined as soon as it is listed; if the host is not up yet, the program waits for it (Escape gives up). |
| `--name` | Your name in the lobby, up to 30 characters: ASCII and the accented letters of the game's languages. Without it, player 1's name. For this run only. |
| `--port` | The TCP/IP port, 1 .. 65535, the same on every machine. Without it, the saved one (`port` in the `network` table of `var/rc2k.toml`) or 47624. For this run only; not saved. |
| `--then` | As for a race: `menus` (the default) or `quit` when the lobby is left. |

No race or replay switch goes with `--host` or `--join` (a lobby chooses its own race), and
`--host` does not go with `--join`; `--name` and `--port` need one of them. A malformed address
(`--join "a b"`, an IPv6 address, a number above 255, a port outside 1 .. 65535) stops the
program with a message. In a launch file the lines are `join = host`, `name = ...` and
`port = ...`; `--host` is a switch only.

### Starting straight into a replay

`--replay` skips the films and the menus and opens the replay viewer on a replay, as if it had
been chosen in the replays menu. The replay starts playing at once (in the menus the viewer
waits for Enter on its play button; nothing else differs: the same viewer, the same cameras).

```sh
rc2k --replay 0                       # savedata/replay/replay00
rc2k --replay 17 --then quit          # savedata/replay/replay17, then the program ends
rc2k --replay ~/kept/my_best_run      # a replay file anywhere
```

| Switch | What it takes |
| --- | --- |
| `--replay` | A number, `0` .. `99`: a saved replay's slot. Slots are counted from 0, as the replays menu counts them (its pages are captioned `0-19`, `20-39`, ...) and as the files are named: slot `7` is `savedata/replay/replay07`. Anything that is not a number is a replay file's path (a file whose name is a number needs its folder: `./12`). |
| `--then` | `menus` (the default): the viewer stays open when the replay has played, and leaving it leads to the main menu. `quit`: the program saves and ends when the play stops, at the replay's end or at a key. |

A replay holds its own stage, cars and random numbers, so none of the race's switches goes
with `--replay`: together with `--stage`, `--car` or another of them the program stops with a
message. In a launch file the line is `replay = 0`.

A saved replay is copied over the last race's replay (`var/tmprpl`) before it plays, as the
menus do it. A replay file given by its path is opened where it lies and is not changed;
saving it from the viewer asks for a slot.

If the slot holds no replay, or the file is not a replay of this game, the program stops
before anything loads, with a message that says why and lists the saved replays by slot and
name.

#### Several replays together

`--replay` given more than once (up to eight times, slots and files mixed) plays the replays together,
their cars driving side by side as in [ghost mode](Network-play#ghost-mode): to compare the drivers of a
championship, or your own runs.

```sh
rc2k --replay 3 --replay 7 --replay ~/kept/anns_run.rc2r
```

- Each replay is first played by itself behind the loading screen, with its own mods, physics settings and
  tyres, and the way its car went is noted. Then the viewer opens on one replay with all the cars in it.
- All the cars get the start signal together. They pass through each other, and a car close to the camera is
  see-through. A false start or a penalty stays as it was driven.
- The first replay's car is the first car, the second's the second, and so on. Each has its
  driver's name over it, as in a network race; [the same key](Network-play#names-over-the-cars) shows and hides them.
- The light, the weather and the splits' rivals are the first replay's.
- A car whose replay is over stays where it stood; the replay ends with the longest one.
- Of a network race the car of the player who recorded it is taken; of a split screen the first player's,
  and the others' while there is room.
- It is an ordinary replay (written to `var/tmptogether`, over the one made before): cut it, change its cameras, save it into a slot,
  make a video of it.
- `--render-replay` given more than once renders them together.
- Several `replay =` lines in a launch file do the same; a `--replay` on the command line is played in place of the file's.

The program stops with a message that names the replay when:

| The replay | Why |
| --- | --- |
| was driven on another stage, or the other way along it | the cars would not be on one road |
| was cut or pasted in the viewer (a part left out at its end is fine) | its race can no longer be laid beside the others' by the clock |
| was made with a mod in another version or with other settings than another replay's, where that changes how the game plays | only one can be in force |
| was made without a mod that another one needs and that changes its stage or its car | it would be another race |
| is damaged, or its mods are not here | as for a replay by itself |

### Rendering a replay to a video

Video rendering is a desktop feature: the replay viewer offers it (and `--render-replay`
works) on Windows, Linux and macOS only, not on phones or the web build.
The render dialog, its progress panel and the notices are laid out for a 600-line screen and
enlarged on a taller one, so they take the same share of a 1080-line, 1440-line or phone screen.

`--render-replay` plays a replay without a window on the screen or a sound device, as fast as
the frames can be drawn, and writes the picture and the game's sound as a video file. The replay
runs tick for tick as when it is watched; only the clock is the video's own.
The random numbers (the lit roadside objects, the camera cuts, the mud, the particles) start from the
replay's own recorded seed, so the same replay always renders to the same pictures.

```
rc2k --render-replay savedata/replay/replay00 --out run.mp4 --size 1920x1080 --fps 60
```

| Switch | What it does |
| --- | --- |
| `--render-replay` | A replay's slot or file, as `--replay` takes it; given more than once, [the replays together](#several-replays-together). The program ends when the replay has played. No race switch and no `--replay` goes with it. |
| `--out` | The video file. Needed. |
| `--size` | The size of the video's frames, `WIDTHxHEIGHT` (each side 160 .. 16384): the race screen is made this size for the render, whatever the options hold. Without it, the race size of the options. |
| `--quality` | `low`, `medium`, `high` (the default) or `best`: how well the encoder keeps the picture (software encoder: constant rate factor 28, 23, 20, 18, with the presets `veryfast`, `veryfast`, `faster`, `fast`; a graphics card's H.264 encoder: quantiser 32, 29, 26, 24; its AV1 encoder: 165, 140, 110, 80; VideoToolbox: quality 40, 55, 70, 85). At 1920 x 1080 and 60 frames a second, "best" makes about 24 Mbit/s (11 GB an hour) on a graphics card's H.264 encoder (high about 19, medium 13, low 9), the software encoder about 30 and the AV1 encoder about 21: the picture is the same to the eye as the lossless frames. |
| `--encoder` | `automatic` (the default) or `software`: [The encoder](#the-encoder). |
| `--no-sound` | The video has no sound. |
| `--from`, `--to` | The part of the replay to render, in seconds from its start (`12.5`, `1706`; two decimals), anywhere in a replay however long (a joined course's runs past half an hour). `--from` is exact to a hundredth of a second; the part ends at the whole second after `--to`. Without them, the whole replay. When a render that **Make video** started fails, its notice gives the render's own reason (a replay these mods cannot play, a refused switch). |
| `--hud` | `FIRST,SECOND`: the HUD pieces of the first two cars, as bits (the replay viewer passes the ones it shows). Without it, as in the viewer: the pieces the last race took in, else players 1 and 2's own HUD settings (the visual preferences page's). A car's HUD shows only where the replay has it switched on (the viewer's HUD buttons). |
| `--fps` | The frames a second, 1 .. 480 (60 if not given). The simulation ticks a hundred times a second; a frame between two ticks shows the blend of them (the options' "smooth frames", forced on here), so 60, 120 or 144 are all smooth. |

`--renderer` chooses the renderer as always: the software renderer needs no graphics card, and the GPU renderers
(`gpu`, `gl`) render at any size too. The program uses SDL's offscreen video driver unless `SDL_VIDEODRIVER` is set.

#### The encoder

The frames are piped as raw pixels to an `ffmpeg` found on the path. It writes H.264 (`libx264`, 4:2:0; an odd side is
cut by one pixel) when it has that encoder, else its own default for the file's extension.

With `--encoder automatic` a graphics card's encoder is used when one works:

- The `ffmpeg` is asked to encode three frames of the video's size with each hardware encoder it lists, and the first
  that works writes the picture. H.264 is tried first, as the most compatible (NVENC, AMF, VAAPI, Quick Sync, in that
  order), then AV1 in the same order. On macOS the card's H.264 encoder is VideoToolbox (constant quality; not run on a
  Mac yet).
- The log's `video:` lines say which encoder was taken and why the others were passed over.
- A card's H.264 encoder stops at 4096 pixels on a side. A wider video (5120 x 1440) gets the card's AV1 encoder when
  it has one, and the software H.264 encoder otherwise. The `.mp4` then holds AV1, which players from about 2019 on
  play.
- The card's H.265 encoders are not used (one tried wrote damaged pictures at large sizes).
- The picture is checked at the end, while the sound is joined to it (the viewer's panel says "finishing the video"
  for that time). When the hardware encoder made a picture that does not decode cleanly, the render goes again with
  the software encoder: from the viewer automatically, from the command line by ending with exit code 4 and removing
  the video.

`--encoder software` never uses the card's.

Tried so far: the AV1 encoder of a Radeon RX 9070 XT, which writes AV1 up to 8192 pixels wide. The NVENC, AMF and
Quick Sync AV1 encoders are set up the same way but untried.

#### Without ffmpeg

With no `ffmpeg` the frames are written as numbered PNG files in a folder named after the video
(`run_frames/frame_000001.png`, ...) and the log says so. The viewer's render dialog asks first
([Differences from the original](Differences-from-the-original)).

- The sound is `run_frames/audio.wav` (16-bit stereo, 44100 Hz).
- `ffmpeg -framerate 60 -i run_frames/frame_%06d.png run.mp4` makes the video from the frames.
- The frames are filtered (Sub) and deflated at level 2, on as many threads as the machine has processors less one,
  each frame keeping its number: about 200 frames a second at 1920 x 1080 on 16 threads, and 1.3 MB a frame.

#### How fast it is, and how the frames reach the encoder

Measured on a Radeon RX 9070 XT:

| Video | Card's encoder | Software encoder |
| --- | --- | --- |
| 1920 x 1080 at 60 frames a second | about a quarter of the software encoder's time, and a fifth of its processor time | the whole |
| 5120 x 1440 (AV1) | about 94 frames a second; the encoder is the limit | about 12 frames a second, on a busy machine |

The log's last `video:` line says where the time of a render went: read-back from the card, copy, waiting for the
encoder, sound, simulation and drawing.

- When the GPU renderer runs on Vulkan and an `ffmpeg` is there, the frames go as NV12 (4:2:0, BT.601 studio range,
  as `ffmpeg`'s own default for RGB), converted by two small passes on the card. So only 1.5 bytes a pixel come back
  instead of 4 and no encoder converts anything. It works for every encoder (NVENC, AMF, Quick Sync, VAAPI,
  VideoToolbox, x264), and the colours are the same with every encoder.
- Otherwise the frames go as 32-bit pixels, converted on the encoder's side. A frame that cannot stay on the card
  (menus on the other renderers) is converted on the processor with the same numbers.
- On the Vulkan device each frame's picture is queued to come back while the next frame is simulated and drawn, and
  is taken a frame later straight into the encoder's buffer. So the read-back and the copy do not stop the game's
  thread for the whole of the card's work. The pictures and their order are the same. The other renderers bring the
  frame back at once.

#### The sound

It is what the game's mixer makes, taken in step with the frames, so it matches the
picture whatever speed the render runs at: after each frame the audio thread takes one turn (every
sound the race asked for) and the mixer is asked for that frame's stretch of time (44100 samples a
second, 735 a frame at 60 frames a second). The samples go to a WAV file beside the video
(`run.sound.wav`) and, when the frames are done, `ffmpeg` joins it to the picture without
re-encoding the picture (AAC sound, Opus in a `.webm`) and the two parts are removed. If the join
fails the video is kept without sound and the log says so. A render never changes the replay:
the sound is only read from the mixer.

![The stopped replay viewer: the time bar, the two cars' view lines, two rows of buttons, and under them the render button (a camera) and the mods button](images/replay-viewer-controls.png)

*The picture is of the game in Portuguese; the pages look the same in every language.*

**The viewer's labels.** While the replay viewer is stopped, moving the highlight to another button shows that
button's name for a second under the render button (and the render button's, when it has the highlight); see
[Differences from the original](Differences-from-the-original#replays).

#### From the replay viewer

Under the two rows of buttons the stopped viewer has a third row with two buttons: the render button (the
snapshot button's camera picture) and, after it, **mods**, which lists the mods the replay was made with
([Testing a mod](Testing-a-mod#3-race-replay-saved-game)). What follows is the render button.

- **Reaching it**: the down arrow from any lower-row button, and from an upper-row button whose way down is greyed
  (the play button too). Up or left goes back to the button it came from. The viewer's shortcut keys, such as S to
  save, work there as anywhere, and the button is still chosen when a render ends.
- **Enter opens a dialog first** (the error dialog's style), each row changed with Left and Right, then "render" or
  "cancel" (Escape):

  | Row | Choices |
  | --- | --- |
  | the size | those of the graphics page's list |
  | the frames a second | up to the display's refresh (a 240 Hz display offers 240, 120, 80, 60 and 30), whatever the page's smooth frames setting, since a video always blends the frames between ticks |
  | the part of the replay | all of it, from the place shown to the end, or between the marks |
  | the quality | as `--quality` |
  | the encoder | automatic, or software only |
  | the sound | on or off |

- The video's file is `savedata/videos/replay_YYYY-MM-DD_HH-MM-SS.mp4`.
- The choices but the part are kept in `var/rc2k.toml` (`[display.video]`: `size`, `fps`, `quality`, `encoder`,
  `sound`, each only when it is not the default).
- **The render runs in a second copy of the game**, started with `--render-replay` on a copy of the replay as it is
  viewed, with no window and no sound device. It takes the next folder lock, so its log is `rc2k-2.log`. The video is
  drawn at the size chosen.
- Meanwhile the viewer shows a panel with the progress bar, the frames written, the speed (frames a second over the
  last ten seconds) and the time left, and a cancel button until it ends. Cancelling removes what was written.
- A render started this way (or from the command line) does not save the options or the best times.

### Pictures of the service area

`--service-picture` draws a car in the service area the way the game's own cars are shown there: the same place, tent, light
and camera, with a van beside the car. The picture is a PNG of 800 x 600, ready to be a mod's car's
[`pictures.service`](Car-files#new-cars). It takes a few seconds, opens no window, plays no sound, changes no option
and no save, and can run while the game is open. The [Blender add-on](Making-a-car#the-picture-of-the-service-area) has a
button that does all of it. Run it in the game's folder:

```
rc2k --service-picture my_mod:my_car --out service.png
rc2k --service-picture my_mod:my_car --van renault --out service.png
rc2k --van-template van.png
rc2k --service-picture my_mod:my_car --van van.png --out service.png
```

| Switch | Effect |
| --- | --- |
| `--service-picture <mod:car>` | The car: a mod's by its mod's id and its file's name, or one of the game's as `game:0` to `game:33`. The mod does not have to be on: it is put in force for the picture, with the mods it needs. For a car a mod only changes, add `--only-mod <that mod>`. |
| `--out <file.png>` | The picture's file. One that is there is written over. |
| `--van <van>` | The van beside the car: one of the game's by its name or number, `plain`, or a picture of your own (`.png` or `.pcx`, square) on the plain van's shape. Without it, the plain van: white, with no team's name. |
| `--list-vans` | Prints the names and numbers of the game's vans, each with its shape (van, camper, lorry or estate car), and ends. |
| `--van-template <file.png>` | Writes the plain van's picture, to paint a team on for `--van` (the upper of its two long sides is the one seen), and ends. |

- The vans, the tent and the place come from your own copy of the game, so a picture shows the original game's art.
- **The edges** are smoothed with 4 samples a pixel by a renderer that can (the GPU API's and OpenGL's); the pictures of the
  game's own cars have the steps of the graphics cards of 1999. The software rasteriser smooths nothing.
- The exit code is 0 when the picture is written and 1 when it is not, with the reason printed (2 for a switch
  the program cannot take). The run's log is `rc2k_car_picture.log`.

### A car's icons

`--car-icons` draws a car's small pictures the way the game's own cars have theirs: the icon in the race's corner, from
the front, with its black rim and the light blue sky behind the windows, and the small car of the results rows, from the
side. They are written as a mod's car takes them. Like the service area's picture it takes a few seconds, opens no
window, plays no sound and changes no option and no save; the
[Blender add-on](Making-a-car#the-icons) has a button that does all of it. Run it in the game's folder:

```
rc2k --car-icons my_mod:my_car --out icons
```

| Switch | Effect |
| --- | --- |
| `--car-icons <mod:car>` | The car, named as for [`--service-picture`](#pictures-of-the-service-area). |
| `--out <folder>` | A folder that is there. The files are written into it, over any of the same names. |

| File | In the car's file |
| --- | --- |
| `my_car_icon.pcx`, `my_car_icon_mask.pcx` | [`icon` and `icon_mask`](Car-files#new-cars) of `[car]`: put them in the mod's `pictures` folder and list them in its `assets.toml` |
| `my_car_results.pcx` | [`results`](Car-files#new-cars) of `[pictures]`: put it in `media` |

- **The race icon** always fills its height; a car too long for that is drawn smaller, whole.
- **The results picture** keeps the scale of the game's cars, so a small car is small in it, until a car is longer than the
  picture.
- **The windows** are the faces the car's glass is drawn on ([`windows`](Making-a-car#the-parts)): they show the sky where
  nothing of the car is behind them. An opening without glass shows black in the race icon.
- The exit codes and the log are those of the service area's picture.

### How the program runs here

| Switch | Effect |
| --- | --- |
| `--renderer <gpu \| gl \| software>` | What draws the 3D (`opengl` is read as `gl`). `gpu` (the default): the GPU API first, then OpenGL 3.3, then the software rasteriser, each if the one before does not start. `gl`: OpenGL (desktop only), the rasteriser if it does not start. `software`: the rasteriser only, which needs no GPU and uses several processor cores. On the handheld `gles` is another name for `gpu`. Any other value stops the program before anything loads, with the names that are valid. The switch wins over the environment variable `RC2K_RENDERER`, and that over the renderer the advanced page keeps in `var/rc2k.toml`. The graphics card the GPU renderer uses is chosen on the graphics page (video card row; where the system lists several cards, its software devices such as llvmpipe left out). A renderer chosen on the advanced page while the game runs is swapped in at once (desktop) and then outranks all of these until the program ends. The log's `render:` lines say which renderer started. |
| `--no-mod-hud` | With `--render-replay`: the video leaves out the HUD pieces of the mods in force (without it the video shows those the viewer shows). |
| `--mod-dev` | For mod authors: watch the program files (`.wasm`) of the interface programs of the mods in folders (looked at about once a second); one that changes is loaded again at its next call, in the menus or in a race, and the mod's store is kept. A mod in a zip is not watched, and neither is any other file. A build that fails shows its own notice. See [Testing a mod](Testing-a-mod#6-for-program-authors). |
| `--pointer <mouse \| touch>` | How the pages are laid out for this run: for a mouse and the keys, or for a finger (taller buttons with more room between them, hints that name the slides instead of the keys). Without it the options file's `pointer` is used, and without that the build's own: `touch` on the phones and tablets, `mouse` elsewhere. On a desktop build `touch` only shows the touch layout (the taps themselves are taken by touch builds only); the mouse and the keys still work. Any other value stops the program before anything loads. |
| `--allow-another` | Start although another copy of the program already runs in this folder. Without it the second copy stops at once with a message that names this switch. |
| `--no-mods` | Safe mode: no mod is read or put in force for this run (no program, picture, stage, rally, car, HUD piece or menu entry of any mod), so the game is as shipped. The mods page shows the saved list switched off for the run and refuses changes (as it does adding and removing), with "safe mode: started with --no-mods"; a replay, saved game or network game that needs a mod is refused with its reason. The saved list and mod settings are not changed, so the next start without it is as before. Does not go with `--only-mod`. See [Mods](Mods#safe-mode). |
| `--only-mod <id>` | Only that mod, with the mods it needs (its `depends`), is in force for this run, whatever the mods page says; the saved list is not changed. |
| `--new-mod <id>` | Makes a new mod and ends, without opening the window: the folder `mods/<id>/` with its `mod.toml` and a `README.md`. The id is lower-case letters, digits, `_` and `-`. Nothing that is there is written over: an id that is taken (a folder or a zip) is refused. Run it in the game's folder. What was made and what to do next is printed (on Windows in a message box when the program was not started from a terminal). See [Making a mod](Making-a-mod#starting-a-new-mod). |
| `--mod-name <name>` | With `--new-mod`: the mod's name on the mods page. Without it, the id. |
| `--mod-author <name>` | With `--new-mod`: the author the manifest names. Without it, `Unknown`. |
| `--program` | With `--new-mod`: the mod has a program. A Rust project that builds it is made in `mod_sources/<id>/` in the game's folder, with a build script. Building needs Rust from [rustup](https://rustup.rs) and nothing else. |
| `--project-dir <folder>` | With `--new-mod --program`: the project is made in that folder (which must be empty or not there, and not inside `mods`) instead of `mod_sources/<id>/`. |
| `--check-mod <id>` | Reads the mod `mods/<id>` as a start of the game does, with that mod and the mods it needs in force, starts its programs, prints the log's lines about it and ends, without a window or sound. The exit code is 0 when the game takes the mod, 1 when the mod is refused or a program of it stops, 2 when the check could not be made (no such switch value, not the game's folder). It can run while the game is open; it changes no option and no mod's store, and writes its log to `rc2k_check.log`. See [Testing a mod](Testing-a-mod#check-a-mod-from-the-command-line). |
| `--describe-look <file \| stage>` | Prints a look (time of day, fog, rain) as the settings a `sections.toml` takes, ready to paste, and ends without opening the window: a `.look` or `localdat` file, a stage of the game by number or English name (`43`, `Myherin`), or a level RC2KEdit keeps in the game's folder (`level43`). Run it in the game's folder. See [Course sections](Course-sections#every-setting). |
| `--measure-stage <file>` | With `--stage` and `--mode single`: the stage is driven by the game's computer driver with no window or sound and on a clock of its own (a hundredth of a second a step, nothing drawn), the stage times at its splits and finish are written into the file (a line `ok` with the times, a line `stuck` with the checkpoints it got stuck at for good, each as `checkpoint@stretch`, the stretch being how many timed places the car had crossed), and the program ends. To time a stage for every class, run it once in a car of each class (`--car`) and once with `--stage-set arcade`; the same stage always gives the same times. Nothing is saved: records, options and the game's data stay as they were. |
| `--stage-id <id>` | With `--measure-stage` and `--only-mod`: the stage of that mod to drive (its folder's name in `stages/`). The run lists it as the first stage of a rally of its own, so `--stage 7-1` chooses it. |
| `--instance <1 .. 8>` | Run as that numbered instance of the folder, beside the others, with nothing written by two at once: its own lock (`rc2k.lock`, `rc2k.lock.<n>`; a taken one stops the start), log (`rc2k-<n>.log`) and, from 2 up, its own `var` and `savedata` folders in `instances/<n>/` (the options, best times, saved games, replays, snapshots, the game's log and the debug window's layout). The first start of an instance copies the folder's `var` files (not the game's log) so it begins with the same options; its `savedata` begins empty. Shared and read only: the game's `files`, films and languages. Shared and to be told apart by the player: the network port (give each hosting instance its own with `--port`), the controllers and the sound device. `--instance 1` is the folder's own folders. |
| `--game-data <folder \| zip>` | Where to take the game's data from when the program's folder has none. Without it, the first-run page opens (see below). |

![The first-run page: "This folder has no game data", two buttons, Pick a folder and Pick a zip file, and Esc: quit](images/first-run-page.png)

**First run.** A program started in a folder with no game data (no `files/d/gfx/jade.bun`) opens a
page that asks for the game: pick a folder or a zip file on disk, or drop one on the window
(nothing is downloaded). A folder that holds an installed game (its `files`, `var` with the
installation record) is entered and the game runs in it as it is; a folder in the download / CD
layout is entered and the installer runs on it; a zip is first unpacked into
`rally-championship-source` in the user's data folder (`$XDG_DATA_HOME`, `%LOCALAPPDATA%`,
else `~/.local/share`) and then treated as a folder. The game's folder may be up to three levels inside
what was picked. Zips over 4 GB (zip64), encrypted ones and a name that would leave the unpacking
folder are not read. On iOS there is no page: the app writes `Put the game here.txt` into its Documents folder (so the Files app lists Rally Championship under On My iPhone) and a message box says to copy the game's folder or a zip there and start again. The web build has its own page in the browser.

**Two copies in one folder.** The first copy holds a lock on `rc2k.lock` in the game's folder
while it runs (the system lets it go when the program ends, even if it crashes); a copy that
finds the lock taken stops. With `--allow-another` the copy starts beside it, takes the next
number (`rc2k.lock.2`, up to eight copies) and, when the log's name was not given, writes
`rc2k-2.log` instead of `rc2k.log`, so it does not empty the first copy's log. What the copies
share, and what to expect:

- The options (`var/rc2k.toml`) are written when a copy ends: **the last copy to quit wins**,
  and what the other copies changed in the options screens is lost.
- Saved games, replays, best times and the game's own log (`var/logfile.txt`) are the same
  files for every copy: a save made in one is not seen by a copy that has already read the
  folder, and the later write replaces the earlier. The last race's replay is the exception: a
  copy beside the first (`--allow-another`) keeps it in `var/tmprpl.<number>`, so two copies'
  races (a network race on one machine, say) never write one file.
- Only one copy at a time can host a network game on the default port; the others can join it
  (this is how two copies of the game play each other on one machine).
- A second window needs its own place on the screen and its own sound: the copies do not
  coordinate either.

For two copies that must not touch each other's options and saves, use two game folders.

### The options files' switches

| Switch | Effect |
| --- | --- |
| `--load-old-options` | Read the options from the original's file, `var/ral.dat`, whatever the new file holds. |
| `--save-old-options` | Write the original's file as well when the options are saved. |

See "Options" below.

### The original's switches

The 1999 program's own switches are still read. A switch is recognised by its first two
characters.

| Switch | Effect |
| --- | --- |
| `-v` | Shows the version in a box and ends. |
| `-a` | No sound. |
| `-u` | Uninstalls the game in this folder ([Installing the game](Installing-the-game)). |
| `-p`, `-i` | The 1999 installer's own switches. They are passed over: the program does nothing for them. |
| `-c 1`, `-c 2` | In 1999, told the game to pass over the second or the first 3D card. Still read, but today's renderers do not choose between cards. |

## Options

The game's options (screen modes, sound volumes, players, controls, unlocked cars) are set in
the game's own options screens and saved when each of those pages is left (and when the program
ends), so a crash or a killed process keeps the changes made in the pages already left. The review
menu after a stage opens the options too: audio, display, the players' details (names, controllers,
buttons, visual preferences) and the cars' specifications; what a race fixes (the number of players,
the cars) is not changed there.

| File | What it is |
| --- | --- |
| `var/rc2k.toml` | This program's options file: text, one table per area (`display`, `sound`, `network`, a table for each player and others), the values readable (names as texts, the saved connection as a GUID). Read at start, written when the options are saved. A file that is not valid text of this kind (a hand edit gone wrong) is told as damaged, copied to `var/rc2k.toml.damaged`, and written anew from the defaults at the next save. |
| `var/ral.dat` | The original program's options file. Read only when `var/rc2k.toml` does not exist yet (its values are brought over and the new file is written at once), or with `--load-old-options`. Written only with `--save-old-options`. |
| `var/ral.cfg` | Switches as `name=value` lines, read at start and never written by the game: the log level, skipping the films, physics tuning. |

The layouts are on [Options files](Options-files) and [Settings files](Settings-files).

![The options menu: nine items, the last three being the ones this game adds](images/options-page.png)

*The last three items are this game's own: "avançado" (advanced), "código de gravação" (save code) and "mods". The picture is of the game in Portuguese; the pages look the same in every language.*

### The opponents' cars

Two rows of the advanced page's second part say which cars the computer drivers of the arcade and of a network
race drive. Both start as the original game has them, and a change counts from the next race.

| Row | Values | What it does |
| --- | --- | --- |
| different opponent cars | 3 (the original's), 4, 5 | How many different cars the arcade's opponents drive (the bots of a network race are all different). When fewer cars can be drawn, the race has as many as there are. |
| opponents | as the original, same category, similar pace, any car | "As the original": the game's own cars near yours in its order of cars, drawn as the original draws them. "Same category": cars of your car's class (A8 to A5) or of its mod's category; when there are too few, those nearest to yours in speed fill up. "Similar pace": cars about as fast as yours, whatever their class. "Any car": any car you could choose yourself for the arcade, the mods' cars and a cheat's car while its cheat is on. In the arcade each new go at a level draws other cars, and they stay your rivals for all the level's stages. |

- With 3 and "as the original" an arcade race has exactly the original's opponents.
- "Same category" and "similar pace" draw from the same cars as "any car". Three of the cheats' cars are never drawn for
  their pace, as their figures say nothing of how fast they go.
- A network race takes the host's "opponents" row ([Network play](Network-play)).
- A replay keeps what its race had, whatever the rows say when it is watched.
- In `var/rc2k.toml`: `opponent_kinds` (3 to 5) and `opponents` (0 as the original, 1 same category, 2 similar pace, 3 any car) in `[display]`, left out while they are the original's.

The options menu's **Save code** page shows the player's saved games, car set-ups and best times as text and as QR codes, copies it,
and takes one in from the clipboard or a camera: [Save code](Save-code).

## Environment variables

These are useful to anyone (`RC2K_RENDERER` has a switch of its own, `--renderer`, which wins):

| Variable | Effect |
| --- | --- |
| `RC2K_RENDERER` | Same as `--renderer`, which outranks it: `software` draws with the software rasteriser instead of the GPU. `gl` asks for OpenGL (desktop). `gpu` (or nothing) is the default: the GPU API first, then OpenGL, then the rasteriser. On the handheld `gles` means the same as `gpu`. An unknown value is noted in the log and ignored. |
| `RC2K_MONITOR_SIZES`, `RC2K_DESKTOP_SIZE` | `WxH` lists (comma separated) and one `WxH`: stand in for the display's modes and desktop size in the graphics page's resolution list, for trials on a machine without that display. |
| `RC2K_NO_ERROR_DIALOG` | Any value: an error that ends the program is not shown on a panel waiting for a key; the program ends at once. For unattended runs. (Builds made with the `remote` feature show the panel only when `RC2K_ERROR_DIALOG` is set.) |
| `RC2K_STEAM_LIBRARY`, `RC2K_STEAM_OFF` | The first names the file of Valve's Steam library to load, tried before the program's folder and the system's path ([Network play](Network-play#playing-through-steam)). With the second set, Steam's library is not loaded at all (in builds made with the `remote` feature). |
| `RC2K_FRAMES` | A number: the program ends itself after that many pictures and leaves the last one in `rc2k_frame.raw`. For quick automated checks. |

The rest are diagnostics for people working on the code. They change nothing unless set.

| Variable | Effect |
| --- | --- |
| `RC2K_PROFILE` | Starts a sampling profiler. Windows: samples go to `rc2k_profile.txt` beside the log. Handheld: `profile.txt` every 5 seconds. |
| `RC2K_MIRROR_BESIDE`, `RC2K_PLAYERS_BESIDE` | `0` turns off drawing the mirror (or the two players' views) on separate threads; any other value turns it on. By default it is on with two or more processor cores. |
| `RC2K_CAR_PART` | `0` turns off drawing the player's car as a separate piece of its view. |
| `RC2K_FACE_RUNS` | `0` draws the course's sorted faces on the view's thread alone; a number cuts every such list into that many runs (with `RC2K_DRAW_SERIAL` any number, one after another). Unset: runs as the idle drawing threads allow. |
| `RC2K_DRAW_SERIAL` | Draws the threaded parts one after another on the game's thread, to tell threading problems from merging problems. |
| `RC2K_VIEW_CUTS` | A developer switch: a comma list of the view's cuts to turn off, `cells`, `hidden`, `corners` (what is left out by where the view looks; `sight` is the three), `distance` (the far cells' limit) and `depth` (the far depth every polygon is clipped at; `all` is the five), to draw frames with and without them and compare. The picture's lighting changes with what is drawn, so compare by day. Unset, the game cuts as always. |
| `RC2K_MIRROR_ALWAYS` | Draws the rear-view mirror in every view, replays included, whatever the options say. |
| `RC2K_2D_QUADS` | `0`: the menus' 2D is uploaded as pixels instead of being drawn by the GPU as rectangles. |
| `RC2K_2D_CHECK`, `RC2K_QUAD_CHECK`, `RC2K_CANVAS_CHECK`, `RC2K_BACKGROUND_CHECK`, `RC2K_CHECK_SAME`, `RC2K_FRAME_VIEW_CHECK` | Self-checks of the drawing: the picture is made two ways and compared, with differences logged. |
| `RC2K_DUMP` | Writes a frame's drawing commands to a file. |
| `RC2K_GPU_CUT` | A list of names (`fog`, `alpha`, `tex`, `blend`, ...): each removes one kind of GPU work, to see what it costs. The picture is wrong under a cut. |
| `RC2K_GPU_TIME` | A number n: every n-th frame, measure how long the GPU still needed after the last command. |
| `RC2K_BREAKS_DUMP`, `RC2K_SEETHRU_AREA`, `RC2K_SEETHRU_DUMP` | Measurements of the handheld's OpenGL ES drawing. |
| `RC2K_BATCH_DUMPS` | Read by the batching tests (not the game): a folder of `RC2K_DUMP` files (`.bin`), each batched the ways the game does, timed and checked to give the same batches with and without the shortcut for a fan drawn like the one before. |
| `RC2K_STAGE_TIMES` | Handheld and phone builds: add the game's stage times (logic, scene, sound) to the log's five-second lines. Unset, no clock is read for them. The debug window's Profiler tab times them whenever it is open. |
| `RC2K_MIX_WAV` | With a remote build: the sound mixed in a race (fixed 20 ms turns, as `RC2K_MIX_HASH`) written to this WAV file (16-bit stereo, 44100 Hz), to listen to without an audio device. |
| `RC2K_SIM_HASH`, `RC2K_SIM_CHUNKS`, `RC2K_FAN_HASH`, `RC2K_SOUND_HASH`, `RC2K_MIX_HASH`, `RC2K_COURSE_HASH` | Log a running hash of the simulation, the drawing commands, the sound commands, the mixed sound or the loaded course, to compare two runs. |
| `RC2K_DIR` | Web build only: the folder the game's files are in. |

In the web build the page's address sets them: `?env=NAME=VALUE`, repeated for each one (for example `index.html?env=RC2K_LOAD_TIMES=1`), only on `localhost` / `127.0.0.1` or with the console switch `localStorage.rc2kDev = "1"`: a hosted page ignores them otherwise.

Builds made with the `remote` feature (for automated tests, see [Testing](Testing)) read a few
more: `RC2K_REMOTE`, `RC2K_REMOTE_STICK`, `RC2K_HELD_RACE`, `RC2K_SPEED`, `RC2K_SLOW_FRAMES`,
`RC2K_SHOT_CLOCKS`, `RC2K_HELD_SHOTS`, `RC2K_MANGLE`, `RC2K_LOAD_TIMES`, `RC2K_LOSE_FRAMES`,
`RC2K_FAIL_RENDERER`, and for a `--measure-stage` run `RC2K_MEASURE_PACE` (the speed the
computer driver wants round the bends, in per cent of the game's, 50 to 400) and
`RC2K_MEASURE_TRACE` (a file that gets a line for each step of the stage: the stage time, the
car's place, its speed along and across itself, throttle, brake, gear, the surface under its
first wheel, its checkpoint). Ordinary builds ignore them.

## The logs

| File | What it holds |
| --- | --- |
| `rc2k.log` (or the name given on the command line) | The program's own log: which renderer started, what a launch asked for, and why the program ended if it ended on an error. Written anew at each start. |
| `var/logfile.txt` | The game's log, as the 1999 program wrote it: the date, the version, what it found out about the machine, then the game's own messages. Written only when the `logfile` setting in `var/ral.cfg` turns it on. |

See [Log files](Log-files) for more.

### Reporting a problem

Send:

- `rc2k.log` from the run that went wrong (it is overwritten at the next start, so copy it
  first), and `var/logfile.txt` if there is one;
- your system, and which build you used (a release, or the commit you built);
- what you did. If it happened in a race, the last race's replay, `var/tmprpl`, is often enough
  to play the problem back ([Replay files](Replay-files)).

When the game stops on an error of its own it shows a report with an error number; the same
number and text are in `rc2k.log`.
