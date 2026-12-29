# Settings and variants

*Category: [Modding](Modding)*

A mod may offer the player options: a switch, a slider, a choice. Each has a row on the mod's page of the
mods list. A value can bring files with it (a *variant*: a folder of files used while the setting has that
value), and a rally can read one as a rule. This page has the two tables of `mod.toml` that declare them,
the file the values are kept in, and what a setting does to replays and records.

## A whole example

A mod with a night texture behind a switch, a slider no file goes with, and a choice of two skies:

```
mods/wales-night/
  mod.toml
  files/a/TX0001.PCX                       the mod's own texture
  variants/moon/files/a/TX0001.PCX         used instead while "moon" is on
  variants/cloud/files/a/TX0002.PCX        used while "sky" is "cloud"
```

<!-- example: manifest -->
```toml
id = "wales-night"
name = "Wales at night"
version = "1.2.0"
author = "A. Driver"

[[settings]]
id = "moon"                 # what the saved values and the replays call it
label = "Full moon"         # what the page shows
kind = "switch"
default = false

[[settings]]
id = "grip"
label = "Grip"
kind = "slider"
min = 0
max = 10
step = 2                    # 1 when left out
default = 4

[[settings]]
id = "sky"
label = "Sky"
kind = "choice"
choices = [{ id = "clear", label = "Clear" }, { id = "cloud", label = "Cloudy" }]
default = "clear"

[[files_if]]
setting = "moon"
value = true
folder = "variants/moon"

[[files_if]]
setting = "sky"
value = "cloud"
folder = "variants/cloud"
```

## `[[settings]]`

| Key | Needed | Rule |
| --- | --- | --- |
| `id` | yes | Lower-case letters, digits, `_` and `-`; 1 to 48 characters; no id twice. |
| `label` | yes | What the page shows: 1 to 200 characters, no control character. It may be a key of the mod's texts, `text:<key>` ([Mod texts](Mod-texts)), as a choice's `label` may. |
| `kind` | yes | `"switch"`, `"slider"` or `"choice"`. |
| `default` | yes | One of the setting's values: `true` or `false`, a whole number, a choice's id. |
| `min`, `max` | a slider | Whole numbers within 1 000 000 of zero, `min` less than `max`. |
| `step` | no, a slider only | 1 or more; 1 when left out. `max` is a whole number of steps from `min`, and so is `default`. |
| `choices` | a choice | 2 to 16 tables of `id` (as a setting's id) and `label`, stepped through in this order; no id twice. |

A mod declares at most **five** settings. A key the kind does not have (a `min` on a switch) is refused, as
is any key not in this table.

## `[[files_if]]`

A table names a folder of the mod whose files stand in while a setting has a value.

| Key | Needed | Rule |
| --- | --- | --- |
| `setting` | yes | The id of one of the mod's settings. |
| `value` | yes | A value of that setting, written as its kind is: `true` / `false` with no quotes, a number of the slider, a choice's id in quotes. |
| `folder` | yes | A folder of the mod: lower case, `/` between the parts. Not the same as, and not inside, the folder of another table. |

- The folder holds files laid out **as the mod's own tree**: `variants/moon/files/a/TX0001.PCX` stands for
  `files/a/TX0001.PCX`.
- A file of it may stand for a file under `files/` or `srclvls/`, or for a picture of one of the mod's
  stages (`variants/blue/stages/flat/tx0902.pcx`). A file that stands for anything else refuses the mod.
- While the value holds, the variant's file is used before the mod's own file of that path and before the
  game's. The mod need not hold the file itself: a variant may replace a file of the game's directly.
- A setting may have several tables, one for each value that brings files. A value with no table brings
  none.
- Any folder name will do; `variants/<name>` is only the habit.
- A mod has at most 80 `[[files_if]]` tables.

## The page

On the mods page, Enter on a mod with settings, HUD pieces or menu entries opens its page, and so does Enter
on a refused mod. Any other mod is switched on or off by Enter.

- The first row is the mod itself. Then a row for each setting, in the manifest's order.
- Left and right, or Enter, step a value: a switch turns over, a slider stops at its ends, a choice goes
  round.
- A value takes effect **at once**. A setting that picks files reads the mod's files again, as switching a
  mod does; a setting no files go with changes at once without reading anything.
- The button "defaults" asks, then sets every setting of the mod, and every choice of its HUD page, back.
- The mod's `description` is under the rows.
- A mod with HUD pieces has a row "HUD pieces" after its settings, and a mod whose program adds menu
  entries a row "menu entries" ([Interface programs](Program-interface)).

## Where the values are kept

Each mod's values are in a file of its own in the game's folder, `var/mods/<mod id>/settings.toml`
([what the game keeps for a mod](Mods#what-the-game-keeps-for-a-mod)): the file's `format`, then a key
for each setting that was changed. This is `var/mods/wales-night/settings.toml`:

<!-- example: values -->
```toml
format = 1

[values]
moon = true
grip = 6
sky = "cloud"
```

- A mod no setting of which was ever changed has no file; "defaults" takes the file away again.
- The file stays when the mod's files are taken out of `mods` by hand, so the mod put back has its
  values again. "Remove a mod" on the mods page deletes it with the mod.
- A value the mod no longer allows is not used: the setting has its default, the log says so, and the
  value stays in the file.
- A file that is not values, or of another `format`, is kept beside it as `settings.toml.bad`, and
  every setting of that mod has its default until one is changed. The log says why.
- The log names the values in force at the start: `mods: settings in force: sample_track.blue=false`.

## Settings that change play

A setting **changes play** when its value reaches a race. That is worked out from the mod's files; the
manifest does not say it. A setting changes play when:

- a folder of its `[[files_if]]` holds a file that counts as behaviour
  ([looks and behaviour](Mod-folder#looks-and-behaviour)): a course, a table, a picture of a stage of the
  mod; or
- a rally of the mod reads it: `"@id"` in the rally's `[course.rules]` or `[course.args]`
  ([below](#a-rally-rule-bound-to-a-setting)).

Any other setting is a look: one whose folders hold only textures, sounds and films, and one that only the
mod's programs read. A program may read every setting of its mod ([below](#reading-a-setting-from-a-program))
and the reading never counts, because whatever a program does to a race is kept with the race itself:

| What a program can do with a value | Where it is kept |
| --- | --- |
| Draw a HUD piece, fill a page or a menu entry | Nothing of the race: only the drawing changes. |
| Start a race (`StartRace`): its stage, car, field, look, rain or snow, set-up | In the race. A race whose cars or field differ from what the game's menus could start, or with a look or a rain or snow of its own, enters no records; a replay keeps its look, rain or snow and each car's modifiers. |
| Repair or set up the car at a rally's service | In the car, as the player's own service would leave it, within the same time; a replay keeps each car's state. |
| Set one of the game's options (`SetGameOption`) | The option is the player's, as if set on the game's options pages. |
| Give a course builder a value | Only through a rally's `"@id"`, which makes the setting one that changes play. |

A setting that changes play counts four ways:

| Where | What happens |
| --- | --- |
| The mod's fingerprint | The declaration (kind, range, choices, default) is in it. A mod whose options changed is not the mod a replay was made with. |
| Replays and saved games | The value is kept with them, and they are played with that value whatever the player has chosen. The player's own value is back afterwards. |
| Records | The mod's rallies and stages keep their records for each combination of values. |
| Network games | The host's values are every player's for the session. |

A look counts in none of them: each player has their own value, in a replay and in a network game too.

In the example above no setting changes play: `moon` and `sky` bring only textures, and nothing reads `grip`
but a program. In the next example `wear` and `fresh_tyres` change play, as a rally reads them.

## A rally rule bound to a setting

A rally whose course a program builds may read a rule from a setting of its mod, with `@` and the
setting's id ([Rallies and cars](Mod-rallies-and-cars)):

<!-- example: manifest -->
```toml
id = "long_wales"
name = "Long Wales"
version = "1.0.0"
author = "A. Driver"
depends = { connected = ">= 1.3" }

[[settings]]
id = "wear"
label = "Damage"
kind = "choice"
choices = [{ id = "stage", label = "As one stage" }, { id = "full", label = "Full" }]
default = "stage"

[[settings]]
id = "fresh_tyres"
label = "Tyres change with the stage"
kind = "switch"
default = false
```

<!-- example: rally mod=long_wales id=wales -->
```toml
name = "Long Wales"
description = "The six Welsh stages as one drive."

[course]
program = "connected:course_builder"

[course.rules]
damage = "@wear"            # a choice whose ids are among stage, third, half, full
tyres = "@fresh_tyres"      # a switch

[[stage]]
course = 41

[[stage]]
course = 42

[[stage]]
course = 43

[[stage]]
course = 44

[[stage]]
course = 45

[[stage]]
course = 46
```

The player's choice is read when the stage is chosen. The mod must declare the setting, of the right kind;
a rally that names one it does not have refuses the mod with the reason. The rally reads both settings, so
both change play.

The builder's own arguments may be bound the same way. A value of `[course.args]` may be a whole number, a switch or
`"@id"`: a setting of the rally's own mod. The value the builder is given is the setting's value when the rally is
picked: a switch 1 or 0, a slider its number, a choice the number of the chosen choice, counted from 0. The number is
kept with replays and with the kept build, as a rule bound to a setting is, so a replay is built with the value it was
raced with. A setting the mod does not declare refuses the rally file:
`` `course.args.stage` is bound to `@which`, which the mod does not declare ``.

<!-- example: part -->
```toml
[course.args]
stage = "@which"            # a choice setting: the builder is given 0, 1, ... for the choice picked
```

## Reading a setting from a program

Every interface program of a mod can read the mod's own settings, with the values the player chose (or the
defaults), and never another mod's. All its handlers read them the same way, as a `Settings`
(`rc2k_program::query::Settings`), by the setting's `id`:

| Handler | Where the settings are |
| --- | --- |
| A HUD piece | in its input: `frame.settings` |
| Any other (menus, pages, races) | `guest::settings()` |

| Read | Gives |
| --- | --- |
| `settings.switch("id")` | `Some(true)` or `Some(false)` for a switch |
| `settings.number("id")` | the number of a slider |
| `settings.choice("id")` | the place of the chosen choice in `choices`, from 0 |

Each gives `None` when the mod has no setting of that id and kind. A value does not change while a handler
runs: when the player changes a setting, the game starts the mod's program again.

A course builder is not told the settings: a rally gives it a value as an argument (`"@id"` in
`[course.args]`, above).

A mod with a switch that hides the computer's cars on its map:

<!-- example: manifest -->
```toml
id = "my_map"
name = "My map"
version = "1.0.0"
author = "A. Driver"

[[settings]]
id = "show_computer_cars"
label = "Show the computer's cars on the map"
kind = "switch"
default = true

[[programs]]
file = "programs/my_map.wasm"
api = 1
kind = "interface"

[[hud_pieces]]
id = "map"
name = "Map"
per_player = true
replaces = "minimap"
```

and its piece:

```rust
fn draw_map(frame: HudFrameIn) -> Result<Vec<DrawCmd>, Failure> {
    let Some(map) = &frame.map else {
        return Ok(Vec::new());
    };
    // The player's choice; the manifest's default (on) if the switch cannot be read.
    let show_computer_cars = frame.settings.switch("show_computer_cars").unwrap_or(true);
    let mut drawing = Vec::new();
    for car in &map.cars {
        // The players' cars always show; the computer's only while the switch is on.
        if !car.driver.is_human() && !show_computer_cars {
            continue;
        }
        // ... a dot where the car is, in `car.marker_color` (the game's colour for a player's car)
    }
    Ok(drawing)
}
```

Nothing reads `show_computer_cars` but the program, so it is a look: it splits no records and no replays. The
sample [`dash_hud`](Sample-mods) does this on its map.

An interface program can also set one of its mod's settings when the player picks a menu entry
(`SetOwnSetting`): [Interface programs](Program-interface).
