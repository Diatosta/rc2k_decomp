# Testing a mod

*Category: [Modding](Modding)*

A checklist for a mod's author: how to see that the game took the mod, why it did not, and how to try it in a race, a
replay, a saved game and a network game. The refusal texts are on [Why a mod is refused](Mod-refusals). The last parts
are for people who work on the game's own code.

## 1. Is the mod taken?

Put the mod in the `mods` folder (a folder named by its id, or `<id>.zip`), or use the page's "add a mod" row
([Packaging a mod](Packaging-a-mod)). A mod found in the folder is on the list, switched off.

| Where | What it shows |
| --- | --- |
| The mods page (the last item of the options menu) | One row for each mod: `on`, `off`, `refused` or `folder missing`. A refused mod has its reason under the rows. Enter opens the mod's own page when it has settings ([Mods](Mods)). |
| The debug window's Console tab | A table: id, version, state, what it holds, the program kinds, the fingerprint. Under it the last 400 lines of the program's log. |
| `rc2k.log` | One line for each mod at the start, and a line for each change. |

The states in the Console are `in force`, `off`, `refused` and `folder missing`. While a game is played, a change of the
list waits for the game's end: `on when the game ends` and `off when the game ends`. The debug window is in the
Windows 64-bit, Linux and macOS builds ([The debug window](The-debug-window)); the other builds have the page and the
log.

If the row says `refused`, read the reason and look it up on [Why a mod is refused](Mod-refusals). The whole mod is off
until it is fixed.

### Look in the mods folder again

Nothing watches the `mods` folder. The game reads it when it starts, and again when the mods page's row "look in the
mods folder again" is chosen (and after a mod is added or removed from the page). So after a change to a file:

1. Save the file.
2. Choose "look in the mods folder again". A mod found by hand is listed, switched off. A mod whose files are gone
   leaves the list.
3. Switch the mod on, or off and on, and read its row.

The row is not available while a game, or a replay with its own mods, is being played: the page says so. Finish or leave
it first. A program that was stopped is tried again when the mods are read again.

### What the log says

`rc2k.log` begins empty at each start. The lines of the mods begin `mods:`. A mod that is taken, one that is off, one
that is refused, and the totals:

```text
mods: wales 1.0.0 on: 12 pictures, 2 sounds, 1 course files; fingerprint 3f9a5c07d2e41b86
mods: night 0.2.0 off
mods: sample refused: the folder is named sample but the manifest's id is sample_rally: the folder is named by the id
mods: 1 mod(s) in force: wales
mods: settings in force: wales.fog=true, wales.laps=3
```

A program is listed too, for example `mods: wales program programs/build.wasm 1a2b3c4d (212 KB, api 2, course_builder)`.
Changes to a setting write `mods: <id>: setting <setting> is <value>`. A stopped program writes
`mods: <id>: interface program stopped: <reason>` and shows a notice over the race. A mod that is on the list but
whose folder is gone writes `mods: <id> is on the list but its folder is not there`.

The values in `<>` of a refusal, and the fingerprint, are the same as in the Console tab.

## 2. Settings

Open the mod's page (Enter on its row). Each setting has a row: step it, and watch what changes.

- A setting that picks files (its value has a `[[files_if]]` folder) reads the mod's files again when it changes. A
  loading picture shows.
- A setting that only the mod's rules read applies at once.
- A setting that changes play is kept with a replay or a saved game made after it ([Mods in play](Mods-in-play)).
- Each change is a log line, so the log shows which value was used for a race.
- The "defaults" button puts every setting back; the log says `<id>: its settings are back to the defaults`.

A slider takes its end values and every step between; try both ends. A manifest whose default is not one of the
setting's values is refused when the mod is read ([Mod settings](Mod-settings)).

## 3. Race, replay, saved game

1. **Race it.** Pick what the mod gives: its stage in the stage choice, its rally in the stage choice or (the first six
   rallies of the mods) the arcade's levels 7 to 12, its cars in the car choice. Play a short race, or one stage.
2. **Save a replay** of the race and watch it. A race made with mods keeps them with the replay: each mod, its version,
   its fingerprint and the areas it has files in.
3. **Watch the replay with the mod off.** The replay is played with exactly its own mods: the mod is switched in for it,
   even if it is off, and the player's other mods are switched out. The player's own list comes back afterwards.
4. **Watch it with the mod removed** (move the folder away and look in the folder again). The outcome depends on the
   mod:
   - A mod of *looks only* (pictures, sounds, tunes, films, menu models, maps, language files, an interface program)
     plays: the replay is watched with the game's own look.
   - A mod that *changes play* (it has files in the courses, car models, scenery models or data files, a course builder,
     a setting that changes play, added pictures) is refused: the replay is not opened and the message
     ``the replay was made with the mod `<id>` <version>, which is not installed here`` is written to the log as
     `replay refused: ...`. The same happens if the mod is installed with other behaviour files:
     ``the replay was made with the mod `<id>` <version>, but its files here (version <v>) play differently``. A
     different version with the same behaviour files is fine.
5. **The replay checker.** In the replay viewer, the **mods** button lists the replay's mods: `Unmodified` or `Made with
   N mod(s):`, and for each mod its version, `looks only` or `changes play` (with the areas, and `settings`), and how
   this install stands: `installed here, the same`, `not installed here`, `version <v> here, with other files` or
   `version <v> here (plays the same)`. A rally of a mod shows its content id `<mod>:<rally>`.
6. **A saved game.** Save in a game made with the mod, switch the mod off, load: the saved game puts its own mods in
   force, the menus included, and the player's list comes back when you leave. A mod that changes play and is not
   installed (or has other files) refuses the load with the notice `This saved game cannot be loaded here: <reason>.`
   and the log line `saves::load_savegame: slot <n> refused: <reason>`.

Which kinds of file change play, and so are in the fingerprint, is under "What changes the fingerprint" below.

## 4. A network game

A network game is played with the host's mods that change play ([Mods in play](Mods-in-play), [Network play](Network-play)).
To try it, run a host and a client (two machines, or two copies with `--instance`, see
[Running and options](Running-and-options)).

- The host with the mod on, the client without it: the client is asked whether it agrees to take the host's mods; a
  notice names each mod with its version and size. A mod over 32 MB or 2048 files cannot be sent at all.
- What arrives is kept apart in `mods/.received/<host>/<id>/` and is used only for that game. It is checked like any
  mod: it must be accepted, and its fingerprint must be the one the host offered.
- The lobby shows `mods: <ids>` or `no mods` above the players' table.
- The client's own mods that change play are off for the game, and come back after it.

## 5. What changes the fingerprint

The fingerprint is a hash of the mod's *behaviour files*: their names and bytes. It is the number in the Console tab and
in the log (`fingerprint 3f9a...`). A replay or a saved game keeps it, and a host and a client compare it.

| In the fingerprint (changes play) | Not in it (looks only) |
| --- | --- |
| Course files: `srclvls/`, `files/levels/`, everything in `stages/` (also a stage's pictures), but for the editor's reference pictures | Pictures and screens (`.pcx`, `.png`, `.bun`) outside `stages/` and `pictures/` |
| Car models (`files/b/*.ro3`) and scenery models (`files/a/`, `files/s/extr/`, `models/*.ro3`) | Sounds (`.wav`), tunes (`files/music/`), films, maps (`files/maps/`) |
| Data files: everything else, including `rallies/*.toml`, `cars/*.toml`, `assets.toml` | Menu models (other `.ro3`), language files (`files/locale/`) |
| The mod's course builders (`.wasm`) and the pictures of added assets (`pictures/`) | `mod.toml`, an interface program, `.lwo` and `.ro4` files, the stage editor's older lists of reference pictures (`views.toml` and `*.views.toml`, which a mod may no longer hold) |
| A setting that changes play (its declaration), and the files of a variant of it that change play | A setting that only picks looks files |

So:

- Changing a texture, a sound or the manifest does not change the fingerprint: a replay made before still plays.
- Changing a course, a rally, a car, `assets.toml` or a course builder does: replays made before are refused
  (`... play differently`) with the changed mod, until the old files are put back.
- Adding a setting with no variant folder to a mod adds a play change to it.
- To see the number: Console tab column "fingerprint of its behaviour files", or the `on:` line of the log. Make the
  change, look in the folder again, and compare.

An asset pack's models and pictures count as play, as above. Presentation is not play: a mod whose programs are all
interface programs and that has nothing else that changes play has the fingerprint of a mod with no behaviour
file, `cbf29ce484222325` (pictures are looks and are not hashed).

## 6. For program authors

| Switch or variable | What it does |
| --- | --- |
| `--mod-dev` | Watches the `.wasm` file of the **interface programs** of the mods in **folders**: the file's size and time are looked at about once a second, and a changed file is read, its instance dropped (its memory is lost; the mod's store is kept) and made again from the new file at the next call, in a menu or in a race. A mod in a zip is not watched, nor is a course builder, nor any other file. A file that is gone, does not load or does not start stops the mod's programs with a notice, until the file changes again. |
| `--mod-hud` | With `--render-replay`: the video shows the HUD pieces of the mods the player has on. Without it a rendered video has no mod HUD. |
| `--mode arcade --level 7` to `12` | Starts the arcade at a level of the mods' rallies (the first six levels the mods in force make). |
| `RC2K_SNAPSHOT_CHECK` | Any value, in any build: each frame, the figures a HUD program is given about a view (speed, gear, place, stage time) are compared with what the game's own panel shows, and a difference is logged as `snapshot: view <n> <what>: snapshot <a>, panel <b>`. Silent when they agree. |

A course builder's file is read again each time it builds, and must be the one the mod was accepted with. If you change
it, look in the mods folder again; otherwise the build fails with `the file <file> of the mod <id> changed since the mod
was accepted`.

For a tight loop: build the `.wasm`, start the game with `--mod-dev`, open the page or the race that calls the program,
change the code, build again and look at the log: `<id>: its program <file> changed (<hash>), made again at its next call`.

## 7. Headless runs

A build made with the cargo feature `remote` can be driven by `tools/remote.py` ([Testing](Testing)): it starts the game
on a copy of `var` and `savedata`, with no window (SDL's `offscreen` video driver unless `SDL_VIDEODRIVER` names
another) and no sound, takes key presses and screenshots, and prints the log with `tools/remote.py log 50`.

```sh
tools/remote.py build                       # a build with the feature `remote`
tools/remote.py start                       # runs the game in the copy's folder `game`, beside its `var`
tools/remote.py log 50                      # the last lines of rc2k.log: the `mods:` lines
```

Put the mod in the copy's `mods` folder before `start`, or add it through the page with `RC2K_PICK_MOD`:

- `RC2K_PICK_MOD` is only read by builds with the feature `remote`. It names a text file; the file holds the path of
  the zip (for "add a mod") or the folder (for "add a mod folder") that the page's row then adds, with no dialog. An
  empty file means "nothing picked". It is read each time the row is chosen, so a script can change the file between two
  adds. The checks and the question of a replaced id are the page's own.
- Drive the page with the keys: `remote.py press` / `key` to go to the row and choose it.

A build with the feature `remote` does not show the game's message boxes (a script waits for no key): a
notice, a program's `ShowMessage` among them, is only the log line `notice: <text>`. Start it with
`RC2K_ERROR_DIALOG=1` to have the boxes drawn (a key then closes each).

`RC2K_REMOTE_HOME` moves the copy's folder. A held race (`RC2K_HELD_RACE`, [Testing](Testing#held-races)) makes a race
repeatable, so two runs with a mod on and off can be compared.

## 8. The repository's tests

For people who change the game.

- `cargo test -p rc2k_core mods` runs the rules of mods: manifests, settings, the checks of files, zips, stages,
  rallies, cars, edit lists, dependencies, replays and fingerprints (`rc2k_core/src/mods/`).
- `cargo test -p rc2k_core --test wiki_examples` reads every example file of the wiki with the game's own readers. An
  example marked on the line before its fence (`<!-- example: manifest -->`, `rally`, `stage`, `sections`, `edits`,
  `assets`, `car`, `values`, `records`, `toml`, `part`) must be accepted. Run it after changing a page with a file in it.
- `src/mods/` has tests of the folder scan, zip reading, installing and the set of mods in force; `src/programs/` of
  the programs' hosts.

## 9. Common mistakes

| Mistake | What the game says | Fix |
| --- | --- | --- |
| A zip made of the folder, so `mod.toml` is one level down | `mod.toml cannot be read: <zip> holds no such file` | Zip the folder's content, so that `mod.toml` is at the zip's top. |
| The folder is not named by the id | `the folder is named <x> but the manifest's id is <y>: the folder is named by the id` | Rename the folder (or the zip) to the id. |
| A capital in an id (`id = "MyMod"`) | ``mod.toml: id `MyMod`: ids and names hold only lower-case letters, digits, `_` and `-` `` | Lower case only, 32 characters at most. |
| A key the game does not know in `mod.toml`, a stage, a rally, a car or an edit list | `mod.toml: unknown field ...` (the file's name first) | Remove it. Keys are not ignored, so a mod for a later game is not half read. |
| `version = "1.0"` | ``mod.toml: the version `1.0` is not major.minor.patch (three numbers)`` | `"1.0.0"`. |
| `game = ">= 0.2"` for a game that is 0.1 | `the mod needs the game >= 0.2.0, this is the game 0.1.0` | Ask for the version you need, no more. |
| A rally with no `[[stage]]` or more than six | `rallies/<id>.toml: a rally has 1 to 6 stages; this one has <n>` | One to six (a rally with a `[course]` takes 2 to 64). |
| A rally naming a stage of a mod that is off | `rallies/<id>.toml: stage <n>: the stage <mod>:<name> is not in a mod in force` | Switch the mod on, and put it in `depends`. |
| A PNG screen with alpha, or over 800 x 600 | `the file <key> cannot be used: a PNG colour type the original takes for one byte a pixel` (or `a PNG picture of <w> x <h> pixels, and the game takes at most 800 x 600`) | Save it without alpha and at most 800 x 600. Only `tx<digits>.png` texture pictures may have alpha ([Replacement textures](Replacement-textures)). |
| An asset pack's big picture that is a PNG with alpha | The same: a `.png` that is not named `tx<digits>.png` is looked at as a screen. | Save it without alpha. |
| A file in `models/` or `pictures/` that `assets.toml` does not list | `assets.toml: the file <key> is in a folder for added models and pictures, and the list names no model or picture with it` | List it, or take it out. |
| A file with an accent, a `:` or a trailing space in its name | `the file <path> has a character a game file name cannot have ...` | Plain letters, digits, space and `._-+=,()[]!#$&'@~`. (A zip with such an entry is refused the same way; only litter such as `.DS_Store` or `Thumbs.db` is left out.) |
| Two files whose names differ in case | `the files <a> and <b> differ only in case: ...` | One name. |
| A file under `var/` or `savedata/` | `the file <path> is in a folder of the player's own saves and settings, which a mod cannot replace` | A mod never holds them. |
| The folder `mods/x` and the zip `mods/x.zip` both there | `both the folder x and the archive x.zip are there: ...` | Remove one. |
| A mod that needs another which is not there | `needs the mod <id> (>= <v>), which is not installed` | Add it. |
| A change not seen | (nothing) | "look in the mods folder again". |
| A replay of a mod that changes play refused | `the replay was made with the mod ..., but its files here ... play differently` | The behaviour files changed: put back the old files, or make the replay again. |

Code: `src/mods/` (`scan.rs`, `mod.rs`, `pick.rs`), `src/menu/mods_install.rs`, `src/debug/console.rs`,
`src/programs/interface.rs`, `src/race/snapshot.rs`, `rc2k_core/src/mods/` (`record.rs`, `fingerprint.rs`),
`rc2k_core/tests/wiki_examples.rs`, `tools/remote.py`
