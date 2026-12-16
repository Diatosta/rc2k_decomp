# {{title}}

A mod for Rally Championship (rc2k). This file is for the people who read the mod; the game does
not look at it.

## Where it is

This folder is the mod: `mods/{{id}}/` in the game's folder. The game lists it at options, mods,
where it is switched on and off. After changing its files, choose "look in the mods folder again"
on that page (or start the game again).

## What goes in it

A mod with only its `mod.toml` is listed and changes nothing. Add what yours is for:

| Put here | What it does | The wiki's page |
| --- | --- | --- |
| `mod.toml` | the mod's name, version, author and description | mod.toml |
| `files/...` | a file in the place of the game's file of the same path (a picture, a sound, a model) | Replacing the game's files |
| `cars/<NN>.toml`, `cars/<id>.toml` | a change to one of the game's cars, a new car | Car files, Making a car |
| `stages/<id>/` | a stage of the mod (the stage editor makes these) | Stages of a mod |
| `rallies/<id>.toml` | a rally of the game's stages and the mod's | Rallies and cars |
| `lang/<code>.toml` | the mod's texts in one language | Mod texts |
| `assets.toml`, `models/`, `pictures/` | models and pictures the stage editor can place | Asset packs |
| `programs/<name>.wasm` | a program: menus, pages, a piece of HUD, a course builder | Mod programs |

The whole list, with the rules of each file, is on the wiki's "What goes in a mod folder" page. The
page "Why a mod is refused" explains each message the Mods page can show.

## Giving it to someone

Zip what is inside this folder (so that `mod.toml` is at the top of the zip) and name the file
`{{id}}.zip`. The other player adds it with "add a mod" on the Mods page. The wiki's "Packaging a
mod" page has the details.
