# Sample menus demo

`mods/menus_demo` is a sample mod that rebuilds the game's menus and results screens as pages of an interface program
([Program interface](Program-interface#pages)), from the game's own data. It shows what a mod's pages can do; it adds
nothing to the game but one entry, **Menus**, in the rally modes menu. The program is `tools/programs/menus_demo`
(built by its `build.sh`, as every sample program).

| Page | Vanilla screen | Data and verbs |
| --- | --- | --- |
| Main menu | the main menu | buttons that open pages |
| Single rally, rally page | the rally choice, the route page | `Rallies`, `Stages` queries; the stage's map as a `Picture`; `PickCar`; `StartRace` of the whole rally |
| Time trial, stage page | the stage choice and the stage's page | the same; `StartRace` of one stage |
| Best scores | the best scores pages | `Records` query: a table with flag, name, car and score; a choice picks the group |
| Championship | the standings | `Standings` query: a table with position, flag, name, car, points; a choice picks the class |
| Results | the stage results (class and overall) | `Ranking` query after a stage; `stage.finished` for the player's own place and time |
| Arcade | the arcade's level choice | `ArcadeLevels` query: a table of levels (level, name, stages, open or locked); `StartRace` in the arcade mode at the level picked, with the car chosen |
| Options: gameplay, sound, visual | the options pages | `GameOptions` query and `SetGameOption`: the game's own options as ticks and sliders (a volume slider is heard as on the game's page) |
| Options: controls | the redefine keys pages | `Bindings` query: a row for each driving action and its key; picking a row is `CaptureKey`, and the row asks for a key |
| Saved games, replays | the load game and load replay screens | `Slots` query: a table of what is saved; picking a row is `LoadSlot` or `PlayReplay`; the replays page saves the last race's replay (`SaveSlot`) under a typed name |
| Mods | the Mods page | `Mods` query |
| Service area | the service area | `rally.service` and `RepairParts`, one gauge for each part |

The game holds some tables only at some times: the **Championship** page has rows only while a championship is under
way, and the **Results** page's ranked times are held after a race that has a field (the service area page has a button
to them, as the game shows the results before the service); a table the game does not hold is refused as not kept and the
demo shows a notice in its place. The time trial and rally pages start the race with the first car of the game's list until
a car is chosen on the game's own car screen (the **Choose the car** button, `PickCar`).

What a program cannot do, and the demo does not show: anything of the network screens, and saving a game (a game is
saved from a championship's own screens).

To try it: build the mod's program, put `mods/menus_demo` in the game's `mods` folder, switch it on in the Mods page and
pick **Menus** in the rally modes menu.
