# race_probe: the program

The source of the sample mod [race_probe](../../../mods/race_probe/README.md), **the sample of a program that
starts races**: six entries on the mods page each start a race, and the program shows what the game tells it when
the race begins and ends. To see it in the game: options, mods, switch "Race probe" on, Enter on it, "menu
entries", then "Probe race", "Probe stage", "Probe fragile car", "Probe rally", "Probe dusk rain" or "Probe built
course" (with the sample mod "Rebuild test" on). That page says what the player sees; this one walks through the
mod's files and the program's code.

## The files

The mod has two halves: what the game loads, in `mods/race_probe/`, and the program's source, in
`tools/programs/race_probe/`. The labels and messages are plain words in the code: the mod has no language files.

| File | What it is for |
| --- | --- |
| `mods/race_probe/mod.toml` | the manifest: the mod's name and its one program |
| `mods/race_probe/programs/race_probe.wasm` | the built program (made by the build, not kept in git) |
| `mods/race_probe/README.md` | what the player sees and how the game's tests use it |
| `tools/programs/race_probe/Cargo.toml` | the crate: its name and its one dependency, the API crate `rc2k_program` |
| `tools/programs/race_probe/src/lib.rs` | the whole program |

## How it works

### The manifest

`mods/race_probe/mod.toml` names the program and nothing else. The menu entry and the race are the program's:

```toml
[[programs]]
file = "programs/race_probe.wasm"
api = 1
kind = "interface"
```

### The program, top to bottom

`src/lib.rs`. A **token** is a number the program chooses for a race it starts; the game gives it back in every
event of that race. `TOKEN` is 4242 ("Probe race"), `STAGE_TOKEN` 4243 ("Probe stage"), `FRAGILE_TOKEN` 4244
("Probe fragile car"), `RALLY_TOKEN` 4245 ("Probe rally"), `DUSK_TOKEN` 4246 ("Probe dusk rain") and `BUILT_TOKEN`
4247 ("Probe built course"). A `thread_local!` cell, `STARTED_TOKEN`, keeps the token the last `race_started`
brought, until a race's end takes it.

**1. `init`** names the function for each event. The first two are the way in; the four after are the race's
news, for the races this program started (`Races::Own`; `Races::All` would be every race of the game):

```rust
handlers.menu_entries(Place::ModsPages, mods_page_entries);
handlers.menu_pick(entry_picked);
handlers.race_started(Races::Own, race_started);
handlers.stage_finished(Races::Own, stage_finished);
handlers.race_finished(Races::Own, race_finished);
handlers.rally_finished(Races::Own, rally_finished);
```

**2. `mods_page_entries`** is called when the mods page lists the mod. It adds six entries to the mod's own page:
"Probe race" with the key `probe_race`, "Probe stage" with the key `probe_stage`, "Probe fragile car" with the key
`probe_fragile`, "Probe rally" with the key `probe_rally`, "Probe dusk rain" with the key `probe_dusk`, and "Probe
built course" with the key `probe_built`.

**3. `entry_picked`** is called when the player picks an entry, and is told which by its key. It answers with
`Action::StartRace` and that entry's race.

`rally_stage_race` (the entry "Probe race") builds its race step by step:

- `PlayerSpec::new("game:4")`: the player's car, by its id;
- `player.modifiers`: power, grip and brakes in thousandths of the car's own (1100, 1050 and 1200: 10 % more
  power, 5 % more grip, 20 % more brakes);
- `player.start_state`: the state the car starts in, here its four tyres worn by 10, 20, 30 and 40 %
  (`tyre_wear`);
- `CourseRef::RallyStage { rally: "game:1", stage: 1 }`: where the race is driven;
- `StartSpec::new(Mode::SingleRally, course, player)`: the race, in the mode of the single rally;
- `race.opponents`: the rivals' cars (`game:3` and `game:7`) and their skill (60);
- `race.records_key`: which records the times go to (`game:1`);
- `race.token`: `TOKEN`.

`single_stage_race` (the entry "Probe stage") shows three other parts of a race:

- `player.setup`: set-up values of the car, each as its place and the value. `(1, 4)` is the tyre (place 1) set to
  wet gravel (4); `(4, 65)` is the brake balance (place 4) at 65 of 100. The game sets the car up as the event
  does and then writes these; a value not named stays as it was.
- `player.gearbox`: `Gearbox::Automatic`, one of the three gearboxes of the game's car choice;
- `CourseRef::Stage(StageRef::new(41, true))`: a stage by its number and the way it is driven (`true`: from its
  finish to its start). The game finds the rally the stage is in.

It is a time trial with nothing else changed, so its time enters the game's best times; the race of "Probe race"
has modifiers and rivals, so its times are told to the program alone.

`fragile_car_race` (the entry "Probe fragile car") changes one thing of a single rally's stage:

- `player.modifiers.durability`: how well the car stands wear and hits, in thousandths of the car's own.
  `FRAGILE_DURABILITY` is 250, so every rise of one of the car's gauges (the engine, the suspension, each tyre's
  wear and the rest) counts 1000 / 250 = four times. 2000 would be a car that lasts twice as long; 0 is refused.

That one figure makes the race another one than the menus start: its times are told to the program alone, and its
replay keeps the durability and plays back with it.

`made_rally_race` (the entry "Probe rally") races on a rally that is in no file:

- `CourseRef::Stages(vec![StageRef::new(41, false), StageRef::new(41, true), StageRef::new(62, false)])`: a list of
  one to six stages, each by its number and the way it is driven, in the order they are raced. The game makes a
  rally of them for this race alone, and takes it away when the race is over. The same stage may come twice: here
  stage 41 is driven there and back.
- `Mode::SingleRally` and `race.opponents`: the game runs the list as a whole rally, which is run in the mode of the
  single rally, by one player, against a field.
- `race.records_key` is left empty: a rally made for the race has no records. Its times come to the program in the
  results of each stage and of the rally, and go nowhere else.
- `race.token`: `RALLY_TOKEN`.

The game calls `race_started` and `stage_finished` for each of the three stages, and `rally_finished` at the end.
The program has no handler for the service (`Handlers::rally_service`), so the game shows its own service area.

`dusk_rain_race` (the entry "Probe dusk rain") changes the conditions of the game's stage 41, a sunny, dry one:

- `race.environment.look = Some(Look::OfStage(65))`: the race is drawn in the look of the game's stage 65 (`DUSK_LOOK_OF`):
  its light, fog, sun, lamps, the cars' lights (on) and the sky's turn. The road, the scenery and the sky's picture stay
  stage 41's. `Look::File("programs/dusk.look")` would take a look file of the mod's own instead.
- `race.environment.fall = Some(Fall::new(FallKind::Rain, 220))`: rain, 220 of 255 (`DUSK_RAIN`), the same all along
  the stage, in place of the look's own: drawn and heard. Nothing of a look changes how the car drives.

A race in its own conditions is not one the menus start: its times are told to the program alone, and its replay
keeps the look and the rain and plays back in them.

`built_course_race` (the entry "Probe built course") races on a course that another mod's program builds:

- `CourseRef::Source { program: BUILDER.into(), stages: vec![StageRef::new(34, false)], args: Vec::new() }`: the
  course builder named by its mod's id, a colon and the program's kind (`BUILDER` is
  `"rebuild_test:course_builder"`, the builder of the sample mod `rebuild_test`; a builder of this mod's own would be
  `"course_builder"` alone), the stages it is given (one to 64, each by its number and its way) and named whole
  numbers. This builder makes its course of the first stage it is given and reads no numbers, so none is given.
- The game builds the course when it takes the answer, before the race starts, and tells the player it is building
  (or reads the build it kept of the same course). `rebuild_test` must be switched on: a builder that is not, or that
  fails, refuses the race, and since the program has no `race_refused` handler the game shows the reason to the
  player.
- `Mode::SingleRally` and no opponents: the course is raced alone, as one stage of a rally the game makes for it.
- `race.records_key` is left empty: a built course of a program's race has no records.
- `race.token`: `BUILT_TOKEN`.


**4. `race_started`** is called when the race is on the start line, with the token. It writes a line to the
game's log (`guest::log`, level `Info`: `race.started token=4242`, `4243` for "Probe stage", `4244` for "Probe
fragile car", `4245` for "Probe rally", `4246` for "Probe dusk rain", `4247` for "Probe built course") and keeps the
token in `STARTED_TOKEN`.

**5. `stage_finished`** is called at the end of a stage, and **`race_finished`** at the end of the race, each
with `ResultsIn`. Each answers `show_results` with its event's name.

**6. `rally_finished`** is called at the end of the rally, with a `RallyFinishedIn`. A rally has results of its
own (`RallyResults`). The game's own championship ends with other results, which the probe started none of, so
for those it answers `Action::Nothing`. For a rally it takes `STARTED_TOKEN` and makes the line `rally.finished:`
with the outcome, the token, the token seen at the start, the total time in milliseconds, the place, the tyres'
wear and how many damage gauges there are. It writes the line to the log and answers `Action::ShowMessage` with
it.

**7. `show_results`** is the last function of the file. It takes the first car of the results (a failure if there
is none) and `STARTED_TOKEN`, and makes the same line with the event's name, the results' outcome and token, and
that car's time, place, tyres and damage gauges. It writes the line to the log and answers `Action::ShowMessage`
with it.

The last line of the file, `rc2k_program::interface_program!(init);`, connects `init` to the game.

## Building this sample

`tools/programs/build_mods.sh` builds the program with the other samples and copies it to
`mods/race_probe/programs/`. Copy `mods/race_probe` into the game's `mods` folder and switch it on at options, mods.

## Make your own

Start from `rc2k --new-mod <id> --program` in the game's folder, and build with the new project's `build.sh` or
`build.cmd`, not with `cargo build`: cargo only compiles; the script also copies the program into the mod and
has the game check it. [career_test](../career_test/README.md) is the larger sample of a mod that starts races.

## Wiki

- [Starting races, pages after them](../../../wiki/modding/Program-race-examples.md)
- [Interface programs](../../../wiki/modding/Program-interface.md)
