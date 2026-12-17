# race_probe

A test mod with one program: two entries on the mods page each start a race, and the program shows what the game
tells it when the race begins and ends. The game's tests run it (`src/programs/interface_tests.rs`).

## What the player sees

On the mods page, under "Race probe", two entries:

- "Probe race" starts the first stage of the game's first rally in car 4, with worn tyres and more power, grip and
  brakes than the car has, against two rivals.
- "Probe stage" starts the game's stage 41 by its number alone, driven backwards, as a time trial, in car 4 on wet
  gravel tyres, with its brakes balanced to the front and an automatic gearbox.

When the stage is over a message shows the outcome, the time, the place and the tyres.

## How to try it

1. Build the programs (`tools/programs/build_mods.sh`). It copies the program into `mod/programs/`.
2. Copy this folder (`tools/programs/race_probe/mod`) into the game's `mods` folder as `race_probe`.
3. Start the game, go to options, mods, and switch "Race probe" on.
4. Options, mods, Enter on "Race probe" (the mod's own page), "menu entries", then the entry "Probe race" (the
   race starts on the first stage of the game's first rally) or "Probe stage" (it starts at the other end of that
   stage, as a time trial).
5. Drive the stage to its end, or leave it. A message shows how it ended, and the same line is in `rc2k.log`.

## The files

```
tools/programs/race_probe/mod/      the mod: what the game loads
  mod.toml                          the manifest: the mod's name and its one program
  programs/race_probe.wasm          the program (built; not kept in git)
```

The program's source is `tools/programs/race_probe/`. Its [README](../README.md) walks through the manifest and
the code, function by function, and says how to build it and how to start a mod like it.

## Wiki

- [Starting races, pages after them](../../../../wiki/modding/Program-race-examples.md)
- [Interface programs](../../../../wiki/modding/Program-interface.md)
