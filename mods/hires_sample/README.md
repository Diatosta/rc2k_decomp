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

## Make your own

1. Find the name of the game's file you want to replace (see [Textures and pictures (PCX)](../../wiki/contributing/Textures-PCX.md)).
2. In the game's folder run `rc2k --new-mod my_look --mod-name "My look"`. It makes `mods/my_look/` with its `mod.toml`
   and a `README.md` that lists what a mod can hold.
   [Your first mod](../../wiki/modding/Your-first-mod.md) walks through the same mod by hand.
3. Put your picture at `mods/my_look/files/<folder>/<NAME>.png`, the same folder and name as the game's file.
4. To make the test card: `python3 tools/hires_sample/make_picture.py OUT.png [LABEL]` (needs Pillow).
5. Switch the mod on and look at the place the picture is used. See
   [Testing a mod](../../wiki/modding/Testing-a-mod.md) if it does not show.

## Wiki

- [Your first mod](../../wiki/modding/Your-first-mod.md)
- [Replacement textures](../../wiki/modding/Replacement-textures.md)
- [Replacing the game's files](../../wiki/modding/Replacing-the-games-files.md)
