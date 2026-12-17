# damage_hud

A sample mod with one program that draws a piece of HUD: a small car seen from above, above the rev dial, whose
parts go from green through yellow to red as the car is damaged.

## What the player sees

- A car seen from above at the bottom left of the race screen, above the rev dial.
- The engine, the gearbox, the steering axle, the electrics, the body, the four wheels, their suspensions and
  the four lights, each coloured by its damage: green is whole, red is gone.
- A short label and a figure for the engine, the gearbox and the body (ENG, GBX, BODY in English; the labels
  follow the player's language), and a figure beside each wheel.
- On the mods page, under "Damage HUD", the player chooses who sees the piece, its size and its place.

## How to try it

1. Build the programs (`tools/programs/build_mods.sh`) and copy `mods/damage_hud` into the game's `mods` folder.
   A built game (`./build.sh <target>`) has it already.
2. Start the game, go to options, mods, and switch "Damage HUD" on. The piece is on by default.
3. Start a race. The car is at the bottom left of the screen. Hit a wall: the parts that took the hit turn
   from green towards red and their figures go up.
4. On the mods page, open the mod's page to choose who sees the piece, its size and its place.

## The files

```
mods/damage_hud/                    the mod: what the game loads
  mod.toml                          the manifest: the program and the piece of HUD
  lang/en.toml                      the labels (also de, es, fr, it, pt)
  programs/damage_hud.wasm          the program (built; not kept in git)
```

The program's source is `tools/programs/damage_hud/`. Its [README](../../tools/programs/damage_hud/README.md)
walks through the manifest and the code, function by function, and says how to build it and how to start a mod
like it.

## Wiki

- [Interface programs](../../wiki/modding/Program-interface.md): HUD pieces, the draw commands, the limits
- [Mod programs](../../wiki/modding/Mod-programs.md)
- [The API](../../wiki/modding/Program-API.md)
- [Mod texts](../../wiki/modding/Mod-texts.md)
- [Testing a mod](../../wiki/modding/Testing-a-mod.md)
