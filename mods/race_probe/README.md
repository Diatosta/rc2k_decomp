# race_probe

**The sample of a program that starts races.** Five entries of the mod each start a race of the game's own stages,
set up by the program (the car, its tyres, its set-up, rivals, the look and the rain, a course another mod's program
builds), and when the race ends the program shows what the game told it. To see it: options, mods, switch "Race
probe" on, Enter on "Race probe", "menu entries", then "Probe race", "Probe stage", "Probe fragile car", "Probe
rally", "Probe dusk rain" or "Probe built course". The game's tests run it too (`src/programs/interface_tests.rs`).

## What the player sees

On the mods page, under "Race probe", six entries:

- "Probe race" starts the first stage of the game's first rally in car 4, with worn tyres and more power, grip and
  brakes than the car has, against two rivals.
- "Probe stage" starts the game's stage 41 by its number alone, driven backwards, as a time trial, in car 4 on wet
  gravel tyres, with its brakes balanced to the front and an automatic gearbox.
- "Probe fragile car" starts the first stage of the game's first rally in car 4, which wears and breaks four times
  as fast as it does: the tyres wear in a quarter of the distance, and a knock does four times the damage.
- "Probe rally" starts a rally of three stages that is in no file: the game's stage 41, the same stage back again,
  then its stage 62, in car 4 against two rivals. The game runs it as a whole rally: the service area before the
  first stage and after the second, and the results and the standings after each stage. The rally is named "Race
  probe", after the mod. Its times enter no records.
- "Probe dusk rain" starts the game's stage 41, a sunny one, in car 4, in the look of the game's stage 65 (dark and
  foggy, the cars' lights on) and in heavy rain (drawn and heard: the road grips as it does). Its times enter no
  records; its replay plays in the same look and rain.
- "Probe built course" starts a race on the course that the course builder of the sample mod `rebuild_test` makes of
  the game's stage 34, in car 4, alone. The game builds the course first (a notice says so while it builds; the
  second time it reads the build it kept), then the race starts. It needs `rebuild_test` switched on; without it the
  game says the builder's mod is not switched on and starts nothing. Its times enter no records.

When a stage is over a message shows the outcome, the time, the place and the tyres; when the rally is over, one
more shows the same of the whole rally.

## How to try it

1. Build the programs (`tools/programs/build_mods.sh`) and copy `mods/race_probe` into the game's `mods` folder. A
   built game (`./build.sh <target>`) has it already.
2. Start the game, go to options, mods, and switch "Race probe" on.
3. Options, mods, Enter on "Race probe" (the mod's own page), "menu entries", then the entry "Probe race" (the
   race starts on the first stage of the game's first rally), "Probe stage" (it starts at the other end of that
   stage, as a time trial), "Probe fragile car" (the same stage as "Probe race"; the message at the end shows the
   tyres' wear, four times what the car's own would be), "Probe rally" (the service area opens; leave it to start
   the first stage), "Probe dusk rain" (stage 41 at dusk in the rain) or "Probe built course" (the course is built,
   then the race starts; switch the sample mod "Rebuild test" on first).
4. Drive the stage to its end, or leave it. A message shows how it ended, and the same line is in `rc2k.log`.

## The files

```
mods/race_probe/                  the mod: what the game loads
  mod.toml                        the manifest: the mod's name and its one program
  programs/race_probe.wasm        the program (built; not kept in git)
```

The program's source is `tools/programs/race_probe/`. Its [README](../../tools/programs/race_probe/README.md) walks
through the manifest and the code, function by function, and says how to build it and how to start a mod like it.

## Wiki

- [Starting races, pages after them](../../wiki/modding/Program-race-examples.md)
- [Interface programs](../../wiki/modding/Program-interface.md)
