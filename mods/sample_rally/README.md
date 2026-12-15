# sample_rally

A rally mod. It adds one rally, "Sample Mix", of six stages: the stage of [sample_track](../sample_track/README.md)
twice, once forwards and once reversed, and four of the game's stages.

## What the player sees

A rally called "Sample Mix" in the single rally and the time trial (a mod's rallies are not in the
championship). It needs `sample_track`. If that mod is off or missing, this one is left out and the mods page says why.

## Structure

```
sample_rally/
  mod.toml                  the manifest, with `depends`
  rallies/mixed.toml        the rally: its name and its six stages
```

## How it works

The manifest asks for the other mod:

```toml
depends = { sample_track = ">= 1.0" }
```

The rally file is a name and one to six `[[stage]]` tables, in the order they are driven (this one has six):

```toml
name = "Sample Mix"

[[stage]]
stage = "sample_track:flat"

[[stage]]
course = 41

[[stage]]
course = 22
direction = "reverse"
```

A stage of another mod is named by the mod's id, a colon and the stage's name. A stage of the game is a
`course` number. `direction = "reverse"` drives it backwards. The file's name (`mixed`) is the rally's id.

## What it teaches

- A mod can use another mod's stage. `depends` makes the game load them in order and refuse the rally when
  the stage is not there.
- A rally is a list of stages in a text file. No tool is needed.
- A rally can mix the game's stages with the mod's own, forwards and reversed.

## Make your own

1. Make `mods/my_rally/` with a `mod.toml` (id, name, version, author, description, `game = ">= 0.1"`).
2. If you use a stage from another mod, add `depends = { that_mod = ">= 1.0" }`.
3. Write `rallies/<id>.toml`: a `name` and one to six `[[stage]]` tables. Use `stage = "mod:name"` or `course = N`.
4. Switch it on, with the mods it needs, at options, mods. Pick it in the single rally.
5. Zip it as in [sample_track](../sample_track/README.md), or leave the folder as it is.

## Wiki

- [Making a mod](../../wiki/Making-a-mod.md), part 3
- [Rallies and cars](../../wiki/Mod-rallies-and-cars.md)
- [Mod manifest, depends](../../wiki/Mod-manifest.md)
- [Why a mod is refused](../../wiki/Mod-refusals.md)
