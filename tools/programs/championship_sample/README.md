# championship_sample: the program

The source of the sample mod [championship_sample](../../../mods/championship_sample/README.md): a championship
of the mod's own rallies, run on the game's championship screens. That page says what the player sees and how
to try it; this one walks through the program.

Words used below. A **handler** is a function of the program that the game calls when something happens. A
**series** is what the program asks the game to run: rallies one after another, scored by points, as the game
runs its championship ([`CourseRef::Series`](../../../wiki/modding/Program-interface.md#a-series-of-rallies)).
The **store** is a set of values kept under text keys, which belong to the program and which the game saves
with the player's data. A **token** is a number the program gives to a race or a car choice; the game gives it
back in the events of that race or choice.

## The files

| File | What it is for |
| --- | --- |
| `mods/championship_sample/mod.toml` | the manifest: the mod's id, name, its dependency on `sample_track`, its one program |
| `mods/championship_sample/lang/en.toml`, `pt.toml` | the words of every `text:` key: the menu entries, the car choice's title, the rallies' names |
| `mods/championship_sample/programs/championship.toml` | the championship: the rallies in order, each with its stages and services, the points, the classes, the pictures |
| `mods/championship_sample/programs/*.png` | the pictures: the championship's welcome, each rally's welcome and logo |
| `tools/programs/championship_sample/Cargo.toml` | the crate: `rc2k_program`, and `serde` with `toml` to read the championship's file |
| `src/lib.rs` | `init` and the handlers |
| `src/championship.rs` | the championship's file read, and the series made of it |
| `src/saved.rs` | the championships in progress, one for each player, in the store |

## How it works

### `lib.rs`, top to bottom

**1. `init`** registers six handlers:

```rust
handlers.menu_entries(Place::RallyModes, rally_modes_entries);
handlers.menu_entries(Place::ModsPages, mods_page_entries);
handlers.menu_pick(entry_picked);
handlers.car_picked(car_picked);
handlers.series_progress(Races::Own, series_progress);
handlers.rally_finished(Races::Own, rally_finished);
```

**2. `rally_modes_entries`** answers the rally modes menu with one entry, `championship`: "Sample championship",
or "Continue Ana (2/3)" while a championship is in progress (all the mods together have three places on that
menu, `RALLY_MODES_ROOM`). **`mods_page_entries`** answers the mod's own page of the Mods list: `new` ("New
championship"), and for each player with a championship in progress `continue.N` and `forget.N`.

**3. `entry_picked`.** `championship` is `continue.N` of the last player in the store's list, or `new` when there
is none. For `new` it asks the game for every car (`guest::query` of `CarRecord`), keeps those whose `class` is
the file's `player_class` (`class3`, the A5 class), and answers `Action::PickCar`: the game's own car choice
opens with those cars. For `continue.N` it reads the player's kept state and car from the store and starts the
series from that state at once. `forget.N` lets the player's championship go.

**4. `car_picked`** is told the car chosen. It reads the championship's file, makes the series of it
(`championship::series`) and starts it (`start`).

**5. `start`** makes the `StartSpec`: the rally mode, the course `CourseRef::Series`, one player with the car,
no opponents (the series races the game's own drivers), and the token `CHAMPIONSHIP_TOKEN`.

```rust
let course = CourseRef::Series(Box::new(series));
let mut race = StartSpec::new(Mode::SingleRally, course, PlayerSpec::new(car));
race.token = CHAMPIONSHIP_TOKEN;
Action::StartRace(Box::new(race))
```

From here the game runs the championship: the welcome, each rally's welcome, stage details, services, stages,
results, standings, the championship tables, the finish ramp and the reviews, all of them the game's screens.

**6. `series_progress`** is called where the game's championship saves: before a service, at the end of each
rally, and when the player picks "save rally" in a review. It is given where the series stands (`rally`,
`rallies`, `stages_done`), the player's name and car, and `state`, the game's own record of the series. It
keeps them in the store (`saved::keep`). When the player picked "save rally" (`asked`) it answers a message,
"Championship kept for Ana".

**7. `rally_finished`** is told the end of each rally (`RallyFinishedIn::Rally`: the player's place over the
rally) and of the series (`RallyFinishedIn::Championship`: `Outcome::Finished` or `Outcome::Quit`, and the
player's row of the final standings). A finished championship is let go from the store and the player is shown
the class place and points; a championship the player left stays, to be continued.

### `championship.rs`

`read` reads `programs/championship.toml` (`guest::read_file`) into the `Championship` struct with `toml`.
`series` turns it into a `Series`: it asks the game for the stages the file names by id
(`guest::query` of `StageRecord` with `QueryArgs::ids`), which answers a record for each id in the order asked;
`StageRecord::place` is the number a `StageRef` takes. Each leg becomes `Leg::Stage(StageRef)` or
`Leg::Service { minutes }`. The points, the classes and the welcome picture are copied over.

### `saved.rs`

The store keeps, for each player (at most three), `about.N` (the player, the car, the rally and how many) and
`state.N` (the state), and the list `players`. A store key is lower-case letters, digits and `_ . -`, so the
player's name is in the list and its place is in the keys. `keep` puts a player's championship in, `forget`
takes one out and moves the others up, `about`, `state` and `place_of` read.

## Building this sample

`tools/programs/build_mods.sh` builds the program with the other samples and copies it to
`mods/championship_sample/programs/championship_sample.wasm`.

## Make your own

1. In the game's folder run `rc2k --new-mod my_cup --mod-name "My cup" --program`.
2. Copy `programs/championship.toml` into your mod's `programs/` folder and change the rallies, the stages, the
   services' minutes and the points. Draw your own pictures (800 by 600 for the welcomes, 48 by 96 for the
   logos) or leave the keys out (no picture: no welcome screen for that rally, no head over its column).
3. Copy `src/championship.rs` and `src/saved.rs`, and the handlers of `src/lib.rs`, into your project.
4. Build with the project's script and switch the mod on.

## Wiki

- [Interface programs](../../../wiki/modding/Program-interface.md): "A series of rallies"
- [Starting races, pages after them](../../../wiki/modding/Program-race-examples.md)
- [Mod programs](../../../wiki/modding/Mod-programs.md), [The API](../../../wiki/modding/Program-API.md)
