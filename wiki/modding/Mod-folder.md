# What goes in a mod folder

*Category: [Modding](Modding)*

Every path a mod may hold, what the game takes each file for, how files are named, what is checked when
the mod is found, and which files change how the game plays. The same holds for a folder and for a `.zip`.

## The tree

```
mods/
  my_mod/                       the folder is named by the mod's id
    mod.toml                    the manifest (needed)
    files/...                   files in the place of the game's own
    srclvls/levelNN/...         raw course files, edit lists and sections of the game's stages
    stages/<id>/...             stages the mod adds
    rallies/<id>.toml           rallies the mod adds
    cars/<NN>.toml              changes to one of the game's cars, another model for it
    cars/<mod>/<car>.toml       the same for a car another mod adds
    cars/<id>.toml              cars the mod adds
    assets.toml                 the list of added models and pictures
    presets.toml                looks for the stage editor the game used to have (not read)
    models/*.ro3                added models
    pictures/*.pcx, *.png       added pictures
    programs/*.wasm             programs, and data files of their own
    variants/<name>/...         files that go with a value of a setting
```

| Path | What it is | Counts as | Format |
| --- | --- | --- | --- |
| `mod.toml` | the manifest | neither (it is not in the fingerprint) | [mod.toml](Mod-manifest) |
| `files/**` | a file in the place of the game's file of the same path | by its kind, see [below](#looks-and-behaviour) | [Replacing the game's files](Replacing-the-games-files), [Data formats](Data-formats) |
| `srclvls/levelNN/cdat00c` and the other raw course files | a course the game reads before its packed one | behaviour | [Course files](Course-files) |
| `srclvls/levelNN/cdat00c.edit.toml` | an edit list: changes to the game's stage NN | behaviour | [Stages of a mod](Mod-stages#the-edit-list) |
| `srclvls/levelNN/sections.toml`, `<name>.look` beside it | sections for the game's stage NN | behaviour | [Course sections](Course-sections) |
| `stages/<id>/stage.toml`, `cdat00c` | a stage of the mod: its manifest and its course (both needed) | behaviour | [Stages of a mod](Mod-stages) |
| `stages/<id>/localdat`, `map.sq`, `menu.png`, `pacenotes.toml`, `sections.toml`, `<name>.look`, `tx0902.pcx`, `tx0904.pcx` .. `tx0988.pcx` (even numbers) | the stage's settings, route map, sections, looks and own pictures | behaviour | [Stages of a mod](Mod-stages) |
| `rallies/<id>.toml` | a rally | behaviour, of the rally only | [Rallies and cars](Mod-rallies-and-cars) |
| `cars/<NN>.toml`, `cars/<id>.toml` | a changed car, a new car (with a model of its own: [Making a car](Making-a-car)) | behaviour | [Car files](Car-files) |
| `lang/<code>.toml` | the mod's texts in one language | neither (a look) | [Mod texts](Mod-texts) |
| `assets.toml`, `models/`, `pictures/` | added models and pictures | behaviour | [Asset packs](Adding-models-and-pictures) |
| `presets.toml` | wall, road and stream looks for the stage editor the game used to have | neither (the game does not read it) | |
| a `.wasm` file a `[[programs]]` table names | a program | a course builder: behaviour; an interface program: neither | [Mod programs](Mod-programs) |
| other files under `programs/` | data a program of the mod reads, and the documents of its modes | behaviour | [Editor modes](Program-editor-modes#documents-on-disk) |
| the folder of a `[[files_if]]` table | files that stand for the mod's own while a setting has a value | as the file each stands for | [Settings and variants](Mod-settings) |
| `stage_lines/...` | the road lines of the stage editor the game used to have (a list of its reference pictures, `*.views.toml`, is refused) | see the page | [Stages of a mod](Mod-stages#what-the-removed-stage-editor-wrote-into-a-mod) |

Not allowed:

- `var/**` and `savedata/**`: the player's own saves and settings. A mod that holds a file there is
  refused.
- A file in `stages/<id>/` that is none of the stage's files, and a file in `models/` or `pictures/` that
  `assets.toml` does not name: the mod is refused, naming the file.

Any other file is taken as a data file of the game's, and **a data file counts as behaviour**. A
`README.txt` in a mod gives it a fingerprint and takes the game's own records out of use while the mod is
on, as a changed table would. Keep notes, sources and licence texts out of the mod's folder, or in a file
whose name begins with a dot, which is not looked at. The one exception is `README.md` at the mod's root
(any case): the mod's own notes, which are not looked at either. A `README.md` in a deeper folder is a
file like any other.

Nothing in a mod's folder says who made it. The game keeps the ids of the mods made on this machine (with
the mods page's "new mod" or `--new-mod`) in a file of its own, `var/mods/own.toml`:

<!-- example: own_mods -->
```toml
format = 1

[[mod]]
id = "night_hud"
project = true

[[mod]]
id = "my-edits"
```

`project = true` is a mod made with a program's project. Removing
a mod on the mods page takes it out of the list.

## Names

- **The mod's id**, which is the folder's name: lower-case letters, digits, `_` and `-`, 1 to 32
  characters, and not a Windows device name (`con`, `prn`, `aux`, `nul`, `com0` to `com9`, `lpt0` to
  `lpt9`; for a file also `conin$` and `conout$`).
- **Content names** (a stage's folder, a rally's and a new car's file name, a setting's id, an added
  model's or picture's name): the same letters, 1 to 48 characters. A new car's file name is 1 to 32 characters and not all digits. A look
  file's name is at most 24 characters before `.look`.
- **Files**: ASCII letters, digits, space and `._-+=,()[]!#$&'@~`. No other character: not a letter with
  an accent, and none of `: * ? " < > |`. A part of a path does not start with a space, does not end with a
  space or a dot, and is not empty, `.` or `..`. No part is a Windows device name, with or without an
  extension (`con`, `nul.txt`, `COM1`; the names as for the id).
- **Case** does not matter, and `/` and `\` are the same: the game matches names as it matches its own.
  Two files of a mod that differ only in case are refused, since the game could not tell them apart.
- **Length**: a file's path, with the game's folder and `mods/<id>/` in front, must fit the game's path
  buffer of 256 characters. A game installed deep in the disk leaves less room; the refusal says how much.
- **Depth**: folders at most 16 deep.
- **Links** and other special files inside a mod are refused. A mod holds plain files and folders.
  The mod's own folder in `mods` may be a link to a folder kept elsewhere; a link to a zip is refused.
- **Not looked at**: names that begin with a dot (`.git`, `.DS_Store`), `Thumbs.db` and `desktop.ini`, and
  `README.md` at the mod's root. They cannot refuse a mod or change its fingerprint.

## Which file wins

The game asks for a file by its path. It looks in the mods in force, in the order of the mods page, and
then in its own folder.

- When two mods hold a file of one path, the **earlier** mod's is used.
- A mod is always after the mods it `depends` on, whatever the page's order.
- A file of a variant folder in force comes before the mod's own file of the same path.
- Edit lists are not files that win: the lists of several mods for one stage are all applied, in the mods'
  order, unless two change the same thing ([the edit list](Mod-stages#the-edit-list)).
- A texture's PNG and PCX are layers of one picture
  ([Replacement textures](Replacement-textures)).

Files the game finds by a list of a folder (the language files, the screenshot numbers) are listed from
the game's own folder: a mod replaces such a file by its name and cannot add one.

## Looks and behaviour

A file is a **look** when it is only drawn or heard, and **behaviour** when it changes how the game plays.
The difference decides three things: the mod's fingerprint, whether replays and saved games need the mod,
and whether the game's own records stay in use ([Mods in play](Mods-in-play)).

| Kind | Where | Counts as | On the mods page |
| --- | --- | --- | --- |
| Textures, sprites, fonts | `.pcx`, `.png`, `.bun` anywhere but `pictures/` and the course folders (`stages/`, `srclvls/`, `files/levels/`: a file there is a course file, behaviour) | look | pictures |
| Menu screens, stage maps, slides | `files/g/graphics/screens`, `files/g/slides` `.png` | look | pictures |
| Sounds and speech | `.wav` outside `files/music` | look | sounds |
| Music | `files/music/**` | look | tunes |
| Films | `.mpg`, `.avi` | look | films |
| In-race maps | `files/maps/**` | look | maps |
| Language texts | `files/locale/**`, `lang/**` (also a speech in a language, `lang/pt/...`) | look | language files |
| Models of the menus | `.ro3` outside the folders below | look | menu models |
| The other copies of models | `.lwo`, `.ro4` | nothing (the game never opens them) | unused files |
| Presets for the removed stage editor | `presets.toml` at the mod's top | nothing (the game does not read it) | unused files |
| What saving leaves beside a file | `*.bak` (the file before the last save), `*.tmp` (a write cut off) | nothing (neither the game nor a program may read one) | unused files |
| An interface program | the `.wasm` of a `kind = "interface"` table | nothing | interface programs |
| Models of the cars and their parts | `files/b/**.ro3` | **behaviour** | car models |
| Models of the scenery and the extras | `files/a/**.ro3`, `files/s/extr/**.ro3`, `models/**.ro3` | **behaviour** | scenery models |
| Courses, edit lists, sections, a mod's stages | `srclvls/**`, `files/levels/**`, `stages/**` | **behaviour** | course files |
| Pictures of added models and pictures | `pictures/**` | **behaviour** | added pictures |
| A course builder | any other `.wasm` | **behaviour** | programs |
| Everything else: tables, `rallies/`, `cars/`, `assets.toml`, any file not known | anywhere | **behaviour** | data files |

Why a model counts: the game reads a car model's part sizes to decide how the parts fall off, and a
scenery model's points to decide whether a car has hit it. A menu model, a texture, a sound is only drawn
or heard. The pictures of added assets count because a replay is played with exactly the assets it was
made with. A file whose kind the game does not know counts as behaviour, so a replay is only ever refused
too soon, never too late.

### The fingerprint

A mod's fingerprint is a 64-bit hash of its behaviour files: each file's name (lower case, `/`) and bytes,
in the order of the names. It is the same on every system, whatever order the folder is read in. Into it
also go:

- the behaviour files of the variant folders, each with its setting and value;
- the declaration (kind, range, choices, default) of every setting that changes play
  ([Settings and variants](Mod-settings#settings-that-change-play)).

Not in it: looks, an interface program, what a car's pages say of it (its `[sheet]`), and `mod.toml`
itself. A new `version`, `name` or `depends` leaves the fingerprint as it was.

Records go by a second, smaller hash, the **race fingerprint**: only the files that decide a time on the
road. A picture the mod adds is not in it, so a changed picture keeps the best times. Each stage of a rally
has one of its own, of the files that reach that stage, so a new version keeps the times of the stages it
leaves alone
([Records](Mods-in-play#a-mods-rallies)).

A mod of looks only has the empty fingerprint, `cbf29ce484222325`. The log and the debug window's Console
tab show each mod's:

```
mods: my_reskin 1.0.0 on: 1 pictures; fingerprint cbf29ce484222325
mods: sample_car 1.0.0 on: 2 data files; fingerprint 8cff312b273047a0
```

### What behaviour does

| A mod with | Replays and saved games made with it | The game's own records |
| --- | --- | --- |
| looks only | play with or without it | in use |
| behaviour in `rallies/`, `stages/` or a course builder only | need the mod, with the same fingerprint | in use: the mod's rallies keep records of their own |
| any other behaviour file (a car, a table, a course or model of the game's, an edit list, an asset pack, any unknown file) | need the mod, with the same fingerprint | **out of use** while the mod is on: the set of mods keeps its own |

A file under `programs/` that is not a `.wasm` (a course builder's own data, as the sample `connected`'s
`programs/joins.toml`) belongs to the builder: it is in the mod's fingerprints, as what the built course is made
from, and leaves the game's own records in use.

An asset pack is in the last row: its models are scenery models and its `assets.toml` a data file, so
switching one on puts the game's own records aside until it is off again, even while no stage uses its
models.

## The checks of pictures, sounds and models

A mod is looked at when it is found. A picture, sound or model the game could not use **refuses the whole
mod**, with the file's name and the reason, instead of a missing picture, a silence or a crash later.

| File | Must be |
| --- | --- |
| `.pcx` | A head of 128 bytes; the first byte 10; 8 bits a pixel; 1 plane (a palette at the end) or 3 planes (full colour); the right and bottom edges not before the left and top. |
| `.png` of a screen (any `.png` but a texture's, one in `pictures/` or `programs/`, and a stage's `menu.png`) | 8 bits a channel; grey, RGB or palette, no alpha; not interlaced; at most 800 x 600. |
| `.png` of a texture (`txNNNN.png`), of `pictures/`, of `programs/`, a stage's `menu.png` | As the [replacement textures](Replacement-textures) are: any size, alpha allowed. Only its header is looked at when the mod is found; the data is read when the picture is loaded. |
| `.wav` | A RIFF WAVE file in PCM (format tag 1), 1 or 2 channels, 8 or 16 bits, its `fmt ` chunk in the first 4 KB and before the `data` chunk. |
| `.ro3` | At most 262144 bytes, and every count of the head, the points, the faces and the normals inside the file ([Object files](Object-files)). |

- The game takes at most 800 x 600 pixels of a PCX and cuts the rest. A texture is 256 x 256: a smaller
  picture fills its top left corner, and a mod's bigger PCX or PNG of a texture is a
  [replacement texture](Replacement-textures).
- A `.png` of a screen replaces the game's `.png`. The game looks for a missing `.png` as `.pcx`, so a mod
  that holds only a `.pcx` does not replace a `.png` the game has. A missing `.avi` is looked for as `.mpg`
  the same way.
- Films are not looked at when the mod is found; the player reads them when they play.
- Stages, rallies, cars, sections, edit lists and `assets.toml` are read whole and checked too, each by
  the rules of its page.

## A `.zip` instead of a folder

`mods/my_mod.zip` holds the same tree, with `mod.toml` **at its root**, not inside a folder of its own. The
zip's name without `.zip` is the mod's id. A folder is the way to make a mod and a zip the way to give one
away: both are read the same way, with the same checks. The game reads a file straight out of the zip when
it is asked for; nothing is unpacked to the disk.

| Rule | Otherwise |
| --- | --- |
| Files are stored or deflated. | Another way of packing refuses the mod. |
| Not encrypted, not in several parts, not in the 64-bit form. | Refused. |
| Every file's checksum holds. | Refused. |
| No name leaves the mod: no `..`, no name that starts with `/`, no drive, no `\`. | Refused. |
| A file unpacks to at most 256 MB. | Refused. |
| Only one of `mods/x` and `mods/x.zip` is there. | **Both** are refused: the game never guesses which is meant. |

A film in a zip is played like any other: the player reads a film whole into memory.

A mod in a zip is never written to. A document the removed stage editor saved for a zipped mod is in the player's
own store, `var/mods/<id>/documents/`, and is still read ([Editor modes](Program-editor-modes#documents-on-disk)).

## Sizes

| Limit | Value |
| --- | --- |
| A mod sent to another player in a network game | 32 MB and 2048 files |
| A file in a zip, unpacked | 256 MB |
| A mod, added from the mods page or put into `mods` by hand | 65 536 files; 256 MB of the files that decide play (pictures, sounds and films do not count) |
| `mod.toml` | 64 KB |
| A stage's edit list, a mode's document | 32 MB |
| Any other text file of a mod (`.toml`) | 1 MB |
| A language file of `lang/` | 64 KB and 1000 keys; 32 languages a mod |
| A large picture (PNG) | 256 MB the file, 268 435 456 pixels (16384 x 16384) |
| A program's module | 64 MB |
| An object file | 262144 bytes |
| Rallies of all mods in force | 248 |
| New cars of all mods in force | 14 |
| Added models and pictures of all mods in force | 400 and 1000 |

A mod may be bigger than 32 MB (a set of large textures is), within the bounds of the table; it then cannot be
sent by a host: each player of a network game adds it on their own machine.
