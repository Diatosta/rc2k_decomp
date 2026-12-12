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

One manifest with every key there is. No mod needs them all; the parts are explained below.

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

[[programs]]                        # a program that builds courses
file = "programs/builder.wasm"
api = 1
kind = "course_builder"

[[programs]]                        # the mod's interface program
file = "programs/night_hud.wasm"
api = 2
kind = "interface"
hud_inputs = ["speed", "times"]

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

[[legacy_import]]                   # an older file of the game's the mod's editor mode reads once
from = "var/rc2k_joins.toml"
targets = ["wales_fwd", "wales_back"]
```

## The keys of the mod itself

| Key | Needed | Rule |
| --- | --- | --- |
| `id` | yes | Lower-case letters, digits, `_` and `-`; 1 to 32 characters; not a Windows device name (`con`, `nul`, `com1` ...: `` id `con`: an id cannot be a Windows device name (`con`, `nul`, `com1`...) ``). It is the folder's name, and what options, replays, saved games and records call the mod. |
| `name` | yes | 1 to 200 characters, no control character. The mods page has room for 30; a longer one ends with two dots there. |
| `version` | yes | Three numbers, `major.minor.patch`. Nothing else: no `v`, no `-beta`. |
| `author` | yes | 1 to 200 characters, no control character. |
| `default_language` | no | The language of `lang/` shown to a player whose own the mod lacks (default `en`); it needs a file ([Mod texts](Mod-texts)). |
| `description` | no | Up to 200 characters, no control character. The mod's page wraps it into at most three lines. `name` and `description` may name a key of the mod's texts (`text:name`, see [Mod texts](Mod-texts)). |
| `game` | no | `">= 0.1"` or `">= 0.1.2"`: the least version of the game. A part left out is 0. |
| `depends` | no | A table of mod ids, each with `">= major.minor"` or `">= major.minor.patch"`; 32 at most. |

**`game`.** The game's version is the number in its `Cargo.toml`. A mod that asks for more is
refused: `the mod needs the game >= 9.0.0, this is the game 0.1.0`. A mod that uses a key of a later
game says so with `game`, so that an older game names the version instead of the key it does not know.

### `depends`

`depends = { sample_track = ">= 1.0" }` says the mod needs `sample_track`, at 1.0.0 or later, switched on.

- The need is always "at least". There is no upper bound and no exact version.
- A mod is loaded **after the mods it needs**, whatever the order of the mods page. Its files come after
  theirs, and its rallies can name their stages.
- When a needed mod is not installed, is off, is refused, is too old or was itself left out, the mod is
  **left out**: it shows as refused, with the reason (`needs the mod sample_track (>= 1.0.0), which is
  off`), and comes back by itself when the need is met.
- Mods that need each other in a ring are all left out, with the ring named (`a -> b -> a`).
- A mod cannot need itself: `mod.toml: depends: a mod cannot depend on itself`.
- A mod whose HUD piece replaces one of the game's, and its section of the debug window, reach the courses
  of the mods that need it ([Interface programs](Program-interface)).

The manifest is not part of a mod's fingerprint: `game` and `depends` decide whether a mod is in force,
and what it holds decides how it plays.

## `[[settings]]` and `[[files_if]]`

Up to five options, each a switch, a slider or a choice, and folders of files that go with a value. They
have a page of their own: [Settings and variants](Mod-settings).

## `[[programs]]`

A table for each WebAssembly module of the mod ([Mod programs](Mod-programs)).

| Key | Needed | Rule |
| --- | --- | --- |
| `file` | yes | The module's path in the mod. It ends with `.wasm` and must be a file of the mod, at most 64 MB. |
| `api` | yes | The version of the API the module was built for: 1 or 2. It must be what the module's own `rc2k_api` answers. |
| `kind` | no | `"course_builder"` (when left out) or `"interface"`. |
| `hud_inputs` | no | Only for an interface program: the parts of the race its HUD pieces are told of, from `"damage"`, `"speed"`, `"times"`, `"position"`, `"course"`. A part not asked for is empty. |

- An interface program needs `api = 2`.
- A mod has at most **one** interface program, and any number of course builders.
- One file may be listed once for each kind, so one module can be both.

## `[[hud_pieces]]`

The pieces of HUD the mod's interface program draws ([Interface programs](Program-interface#hud-pieces)).
A mod that lists pieces must have an interface program, and the program must have a handler for each.

| Key | Needed | Rule |
| --- | --- | --- |
| `id` | yes | 1 to 32 characters: lower-case letters, digits and `_ . : / -`; no piece twice. |
| `name` | yes | What the HUD page calls it: 1 to 200 characters. |
| `per_player` | no | `true`: drawn once for each player's view. `false` (when left out): once, over the whole screen. |
| `default_on` | no | Whether it is shown before the player chooses. `true` when left out. |
| `replaces` | no | The piece of the game's HUD it is drawn instead of. The one id there is: `"progress_bar"`. Two pieces of a mod cannot replace the same one. |
| `options` | no | The rows the piece has on the HUD page, from `"players"`, `"scale"`, `"x"`, `"y"`. Left out: all four, or `"players"` alone for a piece that `replaces` one, which sits where that one sits. An empty list is refused. |

A mod has at most 3 pieces, and their rows together at most 12.

## `[[legacy_import]]`

An older file of the game's own, in the player's `var` folder, whose content moved into a mod. The game
reads it once and hands its text to the mod's editor mode
([Editor modes](Program-editor-modes)). The mod never sees a path.

| Key | Needed | Rule |
| --- | --- | --- |
| `from` | yes | `"var/<name>"`. The only name there is: `var/rc2k_joins.toml`, the joins of the connected rally. No other file of the player's can be named. |
| `targets` | yes | 1 to 64 editor targets the file is read for, each 1 to 48 characters of `a-z`, `0-9`, `_` and `-`. |

At most 2 tables; the file is read up to 4 MB; the mod must have an interface program.

The file itself is at most 64 KB, and holds at most 16 `[[programs]]` and 80 `[[files_if]]` tables
(`mod.toml: <list>: at most <n>`).

## What the game says

Every problem of the manifest refuses the mod, with a reason that starts with `mod.toml:`. The ones met
most:

| Reason | Cause |
| --- | --- |
| `mod.toml cannot be read: ...` | There is no `mod.toml` at the mod's top, or it is not text. |
| `mod.toml: unknown field ...` | A key the game does not know: a typing mistake, or a key of a later game. |
| `mod.toml: missing field ...` | One of `id`, `name`, `version`, `author` is not there. |
| `mod.toml: id ...: ids and names hold only lower-case letters, digits, _ and -` | A capital, a space or a dot in the id. |
| `mod.toml: the version ... is not major.minor.patch (three numbers)` | `"1.0"`, `"v1.0.0"`. |
| `the folder is named X but the manifest's id is Y: the folder is named by the id` | Rename one of the two. |
| `mod.toml: programs: ...: api 3 is not one this game runs (it runs 1..=2)` | The module is for a later game. |
| `mod.toml: programs: a mod has one interface program` | Two `kind = "interface"` tables. |
| `mod.toml: hud_pieces: the pieces are drawn by an interface program, which the mod has none of` | Pieces without the program. |

The whole list, with the cure for each, is on [Why a mod is refused](Mod-refusals).

## The manifest the stage editor writes

A mod the [stage editor](Stage-editor) makes gets a manifest with the id typed in the editor, the same
text as its name, the version `0.1.0`, the editor as its author and a line of description. Before giving
the mod away, change `name`, `author` and `description`, set the `version`, and add `game`. The `id` stays:
it is the folder's name and what the mod's content is called by.

Code: `rc2k_core/src/mods/manifest.rs` (the keys and their checks), `rc2k_core/src/mods/setting_def.rs`
(settings and variants), `rc2k_core/src/mods/id.rs` (ids), `rc2k_core/src/mods/depends.rs` (the needs and
the order), `rc2k_core/src/stage_edit/mod_folder.rs` (the editor's manifest).
