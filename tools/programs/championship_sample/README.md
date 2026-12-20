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
| `mods/championship_sample/programs/*.wav` | the speeches played on the championship's welcome and each rally's |
| `tools/programs/championship_sample/Cargo.toml` | the crate: `rc2k_program`, and `serde` with `toml` to read the championship's file |
| `src/lib.rs` | `init` and the handlers |
| `src/championship.rs` | the championship's file read, and the series made of it |
| `src/saved.rs` | the championships in progress, one for each group of players, in the store |

## How it works

### `lib.rs`, top to bottom

**1. `init`** registers seven handlers:

```rust
handlers.menu_entries(Place::RallyModes, rally_modes_entries);
handlers.menu_entries(Place::ModsPages, mods_page_entries);
handlers.menu_pick(entry_picked);
handlers.screen_closed(screen_closed);
handlers.car_picked(car_picked);
handlers.series_progress(Races::Own, series_progress);
handlers.rally_finished(Races::Own, rally_finished);
```

**2. `rally_modes_entries`** answers the rally modes menu with one entry, `championship`: "Sample championship",
or "Continue Ana & Rui (2/3)" while a championship is in progress (the menu's ring takes the entries of every mod,
as many as they give). **`mods_page_entries`** answers the mod's own page of the Mods list: `new` ("New
championship"), and for each championship in progress `continue.N` and `forget.N`. **`saved_game_entries`**
answers the load screen's Mods pages (`Place::SavedGames`): a `continue.N` for each championship in progress, its
row "Ana & Rui (2/3)" and its `SavedGame` (the title "Rally 2/3 - stage 4/6", the players with their nations, cars
and places, and when it was kept); picking it goes on with that championship as the menus' `continue.N` does.

**3. `entry_picked`.** `championship` is `continue.N` of the last championship in the store's list, or `new` when
there is none. For `new` it answers `Action::ShowScreen` with the game's players screen
(`GameScreen::Players`, one to four, with `PlayersScreen::split_screen` on so that two to four may also race
together on one split screen). For `continue.N` it reads the kept state and the players' cars from the store
and starts the series from that state at once. `forget.N` lets the championship go.

**4. `screen_closed`** is told the number of players the player chose: `ScreenAnswer::Count` for players taking
turns, `ScreenAnswer::SplitScreen` for players on one split screen. It keeps both in a
`thread_local!` (the program's instance lives for the whole session) and calls `pick_car(1)`: the program asks the
game for every car (`guest::query` of `CarRecord`), keeps those whose `class` is the file's `player_class`
(`class3`, the A5 class) and that are not `secret` (the game's hidden cars), and answers `Action::PickCar` with `CarPicker::player` set, so that the screen's own title
names the player who chooses.

**5. `car_picked`** is told each car chosen. Until every player has one, it opens the next player's choice; with the
last it reads the championship's file, makes the series of it (`championship::series`) and starts it (`start`).

**6. `start`** makes the `StartSpec`: the rally mode, the course `CourseRef::Series`, a `PlayerSpec` for each car
(the players drive each stage in turn, or all at once with `Series::split_screen` set), no opponents (the series races the game's own drivers), and the token
`CHAMPIONSHIP_TOKEN`.

```rust
let course = CourseRef::Series(Box::new(series));
let first = cars.first().map_or("", String::as_str);
let mut race = StartSpec::new(Mode::SingleRally, course, PlayerSpec::new(first));
race.players = cars.iter().map(PlayerSpec::new).collect();
race.token = CHAMPIONSHIP_TOKEN;
Action::StartRace(Box::new(race))
```

From here the game runs the championship: the welcome, each rally's welcome, stage details, services, stages,
results, standings, the championship tables, the finish ramp and the reviews, all of them the game's screens.

**7. `series_progress`** is called where the game's championship saves: before a service, at the end of each
rally, and when the player picks "save rally" in a review. It is given where the series stands (`rally`,
`rallies`, `stages_done`), each player's name and car (`players`), and `state`, the game's own record of the
series, with `kept`, the date and time it was kept. It keeps them in the store (`saved::keep`). When the player picked "save rally" (`asked`) it answers a
message, "Championship kept for Ana & Rui".

**8. `rally_finished`** is told the end of each rally (`RallyFinishedIn::Rally`: the first player's place over
the rally) and of the series (`RallyFinishedIn::Championship`: `Outcome::Finished` or `Outcome::Quit`, and the
players' rows of the final standings). A finished championship is let go from the store and the best placed
player is shown the class place and points; a championship the players left stays, to be continued.

### `championship.rs`

`read` reads `programs/championship.toml` (`guest::read_file`) into the `Championship` struct with `toml`.
`series` turns it into a `Series`: it asks the game for the stages the file names by id
(`guest::query` of `StageRecord` with `QueryArgs::ids`), which answers a record for each id in the order asked;
`StageRecord::place` is the number a `StageRef` takes. Each leg becomes `Leg::Stage(StageRef)` or
`Leg::Service { minutes }`. The points, the classes, the pictures and the speeches (`Series::welcome_speech`,
`SeriesRally::speech`) are copied over, and the file's `best_scores` table becomes `Series::best_scores`
(`SeriesScores::new(key, title)`): the game enters the players' points into it at the end.

### `saved.rs`

The store keeps, for each group of players (at most three championships), `about.N` (a head line with the rally,
how many, the stages done and the date kept, then a line for each player: name, car, nation and places, fields
separated by tabs) and `state.N` (the state), and the list `players` (one line a group, its names joined by
" & "). A store key is lower-case letters, digits and `_ . -`, so the names are in the list and the group's place
is in the keys. `keep` puts a championship in, `forget` takes one out and moves the others up, `about`, `state` and
`place_of` (the place of a group by its names, in any order) read.

## Building this sample

`tools/programs/build_mods.sh` builds the program with the other samples and copies it to
`mods/championship_sample/programs/championship_sample.wasm`.

## Make your own

1. In the game's folder run `rc2k --new-mod my_cup --mod-name "My cup" --program`.
2. Copy `programs/championship.toml` into your mod's `programs/` folder and change the rallies, the stages, the
   services' minutes and the points. Draw your own pictures (800 by 600 for the welcomes, 48 by 96 for the
   logos) and record your own speeches (WAVE, mono, 16 bits, 8000 to 48000 samples a second), or leave the keys
   out (no picture: no welcome screen for that rally, no head over its column; no speech: a silent welcome).
3. Copy `src/championship.rs` and `src/saved.rs`, and the handlers of `src/lib.rs`, into your project.
4. Build with the project's script and switch the mod on.

## Wiki

- [Interface programs](../../../wiki/modding/Program-interface.md): "A series of rallies"
- [Starting races, pages after them](../../../wiki/modding/Program-race-examples.md)
- [Mod programs](../../../wiki/modding/Mod-programs.md), [The API](../../../wiki/modding/Program-API.md)
