# {{title}}

A mod for Rally Championship (rc2k) with a program. This file is for the people who read the mod;
the game does not look at it.

## Where it is

- This folder is the mod: `mods/{{id}}/` in the game's folder. The game lists it at options, mods.
- The program's source is a Rust project in a folder of its own: `mod_sources/{{id}}/` in the
  game's folder, unless it was made or moved somewhere else.

## The program has to be built first

`mod.toml` lists the program `programs/{{program}}.wasm`. Until that file is there, the Mods page
shows the mod as refused and says the program is not there. To build it, run the
project's build script (`build.cmd` on Windows, `./build.sh` elsewhere). It builds the program,
copies it into `programs/` here and asks the game to check the mod. The project's `README.md`
explains each step.

## What else goes in it

Everything a mod without a program can hold: pictures, sounds, cars, stages, rallies, texts. The
list is on the wiki's "What goes in a mod folder" page. The page "Why a mod is refused" explains
each message the Mods page can show.

## Giving it to someone

Build the program, then zip what is inside this folder (so that `mod.toml` is at the top of the
zip) and name the file `{{id}}.zip`. The zip holds the built program, not its source. The other
player adds it with "add a mod" on the Mods page.
