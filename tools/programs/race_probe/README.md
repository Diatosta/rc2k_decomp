# race_probe

A test mod with one program: an entry on the mods page starts a race, and the program shows what the game tells
it when the race begins and ends. The game's tests run it (`src/programs/interface_tests.rs`).

## What the player sees

On the mods page, under "Race probe", an entry "Probe race". It starts the first stage of the game's first
rally in car 4, with worn tyres and more power, grip and brakes than the car has, against two rivals. When the
stage is over a message shows the outcome, the time, the place and the tyres.

## The files

```
tools/programs/race_probe/
  mod/mod.toml                the manifest: the mod's name and its one program
  mod/programs/race_probe.wasm    the program (built; not kept in git)
  Cargo.toml                  the crate: its name and its one dependency, the API crate rc2k_program
  src/lib.rs                  the whole program
```

## How it works

`src/lib.rs`, top to bottom:

**1. `init`** names the function for each event. The first two are the way in; the four after are the race's
news, for the races this program started (`Races::Own`):

```rust
handlers.menu_entries(Place::ModsPages, mods_page_entries);
handlers.menu_pick(entry_picked);
handlers.race_started(Races::Own, race_started);
handlers.stage_finished(Races::Own, stage_finished);
handlers.race_finished(Races::Own, race_finished);
handlers.rally_finished(Races::Own, rally_finished);
```

**2. `mods_page_entries`** adds the entry to the mod's own page of the mods list.

**3. `entry_picked`** answers the pick with `Action::StartRace`. The function builds the race step by step:

- `PlayerSpec::new("game:4")`: the player's car, by its id;
- `player.modifiers`: power, grip and brakes in thousandths of the car's own (1100 is 10 % more);
- `player.start_state`: the state the car starts in, here its tyres' wear;
- `CourseRef::RallyStage { rally: "game:1", stage: 1 }`: where the race is driven;
- `race.opponents`: the rivals' cars and their skill;
- `race.records_key`: which records the times go to;
- `race.token`: a number of the program's choice, which the game gives back in every event of this race.

**4. `race_started`** is called when the race is on the start line, with the token. The program writes a line
to the game's log (`guest::log`) and remembers the token.

**5. `stage_finished`, `race_finished`, `rally_finished`** are called at the end of a stage, of the race and of
the rally, each with the results: the outcome (finished, retired, left), the token, and for each car its time,
place, tyres and damage gauges. All three answer `show_results`, the last function of the file: an
`Action::ShowMessage` with those figures.

## Building this sample

`tools/programs/build_mods.sh` builds the program with the other samples and copies it to `mod/programs/`. Copy
`mod/` into the game's `mods` folder as `race_probe` and switch it on at options, mods.

## Make your own

Start from `rc2k --new-mod <id> --program` in the game's folder, and build with the new project's `build.sh` or
`build.cmd`, not with `cargo build`: cargo only compiles; the script also copies the program into the mod and
has the game check it. [career_test](../../../mods/career_test/README.md) is the larger sample of a mod that
starts races.

## Wiki

- [Starting races, pages after them](../../../wiki/Program-race-examples.md)
- [Interface programs](../../../wiki/Program-interface.md)
