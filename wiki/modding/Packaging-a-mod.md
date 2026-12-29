# Packaging and sharing a mod

*Category: [Modding](Modding)*

A folder is the way to make a mod and a `.zip` the way to give one away.

## Before zipping

1. Set `name`, `author`, `description` and `version` in `mod.toml`.
2. Add `game = ">= x.y"` with the version of the game you made it on, so an older game says which version
   it needs.
3. List the mods yours needs in `depends`.
4. Take out what is not the mod's: notes, sources, backups (`.bak` files). **Every file in
   a mod counts**: a file the game does not know is taken as a data file, changes the fingerprint and
   puts the game's own records aside ([looks and behaviour](Mod-folder#looks-and-behaviour)). Only names
   that begin with a dot, `Thumbs.db`, `desktop.ini` and a `README.md` at the mod's root are not looked at; `.bak`, `.tmp`, `.lwo`
   and `.ro4` files change no fingerprint, but still take room.
5. Build the programs, if the mod has any: the `.wasm` files must be in the mod, where `[[programs]]`
   names them.
6. Run through [Testing a mod](Testing-a-mod).

## The zip

The zip holds the mod's tree with `mod.toml` **at its root**, not inside a folder, and is named by the
mod's id: `wales-night.zip` for `id = "wales-night"`.

```
wales-night.zip
  mod.toml
  files/a/TX0005.PCX
  rallies/night.toml
```

On Linux and macOS, in the mod's folder:

```
cd mods/wales-night
zip -r ../../wales-night.zip . -x '.*'
```

With 7-Zip, in the mod's folder:

```
7z a -tzip ..\..\wales-night.zip *
```

On Windows without tools: open the mod's folder, select everything **inside** it, and choose "Send to",
"Compressed (zipped) folder"; then name the zip by the id. Zipping the folder itself puts `mod.toml` one
folder down, and the game answers `mod.toml cannot be read`.

What the game reads ([the rules](Mod-folder#a-zip-instead-of-a-folder)):

- files stored or deflated (the usual two); not another way of packing;
- no password, not split in parts, not the 64-bit form;
- at most 256 MB a file, unpacked.

The game reads files straight out of the zip. Nothing is unpacked, so a zip costs no disk beside itself.

Try the zip itself before giving it away: take the folder out of `mods`, put the zip in, and look at the
mods page. A folder and a zip of one id in `mods` are both refused.

## Installing, for those who get it

- **By the page:** options, mods, the "add or remove" button, "add a mod": pick the zip. The game checks it, copies it
  to `mods/<id>.zip` and lists it, off ([Mods](Mods#adding-and-removing-a-mod-from-the-page)).
- **By hand:** copy the zip, or the unzipped folder, into the game's `mods` folder, then start the game or
  choose "look in the mods folder again".
- Then switch it on.
- A mod that needs other mods (`depends`) is added after them. "add a mod" refuses it otherwise: `it needs the
  mod <id> (>= 1.0.0), which is not installed: add that mod first`, or `..., but the version installed is 1.1.0`.

The page's "add" takes a mod of any size a mod in `mods` may have ([The mod folder](Mod-folder#sizes)); a host of a
network game sends one only up to **32 MB and 2048 files**.

## Versions

`version` is three numbers. The game compares them when it must choose and when another mod asks:

- **Adding a mod that is already installed** asks, showing both versions and which is newer. On yes the
  new one replaces the old, keeping its place and its switch.
- **`depends`** of another mod is "at least": `{ wales = ">= 1.2" }` is met by 1.2.0, 1.3.0 and 2.0.0.
  There is no upper bound, so a mod others depend on should keep what they use: the names of its stages,
  its added models and pictures, its settings.

The version is **not** what replays, saved games, records and network games go by. They go by the
**fingerprint** of the behaviour files:

| You change | Old replays and saved games | Records | Network |
| --- | --- | --- | --- |
| the version, the name, the description | play | kept | the same mod |
| a replaced picture, a sound, a text | play | kept | the same mod |
| a picture the mod adds (`pictures/`) | are refused, naming the mod | kept (they go by the [race fingerprint](Mod-folder#the-fingerprint)) | a client with the old one is offered the host's |
| a rally, a stage, a car, a table, a course builder, an option that changes play | are refused when their race used the changed piece, naming the mod | a stage it reaches starts again, the others keep their times ([Records](Mods-in-play#a-mods-rallies)) | a client with the old one is offered the host's |

So keep the zip of every released version that changed play: a player who wants to watch an old replay
needs that one. And gather changes of play into few releases.

## What a mod may hold of the game

A mod is your own work. The original game's files are not yours to give away, changed or not: a mod that
ships a repainted copy of one of its textures ships the game's picture.

The formats are made so that a mod need not hold any of it:

- an **edit list** holds only the changes to a stage, not the stage;
- a **stage** drawn from nothing is a course of its own that names the game's textures by number;
- a **rally** names stages by number;
- a **car file** names the car it is made from and the figures it changes;
- a picture drawn from nothing replaces a texture as well as a repainted one does.

## A note to put beside the zip

A mod's page shows its `description`, 200 characters at most. Whatever else a player should know goes
beside the zip, or in a `README.md` at the mod's root (the game does not look at it), and not in any other file:

- what it changes, and whether it changes play (replays, records);
- the version of the game it needs, and the mods it depends on;
- its settings and what each does;
- how to install it: "options, mods, add a mod".
