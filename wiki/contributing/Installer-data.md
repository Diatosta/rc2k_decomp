# Installer data

*Category: [Data formats](Data-formats)*

The installer is part of the game's program and draws its own screens. It needs three small
files for that, and it has a built-in list of what to copy. The
files the installer **writes** (the install record) are on
[Install records](Install-records); how to use the installer is on
[Installing the game](Installing-the-game).

Numbers are little-endian.

## The installer's pictures

| File | Size | What it is |
| --- | --- | --- |
| `files/d/gfx/BACKDROP.PCX` | an 800 × 600 PCX | The background of every installer page. An ordinary picture: see [Textures and pictures (PCX)](Textures-PCX). |
| `files/d/gfx/INSTALL.PAL` | `0x300` (768) bytes | A palette for the progress bar. |
| `files/d/gfx/INSTALL.BUN` | its first `0x3000` (12,288) bytes are read | The progress bar's picture, as a glyph table. |

`INSTALL.BUN` and `INSTALL.PAL` must be present in the folder the installer runs from: a missing
one stops it with an error. A missing `BACKDROP.PCX` is passed over: the pages are drawn without it.

### `INSTALL.PAL`

256 colours of three bytes each: red, green, blue, each 0 .. 255. No header. Entry n is at
byte 3 × n.

### `INSTALL.BUN`

A glyph table with two glyphs, in the layout described on [Fonts](Fonts) ("A glyph table"):
two u32 offsets, then two records of run-length coded rows, one byte a pixel.

| Glyph | Content |
| --- | --- |
| 0 | The left half of the full progress bar, `0xC8` (200) pixels wide. |
| 1 | The right half, the same size. |

Each pixel byte is an entry of `INSTALL.PAL`. A glyph record stores widths and counts in
single bytes, so a glyph can be at most 255 pixels wide, which is why the 400-pixel bar is in
two halves.

The installer draws the two glyphs side by side at a fixed place on the 800 × 600 screen and
cuts them off on the right at the progress made so far: 4 pixels of bar for each percent. The
percentage is written on the bar, from its middle, with the game's own font.

Only the first `0x3000` bytes are read: the table must fit in them.

## What the installer copies

The installer takes the game from the folder it is started in: the contents of the game's CD,
or of a download of it, with the program put beside them (this version does not ask for a
disc). It recognises such a folder by the game's data being there (`files/d/gfx/JADE.BUN`)
with no install record (`var/install.cfg` or `var/ral.zog`).

What is copied is decided by a short list built into the program, not by a file. In words:

| From the source folder | Copied |
| --- | --- |
| Top level | Every `*.txt` and `*.pdf` (the readme and the manual); none on macOS. The original program file `ral.exe` is listed and not copied: this program replaces it. |
| `files/a`, `files/b`, `files/d`, `files/m`, `files/maps`, `files/levels`, `files/replay`, `files/s` | Whole, with everything under them. |
| `files/g` | `frnt`, `graphics` and `slides`, whole. |
| `files/fmv`, `files/music` | Whole. |
| `files/locale` | The chosen language's folder. |
| `files/speech` | `m`, `f`, `cars` and `rally`, for the chosen language. |
| `var` | `ral.cfg` only. |

It also makes the empty folders `savedata/carsetup`, `savedata/replay`, `savedata/savegame`
and `savedata/snapshot`, copies itself (the `rc2k` program and, on Windows, its DLLs) into
the new folder, and writes the install record.

The original installer offered smaller installations that left the films, music, slides and
announcer's speech on the CD. This version always installs everything.

A source folder with several languages has a `lang.cfg` file naming them and, for each, a
folder prefix; `files/locale` and `files/speech` then exist once per language under that
prefix. See [Install records](Install-records) for `lang.cfg`.

### The list's form

The built-in list is a tree of three kinds of entry, walked from the left, from the folder the
installer copies from:

| Entry | Meaning |
| --- | --- |
| A folder with its entries | The folder is made in the destination; its entries are looked for inside it. |
| A file pattern (`*.txt`) | The files matching it in the current folder. |
| A folder tree | The folder and everything under it. |

The installer first lists, on the disc, everything the tree names: the folders, the files its
patterns match and every folder and file under its trees. That one plan is what it copies, and
what the uninstaller later removes from the installed folder. A `%` in a name is replaced by the
language's folder prefix. The uninstaller has two lists of its own: the game's files (the files
in the folder and `files`), and the saves and settings (`savedata` and `var`), which it leaves
alone when asked to keep them.

## Code

`src/install/open_installer.rs` (loading the three files), `src/install/install_frames.rs`
(the progress bar), `rc2k_core/src/install/script.rs` (the lists of folders and files),
`src/install/plan.rs` (the plan), `src/install/install_files.rs`
(copying), `src/install/record.rs` (recognising a source folder), `src/install/vars.rs`
(the file names, in `vars::fixed`).
