# Mods

*Category: [Modding](Modding)*

A mod is a folder in the game's `mods` folder (beside `files` and `var`), or a `.zip` there. It puts files
of its own in the place of the game's (pictures, sounds, music, models, courses, tables) and may add
stages, rallies, cars and programs. The game reads a mod's file where it would have read its own of the
same name. Nothing of the game's folder is changed or copied, and a game with no mod in force runs exactly
as it did.

This page is the player's side: the mods page of the options, switching, order, adding and removing.
**Making** a mod starts at [Modding](Modding).

## The mods page

The **mods** page is the last item of the options menu, before "back".

![The mods page: a numbered list of ten mods, each with its version and whether it is on, a line of help under the list, and at the bottom right the page selector "1-10 de 12" and the buttons "juntar ou tirar" and "voltar"](images/mods-page.png)

*Each row ends in the mod's version and "sim" (yes: on) or "não" (no: off). The buttons are the page selector (rows 1 to 10 of 12), "add or remove" and "back". The picture is of the game in Portuguese; the pages look the same in every language.*

- The list shows ten mods a part; with more, the page selector ("1-10 of 23") turns the parts. The button "add or
  remove" opens the actions ([below](#adding-and-removing-a-mod-from-the-page)).
- There is no "apply" button: a change counts at once.
- Each row has the mod's number and name on the left (room for 30 characters; a longer name ends with two
  dots) and `version - state` on the right.

| State | Meaning |
| --- | --- |
| `on` | switched on, and its checks passed |
| `off` | switched off |
| `refused` | its checks failed; the reason's first line is under the rows, all of it on the mod's own page and in the debug window's Console tab |
| `folder missing` | the list names it but its folder (or archive) is not there; it keeps its place for when it comes back |
| `safe mode` | the run was started with `--no-mods`: the list is shown as it was saved, and no mod is read (see [Safe mode](#safe-mode)) |

Keys on a row:

- **Enter** switches the mod on or off. On a mod with settings, HUD pieces or menu entries it opens the
  mod's page, where the first row is the switch.
- **Left** and **right** move it earlier or later in the order. The highlight follows the mod.

A new folder or archive is found at the next start, or with "look in the mods folder again", and is listed
**off**: a mod is never switched on by itself.

Changes are kept with the other options and take effect at once in the menus. While a rally, a time
trial, an arcade game or a championship is being played, the change waits for its end (the row has a star
until then), so the files of a race never change underneath it.

### The order

The order of the list is the order files are looked in. When two mods hold a file of the same name, the
first of the two wins; a file no mod holds is the game's. One thing goes the other way: when two mods change the same
figure of a car, the later one in the list wins ([Car files](Car-files)).

A mod that needs other mods is always loaded after them, whatever the list's order
([`depends`](Mod-manifest#depends)). When a mod it needs is off, missing, refused or too old, the mod is
left out and shows as refused with the reason; it comes back when the need is met.

The list is kept in `var/rc2k.toml`:

<!-- example: part -->
```toml
[[mods.list]]
id = "wales-night"
enabled = true
```

The player's own files in `var` are read with a size cap: 1 MB for the settings and list files (this one, the mod
settings, the HUD choices, the texture lists) and 16 MB for the records file `var/mods/records.toml`; a file past its cap
is refused with its reason and never read whole ([Mod refusals](Mod-refusals)). In `mods`, only a regular `.zip` file
or a folder is a mod: a pipe, a device, a socket or a link named `.zip` is refused before it is opened, and a zip
whose local file headers do not match its directory is refused whole.

### A mod's own page

Enter on a mod that offers something opens its page:

| Row | Does |
| --- | --- |
| the mod itself | Enter, left or right switch it on or off. |
| a row for each setting | Left and right (or Enter) step the value: a switch turns over, a slider stops at its ends, a choice goes round. |
| "HUD pieces" ("1 of 1 shown") | For a mod that draws HUD: Enter opens the page of its pieces (who sees each, and the size and place of those that offer them). |
| "menu entries" ("5 entries") | For a mod whose program adds entries: Enter opens a page of them, ten to a page. Enter on an entry does what the mod's program answers (it may open a page of its own, which Escape closes). A locked entry shows its reason and cannot be picked. |

- The mod's description is under the rows, in at most three lines. A mod with texts in several languages ([Mod texts](Mod-texts)) shows its words in the game's language; when it has none in that language the page adds "texts in en" (the language shown).
- The button "defaults", on a mod's page and on its HUD page, asks, then sets every setting and HUD choice
  of the mod to its default.
- The button under the rows, or Escape, goes back to the list.
- A value takes effect at once. The values are kept in the mod's `var/mods/<id>/settings.toml`
  ([Settings and variants](Mod-settings)); the HUD choices in its `var/mods/<id>/hud.toml`
  ([what the game keeps for a mod](#what-the-game-keeps-for-a-mod)).

## Adding and removing a mod from the page

The actions have a page of their own: the button between the page selector and "back" (it reads "add or remove")
opens it, and there the same button (now "mods") or Escape goes back to the list. The list itself holds only mods;
when there are more than ten, the page selector above that button ("1-10 of 23", an arrow at each end) turns its
parts with left and right (or Enter).

- **new mod** (every system) opens a form: the mod's **id** (lower-case letters, digits, `_` and `-`; it names
  the mod's folder), its **name**, and on the desktop systems **with a program**. "make the mod" makes the
  folder `mods/<id>/` with its `mod.toml` and a `README.md`, and the list shows the new mod, switched off.
  With a program, a Rust project that builds it is made in `mod_sources/<id>/` in the game's folder as well;
  the mod reads `refused` until the project's build script has run once. Nothing that is there is written
  over: an id that is taken is refused, and the form says why. See
  [Making a mod](Making-a-mod#starting-a-new-mod).
- **add a mod** opens the system's file dialog for a `.zip` (Windows, Linux, macOS, the Steam Deck,
  Android's picker; on the web, the browser's file dialog, or a zip dropped on the page before the row is
  chosen).
- **add a mod folder** does the same for a folder, where the system has a dialog for one: the desktop
  systems, not Android, iOS, the handheld or the web.
- The handheld and iOS have no dialog and so no add rows: a mod is put in the `mods` folder by hand (in
  Files on iOS) and found with the next row.
- **look in the mods folder again** (every system) reads `mods` again at once, with no restart. Mods
  copied there by hand are listed (off), those whose files are gone leave the list (switched off first),
  and a mod whose files changed is read again.
- **remove a mod**, in steps:
  1. Choose the row. The next mod chosen with Enter is the one to remove (Escape, the row again, or the page's
     button stops it).
  2. The page asks. It names the mod and the mods that need it, which are **switched off** with it, and says
     that the mod's settings, HUD places, saved data and stored documents go too.
  3. On yes the mod is switched off and its folder or archive is deleted from `mods`.
  4. The game's own folder for it (`var/mods/<id>/`, [below](#what-the-game-keeps-for-a-mod)) is deleted with
     all it holds, and the mod leaves the page (for a mod made on this machine, the game's list of those too:
     [The mod folder](Mod-folder)).
  5. The records of its rallies and stages are kept.

What "add" does:

1. The mod picked is **checked as a mod of the folder would be**: a readable `mod.toml` at its top, its
   files, the sizes a mod in `mods` may have ([The mod folder](Mod-folder#sizes)), the version of the game it asks for. Every mod it depends on must
   be installed already; a missing or too old one is named.
2. If it passes, an archive is copied as it is to `mods/<id>.zip` and a folder to `mods/<id>`. The id is
   the manifest's, whatever the picked file is called.
3. The mod is on the page at once, **off**, with the highlight on it.
4. Anything else gets a message with the reason, and nothing is copied.

If a mod of the same id is installed, the page asks, showing both versions and whether the one picked is
newer or older. On yes it replaces the installed one: the old files are put aside and deleted only once
the new ones are in place, and the mod keeps its place and its switch.

While a replay's or a saved game's mods are in force, or an event is being played, mods are neither added
nor removed; the page says so. The mods a network game received (`mods/.received`) are not on the page and
are not touched.

## What the game keeps for a mod

What the game knows about mods is in `var/mods` in the game's folder: two files for all the mods, and a
folder for each mod, named by the mod's id.

```text
var/mods/
  records.toml        the records of the mods' rallies and stages, and the game's own under mods that change play
  own.toml            the mods made on this machine
  <mod id>/
    settings.toml     the player's values of the mod's settings
    hud.toml          the player's choices for the mod's HUD pieces
    store.rc2m        what the mod's program keeps
    best_scores.toml  the best scores of the mod's series
    documents/        documents the removed stage editor saved for a mod that is a zip
```

| File | Holds | More |
| --- | --- | --- |
| `records.toml` | Best times, scores and holders, by rally and fingerprint. | [Mods in play](Mods-in-play) |
| `own.toml` | The ids of the mods made on this machine. | [The mod folder](Mod-folder) |
| `<id>/settings.toml` | A value for each setting the player changed. | [Settings and variants](Mod-settings) |
| `<id>/hud.toml` | A table for each HUD piece the player changed. | [Interface programs](Program-interface) |
| `<id>/store.rc2m` | The keys and values of the mod's program. | [Interface programs](Program-interface) |
| `<id>/best_scores.toml` | The best scores tables of the mod's series (`Series::best_scores`): ten rows a group, for each class and the overall. | [Interface programs](Program-races#series-best-scores) |
| `<id>/documents/` | A mode's documents saved by the removed stage editor, read in place of the mod's own for a race. | [Editor modes](Program-editor-modes#documents-on-disk) |

- Each file says its `format` (the records file its `version`), which is 1. A file of another format is
  not read: it is refused with its reason, and never written over unread.
- A file is made when there is something to keep, and written whole or not at all. A mod with nothing
  kept has no folder.
- A folder belongs to the mod's id: an update of the mod (a newer copy added over it) keeps it, and so
  does taking the mod's files out of `mods` by hand, so the mod put back has its values and data again.
- **Remove a mod** on the mods page deletes the mod's folder here whole. `records.toml` is not in it:
  records stay, and count again if the same mod, with the same behaviour files, comes back.
- Only a mod's id names a folder (lower-case letters, digits, `_` and `-`); the game looks into no
  folder of another name.
- "Delete all saved data" deletes `var/mods` with the rest of the player's files.

## What is read again when the mods change

Switching a mod swaps the files the game looks in and reads again only what the changed mods have files
for. A loading picture shows while it happens.

| Area of the mod's files | Read again |
| --- | --- |
| language files | the language: texts, units (the player's choice of units is kept), keyboard, letter cases |
| pictures | the fonts and the buttons' sprites, and the menu's scene (its textures) |
| menu models, car models, scenery models, course files, data files | the menu's scene: the menu and car-choice models, the kinds' tables; the course list for course files |
| sounds | the menus' sounds (the sounds of a race are loaded by the race) |
| rallies a mod adds | the stage choice's rallies, their best times and records |
| car patches, new cars, other behaviour files | the game's records in use ([Mods in play](Mods-in-play#the-games-own-records)) |
| tunes, films, maps, unused files | nothing: each is read when it is played or shown |
| screens | read each time the screen is shown, so they are seen at once |

A race loads its course, models, tables and sounds when it starts, so it always sees the mods in force
then.

## Safe mode

Start the game with `--no-mods` (`rc2k --no-mods`; on Windows add it to the shortcut's Target, after the
program's name; a desktop entry takes it on its `Exec` line) for a run with **no mod at all**: the `mods`
folder is not read, no mod's program, picture pack, stage, rally, car, HUD piece or menu entry is loaded, and the
game is as shipped. It is for finding out whether a mod is what breaks the game, or for getting past a mod that
keeps the game from starting.

- A notice at the start says safe mode is on. The mods page lists the mods you chose with the state
  `safe mode`; they are not judged, and nothing on the page can be changed: switching, moving, adding,
  looking again and removing are all refused with "safe mode: started with --no-mods".
- Your choices are **not changed**: the list and the settings of the mods are saved as they were, and the next
  start without the switch has the same mods on. The mods' records, saved games and stores are not touched.
- What needs a mod is refused with its reason, and the game goes on: a replay or a saved game made with a mod
  that changes play (the replay viewer's mods window says which), a rally of a mod, and a network game whose host
  plays with mods (join one without the switch). A replay or saved game made with no mod plays as always, and
  what you save in safe mode needs no mod.
- `--only-mod <id>` has only that mod in force for the run, whatever the mods page says (the page's choices are not
  changed). `--no-mods` does not go with it.

## When a mod is refused

A refused mod is switched off whole; none of its files is used. The reason is in words: its first line under
the rows of the page (of the first refused mod on show), all of it on the mod's own page.
[Why a mod is refused](Mod-refusals) lists the reasons.

Press the refused mod's row to open its page, which has the whole reason. The fault is put right in the mod's
folder ([Why a mod is refused](Mod-refusals)).

A mod whose big picture cannot be held (not enough memory, or a picture bigger than the graphics card's textures) is not
refused: the game draws its own copy of that picture and shows a notice once, naming the mod and the picture (at most
three notices a mod, then one saying the rest are in the program's log), so that you
can switch the mod off on this page ([Adding models and pictures](Adding-models-and-pictures)).

A course a mod's program builds whose program says it could not make the course's map (`OUT_NO_MAP`) is not refused
either: the race is played, its stage page shows the first stage's picture and its race the first stage's map, and a
notice says so once a run, naming the mod, the course and the program's reason ([Course builders](Program-course-builders)).

## Records, replays, saved games, network games

- A mod of pictures and sounds changes none of them: replays play with or without it, and the game's
  records stay in use.
- A mod that changes how the game plays keeps its own records, and replays and saved games made with it
  need it.
- A network game is played with the host's mods that change play; a client that lacks one is offered it.

The whole of it is on [Mods in play](Mods-in-play).

## The debug window's Console tab

In a build with the [debug window](The-debug-window), the tab lists each mod with its state, what it
holds, its programs, its fingerprint and, for a refused one, the reason. Under it are the last 400 lines
of the program's log (`rc2k.log`), where the mods found at the start are written too.
