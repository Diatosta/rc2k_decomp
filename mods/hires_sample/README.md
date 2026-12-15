# hires_sample

A texture mod. It puts one 2048 x 2048 picture in the place of a small texture of the game, to show that a
replacement may be any size.

## What the player sees

A test card ("2048", a fine grid and rings) on the start plate of the first stage of Wales. The game's own
picture is 128 x 128 and much blurrier at the same place.

## Structure

```
hires_sample/
  mod.toml                  the manifest
  files/a/TX0740.png        the picture, in the place of the game's file a/TX0740.PCX
```

The picture is made by `tools/hires_sample/make_picture.py`. It is drawn from nothing, with no picture of the
game in it. The result is kept in the mod.

## How it works

The manifest has no special key. Everything is in the path. A file under `files/` stands in the place of the
game's file of the same path. Names are matched in any case. A PNG beside or in place of a PCX is used for the same texture.

```
files/a/TX0740.png   replaces   a/TX0740.PCX
```

The game reads a PNG of any size where it asked for the texture. A texture is a "look": it is only drawn, so
it does not change how the game plays, and the game's records and replays stay in use.

## What it teaches

- Replacing a file of the game is putting a file at the same path under `files/`.
- A replacement picture can be a PNG, and much larger than the original.
- The game's files are never touched. Switch the mod off and the game's own picture is back.

## Make your own

1. Find the name of the game's file you want to replace (see [Textures and pictures (PCX)](../../wiki/Textures-PCX.md)).
2. Make `mods/my_look/mod.toml` as in [Your first mod](../../wiki/Your-first-mod.md).
3. Put your picture at `mods/my_look/files/<folder>/<NAME>.png`, the same folder and name as the game's file.
4. To make the test card: `python3 tools/hires_sample/make_picture.py OUT.png [LABEL]` (needs Pillow).
5. Switch the mod on and look at the place the picture is used. See
   [Testing a mod](../../wiki/Testing-a-mod.md) if it does not show.

## Wiki

- [Your first mod](../../wiki/Your-first-mod.md)
- [Replacement textures](../../wiki/Replacement-textures.md)
- [Replacing the game's files](../../wiki/Replacing-the-games-files.md)
