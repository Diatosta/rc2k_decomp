# Rally Championship 2000 Decomp

A reimplementation in Rust of *Rally Championship 2000* (developed by Magnetic Fields; the
program `RAL.EXE`). It is a complete program of its own, `rc2k`: none of the original's code
runs. It reads the game's data files from the player's own copy of the game, and runs on
Windows, Linux, macOS, the Steam Deck, a handheld (the Anbernic RG34XXSP), Android, iPhone and
iPad, and experimentally in a browser.

Players: [what is different from the 1999 game](Differences-from-the-original) is the list of
everything new, with the highlights at its top.

| You want to | Start at | The sidebar's part |
| --- | --- | --- |
| Install and play the game | [Getting started](Getting-started) | Playing |
| Make a mod: pictures, stages, rallies, cars, programs | [Modding](Modding) | Modding |
| Build the game, change its code, read and write its files | [Building and running](Building-and-running) | Contributing |

## Playing

[Getting started](Getting-started) is the index. Its pages:

- [Installing the game](Installing-the-game): what you need and the steps on every platform:
  the installer on Windows, Linux and macOS, the Steam Deck, the handheld, phones, the web build.
- [Running and options](Running-and-options): command-line switches (including starting
  straight into a race), options, environment variables, logs.
- [Controllers](Controllers): keyboard, pads, wheels, force feedback.
- [Network play](Network-play): a game between machines.
- [Discord status](Discord-status): what Discord shows while you play on a desktop.
- [The debug window](The-debug-window): the developers' pages as a window over the game.
- [Mods](Mods): folders of files that replace the game's, switched on and ordered on the options menu's mods page.
- [Platforms](Platforms): what runs where.
- [Android](Android): the phone and tablet build: installing the app, putting the game's files in, the touch controls, building it.
- [iOS](iOS): the iPhone and iPad build: installing it with AltStore (or from Linux), the game's files through the Files app.

## Modding

[Modding](Modding) is the start for anyone who wants to change the game: what a mod can do, a first mod in
ten minutes, and every file a mod can hold with an example of each.

- [Your first mod](Your-first-mod), [Making a mod](Making-a-mod): a changed picture; a track, a car, a rally.
  [Sample mods](Sample-mods): mods to read and to copy from.
- The files: [mod.toml](Mod-manifest), [What goes in a mod folder](Mod-folder),
  [Replacing the game's files](Replacing-the-games-files), [Replacement textures](Replacement-textures),
  [Settings and variants](Mod-settings), [Mod texts in several languages](Mod-texts).
- Stages, rallies and cars: [Stages of a mod](Mod-stages), [Course sections](Course-sections),
  [Rallies and cars](Mod-rallies-and-cars), [Car files](Car-files), [Making a car](Making-a-car) (a car with a model
  of its own, made in Blender), [Asset packs](Adding-models-and-pictures).
- [Stage editor](Stage-editor): open a stage with a free camera, change it, make new stages, save into a mod. Its
  other pages: [windows and keys](Stage-editor-windows), [objects, painting and textures](Stage-editor-objects-and-pictures),
  [lines, walls and streams](Stage-editor-lines), [roads](Stage-editor-roads), [junctions](Stage-editor-junctions),
  [saving, maps, new stages, sections and pace notes](Stage-editor-stages), [lines in edit lists](Line-files).
  [Editor changes](Editor-changes) lists what the editor and the connected rally's builder add.
- [Mod programs](Mod-programs): sandboxed WebAssembly programs that build courses, draw HUD and add editor
  modes. [The API](Program-API), [course builders](Program-course-builders),
  [interface programs](Program-interface) ([starting races](Program-races), [examples of races](Program-race-examples),
  [pages and the game's screens](Program-pages), [drawing and HUD pieces](Program-hud), [limits](Program-limits)),
  [editor modes](Program-editor-modes), [the connected rally's join editor](Connected-join-editor),
  [a sample career](Sample-career-test).
- [Packaging and sharing](Packaging-a-mod), [Testing a mod](Testing-a-mod),
  [Why a mod is refused](Mod-refusals), [Mods in play](Mods-in-play), [Changes for mod makers](Mod-changes).

## Contributing

### Building and running from source

[Building and running](Building-and-running) is the index. Its pages:

- [Building from source](Building-from-source): what you need and the commands per system.
- [Testing](Testing): the tests and checks, and the remote test driver.
- [Porting to a new platform](Porting-to-a-new-platform): what a new system must provide.
- [Code conventions](Code-conventions): how the code is laid out and written.

### Game flow: a guide to the code

[Game flow](Game-flow) is the index. Start with
[How the game runs](How-the-game-runs): from start-up through the menus to a race and back,
the threads, and where each part lives in `src/`. Then:

- [The front end](The-front-end), [A race, step by step](A-race-step-by-step),
  [Car physics](Car-physics)
- [Drawing a frame](Drawing-a-frame), [Sound and music](Sound-and-music), [Input](Input)
- [Threads and shared state](Threads-and-shared-state), [State and memory](State-and-memory)
- [The installer](The-installer), [Network internals](Network-internals)

### Module reference

[Modules](Modules): one line per folder of `src/`, with a short page for each.

[Code layers](Code-layers): which modules may use which, and the script that checks it.

### Data formats

[Data formats](Data-formats) lists every file the game reads or writes, with a page for each
format: [replays](Replay-files), [saved games](Saved-games), [options](Options-files),
[best times](Best-times), [courses](Course-files), [objects](Object-files),
[textures](Textures-PCX), [fonts](Fonts), [sounds](Sound-samples), [texts](Language-files),
the [network messages](Network-messages) and the rest.

Changing the game starts at [Modding](Modding): those pages say which of these files a mod can replace and how.

## About the project

[About](About) is the index. Its pages:

- [Fixed bugs](Fixed-bugs): the original game's bugs fixed here: what each one was, what it
  did in the game, and how it was fixed.
- [Differences from the original](Differences-from-the-original): what was changed on
  purpose.
- [Project history](Project-history): how the port was made and checked.
- [Performance](Performance): measured frame rates and times.
- [Glossary](Glossary): the words these pages and the code use.
