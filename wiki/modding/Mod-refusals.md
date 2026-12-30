# Why a mod is refused

*Category: [Modding](Modding)*

A mod that does not pass the game's checks is refused: it is off, and the game says why in words. This page lists the
reasons by cause, with the message exactly as the game writes it, what it means and what to change. Where a message has
a part that varies, the part is written between `<` and `>`.

## What a refusal is

- **The whole mod is off.** None of its files is looked at: not the pictures, not the rallies, not the program. There
  is no half-loaded mod.
- **Where the reason shows.**
  - The mods page: the row says `refused` and the reason is written under the rows ([Mods](Mods)).
  - The debug window's Console tab: the state `refused` and the reason in the table, and the program's log under it
    ([The debug window](The-debug-window); not every build has the window).
  - `rc2k.log`: one line for each mod when the game starts, for example `mods: wales refused: <reason>`
    ([Log files](Log-files)).
- **Where a fault is put right.** In the mod's folder: the game repairs nothing itself.
- **When the checks run.** When the game starts, and each time the mods are read again: the page's row "look in the
  mods folder again", or a mod added or removed from the page. Nothing watches the folder: a fix is seen after that row. See [Testing a mod](Testing-a-mod).
- **A mod can be refused twice.** First on its own (a folder, a manifest, a file). Then, once it is switched on, as a
  member of the set of mods in force: it is "left out" when it needs a mod that is not in force, when its rallies do not
  fit after the mods before it, and so on. Both show as `refused` with the reason.
- **Not looked at.** Names that begin with a dot, `Thumbs.db` and `desktop.ini` (any case) are skipped everywhere in a
  mod, and so is `README.md` (any case) at the mod's root: they are not files of the mod and are never refused.
- **The messages are in English** whatever the game's language is.

## The manifest

`mod.toml` is read first. Most of its messages begin `mod.toml:` ([mod.toml reference](Mod-manifest)).

| Message | Cause and fix |
| --- | --- |
| `mod.toml cannot be read: <reason>` | There is no `mod.toml` at the top of the folder (the reason is the system's, for example `No such file or directory (os error 2)`), or at the top of the zip (`<zip path> holds no such file`: a zip made of a folder holds the folder, not the files; zip the folder's content), or it is not UTF-8 text (`it is not UTF-8 text`). |
| `mod.toml: <TOML message>` | The file is not valid TOML, a key is missing, or a key is not one the game knows. The words are the TOML reader's, for example `unknown field` with the key's name, or `missing field` with it. `id`, `name`, `version` and `author` are needed. An unknown key refuses the whole mod, so a mod written for a later game is never half read. Remove or correct the key. `hud_inputs` in a `[[programs]]` table is one: the inputs of a HUD piece are the program's to say, not the manifest's ([Interface programs](Program-hud#hud-pieces)). |
| `mod.toml: id `<id>`: an id cannot be empty` | The `id` is empty. |
| `mod.toml: id `<id>`: an id is at most 32 characters` | The `id` is longer than 32. |
| `` mod.toml: id `<id>`: ids and names hold only lower-case letters, digits, `_` and `-` `` | The `id` has a capital, a space or another character. Use `my-mod`, not `My Mod`. |
| `` mod.toml: the version `<text>` is not major.minor.patch (three numbers) `` | `version` must be `1.2.3`: three whole numbers, digits only. |
| `` `<field>` is empty `` | `name` or `author` is empty (or `description` is spaces only; it may be left out or empty). |
| `` `<field>` is longer than 200 characters `` | `name`, `author` or `description` is over 200 characters. |
| `` `<field>` holds a control character `` | A tab, a line break or another control character is in `name`, `author` or `description`. |
| `` mod.toml: game: the requirement `<text>` is not `>= major.minor` or `>= major.minor.patch` (at least that version) `` | `game` is written `">= 0.1"` or `">= 0.1.2"`; no other comparison exists. |
| `mod.toml: depends: id `<id>`: <id message>` | A key of `depends` is not a valid id (same rules as `id`). |
| `mod.toml: depends: a mod cannot depend on itself` | The mod's own id is in its `depends`. |
| `` mod.toml: depends: `<id>`: the requirement `<text>` is not `>= major.minor` or `>= major.minor.patch` (at least that version) `` | A value of `depends` is not `">= 1.0"` or `">= 1.0.0"`. |
| `` mod.toml: programs: `<file>` is listed twice as <kind> `` | The same file is listed twice with one kind. |
| `mod.toml: programs: a mod has one interface program` | Two `[[programs]]` have `kind = "interface"`. |
| `mod.toml: programs: a mod has one course builder` | Two `[[programs]]` are course builders (`kind = "course_builder"`, or no `kind`). A rally names a builder by its mod alone, so a second could never run: put it in a mod of its own. |
| `` mod.toml: programs: `<file>`: a program's file ends with .wasm `` | The `file` of a program does not end with `.wasm`. |
| `` mod.toml: programs: `<file>`: api <n> is newer than this game runs (it runs 1): the mod needs a newer game `` | The `api` is more than 1: the mod was made for a later game. Update the game. See [Program API](Program-API). |
| `` mod.toml: programs: `<file>`: api <n> is not the one this game runs (it runs 1) `` | The `api` is 0. |
| `` mod.toml: programs: `<file>`: `kind` is `<kind>`, which is none of course_builder or interface `` | The `kind` is not one of the two. Left out, it is `course_builder`. |
| `` mod.toml: hud_pieces: `<id>`: <reason> `` | A `[[hud_pieces]]` entry is wrong; the next rows give the reasons. See [Program interface](Program-interface). |
| ... the id | It is not 1 to 32 lower-case letters, digits and `_ . : / -`. |
| ... the name | It is empty or too long. |
| ... `replaces` | It is not one of the game's fifteen pieces (the message lists them), or it is `overview_map` with `per_player = true` (the map is drawn once, in the quarter no player has). |
| ... `races` | It is neither `all` nor `own`. |
| ... `options: <name> is none of players, scale, x or y` | `options` names something else. |
| ... `options: <name> is listed twice` | A name twice. |
| ... `options: the list is empty (the piece needs a row)` | `options = []`. |
| `` mod.toml: hud_pieces: `<id>`: `races` is `<text>`, which is neither all nor own `` | `races` of a `[[hud_pieces]]` entry is written some other way. Left out it is `all`. |
| `` mod.toml: hud_pieces: `<id>`: `replaces` is `<text>`, which is none of the game's pieces (progress_bar, rev_counter, gear, speed, stage_clock, splits, minimap, driver_panel, messages, pace_notes, start_lights, pause, quit_question, tyre_change, overview_map) `` | `replaces` is not one of the fifteen ids ([mod.toml](Mod-manifest#the-games-pieces-a-piece-may-replace)). |
| `` mod.toml: hud_pieces: `<id>` is listed twice `` | Two pieces have one id. |
| `` mod.toml: hud_pieces: two pieces replace `<id>` `` | Two pieces replace the same piece of the game's HUD. |
| `mod.toml: hud_pieces: the pieces are drawn by an interface program, which the mod has none of` | `[[hud_pieces]]` without an interface program in `[[programs]]`. |
| `mod.toml: hud_pieces: the HUD page has room for 12 pieces and 12 rows; the mod lists <n> pieces of <r> rows` | The pieces' `options` make more than 12 rows in all (a piece has up to 4: players, scale, x, y). |
| `mod.toml: the mod's page has room for 12 rows; its <n> settings and the HUD row need <r>` | The mod's page holds 12 rows: one for the switch, one for each setting and one for the HUD pieces. |

## Texts in several languages

See [Mod texts](Mod-texts). Messages begin with `lang/<code>.toml:` for a file's own problem.

| Message | Cause and fix |
| --- | --- |
| `the text key `<key>` is in none of the mod's languages` | A `text:<key>` of `mod.toml`, a rally or a car names a key no `lang/` file has. Add it, or fix its spelling. |
| `the text key `<key>` is used and the mod has no lang/ folder` | The mod names a key and has no language files. |
| `the default language is `<code>` and the mod has no lang/<code>.toml` | The `default_language` (or `en`, when it says none) has no file. |
| `mod.toml: default_language `<code>`: the mod has no lang/ folder` | The manifest names a default language and the mod has no `lang/`. |
| `lang/<code>.toml: the file is longer than 65536 bytes` / `more than 1000 keys` / `the text of `<key>` is longer than 400 characters` | A file past the limits. Split the mod's words or shorten them. |
| `lang/<code>.toml: the text of `<key>` holds a control character` / `begins with `text:`` / `` `<key>` is not a text `` | A text must be plain, and not name another key. |
| `` the key `<key>` is not lower-case letters, digits, _, - and . `` | A key of a language file or a `text:` has a character outside those. |
| `lang/: at most 32 languages` | More files than the limit. |

## Settings and variants

A mod has at most 5 settings ([Mod settings](Mod-settings)). The messages begin `mod.toml:`.

| Message | Cause and fix |
| --- | --- |
| `` mod.toml: the setting `<id>` is declared twice `` | Two settings have one id. |
| `` mod.toml: setting `<id>`: <id message> `` | The setting's `id` is empty, over 48 characters or has a character other than lower-case letters, digits, `_` and `-`. |
| `` mod.toml: setting `<id>`: the label is empty `` | The `label` is empty or blank. |
| `` mod.toml: setting `<id>`: the label is too long or holds a control character `` | A `label` over 200 characters, or with a control character (a choice's label gives `a choice's label` instead of `the label`). |
| `` mod.toml: setting `<id>`: the kind `<kind>` is not known (switch, slider or choice) `` | `kind` is something else. |
| `` mod.toml: setting `<id>`: `<field>` is not a field of a <kind> setting `` | A field the kind does not have: `min`, `max`, `step` or `choices` on a switch; `choices` on a slider; `min`, `max` or `step` on a choice. |
| `` mod.toml: setting `<id>`: `default` must be true or false `` | A switch's `default` is not a boolean. |
| `` mod.toml: setting `<id>`: `default` must be a whole number `` | A slider's `default` is not an integer. |
| `` mod.toml: setting `<id>`: `default` must be the id of a choice `` | A choice's `default` is not a string. |
| `` mod.toml: setting `<id>`: a slider needs `min` and `max` `` | One of them is missing. |
| `` mod.toml: setting `<id>`: a slider needs min < max (within 1000000 of zero) and a step of 1 or more `` | The range is empty, too wide, or `step` is below 1. |
| `` mod.toml: setting `<id>`: `max` is not a whole number of steps of <step> from `min` `` | `max - min` is not a multiple of `step`. |
| `` mod.toml: setting `<id>`: a choice needs `choices` `` | A choice without `[[settings.choices]]`. |
| `` mod.toml: setting `<id>`: a choice has 2 to 16 choices `` | One choice, or more than 16. |
| `` mod.toml: setting `<id>`: choice `<choice>`: <id message> `` | A choice's `id` breaks the id rules. |
| `` mod.toml: setting `<id>`: the choice `<choice>` is there twice `` | Two choices have one id. |
| `` mod.toml: setting `<id>`: the default `<value>` is not one of its values `` | The default is outside the range, not on a step, or not one of the choices. |
| `` mod.toml: files_if `<folder>`: the mod has no setting `<setting>` `` | A `[[files_if]]` names a setting the mod does not declare. |
| `` mod.toml: files_if `<folder>`: `value` is not of the kind of the setting `<setting>` `` | A boolean for a switch, a whole number for a slider, a string for a choice. |
| `` mod.toml: files_if `<folder>`: `<value>` is not a value of the setting `<setting>` `` | The value is not one the setting can have. |
| `` mod.toml: files_if `<folder>`: `folder` is not a plain folder path (lower case, `/`) `` | `folder` has a capital, a backslash, `..` or another character a file name cannot have. |
| `` mod.toml: files_if `<folder>`: the folder is the same as or inside the folder `<other>` of another `` | Two variants' folders overlap. |
| `` the file <path> in the folder of the variant `<folder>` stands for `<key>`, which is not a file the game reads (files/.., srclvls/.. or a picture of one of the mod's stages) `` | A file in a variant folder, taken without the folder's name, is not a file of the game's (`files/...`, `srclvls/...`) or a picture (`stages/<id>/tx0902.pcx` ...) of one of the mod's stages. A variant stands in for a game file; it cannot add a new kind of file. |

## Folder, names and files

| Message | Cause and fix |
| --- | --- |
| `the folder is named <folder> but the manifest's id is <id>: the folder is named by the id` | The folder (or the zip, without `.zip`) must be named exactly the `id`. Rename it. On Linux the case counts too. |
| `` the file <path> has a character a game file name cannot have (letters, digits, space and ._-+=,()[]!#$&'@~ only) `` | A name has a letter with an accent, a `:`, a `*` and so on, an empty part, `.` or `..`, a part that begins with a space or ends with a space or a dot. Rename the file. |
| `the file <path> is in a folder of the player's own saves and settings, which a mod cannot replace` | The file is under `var/` or `savedata/`. A mod never writes there. |
| `the file <path> has a name too long for the game's path buffer (<n> characters, <room> at most)` | The game's paths hold 256 characters in all, and the mod's own folder name and the game's folder come first, so a deep install folder and a long mod id lower `<room>`. Shorten the file's path or the id. |
| `the files <a> and <b> differ only in case: the game cannot tell them apart` | Two files whose names differ only by capitals. The game looks files up without case. |
| `folders more than 16 deep` | Folders nested deeper than 16 levels. |
| `<path> is a link or another special file, which a mod cannot hold` | A symbolic link or a device in a folder mod. Copy the real file. |
| `the file <path> has a character a game file name cannot have ...` (device names) | Also a part named like a Windows device (`con`, `prn`, `aux`, `nul`, `conin$`, `conout$`, `com0` to `com9`, `lpt0` to `lpt9`), with or without an extension, also with spaces before the extension (`nul .txt`); a mod id may not be one either. |
| `the name <name> is not text` | A file name that is not valid text. |
| `the folder <path> cannot be listed: <reason>` | The system refused to list a folder (a permission, a broken folder). |
| `the file <path> cannot be read: <reason>` | The file exists but could not be read. |
| `both the folder <id> and the archive <id>.zip are there: the program does not choose between them; remove one` | `mods/<id>` and `mods/<id>.zip` both exist. Both are refused until one is removed. |

## A zip

A zip is read in place ([Packaging a mod](Packaging-a-mod)). Entries stored or deflated are read; nothing else is.

| Message | Cause and fix |
| --- | --- |
| `<path> cannot be read: <reason>` | The system could not open or read the zip. |
| `not a usable zip archive: too short` | The file is too small to be a zip. |
| `not a usable zip archive: no end record` | Not a zip, or cut short (a download that did not finish). |
| `not a usable zip archive: in several parts` | A split archive. Make one file. |
| `not a usable zip archive: in the 64-bit form, which is not read` | The zip64 form (more than 65534 entries or 4 GB). Pack fewer or smaller files. |
| `not a usable zip archive: its directory is past its end` | The zip is damaged. |
| `not a usable zip archive: its end record is not at its end` / `... its directory does not end at its end record` | Bytes after the comment, or an end record inside the comment. Repack. |
| `the file <name> reaches into or past the directory` / `the stored file <name> has two lengths` | The entry's sizes do not fit the archive. The zip is damaged or made on purpose. |
| `not a usable zip archive: the local header of <name> differs from the directory in its method` (or `checksum`, `packed size`, `size`, `name`) | The header written before the file's data does not say what the zip's directory says of it. The whole zip is refused: a tool that walks the headers would show other files than the game reads. Make the zip again with a normal tool. (A header that leaves its sizes to a data descriptor, as streaming zip tools write, is not a mismatch.) |
| `<path> is not a regular file (a pipe, a device or a socket): only a regular .zip file is read` / `<path> is a link: only a regular .zip file is read` / `<path> is a folder: ...` | A `.zip` in `mods` that is a pipe, a device, a socket or a link (a link to a folder is still followed for a folder mod). It is refused before it is opened, so that a pipe nobody writes to cannot hold the game. Put the real file there. |
| `not a usable zip archive: a directory entry is broken` | The zip is damaged. |
| `not a usable zip archive: cut short` | The zip is damaged. |
| `not a usable zip archive: a file is in the 64-bit form, which is not read` | An entry too big for the ordinary form. |
| `the archive holds <what>: "<name>"` | An entry whose name could leave the mod. `<what>` is `an empty name`, `a name with \ (archives use /)`, `an absolute name` or `a name with ..`. Repack with `/` separators and relative names. |
| `the file <name> is encrypted` | A password-protected entry. |
| `the file <name> is packed by method <n>, which is not read` | Only stored (0) and deflated (8) are read. Repack with the ordinary method. |
| `the file <name> is larger than 268435456 bytes unpacked` | An entry over 256 MB. |
| `the files <name> and another differ only in case` | Two entries whose names differ only by capitals. |
| `the file <name> cannot be unpacked: <status>` | The compressed data is damaged. |
| `the file <name> is not the length the directory says` | The zip is damaged. |
| `the file <name> fails its checksum` | The zip is damaged. |
| `a file's local header is broken` or `a file's local header is cut short` | The zip is damaged. |
| `<path> holds no such file` | A file the game asked of the zip is not in it. |

A zip entry whose name has a character a game file name cannot have (see the folder rows above) refuses the zip, as
the same name refuses a folder; only litter (names starting with a dot, `Thumbs.db`, `desktop.ini`) is skipped. A zip's
folders may be 16 deep, as a folder's. The other checks apply to a zip as to a folder.

## Pictures, sounds and models

The game looks at each picture, sound and model of a mod when the mod is looked at, so that a bad file is found with its
name and not as a missing picture, a silence or a stop later. All of these messages begin
`the file <key> cannot be used:`, where `<key>` is the file's path in lower case. See [Mod folder](Mod-folder).

| The reason after the colon | Cause and fix |
| --- | --- |
| `it is not a PCX picture (the first byte is not 10)` | A `.pcx` that is not a PCX (a renamed PNG, for example). |
| `a PCX picture has <n> bits a pixel and the game reads 8 (a palette) or 8 in each of 3 planes` | Save it as 8 bits a pixel, with a palette or in full colour. |
| `a PCX picture has <n> planes and the game reads 1 (a palette) or 3 (full colour)` | Other plane counts are not read. |
| `a PCX picture whose right or bottom edge is before its left or top` | A damaged header. |
| `a PCX picture needs a head of 128 bytes` | The file is shorter than a PCX header. |
| `it is not a PNG picture (no PNG signature)` | A `.png` that is not a PNG. |
| `a PNG picture with no header` or `a PNG picture with no data` | A damaged PNG. |
| `a PNG picture of <w> x <h> pixels, and the game takes at most 800 x 600` | A PNG screen (any `.png` whose name is not `tx<digits>.png`) over 800 x 600. |
| `an interlaced PNG picture` | Save it without interlacing. |
| `a PNG picture with an alpha channel; save it as plain 24 bit colour` | A PNG screen with an alpha channel (colour types 4 and 6). A full palette of 256 colours is taken too. |
| `a PNG picture without width or height` | A screen narrower than 2 pixels or with no height. |
| `a PNG picture too big for the picture buffer` | More pixels than the game's picture buffer holds. |
| `a file that is not a PNG`, `a PNG that does not begin with its header` | A texture's PNG (`tx<digits>.png`) with a bad head. |
| `a PNG bit depth other than 8` | A texture's PNG must have 8 bits a channel ([Replacement textures](Replacement-textures)). |
| `an interlaced PNG` | A texture's PNG must not be interlaced. |
| `a PNG colour type that is not known` | A texture's PNG with an unusual colour type. |
| `a picture without width or height`, `a picture of more pixels than are taken` | A texture's PNG with a size of 0 or too many pixels. |
| `it is not a WAVE sound (the game would play it as raw samples)` | A `.wav` that is not a RIFF/WAVE file. |
| `` no `fmt ` chunk in the first 4 KB `` | The format chunk must come in the first 4096 bytes. Re-export without extra chunks before it. |
| `` a `data` chunk before the `fmt ` chunk `` | Chunks out of order. |
| `` a `fmt ` chunk cut short `` | A damaged header. |
| `a sound with format tag <n>: the game plays PCM (tag 1) only` | Export as uncompressed PCM. |
| `a sound of <c> channels and <b> bits: the game plays 1 or 2 channels of 8 or 16 bits` | Other formats (24 bit, 6 channels) are not played. |
| `an object file of <n> bytes, and the game's room for one is 262144` | A `.ro3` model over 256 KB. |
| `<shape message>` | A `.ro3` whose counts do not fit its length: the shape reader's own words. Export the model again. |

Only `.pcx`, `.png`, `.wav` and `.ro3` files are looked at. Other kinds are not checked here.

## Stages

A stage is `stages/<id>/` in the mod ([Mod stages](Mod-stages), [Course files](Course-files),
[Course sections](Course-sections), [Pace notes](Mod-stages#pace-notes)).

| Message | Cause and fix |
| --- | --- |
| `<key> is not inside a stage's folder (stages/<name>/...)` | A file directly in `stages/`. |
| `` <key> is not a file of a stage (a stage has stage.toml, cdat00c, localdat, map.sq, menu.png, sections.toml, pacenotes.toml, looks `name.look` and pictures tx0902.pcx, tx0904.pcx ... tx0988.pcx) `` | A stray file in a stage's folder. The picture numbers are even, 902 to 988. |
| `<key> is a list of reference pictures, which are kept on the player's machine and not in a mod (they may hold personal things): take the file out of the mod (the stage editor the game once had kept them in var/editor/reference)` | A `views.toml` or `*.views.toml` in a mod. |
| `the stage <id> has no stage.toml` | A stage folder without its manifest. |
| `the stage <id> has no cdat00c` | A stage folder without its course. |
| `stages/<id>/stage.toml: the stage's name: <id message>` | The folder's name is not a valid content name (lower-case letters, digits, `_` and `-`, at most 48). |
| `stages/<id>/stage.toml: <TOML message>` | The file is not valid TOML, a key is missing (`name` and `base` are needed) or unknown. |
| `` stages/<id>/stage.toml: `name` is empty `` | The name is empty. |
| `` stages/<id>/stage.toml: `name` is longer than 28 characters `` | Over 28 characters. |
| `` stages/<id>/stage.toml: `name` holds a character the game's menus cannot draw (plain ASCII only) `` | A letter with an accent or another non-ASCII character. |
| `` stages/<id>/stage.toml: `base` <n> is not one of the game's 36 stages `` | `base` must be the number of one of the game's stages. |
| `` stages/<id>/stage.toml: `length_m` is <n>: a stage is between 100 and 500000 metres long `` | Out of range. |
| `` stages/<id>/stage.toml: `surfaces` (tarmac, gravel, mud, snow, per cent) add up to <n>, not 100 `` | The four numbers must add up to 100, none over 100. |
| `` stages/<id>/stage.toml: `temperature` is <n>: between -40 and 60 degrees Celsius `` | Out of range. |
| `` stages/<id>/stage.toml: `start`: "<text>" is not a time of day (hours:minutes, like 16:20) `` | `start` is written `"16:20"`. |
| `` stages/<id>/stage.toml: `description` is longer than 400 characters `` | Also `` `description` is empty `` and `` `description` holds a control character ``. |
| `<course key>: <course problem>` | The course file cannot be run as a stage; the next rows give the problems. |
| ... `not a course file: <reason>` | The file does not read as a course. |
| ... `the course is <n> bytes, more than the 67108864 the game has room for` | The file is over 64 MB. |
| ... `the course has <n> faces, the game takes 1 to <max>` | No faces, or too many. |
| ... `the route forwards\|backwards has <n> checkpoint(s); it needs a first one (marked 1) and a chain of at least two` | A route with no first checkpoint, or fewer than two. |
| ... `... has <n> checkpoints, more than the game's 24576` | A route too long. |
| ... `... has no timed place (start or finish)` | A route with no start or finish line. |
| ... `the course has only markers, no drawn face (a triangle or quad): there is no ground to race on` | Faces, but none of them drawn. |
| ... `face <n> uses texture <t>, which the stage's texture table has no entry for` | A face uses a texture the stage's table does not have. |
| `<course key>: the course names the stage's own picture <n>, but the stage's folder has no tx<n>.pcx` | The course uses a stage picture (even, 902 to 988) that is not in the folder. Add the file. |
| `stages/<id>/sections.toml: <reason>` | A sections file that is wrong; the next rows give the reasons. |
| ... not TOML | The file does not parse. |
| ... `name` | A section's `name` is empty or over 28 characters. |
| ... `look` | It names none of: a look file (lower-case letters, digits, `_`, `-`, ending `.look`), a level (`level43`), a stage of the mod (`stages/hills`), a stage of the game. |
| ... `sky` | Outside 1 to 63. |
| ... the places | They do not follow each other: `the first section starts at checkpoint 0`, `section <n> starts at checkpoint <c>, not after section <m> (<s>)`, `<n> sections: a course has at most 64`, and the blend rules. |
| `` ... section <n>: `<key>` is not a word of a look (...); the nearest is `<word>` ``, `` `<word>` is "<text>": ... are its choices; the nearest is "<choice>" `` | A word of `look = { ... }` or its choice is misspelt: [the words](Course-sections#your-first-sections). |
| `` ... section <n>: `<key>` is a setting: it goes under [section.settings], not into `look` `` | A finer setting written among the words. |
| `` ... section <n>: `<key>` is not a setting ...; the nearest is `<key>` ``, or a value with the range that is wanted | A setting is misspelt or out of its range: [every setting](Course-sections#every-setting). |
| `` ... section <n>: both `start` (a checkpoint) and `start_km` (kilometres) are given: one of them is wanted `` | Also `` neither ... is given ``, `` `blend_km` goes with `start_km` `` and `` `blend` goes with `start` ``. |
| `` ... section <n>: `start_km` is <x>: one distance from 0 to 500 kilometres is wanted `` | Also of `blend_km`, which is a length, not two places. |
| `` <sections key>: the look `level<NN>` is not in the mod (...) `` | RC2KEdit saves the level in the game's folder. Copy it into the mod, best as a `.look` file. |
| `<sections key>: the folder has no <file>` | The sections name a look file that is not in the stage's folder. |
| `<look key>: <n> bytes; a look is a stage's settings file of 8300` | A look file of another size. |
| `<sections key> is not UTF-8 text` | Save the file as UTF-8. |
| `stages/<id>/pacenotes.toml: <TOML message>` | The pace notes file is not valid TOML, a note lacks `at` or `call`, or a key is unknown (a note has `at`, `to`, `call`, `long`, `then`, `apart`, `anchor`; the file `forward` and `backward`; an `anchor` `point` and `from`, whole numbers of 0 or more). |
| `stages/<id>/pacenotes.toml: forward\|backward has <n> notes: the game's tables hold 4094 a direction` | Too many notes in one direction. |
| `` stages/<id>/pacenotes.toml: forward note <n>: `call`: "<text>" is not a phrase the co-driver has (...) `` | A word the game has no recording of: see the lists of [Pace notes](Mod-stages#pace-notes). "into" and the distances are made by the game and never written. Also in `` `then`: ``. |
| `` ... note <n>: `call`: "<text>" is not a thing "<over\|under\|through\|past>" can come before (...) `` | A preposition before a word that is not a thing on the road. |
| `` ... note <n>: `then`: "<corner>" is a corner: a note has one corner, its `call`; give the next corner a note of its own `` | Two corners in one note. |
| `` ... note <n>: `long` is set, but "<call>" is not a graded corner (...) `` | `long = true` with a `call` other than `left 1` .. `right 5`. |
| `` ... note <n>: its phrases make <n> words: a note says at most 12 `` | Too many words in one note. |
| `` ... note <n>: `at` is <x>: metres along the route from the start line, 0 or more `` | A negative or not-a-number `at`. |
| `` ... note <n>: `to` is <x>: the note's end, at or after its `at` (<y> m) `` | `to` before `at`. |
| `` ... note <n>: `to` is <x> m after `at`: a note runs at most 2000 m `` | A note too long. |
| `` ... note <n>: `at` <x> m is before note <m>'s <y> m: list the notes in the order driven `` | Notes out of order. |
| `` ... note <n>: `at` <x> m is inside note <m>, which runs to <y> m: notes may not overlap `` | A note starts before the `to` of the note before. |
| `` stages/<id>/pacenotes.toml: forward\|backward note <n>: `at` <x> m is before the first place a note can start, the second checkpoint after the start line (<y> m) `` | Checked against the course: the game's calls begin two checkpoints after the start line. |
| `` ... note <n>: `at`\|`to` <x> m is past the route's end, <y> m from the start line `` | A place past the route's last checkpoint. |
| `` ... note <n>: `at` <x> m is at checkpoint <k>, whose slots note <m>'s words and end already fill (a checkpoint, about 8 m, has 8 slots): move it on `` | Two notes too close for their words: move the later one on to the next checkpoint (about 8 m), or say less. |
| `` ... note <n>: its words and end run past the route's last checkpoint (<y> m from the start line) `` | A note at the very end with more words than the last checkpoint's slots hold. |
| `` stages/<id>/pacenotes.toml: forward\|backward has notes, but its route has no start line (no timed checkpoint): the game calls none `` | Notes for a route with no timed place. The course's own check refuses such a route first, so this is met only where a course is checked again as it loads (see below). |
| `<pace notes key> is not UTF-8 text` | Save the file as UTF-8. |

The rows above from "Checked against the course" on do not refuse the mod: they leave that direction's notes out (the
stage is driven with its course's own calls), and a notice names the mod; its page in the mods menu and the log
(`<mod> left out: ...`) give these words. A stage's times made for other splits are left out the same way
([Mod stages](Mod-stages#the-computer-drivers-times-times)).

The pace notes are placed again when the stage loads, on the course as loaded. A course changed after the mod was read
whose route no longer takes the notes stops the load with "The
stage's pace notes cannot be used (see rc2k.log for the reason)"; the log line `race::pace_file:` gives the reason in the
words above.

The same checks apply to a `srclvls/level<NN>/sections.toml`, which gives sections to a stage of the game; its
messages begin `stages/stage <NN>/sections.toml:`.

### The edit list

An edit list `srclvls/level<NN>/cdat00c.edit.toml` changes a stage of the game
([the edit list](Mod-stages#the-edit-list)). It is read when the mods are put in force, and applied when the stage is loaded. A list
refused at the first moment leaves its mod out, with a reason on the mod's row. A list refused at the second ends the
stage's loading and writes the reason in the log (see the end of this section).

| Message | Cause and fix |
| --- | --- |
| `the file <key> cannot be read: <reason>` | The file could not be read, or `it is not UTF-8 text`. |
| `the file <key>: the edit list: line <n>: <TOML message>` | Not valid TOML, a missing key (`format` and `stage` are needed) or an unknown one: the format has no spare keys. |
| `the file <key>: the edit list is of format <n>, this program reads formats 1 and 2` | `format` must be 1, or 2 (a list whose added faces have a `rest`). |
| `the file <key>: the edit list's added face <n>: <why>` | An added face's `rest` is given to an object, is all 0, or has a byte the face's other keys hold; or the list is of format 1. |
| `the file <key> is an edit list of stage <n>, not of stage <m>` | The `stage` in the file is not the one in its folder's name. |
| `the file <key>: the edit list names too many faces or points` | Over 1048576 removals, moves, changes, lights or opacities, or over 65536 added faces or points. |
| `the file <key>: an edit list that adds says how many faces and points the stage's file has (file_faces and file_points), and one that does not add leaves them out` | `file_faces` and `file_points` go together, and only with additions. |
| `the file <key>: the edit list has line <id> twice` | Two `[[line]]` with one id. |
| `the file <key>: the edit list changes face <n> twice` | The same for lights (`lights face <n> twice`), opacity (`sets the opacity of face <n> twice`), `removes face <n> twice`, `moves point <n> twice`, `sets object slot <n> twice`, `loads picture <n> twice`, `gives texture kind <n> a picture twice`. One entry for one thing. |
| `the file <key>: the edit list changes face <n> to the look it has` | A change whose `from` equals its `to` (also for lights, opacity and moves: `lights face <n> as it is`, `gives face <n> the opacity it has`, `moves point <n> to the place it has`). Leave out entries that change nothing. |
| `the file <key>: an entry of the edit list names no model or picture` | A `[[object_slot]]`, `[[object_skin]]` or `[[object_picture]]` needs a number or an asset. |
| `the file <key>: an entry of the edit list names a model or picture by number and by id` | Give one of the two. |
| `the file <key>: the edit list names the number <n>, which is one of an added <model|picture>: name it by its id` | Numbers 800 to 1199 (models) and 3000 to 3999 (pictures) are for added assets, named by `model = "mod/name"` or `asset = "mod/name"`. |
| `the file <key>: the edit list's objects: <reason>` | The object slots, skins and pictures together do not fit the game's tables. |
| `the file <key>: the edit list has too many lines` | Over 256 `[[line]]`. |
| `its edit list of stage <n> and the mod <other>'s <overlap>: two mods cannot change the same thing, so the later one is refused` | See the clash rows below. |

The `<overlap>` part reads `both delete face <n>`, `both move point <n>`, `both change the look of face <n>`,
`both change the corner lights of face <n>`, `both change the opacity of face <n>'s second picture`,
`both make object slot <n> hold a kind, different ones`,
`both put different pictures in the picture lists' place of kind <n>` or `both add faces, points or textures`. The later
mod in the list is left out. Put the other first, or change something else.

When the stage loads, the list is applied to the game's course. If it does not fit, the stage is not loaded: the game
says `The edit list of the stage does not fit its course file (see rc2k.log).` and `rc2k.log` has the line
`edit lists: the edit list of stage <n>: <reason>`. The reasons name the list and the stage, for example `the edit list for stage <n> removes face <f>, but the course has only <c> faces`, `... moves point <p> from
<place>, but the course has it at <place>`, `... changes face <f> from <look>, but the course's face is <look>`,
`... adds to a course file of <f> faces and <p> points, but the course has <f2> faces and <p2> points`. An edit list
checks the faces and points it names against the course it was made for, so it refuses a course that is not that one.
Make the list again on the stage's course.

## Rallies

A rally is `rallies/<id>.toml` ([Mod rallies and cars](Mod-rallies-and-cars)). Only a file straight in `rallies/` is
a rally. A rally has one to six stages (a rally with a course program, or a drive, joins 2 to 64). All the messages begin `rallies/<id>.toml:`.

| Message after the file name | Cause and fix |
| --- | --- |
| `the rally's name: <id message>` | The file's name is not a valid content name. |
| `<TOML message>` | Not valid TOML, a key missing (`name`) or unknown. |
| `` `name` is empty ``, `` `name` is longer than 28 characters ``, `` `name` holds a character the game's menus cannot draw (plain ASCII only) `` | The `name` rules, as for a stage. |
| `a rally has 1 to 6 stages; this one has <n>` | Count the `[[stage]]` tables: one to six. |
| `` stage <n>: it has either `course` (a stage of the game) or `stage` (a stage of a mod), not both and not neither `` | One of the two on each stage. |
| `stage <n>: course <c> is not one of the game's 36 stages` | The number is not a stage of the game. |
| `` stage <n>: the stage `<name>`: <id message> `` | The name of a mod's stage is not a valid content name. |
| `` stage <n>: direction `<d>` is neither `forward` nor `reverse` `` | `direction` is one of the two. |
| `` stage <n>: the mod has no stage `<name>` `` | The rally names a stage of its own mod that is not in `stages/`. |
| `stage <n>: the stage <mod>:<name> is not in a mod in force` | The rally names a stage of another mod, which is not in force (off, refused, or not installed). Switch it on, or add it to `depends`. |
| `` a rally has either `[[drive]]`s or its own `[[stage]]`s (with `[course]` and `description`), not both `` | A rally of drives has no stages of its own. |
| `` a rally of drives has 6 `[[drive]]`s; this one has <n> `` | Six drives. |
| `` drive <n>: stage <k>: a stage of a drive has no `direction`: say `reversed = true` for a stage the drive goes through backwards (the stage set turns them all) `` | Remove `direction` from a drive's stage; `reversed = true` drives it backwards in the order it is listed. |
| `` `description` is for a rally with a course program (the others show their stages' own) `` | `description` is only for a rally with `[course]`. Also `` `description` is empty `` and `` `description` is longer than 400 characters ``. |
| `a course is built from 2 to 64 stages; this one has <n>` | A rally with `[course]` (or, as `drive <n>: ` before the message, a drive) counts 2 to 64 `[[stage]]` tables; a rally without one has 1 to 6. |
| `stage <n>: course <c> is stage <n-1> as well (a stage may come again, but not straight after itself)` | In a course (`[course]` or a drive) a stage may come again, but not as the stage right after itself; also `` stage <n>: the stage `<mod>:<name>` is stage <n-1> as well ... ``. |
| `` stage <n>: it has `direction` or `reversed`, not both (they say the same) `` | Give a stage one of the two. |
| `` `program` "<text>" is not `<mod>:<kind>` `` | `program = "my_mod:course_builder"`. |
| `` `program` "<text>": only a course builder builds a rally's course `` | The kind is `course_builder`. |
| `` `course.args` has <n> arguments, at most 16 `` | Also `` `course.args` name "<name>" is not a short name of lower-case letters, digits and `_` `` (at most 64) and `` `course.args` "<name>" is neither a number nor a switch (true / false) nor `@setting` ``. |
| `` `course.args.<name>` is bound to `@<id>`, which the mod does not declare `` | An argument given as `"@<id>"` must name one of the rally's own mod's settings ([Mod settings](Mod-settings#a-rally-rule-bound-to-a-setting)). |
| `` `course.rules.damage` "<text>" is none of "stage", "third", "half", "full" or `@setting` `` | Also `` `course.rules.tyres` ... is neither true nor false nor `@setting` ``. |
| `` `course.rules.<rule>` is bound to `@<id>`, which the mod does not declare `` | The `@setting` must be one of the mod's settings, and of the right kind: a switch for `tyres`, a choice among `stage`, `third`, `half` and `full` for `damage`. |

See [Program course builders](Program-course-builders) for the course arguments.

## Cars

Cars are `cars/<name>.toml` ([Car files](Car-files)). A file named by two digits (`00` to `33`) patches one of the game's
34 cars, and one in a folder (`cars/<mod>/<car>.toml`) a car another mod adds. Any other name is a new car. All the messages begin `cars/<name>.toml:`.

| Message after the file name | Cause and fix |
| --- | --- |
| `the file is named by the car's number, 00 to 33, e.g. cars/07.toml` | A file with a two-character name that is not a car number (a patch). |
| `` the file changes nothing: it has no `[spec]`, `[flags]`, `[model]`, `[sounds]`, `[pictures]` or icon to set `` | A patch with nothing in it. |
| `the car is the mod's own: change its file, cars/<car>.toml` | `cars/<mod>/<car>.toml` is for a car of another mod; this one names the mod it is in. |
| `<reason> (a car another mod adds is changed by a file named by the mod's id and the car's, e.g. cars/other_mod/its_car.toml)` | The folder is not a mod's id, or the file's name not a car's. |
| `` flags.gets_mud: a car with a model of its own gathers mud where its `[pictures] mud` says, and it names none (the game's mud maps fit the game's pictures) `` | Name a mud picture, or take `gets_mud = true` out of the file. |
| `pictures.mud: <file>: a mud picture that is not 256 x 256` | The four maps are one picture of that size. |
| `a new car's file is named by an id of lower-case letters, digits, _ and - (at most 32, not only digits: those name the game's cars), e.g. cars/my_rally_car.toml` | A new car's file name is not a valid id. |
| `model.cabin.steering_wheel.axis: (...) does not point back, to the driver ...`, `... is no direction` | The [steering wheel's](Car-files#a-model-of-its-own-model) axis is written the wrong way round, or is three zeros. |
| `model.cabin.driver_arm_left: the hand is <n> m from the shoulder ...` | The two places of an arm are too near or too far apart. |
| `model.cabin.driver_arm_left: an arm holds a steering_wheel, and the car has none` | Name the wheel's mesh `steering_wheel`, or export the arm as part of `driver`. |
| `model.cabin has a steering_wheel, and the body no face of group 19 (steering_wheel)`, `the body has faces of group 21 (driver_arm_left), and model.cabin does not say where the driver_arm_left is` | The model and the car's file are not of one export. Export the car again. |
| `the steering_wheel's hub is <n> m outside its faces`, `the driver_arm_left's hand is <n> m from the steering_wheel's rim ...`, `the driver_arm_left's shoulder is <n> m outside its faces` | A place in `[model.cabin]` does not fit the model, as after moving a mesh without exporting. Export the car again. |
| `` unknown field `cabin` `` | The game is older than the car: it does not know cars with a [driver of their own](Making-a-car#the-steering-wheel-and-the-driver). |
| `car.name: 1 to 32 printable ASCII characters, none of them a space at either end` | The name is empty, over 32 characters, not ASCII, or has a space at an end. |
| `car.model: <n> is not an original car's number, 0 to 33` | The model of the new car is one of the game's. |
| `car.description: at most 7 lines of at most 48 characters, letters with accents (Latin-1) among them` | The description has more lines, a longer one, or a character the game's fonts have not. With its words in `lang/`, it is the player's language's text that is wrong. |
| `sheet.<key>: 0 to <n>` | A figure of the car's `[sheet]` is below 0, or more than its page shows ([Car files](Car-files#what-its-pages-say-sheet)). |
| `sheet.<key>: 1 to 24 characters, letters with accents (Latin-1) among them` | A word of the `[sheet]` is empty, too long or has a character the game's fonts have not. |
| `spec.<name> is not a field of a car's spec (the fields are <list>)` | An unknown field in `[spec]`; the message lists the real ones. |
| `spec.<name>: <reason>` | The value is wrong: `a whole number is expected`, `a number is expected`, `one number is expected, not a list`, `a list of <n> numbers is expected, this has <m>`, `<n> is not between <low> and <high>`. |
| `flags.<name>: is not a flag of a car (the flags are has_views, gets_mud, hit_sounds, shows_parts, lights)` | An unknown flag. |
| `` flags.<name>: `true` or `false` is expected `` | A flag is a boolean. |
| `flags.lights: a car's number is expected` or `flags.lights: <n> is not a car's number, 0 to 33` | `lights` is the number of one of the game's cars. |
| `<TOML message>` | Not valid TOML, a missing key or an unknown one. |

Also `cars/<name>.toml is not UTF-8 text`. Any number of new cars can be in force together ([Car files](Car-files#many-cars-at-once)).

## assets.toml and asset packs

`assets.toml` lists a mod's added models and pictures ([Adding models and pictures](Adding-models-and-pictures)). The
messages begin `assets.toml:`.

| Message | Cause and fix |
| --- | --- |
| `assets.toml: <TOML message>` | Not valid TOML, a missing or unknown key. |
| `assets.toml: more than 256 models or pictures` | At most 256 of each in one mod. |
| `assets.toml: the picture <name>: <id message>` | Also for `the model <name>`: the name is not a valid content name. |
| `assets.toml: the picture <name> is listed twice` | Also `the model <name> is listed twice`. |
| `assets.toml: the picture <name>: <path> is no file name` | The `file` is not a valid path. |
| `assets.toml: the picture <name> names <path>, which is not a file of the mod` | Also for models. The default file is `pictures/<name>.pcx` and `models/<name>.ro3`. |
| `assets.toml: the model <name> lists the picture <id> twice` | A picture twice in a model's `pictures`. |
| `assets.toml: the model <name> lists too many pictures` | More than 256. |
| `assets.toml: the model <name> behaves like object kind <k>, which is not one of the game's (below 800)` | `behaves_like` must be one of the game's kinds. |
| `assets.toml: the model <name>: sound <v> is past the game's sounds (0 to <n>)` | Also `fades_at <v> is past <n>`. |
| `<key> is in a folder for added models and pictures, and the mod has no assets.toml` | A file in `models/` or `pictures/` with no `assets.toml`. |
| `assets.toml: the file <key> is in a folder for added models and pictures, and the list names no model or picture with it` | A file in `models/` or `pictures/` that `assets.toml` does not list. List it, or move it out of those folders. |
| `assets.toml is not UTF-8 text` | Save as UTF-8. |

When the mods are put in force, the added assets are numbered together:

| Message | Cause and fix |
| --- | --- |
| `adds <models|pictures> past the <400|1000> the game has numbers for (the mods in force that add some: <ids>)` | All mods in force together may add 400 models and 1000 pictures for stages. Switch a pack off. |
| `adds <models of cars|pictures of cars> past the <31568|28768> the game has numbers for (the mods in force that add some: <ids>)` | The models and pictures cars name as their parts are numbered apart ([Car files](Car-files#many-cars-at-once)): some 3000 cars with all of their own fit. |
| `the model <id> is drawn with the picture <id>, which is a part of a car: only that car is drawn with it` | A stage's model names a picture that a car's file names as one of its own. List the picture's file again under another name for the stage's model. |
| `the <model|picture> <id> is a part of a car: a stage cannot use it (list the file again under another name)` | An edit list, a stage or a program names an asset a car's file names as its body, dented body, hull, picture or icon. |
| `holds <mod>/<name>, which <other> holds too` | A model and a picture of one mod have the same name: one id names one asset. Rename one. |
| `the model <id> is drawn with the picture <id>, which no mod in force holds` | A model uses a picture from a pack that is off or missing. Add the pack to `depends`. |

## Programs

A program is a WebAssembly module ([Mod programs](Mod-programs), [Program API](Program-API)). Some refusals are at the
scan, some when the program is first used, some while it runs.

At the scan, with the mod:

| Message | Cause and fix |
| --- | --- |
| `the program <file> is not there (not built yet?)` | `[[programs]]` names a file the mod does not hold. |
| `its program is not built: run build.sh or build.cmd in its project` | The same, for a mod made on this machine with a program's project: the mod is like this until the project's build script (`build.sh`, or `build.cmd` on Windows) has run once. |
| `the program <file> is <n> bytes, more than the 67108864 the game loads` | A module over 64 MB. |

When the program is started (the mod is refused, or its interface program is stopped). A stopped interface program
shows `interface, stopped: <reason>` on the mods page, a notice `The mod <name>'s program stopped: <reason>. It stays off
until the mods are read again.` over the race and in the log `mods: <id>: interface program stopped: <reason>`. The
reasons:

| Reason | Cause and fix |
| --- | --- |
| `it is not a module this game runs: <why>` | The bytes are not a valid WebAssembly module, or use a feature the interpreter does not run, or the module is over the limits (`<n> bytes, more than the 67108864 the game loads`, `declares memory of more than 1024 MB`). Build for the plain core WebAssembly the SDK targets. |
| ... `(built with a newer Rust than the game takes? Use the version in the project's rust-toolchain.toml)` | `<why>` names a feature that is not enabled: a newer Rust switches on WebAssembly features the game does not run. Build with the version the project of a new mod names. |
| `it imports <module>::<name>, which this game does not give (it runs api 1; a program built for a later one needs a newer game)` | The module imports a function the game's API does not have, or has it with another signature (`... (not with the signature the API gives it)`). Only the `rc2k` module's functions of the api the manifest names may be imported. |
| `it does not export <name> as the API says` | A required export is missing or has the wrong type: `memory`, `rc2k_api`, `rc2k_alloc`, `rc2k_free`, `rc2k_init`, `rc2k_call`. |
| `it was built for api <n> but the mod's manifest says api <m> (write `api = <n>` for it in mod.toml)` | The module's `rc2k_api` and the manifest's `api` differ. Make them agree. When `<n>` is more than the game runs, the message ends `(this game runs api 1: the program needs a newer game)` instead. |
| `it asks for api <n>, which is newer than this game runs (it runs 1): the mod needs a newer game` | The program was built with a newer `rc2k_program` than this game has. Update the game, or build with the crate version the game's `--new-mod` project names. |
| `it needed more memory than the <n> MB allowed` | The module's memory is over the limit. |
| `its module is not the one the mod was accepted with (read the mods again)` | The file changed after the scan. Choose "look in the mods folder again". |
| `its module cannot be read: <reason>` | The file is gone or unreadable. |
| `it did not start: it <reason>` | `rc2k_init` trapped or failed. |
| `it registered what the game does not take: it <reason>` | The program's list of handlers is one the game does not take: a handler the game does not have, one twice, or more than 256. The same message stops a program whose handler changed the list while it ran (`guest::change_handlers`) into one the game refuses ([Interface programs](Program-interface#changing-the-handlers-while-the-program-runs)). |
| `it registered what the game does not take: it has the record OUT_REGISTER, which is not what it should be (was the program built with an older rc2k_program than this game's? Build it again)` | The game could not read a registration of the program. The usual cause is a `.wasm` built before the game's last change to the registration record (the API number stays 1 while the crate is unreleased): build the program again with the `rc2k_program` of this game. |
| `added a menu entry but registered no menu.pick handler` | The program added entries to a menu and gave no function for `menu.pick`; it is stopped when the player picks one of its entries. Give `handlers.menu_pick(f)`. |
| `` it registered what the game does not take: it registers <event> with HUD inputs (<names>), which only a HUD piece's handler (hud.frame) is told of `` | A handler of an event other than `hud.frame` was registered with inputs (`Registration::inputs`; `Handlers::hud_frame` is the one call that sets them). |
| `` it registered a HUD handler for the piece `<id>`, which the mod's manifest does not list `` | The program and `[[hud_pieces]]` disagree. |
| `` the mod's manifest lists the HUD piece `<id>`, which the program has no handler for `` | Same, the other way. |

While it runs, a call that fails stops the program with `its <handler> ` and one of these (`<handler>` is the
call's name, for example `menu.pick`). A call of a piece (a HUD piece) does not stop the
program: the piece is switched off, after a few failures or at once for a trap, and the reason is one of these after
`it ` ([HUD pieces at the limit](Program-limits#hud-pieces-at-the-limit)). A HUD piece also has these reasons of its
own:

| Reason | Cause and fix |
| --- | --- |
| `it failed 3 of its last 120 calls, the last because it <reason>` | The piece's calls ran out of instructions or time, gave up or drew what the checks refuse, three times close together. |
| `it ran its reserve of instructions dry 2 times before it filled again: its calls cost more than 400000 instructions on average` | The piece's calls are steadily over a call's allowance (the log warned of it before), or one of them needs more than any reserve every time. Make the drawing cheaper, or do the large job once and keep it. |

The reasons of a failed call:

| Reason | Cause and fix |
| --- | --- |
| `stopped: <trap>` | The program trapped (an out-of-bounds access, an unreachable instruction, a stack overflow). |
| `ran more instructions than a call may` | A call used more instructions than a call is given. |
| `took too long (limit <n> ms)` | A call took longer than its time limit. A call stopped for this or for running more instructions than it may is abandoned mid-function: the program is restarted with a fresh instance for its next call (and loses what it held in memory), and the player gets a notice naming the mod and the program, once a run ([What stops a program](Program-limits#what-stops-a-program)). |
| `was stopped: <path> could not be read: <reason>` | A file the program asked for is there and could not be read (a file of the mod's `programs/` folder that is a link or too large, a damaged zip entry, a damaged packed file of the game). The call ends there: the program is never answered "not found" for such a file, so it cannot build or draw as if the file were missing. |
| `gave up (<status>): <reason>` | The program returned an error status of its own. |
| `gave up (<status>) without a reason` | The same, with no text. |
| `shows a results table with no title, and a program's results table gives its own` / `shows a results table with no heading, and a program's results table names its own rally` | A `ShowScreen` of `GameScreen::Results` whose `title` or `heading` is empty. A program's results table never shows the game's title or the name of one of its rallies: give both (`ResultsTable::new(title, heading, rows)`, [Showing the game's screens](Program-pages#showing-the-games-screens)). |
| `gives row <n> of its results table a time faster than the row before it: ...` / `... a time after a row without one: ...` | The rows of a `GameScreen::Results` without a points column are not in order: the rows with a time come first, each no faster than the one before (a row's gap is its time less the first row's), then the rows with `ResultTime::Retired` or `ResultTime::NotFinished`. With a points column (`points_heading`) the rows are in the program's order. |
| `gives the points column of its results table an empty head: no column is None` / `gives row <n> of its results table <p> points, and the most is 99999` | A `GameScreen::Results` whose `points_heading` is `Some("")`, or a row whose `points` pass `MAX_RESULT_POINTS`. |
| `asked for a game screen the game cannot show: the car <id> of its results is not in force` | A row of a `GameScreen::Results` names a car that is not in force (a mod's car whose mod is off, a number past the game's cars). |
| `shows a driver's result page with no title, and a program's result page gives its own` / `shows a driver's result page with no heading, and a program's result page names its own rally` | A `ShowScreen` of `GameScreen::PlayerResult` whose `title` or `heading` is empty. Give both (`PlayerResult::new(title, heading, name, nation, car)`, [Showing the game's screens](Program-pages#showing-the-games-screens)). |
| `gives its result page a time of <ms> ms, and the most is ...` / `gives its result page a top speed of <n> tenths of a mile an hour, and the most is 5000` | A `GameScreen::PlayerResult` whose `time_ms` or `top_speed_tenths_mph` is past the game's (`MAX_RESULT_TIME_MS`, `MAX_TOP_SPEED`). |
| `asked for a game screen the game cannot show: the car <id> of its result page is not in force` | A `GameScreen::PlayerResult` names a car that is not in force. |
| `asked for a game screen the game cannot show: the car <id> of its players' results is not in force` | A row of a `GameScreen::PlayersResults` names a car that is not in force. |
| `asked for a game screen the game cannot show: the car <id> of its best times is not in force` | A row of a `GameScreen::BestTimes` names a car that is not in force. |
| `shows the players' results with no title, ...` / `... with no heading, ...` / `gives the points column of its players' results an empty head: ...` | A `GameScreen::PlayersResults` whose `title` or `heading` is empty, or whose `points_heading` is `Some("")` (no points column is `None`). |
| `gives row <n> of its players' results a time faster than the row before it: ...` / `... a time after a row without one: ...` / `... <n> points, and the most is 99999` | The rows of a `GameScreen::PlayersResults` are out of order (the rows with a time first, fastest first), or give points past the game's. |
| `shows best times with no title, ...` / `... with no heading, ...` / `shows <n> best times, and the page shows 1 to 10` | A `GameScreen::BestTimes` whose `title` or `heading` is empty, or with no rows or more than ten. |
| `gives best time <n> a time faster than the one before it: ...` / `gives best time <n> a time of <ms> ms, and the most is ...` | The rows of a `GameScreen::BestTimes` are out of order (the best first), or a time is past the game's. |
| `asked for a game screen the game cannot show: the car <id> of its best scores is not in force` | A row of a `GameScreen::BestScores` names a car that is not in force. |
| `shows best scores with no title, ...` / `... with no heading, ...` / `shows <n> best scores, and the page shows 1 to 10` | A `GameScreen::BestScores` whose `title` or `heading` is empty, or with no rows or more than ten. |
| `gives best score <n> a score higher than the one before it: ...` / `gives best score <n> a score of <s>, and the most is 9999999` | The rows of a `GameScreen::BestScores` are out of order (the highest first), or a score is past `MAX_BEST_SCORE`. |
| `shows a review with no title, ...` / `shows a review with no label for its leaving item, ...` / `shows a review whose next item has no label ...` | A `GameScreen::Review` whose `title` or `leave` is empty, or whose `next` is `Some("")` (no next item is `None`). |
| `shows a stage page with no heading, and a program's stage page names its own rally` | A `ShowScreen` of `GameScreen::StageDetails` whose `heading` is empty. A program's stage page never shows the name the game gives the stage's rally: give the line over the stage (`StagePage::new(stages, heading)`, [Showing the game's screens](Program-pages#showing-the-games-screens)). |

An entry on the rally modes menu that chooses a model ([The object of an entry](Program-interface#the-object-of-an-entry))
stops the program with `its menu.entries for rally.modes ... its entry <key> <why>`, where `<why>` is one of:

| Reason | Cause and fix |
| --- | --- |
| `has a model "<id>", which is not the id of a model (...)` | The id is not `modid/name` or a bare `name`. |
| `shows the model <id>, which no mod in force adds` | No `[[model]]` of that id in a mod in force (the asset pack must be in the program's `depends`). |
| `shows the model <id>, and its file <file> is not in the mod` / `is not an object file: ...` / `has no faces to show` / `has no extent: every point is at its origin` | The model's file is missing, not an object file, has no faces, or is a single point. |
| `shows the model <id>, and a face names the game's picture <n>, which a menu cannot hold beside the model's own` | A face names a picture of the game's. Use the model's own pictures (`pictures` of its `[[model]]`, a face's place in the list). |
| `shows the model <id>, and a face names its picture <n>, and the model lists <m>` | A face names a place past the model's list. |
| `shows the model <id>, and the model lists <n> pictures, and a menu holds 8 for each` | A model lists more than 8 pictures. |
| `shows the model <id>, and the models of the menu's entries need more of <what> than the menu has room for` | The models together need more object memory (points, faces) than the menu has left: make them smaller. |
| `shows the model <id>, and the menu's entries show 3 different models already, as many as it holds` | The entries of the menu (every mod's together, or the items of a program's ring) name more than 3 different models. Let entries share a model, or show a picture or a game object instead. |

A HUD frame that runs over, draws wrongly (a drawing the checks refuse, including a `Valid::UntilChange` of an input
the piece did not ask for: "which its piece did not ask for", or a picture or font file that is not there) or whose
handler returns `Err` is only skipped (nothing is drawn for it); the third such frame among the piece's last 120 calls
switches the piece off (`it failed 3 of its last 120 calls, the last because it <reason>`), and a trap switches it off
at once. The program and its other pieces go on.

### Pictures and fonts of a HUD program

A drawing the game refuses is skipped, as above, and the reason is `returned a reply that <why>` (in the stopping message:
`... the last because it returned a reply that <why>`). The `<why>` of a drawing with pictures and fonts:

| `<why>` | Cause and fix |
| --- | --- |
| `draws in font <n>, of the 2 there are` | `Font::Game(n)` is 0 or 1. |
| `draws text in one of the game's fonts inside a round clip (only a font file of the mod is cut to a circle)` | A `Text` with `Font::Game` between a `ClipCircle` and its `EndClip`. Put the text after the `EndClip`, or use `Font::File`. |
| `` draws the character U+<code>, which the game's fonts have not (ASCII and Latin-1 letters, digits, punctuation and spaces, in a Polish game the Polish letters too, each accented letter as one character) `` | A text in a game font has a character those fonts cannot draw. Use a font file of the mod (`Font::File`) for it. |
| `` draws a font "<file>", which is not a .ttf or .otf file of its programs/ folder (a path of lower-case letters, digits and _ - . with / between folders) `` | `Font::File` names something other than a `.ttf` or `.otf` in the mod's `programs/` folder. |
| `` draws a picture "<file>", which is not a .png file of its programs/ folder (a path of lower-case letters, digits and _ - . with / between folders) `` | A `PictureRef::File` that is not a `.png` in `programs/`. |
| `draws the picture <file>, which is not in the mod` (or `draws text in the font <file>, ...`) | No such file in the mod. |
| `draws the picture <file>, which is more than <n> bytes` | A PNG over 4194304 bytes (a font over 2097152). |
| `draws the picture <file>, which could not be read: <why>` | The file is there and could not be read. |
| `draws the picture <file>: <why>` | The file is not a picture the game reads: `a file that is not a PNG`, or the PNG reader's own words (`a PNG without its header first`, an interlaced PNG, a damaged one), or a size past 1024 pixels a side (`the picture <file> is <w> by <h> pixels (a picture is 1 to 1024 pixels a side)`). |
| `draws text in the font <file> is not a TrueType or OpenType font the game can read (<why>)` | A font file the game cannot read. Also `is a font without glyphs`, `is a font without a line height`, `is <n> bytes (a font file is at most 2097152)`. |
| `draws the picture <file>: its drawings name 16 picture files already` | A mod's drawings name 16 different PNG files at most. |
| `draws text in the font <file>: its drawings name 4 font files already` | A mod's drawings and text pictures name 4 different font files at most. |
| `` draws the game's picture <name>, which the game has none of `` | A `GamePicture` whose number there is no picture for (a gear past 7, a digit past 9, a pace note past 15). |
| `draws the made picture <id>, which the program does not hold (never made, or dropped)` | A `PictureRef::Made` of an id the program did not make or has dropped. |
| `draws the part <x>, <y> of <w> by <h> pixels of <picture>, which is <w> by <h> pixels` | A `part` that is not inside the picture: it begins at 0 or more and ends within the picture's width and height. |
| `is valid until a change of <names>, which its piece did not ask for (it would never be drawn again)` | `Valid::UntilChange` names an input the piece's `hud_frame` did not list. |
| `is valid until a change of no input (it would never be drawn again)` | `Valid::UntilChange` of an empty set of inputs. |
| `has a drawn text of <n> characters, more than the 64 allowed` | A `Text` over 64 characters. Also `has an empty drawn text` and `has a drawn text with the character U+<code>, which may not be shown` (a control character). |
| `draws text <n> units high, not 6 to 200` | A `Text`'s `size`. |

The functions that make and read pictures answer an error to the program (`Error::BadPath`, `NotFound`, `TooBig`,
`BadArgument`, `QuotaUsed`, `NotKept`, `NotAllowed`; the codes -2, -3, -5, -7, -6, -8 and -4 of [Program API](Program-API))
and the game writes why in `rc2k.log`, as `program of <id> [warn]: the game refused a picture: <reason>`:

| Reason | Function and code | Cause and fix |
| --- | --- | --- |
| `<file> is not in the mod` | `read_picture`, `text_pixels`, `text_box`: `NotFound` | No such file in the mod's `programs/` folder. |
| `<file> is more than <n> bytes` | `read_picture`: `TooBig` (4194304); `text_pixels`, `text_box`: `TooBig` (2097152) | The file is too large. |
| `the picture <file> is <n> bytes (a picture file is at most 4194304)` | `read_picture`: `TooBig` | The same, found after reading. |
| `the picture <file>: a file that is not a PNG` | `read_picture`: `BadArgument` | The file's first bytes are not a PNG's. Other words after the colon are the PNG reader's own (a PNG without its header first, an interlaced PNG, a damaged one). |
| `the picture <file> is <w> by <h> pixels (a picture is 1 to 1024 pixels a side)` | `read_picture`: `TooBig`; `BadArgument` when a side is 0 | A picture side past 1024. |
| `the font <file> <why>` | `text_pixels`, `text_box`: `TooBig` for a font file over 2097152 bytes, else `BadArgument` | The file is not a font the game reads, as `is not a TrueType or OpenType font the game can read (<why>)`. |
| `the font <file>: the program uses 4 font files already` | `text_pixels`, `text_box`: `QuotaUsed` | At most 4 font files in use. |
| `the font <file> cannot draw "<text>": <why>` | `text_pixels`: `TooBig` when the words would be wider than 1024 pixels (`pixels wide`), else `BadArgument` | The font cannot make this text at this height. |
| `a text picture <n> pixels high (a line is 4 to 256 pixels)` | `text_pixels`: `BadArgument` | `height` outside 4 to 256. |
| `a text picture of <n> characters (1 to 64)` | `text_pixels`: `BadArgument` | An empty text, or one over 64 characters. |
| `a text picture with a control character` | `text_pixels`: `BadArgument` | A line break, a tab or another control character. |
| `a measured text of <n> characters (1 to 64)` | `text_box`: `BadArgument` | An empty text, or one over 64 characters. |
| `a measured text with a control character` | `text_box`: `BadArgument` | A line break, a tab or another control character. |
| `the font <file> cannot measure "<text>": <why>` | `text_box`: `BadArgument` | A glyph of the text is not a letter's outline (`a glyph that reaches more than two lines past its place`, `a glyph of more than 20000 segments`). |
| `a text picture is <w> by <h> pixels (a picture is 1 to 1024 pixels a side)` | `text_pixels`: `TooBig` | The words are wider than a picture may be. |
| `a made picture is <w> by <h> pixels (a picture is 1 to 1024 pixels a side)` | `make_picture`, `replace_picture`: `TooBig`; `BadArgument` when a side is 0 | A made picture is 1 to 1024 pixels a side. |
| `a made picture of <w> by <h> pixels came with <n> bytes, not the <m> it has` | `make_picture`: `BadArgument` | `rgba` is not `width * height * 4` bytes. |
| `the program holds 32 made pictures already (it may drop one)` | `make_picture`: `QuotaUsed` | Drop a picture first. |
| `a made picture of <n> bytes: with the <m> the program holds that is more than the 16777216 it may (it may drop one)` | `make_picture`, `replace_picture`: `TooBig` | The pictures held together would pass 16 MB of pixels. Drop one. |
| `the program holds no made picture <id>` | `replace_picture`, `drop_picture`: `NotKept` | The id was never made, or is dropped. |

A font that cannot draw a text a drawing names (`Font::File`) is written once in the log as `mods: hud: the font <file>
cannot draw "<text>": <why>`, and the text is not drawn.
A course builder is read again from its file each time it builds, and the file must be the one the mod was accepted
with: if it changed, the build fails with `the file <file> of the mod <id> changed since the mod was accepted`. Choose
"look in the mods folder again".

A course builder's result is checked when it is built (the race's start), and
refused with a reason that begins the program's name: for example `has pictures the stage's lists cannot hold: <why>`
(the result's texture table names pictures of kinds past the first 256, which are loaded with the stage, and the
stage's picture lists have no room for them; the pictures the result loads itself, as `OUT_PICTURES`, need no
room) and `has a course the game cannot hold: <why>`. Make the result smaller or name fewer pictures
([Program course builders](Program-course-builders)).

## Dependencies and version

| Message | Cause and fix |
| --- | --- |
| `the mod needs the game >= <v>, this is the game <g>` | Checked before anything else of the mod. `game` asks for a newer game than this one (the number in the program's `Cargo.toml`). Update the game, or lower `game` if the mod does not need it. |
| `needs the mod <id> (>= <v>), which is not installed` | `depends` names a mod that is not in the mods folder. Add it. |
| `needs the mod <id> (>= <v>), which is off` | The mod is installed and off. Switch it on. |
| `needs the mod <id> (>= <v>), which is left out (<reason>)` | The needed mod is on but left out for the reason. Fix that first. |
| `needs the mod <id> (>= <v>), which is left out` | It is wanted but left out. |
| `needs the mod <id> (>= <v>), which is refused (<reason>)` | The needed mod is refused for the reason. |
| `needs the mod <id> (>= <v>), but its version is <v2>` | The installed version is lower than asked. Update it. |
| `is in a cycle of dependencies: <a> -> <b> -> <a>` | Mods that need each other in a ring are all left out. |

A mod left out for a need comes back when the need is met. A mod is loaded after the mods it needs, whatever the list's
order is.

## Adding a mod from the page

"add a mod" and "add a mod folder" check the file before copying it. A refusal shows a notice,
`The mod was not added: <reason>`, and nothing is copied. All the reasons of the mod above can come up, and these:

| Reason | Cause and fix |
| --- | --- |
| `<path> is not a folder` | "add a mod folder" was given a file. |
| `it is not a zip file that can be read (<reason>)` | The file is not a zip, or one of the zip messages above. |
| `it is not a mod: the zip file has no readable mod.toml at its top (<reason>)` | Also `the folder has no readable mod.toml at its top`. The zip holds a folder that holds the mod, or none. |
| `mod.toml is not right: <manifest message>` | The manifest is refused. |
| `it holds more than 65536 files` | A mod holds at most 65536 files, a bound far above any real pack. It has no total size limit (texture packs are large), only this and the bound below, whether it is added from the page or put in `mods` by hand. |
| `its files that decide play hold more than 256 MB` (also with `(reached at <file>)`) | The files that decide play (not pictures, sounds or films) are held in memory to fingerprint the mod: at most 256 MB of them, those in the variants' folders included (counted by the file each stands for). |
| `<file> is longer than <n> bytes` | A text file over its size: 64 KB for `mod.toml`, 32 MB for a stage's edit list and its lines file, 1 MB for other text files of a mod. |
| `it is longer than the <n> bytes the game reads of it` | The player's own files in `var` are read with a cap too: 1 MB (1048576 bytes) for the settings and list files (`rc2k.toml`, a mod's `settings.toml` and `hud.toml` under `var/mods/<id>/`, `rc2k_texture_sets.toml`), 16 MB (16777216 bytes) for the record file `var/mods/records.toml`. A file past its cap is refused with this reason in the log (the options and the records say it in their refusals; the others go on with their defaults, as for a file that is not valid) and is never read whole. Cut the file down or remove it. |
| `mod.toml: <list>: at most <n>` | More `depends` (32), `programs` (16), `hud_pieces`, `settings` or `files_if` (80) than allowed. |
| `it needs the mod <id> (>= <v>), which is not installed: add that mod first` | Add the needed mod first. |
| `it needs the mod <id> (>= <v>), but the version installed is <v2>` | Update the needed mod first. |
| `copying into <folder> failed: <reason>` | The copy to the mods folder failed (no room, no permission). |
| `there is no window to show the dialog over` | The file dialog could not open. |
| `<name> could not be kept: <reason>` | In the web build, the chosen file could not be stored. |

If a mod with the same id is installed, the game asks first: `A mod with this id is installed already:`, then
`<id>: installed <v1>, offered <v2> (newer | the same version | older)`, then `Replace it with the one picked?`. While a
game or a replay is played with its own mods, the page says `Mods cannot be added or removed while a game or a replay is
played with its own mods. Finish or leave it first.`

A host sends a mod of at most 2048 files and 32 MB over the network ([Mods in play](Mods-in-play)); a bigger one
each player adds on their own machine.

## Limits when several mods are on

These leave the mod out with the reason, once it is switched on. The mods before it in the list (and the mods it needs)
count first.

| Message | Cause and fix |
| --- | --- |
| `its <n> rallies do not fit: the mods before it add <m> and the game has room for 248 in all` | The mods in force add at most 248 rallies together. |
| `its <n> cars do not fit: the mods before it add <m> and the game has ids for the texts of 524288 in all` | The only count of cars there is: the ids of their names and pages. |
| `its edit list of stage <n> and the mod <other>'s <overlap>: two mods cannot change the same thing, so the later one is refused` | Two edit lists change the same face or point. |
| `` its HUD piece `<id>` replaces the game's `<piece>`, which the mod <other> replaces already: only one mod can replace a piece of the game's HUD, so the later mod is refused (switch one of the two off) `` | Two mods in force have a HUD piece that replaces the same piece of the game's HUD with `races = "all"`. The later mod is refused: switch one of the two off, or give the piece of one of them `races = "own"`. |
| `its sections of stage <n> and the mod <other>'s: a stage has one set of sections, so the later mod is refused` | Two mods give sections to one stage of the game. |
| `rallies/<id>.toml: stage <n>: the stage <mod>:<name> is not in a mod in force` | A rally names a stage no mod in force has. |
| `adds <models|pictures> past the <room> ...` | See the assets rows. |

## Replays, saved games and network games

A replay or a saved game made with mods, and a network game, can refuse for mod reasons too: a mod that changes play is
not installed, or has other files. Those messages are in [Mods in play](Mods-in-play).
