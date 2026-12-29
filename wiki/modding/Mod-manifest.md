# mod.toml

*Category: [Modding](Modding)*

Every mod has a `mod.toml` at its top: the manifest. It names the mod, says what it needs, and declares
what the game cannot work out from the files: the options it offers, its programs and its pieces of HUD.
This page has every key, its limits and what the game says when one is wrong.

## The smallest manifest

<!-- example: manifest -->
```toml
id = "wales-night"
name = "Wales at night"
version = "1.2.0"
author = "A. Driver"
```

## Every key

One manifest with every key there is but `default_language` (in the table below). No mod needs them all; the parts are explained below.

<!-- example: manifest -->
```toml
id = "wales-night"                  # the folder's name (or the zip's, without .zip)
name = "Wales at night"             # what the mods page shows
version = "1.2.0"                   # major.minor.patch
author = "A. Driver"
description = "Night versions of the Welsh stages."
game = ">= 0.1"                     # the least version of the game it runs on
depends = { wales = ">= 1.0", signs = ">= 2.1.3" }   # mods that must be on, with their least versions

[[settings]]                        # an option on the mod's page: a switch
id = "moon"
label = "Full moon"
kind = "switch"
default = false

[[settings]]                        # a slider
id = "fog"
label = "Fog"
kind = "slider"
min = 0
max = 10
step = 2
default = 4

[[settings]]                        # a choice
id = "sky"
label = "Sky"
kind = "choice"
choices = [{ id = "clear", label = "Clear" }, { id = "cloud", label = "Cloudy" }]
default = "clear"

[[files_if]]                        # files used while a setting has a value
setting = "moon"
value = true
folder = "variants/moon"

[[programs]]                        # a program that builds the course a race is driven on
file = "programs/builder.wasm"
api = 1
kind = "course_builder"

[[programs]]                        # the mod's interface program
file = "programs/night_hud.wasm"
api = 1
kind = "interface"

[[hud_pieces]]                      # a piece of HUD the interface program draws
id = "clock"
name = "Night clock"
per_player = true
default_on = true
options = ["players", "scale", "x", "y"]

[[hud_pieces]]                      # a piece drawn in place of one of the game's
id = "bar"
name = "Night progress bar"
replaces = "progress_bar"
races = "own"                       # only in races on a course this mod's builder made
```

## The keys of the mod itself

| Key | Needed | Rule |
| --- | --- | --- |
| `id` | yes | Lower-case letters, digits, `_` and `-`; 1 to 32 characters; not a Windows device name (`con`, `nul`, `com1` ...: `` id `con`: an id cannot be a Windows device name (`con`, `nul`, `com1`...) ``). It is the folder's name, and what options, replays, saved games and records call the mod. |
| `name` | yes | 1 to 200 characters, no control character. The mods page has room for 28 characters (27 from the tenth mod of the list); a longer one ends with two dots there. |
| `version` | yes | Three numbers, `major.minor.patch`. Nothing else: no `v`, no `-beta`. |
| `author` | yes | 1 to 200 characters, no control character. |
| `default_language` | no | The language of `lang/` shown to a player whose own the mod lacks (default `en`); it needs a file ([Mod texts](Mod-texts)). |
| `description` | no | Up to 200 characters, no control character. The mod's page wraps it into at most three lines. `name` and `description` may name a key of the mod's texts (`text:name`, see [Mod texts](Mod-texts)). |
| `game` | no | `">= 0.1"` or `">= 0.1.2"`: the least version of the game. One to three numbers; a part left out is 0 (`">= 1"` is 1.0.0). |
| `depends` | no | A table of mod ids, each with a least version written as for `game`; 32 at most. |

**`game`.** The game's version is the number in its `Cargo.toml`. A mod that asks for more is
refused: `the mod needs the game >= 9.0.0, this is the game 0.1.0`. A mod that uses a key of a later
game says so with `game`: it is compared before anything else of the mod is read, so an older game names the version
instead of the key it does not know.

### `depends`

`depends = { sample_track = ">= 1.0" }` says the mod needs `sample_track`, at 1.0.0 or later, switched on.

- The need is always "at least". There is no upper bound and no exact version.
- A mod is loaded **after the mods it needs**, whatever the order of the mods page. Its files come after
  theirs, and its rallies can name their stages.
- When a need is not met, the mod is **left out**: it shows as refused, with the reason, and comes back by
  itself when the need is met.

  | The needed mod | The reason ends |
  | --- | --- |
  | is not in `mods` | `needs the mod sample_track (>= 1.0.0), which is not installed` |
  | is switched off | `..., which is off` |
  | is refused | `..., which is refused (<its reason>)` |
  | was itself left out | `..., which is left out (<its reason>)` |
  | is too old | `needs the mod sample_track (>= 1.2.0), but its version is 1.1.0` |

- Mods that need each other in a ring are all left out, with the ring named (`a -> b -> a`).
- A mod cannot need itself: `mod.toml: depends: a mod cannot depend on itself`.
- A mod's section of the debug window reaches the courses of the mods that need it. So does a HUD piece that replaces
  one of the game's and has `races = "own"`: it is drawn in races on a course the mod's own program built, or a
  program of a mod that needs it ([Interface programs](Program-interface)).

The manifest is not part of a mod's fingerprint, but for what it declares of the settings that change play and
their `files_if` ([Settings and variants](Mod-settings)): `name`, `version`, `game` and `depends` never change it.
`game` and `depends` decide whether a mod is in force, and what it holds decides how it plays.

## `[[settings]]` and `[[files_if]]`

Up to five options, each a switch, a slider or a choice, and folders of files that go with a value. They
have a page of their own: [Settings and variants](Mod-settings).

## `[[programs]]`

A table for each WebAssembly module of the mod ([Mod programs](Mod-programs)).

| Key | Needed | Rule |
| --- | --- | --- |
| `file` | yes | The module's path in the mod. It ends with `.wasm` and must be a file of the mod, at most 64 MB. |
| `api` | yes | The version of the API the module was built for: 1. It must be what the module's own `rc2k_api` answers. |
| `kind` | no | `"course_builder"` (when left out) or `"interface"`. |

- A mod has at most **one** interface program, and at most **one** course builder: a rally
  names the builder by its mod (`<mod>:course_builder`).
- One file may be listed once for each kind, so one module can be both.
- What a HUD piece is told of the race is not in the manifest: the program says it where it gives the piece's function
  ([Interface programs](Program-hud#what-a-frame-is-told)).

## `[[hud_pieces]]`

The pieces of HUD the mod's interface program draws ([Interface programs](Program-hud#hud-pieces)).
A mod that lists pieces must have an interface program, and the program must have a handler for each.

| Key | Needed | Rule |
| --- | --- | --- |
| `id` | yes | 1 to 32 characters: lower-case letters, digits and `_ . : / -`; no piece twice. |
| `name` | yes | What the HUD page calls it: 1 to 200 characters. It may be a key of the mod's texts, `text:<key>` ([Mod texts](Mod-texts)). |
| `per_player` | no | `true`: drawn once for each player's view. `false` (when left out): once, over the whole screen. |
| `default_on` | no | Whether it is shown before the player chooses. `true` when left out. |
| `replaces` | no | The piece of the game's HUD it is drawn instead of: one of the ids below. Two pieces of a mod cannot replace the same one. |
| `races` | no | The races the piece is drawn in: `"all"` (when left out), every race and replay, or `"own"`, only races on a course the mod's own builder made, or a builder of a mod that needs this one. |
| `options` | no | The rows the piece has on the HUD page, from `"players"`, `"scale"`, `"x"`, `"y"`. Left out: all four, or `"players"` alone for a piece that `replaces` one, which sits where that one sits. An empty list is refused. |

A mod has at most 12 pieces, and their rows together at most 12 (a piece that replaces one of the game's has one row).

### The game's pieces a piece may replace

`replaces` takes one of fifteen ids. Where each piece sits, how large it is and which input carries what it shows are in [Interface programs](Program-hud#replacing-a-piece-of-the-games-hud).

| `replaces` | The game's piece |
| --- | --- |
| `progress_bar` | The bar along the top: the stage in parts, with a marker for each car. |
| `rev_counter` | The rev counter: the dial's face and its needle. |
| `gear` | The gear: its frame and the digit or letter in it. |
| `speed` | The speed in figures, under the rev counter. |
| `stage_clock` | The stopwatch and the stage time. |
| `splits` | The two clocks on the progress bar's end caps: the rival behind and the rival ahead, with the time between each and the car. |
| `minimap` | The round map at the bottom right, its frame and the markers of the other cars. |
| `driver_panel` | The car's picture and the car's place in the race. |
| `messages` | The message the game shows the driver: the countdown's words, a split time, a warning of damage. Not the pause notice and the question to retire, which are `pause` and `quit_question`. |
| `pace_notes` | The signs of the co-driver's pace notes. |
| `start_lights` | The start lights of the countdown. |
| `pause` | The notice of a paused race: its words and its plate. |
| `quit_question` | The question whether to retire ("Retire? (y/n)"): what is drawn of it; the keys that answer it stay the game's. |
| `tyre_change` | The screen of a roadside tyre change: the backdrop, the wheel turning, what is written round it and the time. |
| `overview_map` | The map of the whole course in the quarter of the screen that a race of three players leaves free. A piece that replaces it needs `per_player = false`. |

**The player's own switch.** A piece that replaces one of the game's is drawn only where the player has the game's own
piece switched on, in the game's HUD options. A piece switched off there is not drawn by the game, and neither is the
piece that stands in for it. The start lights, the pause notice, the question to retire, the tyre change and the overview map have no switch of their
own, so a piece that replaces one of them is drawn whenever the player has the mod's piece on. They are drawn only at times
(the countdown, a paused race, the question asked, a tyre change, a race of three players): the program is called for one only then ([Interface programs](Program-hud#replacing-a-piece-of-the-games-hud)).

**Two mods and one piece.** Only one mod can replace a piece of the game's HUD in every race. When two mods in force
have a piece with `replaces` of the same id and `races = "all"`, the mod later in the order is refused on the Mods page
(the words are on [Why a mod is refused](Mod-refusals)). Switch one of the two off. A piece with `races = "own"` is not part of this: on a
course of its own mod it is drawn in place of another mod's piece that replaces the same one, and on every other course
the other mod's piece is drawn.

## What the game says

Every problem of the manifest refuses the mod. Most reasons start with `mod.toml:`. The ones met
most:

| Reason | Cause |
| --- | --- |
| `mod.toml cannot be read: ...` | There is no `mod.toml` at the mod's top, or it is not text. |
| `mod.toml is longer than 65536 bytes` | The manifest is over 64 KB. |
| `mod.toml: unknown field ...` | A key the game does not know: a typing mistake, or a key of a later game. |
| `mod.toml: missing field ...` | One of `id`, `name`, `version`, `author` is not there. |
| ``mod.toml: id `Night`: ids and names hold only lower-case letters, digits, `_` and `-` `` | A capital, a space or a dot in the id. |
| `mod.toml: the version ... is not major.minor.patch (three numbers)` | `"1.0"`, `"v1.0.0"`. |
| `the folder is named X but the manifest's id is Y: the folder is named by the id` | Rename one of the two. |
| `mod.toml: programs: ...: api 2 is newer than this game runs (it runs 1): the mod needs a newer game` | The module is for a later game. |
| `mod.toml: <list>: at most <n>` | A list is too long. The most: `depends` 32, `programs` 16, `hud_pieces` 12, `settings` 5, `files_if` 80. |
| `the program programs/x.wasm is not there (not built yet?)` | A `[[programs]]` table names a module the mod does not hold: build it, or correct `file`. |
| `mod.toml: programs: a mod has one interface program` | Two `kind = "interface"` tables. |
| `mod.toml: programs: a mod has one course builder` | Two `[[programs]]` tables with `kind = "course_builder"`, or with no `kind`. |
| `mod.toml: hud_pieces: the pieces are drawn by an interface program, which the mod has none of` | Pieces without the program. |
| `` mod.toml: hud_pieces: `<id>`: `races` is `<text>`, which is neither all nor own `` | `races` is written some other way. |

The whole list, with the cure for each, is on [Why a mod is refused](Mod-refusals).

## A manifest the removed stage editor wrote

A mod made by the stage editor the game used to have has a manifest with the id typed there, the same
text as its name, the version `0.1.0`, `the stage editor` as its author and a line of description. Before giving
the mod away, change `name`, `author` and `description`, set the `version`, and add `game`. The `id` stays:
it is the folder's name and what the mod's content is called by.
