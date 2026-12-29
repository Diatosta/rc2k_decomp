# career_test

A sample mod with one program: a small career. The player has money, buys a car and upgrades for it, enters
events (whole rallies of the game) for a fee and is paid a prize by the place. The damage of one rally is still
there in the next until it is repaired. It is a sample to read, not a finished game mode.

## What the player sees

An entry "Career" in the rally modes menu. It opens the career's pages, which are the program's own: home,
garage, events, a question before the career is deleted, the repair page and the results page.

- The player starts with 20000 money and no car.
- At the dealer (the game's own car choice screen, with the prices beside the cars) the player buys a car.
- In the garage the player upgrades the car's power, grip and brakes.
- On the events page the player enters a rally of the game for a fee. The rally is run whole, with rivals.
  The second event is run in the rain, the third at night, the fourth in snow: the row says so, and so does the
  game's stage page before each stage.
- Between the stages of the rally the career's repair page takes the place of the game's service area.
- After the rally the results page shows the place, the prize and what the repairs would cost. A rally in which
  the computer drove or a debug tool moved, froze or held the car pays nothing, and the page says so. The money, the
  car, its upgrades and its damage are kept for the next time the game runs.

[Sample: career test](../../wiki/modding/Sample-career-test.md) walks through a whole career.

## How to try it

1. Build the programs (`tools/programs/build_mods.sh`) and copy `mods/career_test` into the game's `mods` folder.
   A built game (`./build.sh <target>`) has it already.
2. Start the game, go to options, mods, and switch "Career test" on.
3. Go to the rally modes menu (the main menu's start rally) and pick "Career".
4. Press "New career". Open the garage, then "Car dealer..." and take a car you can pay for.
5. Press "Back", open the events page and pick an event. The rally starts.
6. After a stage, repair the car on the repair page or leave it as it is. When the rally ends the results page
   opens.

## The files

```
mods/career_test/                   the mod: what the game loads
  mod.toml                          the manifest: the mod's name and its one program
  lang/en.toml, lang/pt.toml        every text of the pages, by key
  programs/career_test.wasm         the program (built; not kept in git)
```

The program's source is `tools/programs/career_test/`. Its [README](../../tools/programs/career_test/README.md)
walks through the manifest and the code, function by function, and says how to build it and how to start a mod
like it.

## Wiki

- [Sample: career test](../../wiki/modding/Sample-career-test.md)
- [Interface programs](../../wiki/modding/Program-interface.md): the store, pages, races, the service
- [Starting races, pages after them](../../wiki/modding/Program-race-examples.md)
- [Mod programs](../../wiki/modding/Mod-programs.md), [The API](../../wiki/modding/Program-API.md)
- [Mod texts](../../wiki/modding/Mod-texts.md)
