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
| `label` | yes | What the page shows: 1 to 200 characters, no control character. |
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
| `value` | yes | A value of that setting, of its kind: `true` / `false`, a number of the slider, a choice's id. |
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

## The page

On the mods page, Enter on a mod that offers settings opens its page (a mod without any is switched on or
off by Enter).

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

- A mod whose settings all have their defaults has no file.
- The file stays when the mod's files are taken out of `mods` by hand, so the mod put back has its
  values again. "Remove a mod" on the mods page deletes it with the mod.
- A value the mod no longer allows is not used: the setting has its default, the log says so, and the
  value stays in the file.
- A file that is not values, or of another `format`, is kept beside it as `settings.toml.bad`, and
  every setting of that mod has its default until one is changed. The log says why.
- The log names the values in force at the start: `mods: settings in force: sample_track.blue=false`.

## Settings that change play

A setting **changes play** when:

- a folder of its `[[files_if]]` holds a file that counts as behaviour
  ([looks and behaviour](Mod-folder#looks-and-behaviour)): a course, a table, a picture of a stage of the
  mod; or
- **no `[[files_if]]` uses it at all**. A setting with no files to switch is taken to be read by a rule or
  a program, so it is taken to decide play.

It is worked out from the files; the manifest does not say it. A setting whose folders hold only textures,
sounds and films is a look.

A setting that changes play counts four ways:

| Where | What happens |
| --- | --- |
| The mod's fingerprint | The declaration (kind, range, choices, default) is in it. A mod whose options changed is not the mod a replay was made with. |
| Replays and saved games | The value is kept with them, and they are played with that value whatever the player has chosen. The player's own value is back afterwards. |
| Records | The mod's rallies and stages keep their records for each combination of values. |
| Network games | The host's values are every player's for the session. |

In the example above `grip` changes play (nothing uses it), `moon` and `sky` do not (their folders hold
textures).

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
a rally that names one it does not have refuses the mod with the reason. Neither setting has a
`[[files_if]]`, so both change play.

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

## A program and its mod's settings

An interface program can ask for its mod's settings (the `Settings` topic of `query`) and can set one
when the player picks a menu entry (`SetOwnSetting`): [Interface programs](Program-interface).
