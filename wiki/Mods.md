# Mods

*Category: Getting started*

A mod is a folder in `mods` (beside `files` and `var`), or a `.zip` archive there, that puts files of its
own in the place of the game's: pictures, sounds, music, models, courses, tables. The game reads a mod's file where it
would have read its own file of the same name. Nothing of the game's folder is changed or copied,
and a game with no mod in force runs exactly as it did.

This page is the first step: the folder, the manifest, the order, and what can be replaced. Making
new stages, cars and rallies out of a mod's files comes in later steps. The [stage editor](Stage-editor)
makes a mod's first kinds of edit: an edit list that takes faces and objects away from one of the game's own stages, moves its points, changes faces' textures and adds faces and walls. Several mods' edit lists for one stage are all applied, in the mods' order, unless two of them change the same thing: the later mod is then refused whole, with the reason shown here and in the Console.

## A mod's folder, or its archive

```
mods/
  wales-night/
    mod.toml
    files/a/TX0900.PCX          replaces the game's files/a/TX0900.PCX
    files/d/snd/misc/move.wav   replaces files/d/snd/misc/move.wav
    srclvls/level05/cdat00c     a raw course the game reads before its packed one
```

The folder is named by the mod's id. Under it the tree is the game's own: a file is the game's path
from its folder (`files\d\snd\misc\move.wav`) with the mod's folder in front. Names are matched
without regard to case and with `/` or `\` alike, as the game matches its own.

### A `.zip` instead of a folder

`mods/wales-night.zip` holds the same tree, with `mod.toml` at its root (not inside a folder of its
own). A folder is the way to make a mod, an archive the way to give one away: both are read the same
way, and the game reads a file straight out of the archive when it is asked for, so nothing is
unpacked to the disk. The archive's name without `.zip` is the mod's id.

- Files stored or deflated are read. An archive that is encrypted, packed another way, in several
  parts, in the 64-bit form, whose checksum fails, or that holds a name that could leave the mod's
  folder (`..`, a name that starts with `/`, a drive, a `\`) is refused with the reason.
- A folder and an archive with the same id (`mods/x` and `mods/x.zip`) are **both refused**: the
  program never guesses which is meant. Remove one.
- Films cannot be played out of an archive (the player reads a file on the disk): a mod that holds
  one must be a folder, and an archive that holds one is refused with that reason.
- The names may use the same letters as a folder's; the archive is read with the same checks.

### `mod.toml`

```toml
id = "wales-night"
name = "Wales at night"
version = "1.2.0"
author = "A. Driver"
description = "Night versions of the Welsh stages."   # optional
```

| Key | Meaning |
| --- | --- |
| `id` | The mod's name inside files (options, and later replays and saved games): lower case letters, digits, `_` and `-`, up to 32 characters. It must be the folder's name (or the archive's, without `.zip`). |
| `name` | What the mods page shows. |
| `version` | `major.minor.patch`, three numbers. |
| `author` | Who made it. |
| `description` | What it holds, in a line (optional). |
| `wasm`, `settings` | Reserved for later versions (a mod's code, and the options a mod offers). A mod that sets them is refused. |

A key the program does not know is refused, so a manifest written for a later version is never half
understood.

## Switching mods on, and their order

A new folder or archive is found at the next start and listed **off**: a mod is never switched on by itself.
The advanced page (options, Advanced) has a part for the mods, reached with the page's button
(settings, more, mods, ...). Each row reads `number name version - state`:

| State | Meaning |
| --- | --- |
| `on` | switched on, and its checks passed |
| `off` | switched off |
| `refused` | its checks failed; the reason is written under the rows and in the debug window's Console tab |
| `folder missing` | the list names it but its folder (or archive) is not there; it keeps its place for when the folder comes back |

Keys on a row: **Enter** switches the mod on or off, **left** and **right** move it earlier or later
in the order. The highlight follows the mod. Changes are kept with the other options and count from
the **next start** (the row has a star until then): the files of a run never change underneath it.

The order is the order files are looked in: when two mods hold a file of the same name, the first of
the two wins; a file no mod holds is the game's.

The list is kept in `var/rc2k.toml`:

```toml
[[mods.list]]
id = "wales-night"
enabled = true
```

## What a mod may hold, and what the game does

A mod's file replaces **any file the game reads by name** that is read as a file by its path:
textures and pictures (`.pcx`, `.png`: the game's rule that a missing `.png` is looked for as `.pcx`
holds, so a mod that holds the `.png` of a screen replaces it, and one that holds only a `.pcx` does
not replace a `.png` the game has), models, sounds, music, films, maps, language files, the course
files of a stage (`files/levels/...`, and the raw `srclvls/levelNN/cdat00c` and `localdat` the
game reads first), and the data tables.

Not replaced:

- `var/` and `savedata/`: a mod that holds a file there is refused. These are the player's own.
- Files the game looks for by a wildcard (a list of the language files, the screenshot numbers): the
  game's own folder is searched.

## Why a mod is refused

A refused mod is switched off whole; none of its files is looked at. The reasons are in words: the
manifest cannot be read or is wrong (an unknown or reserved key, a bad id or version, a folder named
other than the id), the mod holds no files, a folder and an archive of one name, a file name the game cannot ask for (non-ASCII letters,
`: * ? " < > |`, `..`), two files that differ only in case, a name too long for the game's path buffer
once the mod's folder is in front of it, a link in the folder, a file that cannot be read. Names that
begin with a dot, `Thumbs.db` and `desktop.ini` are not looked at.

## Names of content and fingerprints

Content of the original game keeps its numbers. Content a mod makes (later steps) is named
`modid:name`, the mod's id and a name inside the mod, both written with the same letters as an id
(a name up to 48 characters). Replays and saved games of later versions will name content this way,
not by a slot.

A mod's **fingerprint** is a 64-bit hash of the files that decide how the game plays: its courses,
the models of cars (the parts' sizes decide how they fall off) and every data file that is not known
to be a look. Pictures, sounds, music, films, scenery models, maps and language files are looks and
do not count, so a different texture does not spoil a replay of a race. The hash is of the files'
names (in lower case, `/`) and bytes, in the order of the names, so the order a folder is read in
does not matter and it is the same on every system. The Console tab of the debug window shows it.

## The debug window's Console tab

The tab lists each mod with its state, what it holds, its fingerprint and, for a refused one, the
reason; under it are the last 400 lines of the program's log (`rc2k.log`), where the load is
written too.

Code: `rc2k_core/src/mods/` (the rules, `zip.rs` the archive reader on `miniz_oxide`: no new library, so it builds on every platform including the web), `src/mods/` (reading the folders and archives), `src/files/resolve_path.rs`
and `rc2k_core/src/files/paths.rs` (the overlay), `src/menu/advanced_items.rs`,
`src/screens/advanced_page.rs` (the page), `src/debug/console.rs`.
