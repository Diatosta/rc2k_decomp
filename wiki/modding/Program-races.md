# Interface programs: starting races

*Category: [Modding](Modding)*

How an [interface program](Program-interface) starts a race, a rally or a series of rallies, with what car, rivals and weather, and what the game tells it while the race runs and when it ends. Short whole examples are on [Starting races, pages after them](Program-race-examples).

## Verbs

A pick (`menu.pick`, `page.event`) answers with one verb. The closed list:

| Verb | What the game does |
| --- | --- |
| `Nothing` | Yes: nothing happens. |
| `ShowMessage { text, kind }` | From any event that may answer it: the game's notice, "mod name: text". `Info` and `Warning` look the same. |
| `OpenPage(n)` | Yes: the page screen shows the program's page `n` ([Pages](Program-pages#pages)). From a result event it is asked for and shown when the player is back on that program's pages. |
| `ClosePage` | From `page.event`: the page shown is closed. From `menu.pick`: nothing happens (no page is open). |
| `OpenModSettings` | Yes: the mod's own settings page. |
| `SetOwnSetting { id, value }` | Yes. |
| `StartRace(spec)` | The race the description names: its course, mode, cars, start state, modifiers and opponents (below, with what is refused). |
| `OpenEditor { mode, target }` | Taken and not done: the game has no editor (below). |
| `SetSetup { setup, value }` | From `page.event`, on a page opened by `rally.service`: one of the car's setups (`setup` 0 to 5: gear ratio 0 to 4, tyre 0 to 5, ride height, suspension stiffness, brake balance, steering sensitivity, each 0 to 100) is set. A setup or value that is none is refused ("sets the setup N to V, which is not a setup's value"). |
| `PickCar(picker)` | From `menu.pick`, `page.event` or `car.picked`: the game's own car choice screen opens with the program's cars ([The car choice](#the-car-choice)); the program is told the outcome with `car.picked`. |
| `SetGameOption { name, value }` | From `page.event` only ([The player's own options, keys and saves](Program-interface#the-players-own-options-keys-and-saves)): one of the game's options (the `GameOptions` query lists them) is set as the game's options pages set it. |
| `CaptureKey { action }` | From `page.event` only: the game's own key redefining waits for the player's next key and binds it to the driving action. |
| `LoadSlot { slot }` | From `page.event` only: the saved game in the slot is loaded and played on, as the game's load screen does. |
| `SaveSlot { kind, slot, name }` | From `page.event` only: the last race's replay is saved into one of the player's own replay slots, as the replay save screen does (a saved game is saved from the championship's own screens: refused). |
| `PlayReplay { slot }` | From `page.event` only: the replay in the slot is played by the game's replay viewer. |
| `ShowScreen(spec)` | From `menu.pick`, `page.event`, `car.picked`, `race.refused` or `screen.closed`: one of the game's own screens (its question, its welcome picture, its results table, ...) with the program's words or picture ([Showing the game's screens](Program-pages#showing-the-games-screens)); the program is told how it was closed with `screen.closed`. |
| `RepairParts(mask)` | From `page.event`, on a page opened by `rally.service`: the parts of the car whose bit is set (bit `n` is part `n` of the 14, below) are repaired as the game's service repairs them (damage and wear gone, the state bits of the tyres or the body back). Anywhere else the program is stopped ("asked to repair parts, which only a page of its rally's service may"); a bit past the 14th is refused. |

What the game refuses (the verb is not carried out, a line goes to the log and the program is stopped with a notice):

- `ShowMessage`: a text that is empty or over 512 characters.
- `OpenPage`: more than 16 pages open at once ("has more than 16 pages open"); a page the program does not build (no `page.build` handler, or an answer the checks refuse) stops it as for any event.
- `OpenModSettings`: a mod that has no settings; from `page.event` or from a place other than `mods.pages` ("asked to open its settings from ..., which only the Mods page does").
- `SetOwnSetting`: an id that is not one of the mod's own settings, or a value that is not one of its values. The value
  is a switch's 0 or 1, a slider's value or a choice's place in its list; it is kept like a step on the settings page.
- `StartRace`: a description the game cannot start as described (below).
- `PickCar` ("asked for a car choice the game cannot show"):
  - a car id the game does not have;
  - a starting car that is not one of the cars ("starts the picker on ..., which is not one of its cars");
  - a player outside 1 to 4;
  - no cars, more than 64, a car twice;
  - a note over 18 characters, a reason over 48, a title over 40 (a `text:` key may be up to 64 characters long;
    the words it stands for are cut to fit where they are drawn).

  A program with no `car.picked` handler is stopped when the screen is left ("opened a car choice but registered
  no car.picked handler").
- `ShowScreen` ("asked for a game screen the game cannot show"):

  | Screen | Refused |
  | --- | --- |
  | Any | A text over its length (a title over 32 characters, a question over 64, a `text:` key over 64); a car's model as the picture; a picture the game cannot read. |
  | Question | No words, or two lines. |
  | Stage page | No heading. |
  | Results table | No title or no heading; an empty points head; without a points column, rows out of order. |
  | A driver's result, players' results | No title or no heading; for players' results also an empty points head or rows out of order. |
  | Banner | No words. |
  | Best times, best scores | No title or no heading; none or more than ten rows; rows out of order. |
  | Review | No title, no leaving item, an empty next item; an item over 32 characters. |

  A program with no `screen.closed` handler is stopped when the screen is closed ("showed a game screen but
  registered no screen.closed handler").
- `OpenEditor`: see below.

Rights: an event with `ActionRights::None` may return `Nothing` only; `stage.finished`,
`race.finished`, `rally.finished`, `rally.service` and `series.progress` (notices) may return `Nothing`, `ShowMessage` or
`OpenPage`;
`menu.pick`, `page.event`, `car.picked`, `race.refused` and `screen.closed` may return any verb (the five verbs of the
player's own options, keys and saves only from `page.event`). A verb outside the rights is refused.

`OpenEditor` used to open the stage editor on a mode of the mod's own program and a target. The game has no editor
any more: the answer is still checked (`mode` an id, `target` 1 to 48 of `a-z 0-9 _ -`; anything else stops the
program), and the player is shown the notice "<mod>: the game has no editor to open <mode> (<target>) in", which
is in the log too. See [Program editor modes](Program-editor-modes).

A `StartRace` description (`StartSpec`) holds the mode, the course (a whole rally by its id, one stage of a rally by its
id and number, a stage by its number alone, a list of stages, or a course a course builder program builds), 1 to 4
players (car id, set-up values, a gearbox, modifiers, a start state), the conditions (a look, a rain or snow),
opponents, a records key and a token. The game looks
every id up again when the race starts, and starts **only what it can run exactly as described**. A race that starts
is the race the program described; anything else is refused with its reason, never left out:

| Part | What starts | What is refused, and the reason |
| --- | --- | --- |
| Mode | `SingleRally`, `TimeTrial`, `Arcade` (with `CourseRef::ArcadeLevel`, below) | In the arcade: "N players: the arcade has 1"; "the arcade's levels have their own field: no opponents"; a records key that is neither empty nor `arcade:<level>` ("the records key ... is not the arcade level's own (...)"); a level outside the game's count |
| Course | one of the seven kinds of `CourseRef` ([the table below](#the-kinds-of-course)) | an id that is not there; "the stage N is not there"; "the stage N (the list's stage K) is not there"; a rally the mode does not list; a whole rally in another mode than the rally mode, with two players or more, or with no opponents; a stage past what the stage choice shows of the rally; for `Source`, a builder that is not there or fails ([below](#a-course-a-program-builds)) |
| Players | 1 to 4 in the single rally, 1 or 2 in the time trial | "N players: the mode has 1 to M" |
| A player's car | a car id, or none (empty): the player's own car, the one chosen in the game (the car screen's `PickCar` lets the player choose) | "the car ... is not there"; "the car ... is named ..., as are ...: a race picks a car by its name, so it cannot tell them apart" (two cars in force with one name: name a new car apart from the game's) |
| Set-up | `setup`: any of the car's six set-up values, set after the event's own ([below](#set-up-and-gearbox)); not in the arcade | "the arcade sets every car up itself: it takes no set-up"; a place past 5, a place twice or a value past its most stops the program when the answer is taken ("sets a car up with a tyre of 6: it runs 0 to 5") |
| Gearbox | `gearbox`: `Manual`, `SemiAutomatic` or `Automatic`, or none (the player's own choice) | |
| Modifiers | `power`, `grip`, `brakes`: any figure from 0 to 65535 (thousandths of the car's own figure, 1000 is as it is; [behaviour at each end](#what-the-modifiers-do-from-low-to-high)); `durability`: 1 to 65535 (how well the car stands wear and hits, [below](#start-state-modifiers-and-opponents)) | "player 1: a durability modifier of 0: it may be 1 to 65535 thousandths of the car's own (a thousand is the car as it is); a car cannot stand nothing at all" |
| Start state | the gauges and the tyres' wear the car starts with (below). In a whole rally it holds for the first stage; the later stages go on from the damage the car has | "the gauge G at N: a gauge runs 0 to 100", "tyre 1 is 5 in the damage list and 6 in the tyre wear: say it once" |
| Opponents | 1 to 7 of the game's own cars and a skill 0 to 100 (below) | "the opponent's car ... is not there", "the opponent's car ... is a mod's: ...". No rival, more than 7, or a skill over 100 stops the program when the answer is taken ("starts a race with 8 opponents, not 1 to 7", "gives opponents the skill 120, more than 100") |
| Conditions | `environment`: a `look` (another stage's, or a look file of the mod's) and a `fall` (rain or snow, 0 to 255), each or none (the stage's own), in every mode ([below](#conditions-a-look-and-a-rain-or-snow)) | "the stage N, whose look the race asks for, is not there"; "the mod M has no look file programs/x.look"; "the look programs/x.look of the mod M is N bytes, not the 8300 of a stage's settings"; a path that is not a `.look` file of the `programs/` folder stops the program when the answer is taken |
| Records key | empty (the course's own records), or the rally's own key written out (`RallyRecord::records_key`); empty alone for a rally the game makes for the race, which has no records | "the records key ... is not the rally's own (...)"; "the records key ...: a rally made of a list of stages has no records, so its key is the empty one" (for `Source`: "a course a program builds for the race has no records") |

### The kinds of course

| `CourseRef` | What is raced |
| --- | --- |
| `ArcadeLevel(n)` | The game's own arcade flow from level `n`, with `Mode::Arcade` and with nothing else (the one mode takes the one course). Levels are counted as the arcade's level choice counts them: 1 its first item, 2 to 6 the game's other levels, 7 on the mods' levels. The `ArcadeLevels` query lists them with whether each is open. |
| `Rally(id)` | The **whole rally** of the game (`game:N`) or of a mod, run as the championship runs a rally ([below](#a-whole-rally)). |
| `RallyStage { rally, stage }` | One stage of a rally of the game (`game:N`) or of a mod (`modid:name`), a race of its own. |
| `Stage(StageRef)` | One stage by its number and its way, a race of its own ([below](#a-stage-by-its-number)). |
| `Stages(list)` | A rally the game makes for the race from 1 to 6 stages, run whole ([below](#a-rally-made-of-a-list-of-stages)). |
| `Source { program, stages, args }` | The course a mod's course builder makes of 1 to 64 stages, raced alone ([below](#a-course-a-program-builds)). |
| `Series(series)` | 1 to 6 rallies of the program's stages and services, run one after another as the game's championship ([below](#a-series-of-rallies)). |

### A refused start

A `StartRace` the game cannot start as described (an id that is not there, a mode the rally does not list, a
field outside the limits, a stage with no record) is **not misbehaviour**:

- The reason is written to the log (`asked for a race the game cannot start: ...`).
- The program is told in `race.refused` (`RaceRefusedIn { token, reason }`), which it answers with a verb of a
  pick (a notice, a page). A program that gave no function for `race.refused` gets the reason as a notice.
- The program goes on running and keeps its menu entries.
- The one answer not allowed is another `StartRace` (it would be refused without end): the program is stopped
  for it.

The program is still stopped for what only a program that breaks the rules does: a verb outside its rights, a
malformed reply, an id of its own page or entry that is not there.

### A whole rally

Any rally in the `Rallies` query runs whole:

- The game's six (`game:N`) run with their own section of the championship.
- A mod's rally (`modid:name`, one to six stages) runs with a section made of its stages: the welcome, a service
  area after each pair of stages, the end. It has its own stages, the stages a mod adds and its own best-times
  slots, so a mod's play never writes the game's own best times or record holders. There is no welcome picture
  for it, as the Single rally page shows none.
- A rally of drives (a course a program builds) is raced one drive at a time.

`CourseRef::Rally(id)` with `Mode::SingleRally`, one player and the opponents runs the rally the way the game's
championship runs one section:

1. The stages in order.
2. The **service** between them where the championship has one (the championship's own service screen: the
   player repairs the car within its time).
3. After each stage the championship's **results** (the stage times of the player and the rivals, ranked, in the
   player's class and overall), the **overall standings** over the rally so far and the review menu.
4. After the last stage its results and the rally's own final standings (class and overall), where it ends. The
   championship's season pages (the class and the overall championship over all six rallies) are not shown for
   a program's rally.

What goes with it:

- **The field** is the program's: the `opponents` become the drivers of the rally (their cars, a time on each
  stage from the stage's class times and the skill, as the single stage's field), in the player's class. The
  championship's own drivers are the game's again afterwards. The results pages show the field and the player, a
  few rows, not the championship's two hundred. A car of the game's lowest class races in the first class, as
  the championship's overall results are of the classes from the first.
- **Saving:** nothing of the rally is saved as a championship (the review has no save item).
- **Records:** its times are not the game's records. A rally of the game's stages enters nothing; a rally of a
  mod's own stages enters its stage times in the mod's own best times (shown on the best-times page after a
  stage, kept with the mod's records), never in the game's.
- **Leaving** the rally (the review's quit, the Escape of the results) or a stage with no result (retired,
  crashed out, left) ends it.
- **The splits** of each stage rank the player against the field as the championship's do: against the very
  times the stage's results then show (the place on the screen while driving is the place the results give).

The program hears of it with the race events: `race.started` before each stage (`StartedIn.stage` from 1 and
`stages`: an entry fee is paid when `stage` is 1), `stage.finished` after each stage with the player's `position`
among the field on that stage, and `rally.finished` when the rally is over, with `RallyFinishedIn::Rally(RallyResults)`:
`outcome` `Finished` with the player's **final place among the field by the rally's total** (`position`) and the
**total** (`total_ms`), or, for a rally not finished, `Quit`, `Retired` or `CrashedOut` with no place and no total
(`stages_finished` is how many stages were finished, `stages` how many the rally has). `race.finished` is not sent for a whole rally. The `damage` the last event tells is the car's state
after the last stage run, to be handed on as the next start state.

**The service by the program.** A program that gave a function for `rally.service` has the service between the
stages in its own hands: where the championship's service screen would be, the game calls the handler with
`ServiceIn`:

| Field | What it is |
| --- | --- |
| `token` | The rally's token. |
| The stage, `stages` | The stage just run, from 1, and how many the rally has. |
| `seconds_available` | The seconds of repair the game's service allows: the figure its own service area calls the time available. |
| `parts` | The 14 parts, each with its `damage` 0 to 100 and the `seconds` the game's service area would take to repair it (0 for a part that needs nothing). In order: engine, body, exhaust, electrics, turbo, lights, cooling, steering, clutch, suspension, differential, brakes, gearbox, tyres. |
| `setups` | The six setups. |
| `flat_seconds` | Four figures: what changing the gear ratio, the tyre, the ride height and the stiffness takes, whatever the change. |

What the handler answers:

| Answer | What happens |
| --- | --- |
| `OpenPage(n)` | The program's page `n` is shown on the page screen (over the page the rally was started from, which comes back after) and the player works it as any page. `RepairParts(mask)` and `SetSetup` from its `page.event` act on the car at once. The page's last `ClosePage` (or Escape) ends the service, and the rally goes on with the car as it was left. |
| `Nothing` | No service at all. |
| `ShowMessage` | The message is shown and there is no service. |

The account of the work (`rc2k_program::service::Account`, shared with the program so both add up the same):

- Each part repaired counts its seconds once.
- A setup that is not as the service found it counts its item's time (the gear ratio's is the gearbox's, the
  tyre's the tyres'; brake balance and steering are free).
- Going over the time allowed is permitted as in the game's service area: the stage after starts with
  **10 seconds added for each minute begun over** (`rc2k_program::service::penalty_seconds`; the area's own rule),
  which shows in that stage's time and so in the rally's.
- Work past the time allowed **plus 900 seconds** is refused (the program is stopped, as for any verb it may not
  use).
- Anything the work is charged is the program's.

Programs given the event with `Races::All` are told of every service too; what they answer is a notice
(`Nothing`, `ShowMessage`, or an `OpenPage` kept for later as after any race event), never the service's page or
a repair. A program with no `rally.service` function gets the game's own service area.
[Sample: career test](Sample-career-test) is the example.

**Gauges and parts.** A rally's results tell the 51 damage gauges; the service works on 14 parts.
`rc2k_program::service::part_gauges(part)` says which gauges are a part's (engine 7, body 23 to 28, exhaust 8, electrics 29,
turbo 9, lights 30 to 36, cooling 10, steering 37, clutch 11, suspension 38 to 42, differential 12, brakes 43 to 45, gearbox
13 to 22, tyres 46 to 50); `part_damages(gauges)` gives each part's wear as the game's service area shows it (a part's
overall gauge; the body from its wheels' and its body's hits) and `clear_parts(gauges, mask)` repairs parts in a gauge
list. The first seven gauges (failed, brake fade, the dampers' wear, the brakes' and the engine's heat) belong to no part:
the game does not keep them from one race to the next, and a repair leaves them as they are.

`CourseRef::RallyStage { rally, stage }` is the single-stage event: one race, the stage from 1, with or without
opponents; with them, its `position` (in `stage.finished` and `race.finished`) is the player's place among the
field on that stage, and the splits rank against them. It has no service, results of the championship or standings.
The stage is at most the number of stages the stage choice shows of the rally: a rally whose course a program builds
shows one drive, whatever number of stages it lists.

### A series of rallies

`CourseRef::Series(Box<Series>)` runs the game's own championship on rallies the program describes: the same flow
and the same screens as the championship of the rally modes menu, with the program's rallies, stages, services,
points and pictures. Use it for a championship of your own; [Sample mods](Sample-mods) has one to copy,
`championship_sample`.

```rust
use rc2k_program::action::{CourseRef, Leg, Mode, PlayerSpec, Series, SeriesRally, StageRef, StartSpec};

// A rally: a 40 minute service, two of the game's stages, a 15 minute service, one more stage.
let mut forest = SeriesRally::new("text:forest_rally");
forest.picture = Some("programs/forest_welcome.png".into());
forest.logo = Some("programs/forest_logo.png".into());
// The co-driver's words on the rally's welcome: a WAVE sound of the mod, mono, 16 bits.
forest.speech = Some("programs/forest_speech.wav".into());
forest.legs = vec![
    Leg::Service { minutes: 40 },
    Leg::Stage(StageRef::new(41, false)),
    Leg::Stage(StageRef::new(42, false)),
    Leg::Service { minutes: 15 },
    Leg::Stage(StageRef::new(43, true)),
];
let mut series = Series::new(vec![forest]);
series.welcome = Some("programs/welcome.png".into());
series.welcome_speech = Some("programs/welcome_speech.wav".into());
// The game's own points (20 for the winner down to 1) and every class of drivers are the defaults.
let mut race = StartSpec::new(Mode::SingleRally, CourseRef::Series(Box::new(series)), PlayerSpec::new("game:11"));
race.token = 7;
```

| Field | What it is |
| --- | --- |
| `rallies` | 1 to 6 `SeriesRally`, in the order they are run (the championship tables have six columns). |
| `SeriesRally::name` | the rally's name on the game's screens (stage details, stage pages, results): a `text:` key or the words, 1 to 64 characters. |
| `SeriesRally::picture` | its welcome picture, shown before its first stage as the game shows a rally's sponsor picture: a PNG of the mod's `programs/` folder, 800 by 600 (another size is stretched). None: no welcome for that rally. |
| `SeriesRally::speech` | the speech played on its welcome screen, as the game's co-driver names its own rallies there: a WAVE sound of the mod's `programs/` folder, PCM, mono, 16 bits, 8000 to 48000 samples a second (the game's own are 22050), at most 8 MiB (`MAX_SPEECH_FILE_BYTES`). It needs `picture` (no picture, no screen to play it on: refused). It may be given in several languages: `lang/pt/programs/forest_speech.wav` is the Portuguese of `programs/forest_speech.wav`, played to a player whose game is in Portuguese ([Speeches in several languages](Mod-texts#speeches-in-several-languages)). None: a silent welcome. |
| `SeriesRally::logo` | its head over its column of the championship tables, drawn 48 by 96 pixels where the game's rally logos stand. None: no head. |
| `SeriesRally::finish_scene` | which of the game's finish scenes (the car driven up a rally's finish ramp) ends the rally when the player wins it, and the series after its last rally when the player leads: `Some(n)` the game's rally `game:n`'s, n 0 to 5; none: the one of the game's rally at the same place (the series' first rally ends at `game:0`'s). The scenes are the game's, with its rallies' banners. |
| `SeriesRally::legs` | `Leg::Stage(StageRef)` and `Leg::Service { minutes }` in order: 1 to 6 stages, a service only before a stage (not two in a row, not after the last stage), 1 to 99 minutes each; 12 legs at most. |
| `points` | the points by place, the winner's first, at most 32 places of at most 99 points; a place past the list scores 0. The same table scores each class and the overall table. `Series::new` sets the game's (20 down to 1, `GAME_POINTS`). |
| `classes` | the classes of the game's drivers that race, 0 to 3 as `CarRecord::class` names them (`class0` A8, `class1` A7, `class2` A6, `class3` A5), each once. `Series::new` sets all four. Each player's car must be of one of them. |
| `welcome` | the series' welcome picture, shown before its first rally as the game shows its championship's. None: no welcome. |
| `welcome_speech` | the speech played on the series' welcome, as `SeriesRally::speech` (it needs `welcome`). None: a silent welcome. |
| `best_scores` | `SeriesScores { key, title }`: the table of the mod's own best scores the players' points go into at the series' end ([below](#series-best-scores)). None: the series keeps no best scores. |
| `split_screen` | `true`: the players (two to four) race together on one split screen, each stage one race of every player's car ([below](#series-split-screen)); one player is refused. `false` (`Series::new`): the players take turns. |
| `resume` | a state `series.progress` gave for this series, to go on from there; none: from the start. |

What the player sees, in order, all of it the game's own screens:

1. The series' welcome picture with its speech (the game's recorded voices name its own championship, so a series
   without a speech of its own is silent).
2. For each rally: its welcome picture with its speech; its stage details (its stages and service areas with the times of day);
   before each stage the next stage's page and, where the rally has one, the service area with the time the leg
   gives it; the stage; the class and overall results of the stage and, from the second stage, of the rally so
   far; the best times; the review menu (replays, options, the leaderboards).
3. After each rally: the class and overall championship tables (the series' points, the rallies' logos), the finish
   ramp when the player won the rally, and the review menu, whose "continue championship" goes on with the next.
4. After the last rally: the finish ramp when the player leads the series, and the end review.

**Players.** A series has one to four players, one `PlayerSpec` each in `StartSpec::players` (the first player
first), as the game's own championship has: with more than one, the players drive each stage in turn, each alone on
the screen, in their order, as the championship's "two / three / four players" items run it. Each player has a row in
the results, the standings and the tables, and is scored and repaired as the game's championship does it; the names
are the game's player names. To let the player choose, show the game's players screen (`GameScreen::Players`, see
[Showing the game's screens](Program-pages#showing-the-games-screens)) and then a car choice for each player (`CarPicker::player`
names the player in the screen's title). With `PlayersScreen::split_screen` set, the players screen also offers the
game's split screen items (two, three and four players together) within `fewest` to `most`; one of them closes the
screen with `ScreenAnswer::SplitScreen(n)` in place of `Count(n)`:

```rust
// The players screen closed with a number: the first player's car choice.
fn screen_closed(closed: ScreenClosedIn) -> Result<Action, Failure> {
    let (players, split) = match closed.answer {
        ScreenAnswer::Count(players) => (players, false),
        ScreenAnswer::SplitScreen(players) => (players, true),
        _ => return Ok(Action::Nothing),
    };
    remember_players(players, split); // a static of the program: the instance lives for the session
    let mut picker = CarPicker::new(CAR_TOKEN, a5_offers()?);
    picker.player = 1;
    Ok(Action::PickCar(Box::new(picker)))
}

// Each car chosen: the next player's choice, or, after the last, the series with every car.
fn car_picked(picked: CarPickedIn) -> Result<Action, Failure> {
    let Some(car) = picked.car else { return Ok(Action::Nothing) };
    let cars = add_car(car); // the cars so far, the first player's first
    if cars.len() < players() {
        let mut picker = CarPicker::new(CAR_TOKEN, a5_offers()?);
        picker.player = cars.len() as u8 + 1;
        return Ok(Action::PickCar(Box::new(picker)));
    }
    let mut series = my_series()?;
    series.split_screen = split(); // as the players screen was closed
    let mut race = StartSpec::new(Mode::SingleRally, CourseRef::Series(Box::new(series)), PlayerSpec::new(&cars[0]));
    race.players = cars.iter().map(PlayerSpec::new).collect();
    Ok(Action::StartRace(Box::new(race)))
}
```

<a id="series-split-screen"></a>**On one split screen.** With `Series::split_screen` the series runs as the game's
championship of two players on a split screen does, for two, three or four players: each stage is one race with every
player's car on the road at once, the screen split as the single rally's split screens are (two halves, or four parts
with three or four players), each player with the controls set for that player. Each player's time goes into the
stage's results, the rally's and the tables exactly as when they take turns, the pages between stages show every
player, the program's race events are told every player's car, and the services repair each car. A player out of the
rally has no result in its stages. The replay of a split screen stage keeps every car, as the game's own.

The field is the game's championship drivers of `classes` (names, nationalities, cars, and the times the game gives
them), so `StartSpec::opponents` must be `None`. Each player races in the class of the car; its car is repaired at the
start of each rally and its damage stays from stage to stage within one; the service is always the game's own
(`rally.service` is not raised in a series). A series keeps no records: `records_key` must be empty, the stages' record
holders are made up for each rally, and the game's best scores are not shown at the end (the series' own are, when it
keeps them: [Series best scores](#series-best-scores)).

**Saving and going on.** Where the game's championship saves (the review before a service, the end of each rally, and
when the player picks "save rally" in a review), the program that started the series gets `series.progress` with
`SeriesProgressIn`: where the series stands (`rally` from 1, `rallies`, `stages_done`, which counts stages, not the
players' races), `players` (for each player, the first player first, a `SeriesPlayer`: `name`, `car`,
`overall_place`, `class_place`, `overall_points` and `class_points` so far, the places 0 before the first rally's
points; `nation`, the player's nationality; `rally_class_place` and `rally_overall_place`, the places over the rally
under way or just ended, 0 before its first results), `state`, the game's own record of the series (at most 16 KiB,
one store value), and `kept`, the player's local date and time it was made (a `Stamp`). Keep `state` as it is,
and give it back in `Series::resume` with the same series and as many players to go on from that point: the game puts
it back as its load screen puts back a saved game (a state kept with another number of players is refused).
`split_screen` says whether the players raced on one split screen: give the series back with the same
`Series::split_screen` (a state kept the other way is refused). List the
kept states on the load screen ([The load screen's Mods pages](Program-interface#the-load-screens-mods-pages)) so the player finds
them where the game's own saved championships are.

```rust
fn series_progress(progress: SeriesProgressIn) -> Result<Action, Failure> {
    // One kept state for this player; the series' rallies come from the mod's own file again.
    guest::store_put("state.0", &progress.state)?;
    Ok(Action::Nothing)
}
```

**The end.** `rally.finished` comes with `RallyFinishedIn::Rally` at the end of each rally (`position`: the first
player's place among every driver of the series' classes over the rally; with several players the others' are in the
`series.progress` of the rally's end), and with `RallyFinishedIn::Championship` when the series is over: `token`,
`outcome` (`Finished` when every rally was run, `Quit` when the players left from a review) and each player's
`StandingRow` of the final standings, in the standings' order (class place, each rally's class and overall points
and their totals).

#### Series best scores

A series with `best_scores` keeps best scores as the game's championship does, in the mod's own file
`var/mods/<mod id>/best_scores.toml` (the game's own best scores are never touched): when the series ends (after the
last rally's finish, before the end review) each player's stage points over the series go into the group of the
player's class, and the overall points into the overall group when the series races more than one class, as the
game enters its own; a group keeps ten rows, best first, and a score enters a full group when it is at least the
tenth's, above the rows of the same score. The marks of the last series' entries are cleared first. Then, as the game
shows its championship's new best scores, the game's class best scores screen shows the group of each class a player
got into (in the classes' order), the new rows in the highlight colour, under the game's heading of the class with the
table's title as a second line; then, when a player got into the overall group, the overall best scores screen shows
it the same way. A yes to leaving on a class page ends the series there, as on the game's. `key` names the
table among the mod's (1 to 64 bytes of `a-z 0-9 _ . : / -`, as a records key; two series of one key share it), and
`title` (a `text:` key or the words, 1 to 64 characters) is kept in the player's language at the series' end.

The info menu's Best scores screen shows, after the game's pages and the mods' rallies', a page for each group of a
table that has rows, for every mod in force (in the Mods page's order): captioned with the table's title and the
game's name of the group's page ("Sample championship: best scores A5"). A row's car is drawn as the car of its id
while a car of that id is in force, else as the game's car model the row keeps.

```rust
series.best_scores = Some(SeriesScores::new("cup", "text:cup_title"));
```

The file (made when the first series ends; a file the game cannot read is left as it is, and the series' scores are
not entered, the reason in `rc2k.log`):

<!-- example: series_scores -->
```toml
format = 1

[[table]]
key = "cup"
title = "Forest cup"
rows = [
    # group: 0 to 3 the classes A8 to A5, 4 the overall; name: the game's letters; car: the car's id; model: the
    # game's car (0 to 33) drawn for it when no car of that id is in force; new: entered by the last series.
    { group = 3, name = "Diatosta", score = 54, nation = 21, car = "game:11", model = 11, new = true },
    { group = 4, name = "Diatosta", score = 49, nation = 21, car = "game:11", model = 11, new = true },
]
```

Refused (`race.refused`, the reason in words): a mode other than the single rally, opponents,
a records key, a stage that is not there, a car of a class the series does not race, a picture the mod has not or
that is not a PNG of a size the menus take, a speech the mod has not or that is not a WAVE the game plays (PCM, mono,
16 bits, 8000 to 48000 samples a second, with samples), and a `resume` that is not a state the game made. A series
outside the limits above (a speech that is not a `.wav` path of `programs/`, or a speech with no picture), no player
or more than four stops the program when the answer is taken.

### A stage by its number

`CourseRef::Stage(StageRef::new(place, backwards))` starts the same single-stage event without naming a rally: the
stage's number is `StageRecord::place` of the `Stages` query (the game's own stages are 21 to 76, a mod's 1000 and
up), and `backwards` says which way it is driven. In `Mode::SingleRally` and `Mode::TimeTrial`.

The game finds the stage in the rallies of its stage choice, the game's own first and then the mods' in their order,
and starts it in the first rally that lists it. A stage of the game is therefore always found in the game's own rally,
whatever rallies the mods add. Every stage of a rally can be driven both ways, as the stage choice's two sets show
them: the first set drives each stage the way its rally lists it (`RallyRecord::stages`; forwards for the game's own),
the second set the other way. The race is that rally's stage in that set, and its times belong to that rally's
records in that set; `records_key` is empty or that rally's key.

| Asked for | Started as |
| --- | --- |
| `StageRef::new(41, false)` | stage 1 of `game:0`, first set |
| `StageRef::new(41, true)` | stage 1 of `game:0`, second set (backwards) |
| a mod's stage 1000 that its rally `pack:tour` lists backwards, asked backwards | that stage of `pack:tour`, first set |
| the same stage, asked forwards | that stage of `pack:tour`, second set |

A stage that is in no rally of the stage choice (a mod's stage that no rally lists, or one that is only a part of a
course a program builds) is raced all the same: the game makes a rally of that one stage for the race
([below](#a-rally-made-of-a-list-of-stages)) and races the stage alone in it, the way asked. Such a race has no
records: its time is told to the program and entered nowhere, and `records_key` must be empty.

Refused: a number no stage has ("the stage 7 is not there").

### A rally made of a list of stages

`CourseRef::Stages(list)` names no rally: the program lists 1 to 6 stages (`MAX_STAGE_LIST`), each a
`StageRef::new(place, backwards)`, and the game makes a rally of them in memory, for this race alone. Stages of the
game and of mods may be mixed, and the same stage may come more than once (there and back, say).

```rust
// The game's stage 41 there and back, then its stage 62.
let course = CourseRef::Stages(vec![
    StageRef::new(41, false),
    StageRef::new(41, true),
    StageRef::new(62, false),
]);
let mut race = StartSpec::new(Mode::SingleRally, course, PlayerSpec::new("game:4"));
race.opponents = Some(Opponents::new(vec!["game:3".into(), "game:7".into()], 60));
```

The game runs it as [a whole rally](#a-whole-rally), under the same rules (`Mode::SingleRally`, one player, the
opponents; the `Modes` query's `allows_stage_lists` says which mode takes a list). There is a service before the first
stage and after every second stage, the field is ranked after each stage and over the rally, and the program is told
`race.started` and `stage.finished` for each stage, `rally.service` for each service and `rally.finished` at the end.
A list of one stage is a rally of one stage, with its service and its ranking; for one stage as a plain race use
`CourseRef::Stage`.

What a made rally is and is not:

| | |
| --- | --- |
| Where it is | In memory, from the pick to the end of the race. It is in no menu of the game, no file and no query. |
| Its name | On the game's screens, the name of the program's mod. |
| Records | None. `records_key` must be empty. The stage pages show made-up record holders and times, as for a rally nobody has driven, made anew each race. No time is entered anywhere: the program has the times in `RaceResults` and `RallyResults` and keeps what it wants in its own store. |
| Saved games | None: as in every whole rally a program starts, the game offers no saving inside it. |
| Replays | Each stage's replay is a replay of that stage (its number and its way; a mod's stage by its id). It is saved and played as any other, from the review menu after a stage or by the program (`SaveSlot`, `PlayReplay`), with or without the program. It does not keep the rally, and the replay viewer shows no rally's name (for this replay or any other); a saved replay has the name the player gave it. |

Refused: a number no stage has ("the stage 1001 (the list's stage 2) is not there"), a mode other than the single
rally ("a whole rally is run in the rally mode only"), no opponents, two players or more, and a records key that is
not empty. A list of no stage or of more than 6 stops the program when the answer is taken ("lists 7 stages, not 1 to
6").

### A course a program builds

`CourseRef::Source { program, stages, args }` asks a **course builder** ([Course builders](Program-course-builders))
for the course: the race is driven on what the builder makes of the stages, as the race of a mod's rally with a
`[course]` is. The builder may be the program's own mod's (`program = "course_builder"`) or any other mod's that is
switched on (`"<mod>:course_builder"`). The stages are 1 to 64 `StageRef`s, in the order the builder is given them;
the arguments 0 to 16 named whole numbers, which the builder reads as it reads a rally file's `[course.args]`.

```rust
// The course the builder of the sample mod rebuild_test makes of the game's stage 34 (it builds its
// course of the first stage it is given and leaves the others), raced as a time trial.
let course = CourseRef::Source {
    program: "rebuild_test:course_builder".into(),
    stages: vec![StageRef::new(34, false), StageRef::new(71, false)],
    args: vec![],
};
let race = StartSpec::new(Mode::TimeTrial, course, PlayerSpec::new("game:4"));
```

The game makes a rally for the race ([the made rally above](#a-rally-made-of-a-list-of-stages): in memory, the program's
mod's name, no records, no saved game) whose one stage is the course, and races that stage alone, as `CourseRef::Stage`
races a stage: in `SingleRally` or `TimeTrial`, with the mode's players, with or without opponents; `race.started`,
then `stage.finished` and `race.finished`.

| | |
| --- | --- |
| When it is built | When the game takes the answer, before the race starts: the player sees that the course is being built (Escape stops it), or the kept build of the same builder, stages and numbers is read at once ([The kept build](Program-course-builders#the-kept-build)). The race then starts on the course (as every race a program starts, without the game's stage page) and reads the kept build. |
| What the builder gets | The stages with their ways, the numbers by name, no document of hand work (`BuildIn::document` is `None`). |
| Rules of play | The standard ones of a built course: the car wears over the whole course as over one stage, its tyres are not changed from stage to stage. |
| Replays | As any race on a built course: the replay keeps the builder's mod and module hash, the numbers, the stages and the hash of the course built (`PROG`, [Replays](Program-course-builders#replays)). A replay plays with the mods it was made with, so it plays wherever the builder's mod is installed, whether or not the program that started the race is on; it is refused with the reason if the builder or the course is not the same. |

Refused (`race.refused`, the reason in words): a `program` that names no course builder ("the course program
"roads:interface": only a course builder builds a course"), a builder whose mod is not switched on or has none ("the
course builder of the mod roads: the mod roads is not switched on"), a number no stage has, a records key
that is not empty, and a builder that fails or is stopped ("The course of Race probe could not be built: ..." with the
builder's reason). A `program` over 80 bytes, no stage or more than 64, more than 16 numbers, a number's name that
is not 1 to 64 lower-case letters, digits and `_` or is given twice, and `Mode::Arcade` stop the program when the
answer is taken.

### Conditions: a look and a rain or snow

`StartSpec::environment` runs the race in another **look** than its stage's own, and in rain or snow of its own. A look
is what a stage's settings hold of how it looks: the light and its colours, the fog, the sun and its glare, the lamps
and whether the cars drive with their lights on, the sky's turn and height, and the rain or snow (the fields of
[What a look file changes](Course-sections#what-a-look-file-changes)). The game has no list of weathers or hours:
night, dusk, rain and snow are the look of some stage, or a look file.

- `Look::OfStage(place)`: the look of the stage numbered `place` (`StageRecord::place`: the game's 21 to 76, a
  mod's 1000 and up), its settings as a race of that stage reads them.
- `Look::File(path)`: a look file of the mod's own `programs/` folder (`programs/dusk.look`), in the form of a look
  file of [Course sections](Course-sections): a copy of a stage's `localdat` (8300 bytes) with the look's fields
  changed. Only the look's fields are read from it.
- `Fall::new(FallKind::Rain | FallKind::Snow, amount)`: rain or snow, `amount` 0 (none: a dry race whatever the look
  holds) to 255 (the heaviest the game tells apart), the same all along the stage, in place of the look's own. A
  stage's own rain varies along the road between its least and most; the game's wet stages run from about 5 to the
  heaviest.

The game reads the look when it takes the answer (a stage that is not there, or a file the mod does not have or that
is not 8300 bytes, refuses the race with `race.refused`), and lays it over the course's look from the start line to
the finish: on a course with [sections](Course-sections) every section takes it, with the fall after it, and the
sections still time the course. The road, the scenery and the sky's picture stay the stage's own. Nothing of a look
changes how a car drives: the rain or snow is drawn (the drops or flakes, the windscreen) and heard, and the road
grips the same in any of them, as in the game's own wet stages.

A race in conditions of its own is never a race the menus start: its times go to the program alone, never to the
game's records. Its replay keeps them (the [`PLAY` section](Replay-files#the-play-section)) and plays in them; a replay
whose look file has changed since is refused. In a whole rally (`CourseRef::Rally`) every stage is run in them.

```rust
// The game's stage 41 in the look of its stage 65 (dusk, the cars' lights on), in heavy rain.
let mut race = StartSpec::new(Mode::SingleRally, CourseRef::Stage(StageRef::new(41, false)), PlayerSpec::new("game:4"));
race.environment.look = Some(Look::OfStage(65));
race.environment.fall = Some(Fall::new(FallKind::Rain, 220));
```

The sample `tools/programs/race_probe` starts this race from its entry "Probe dusk rain".

### Set-up and gearbox

`PlayerSpec::setup` gives a car set-up values, each as `(place, value)`. The places and the most of each are those of
a service (`rc2k_program::service::SETUPS`, `SETUP_MOST`):

| Place | Value | Range | What an event sets by itself |
| --- | --- | --- | --- |
| 0 | gear ratio | 0 to 4 | 2 |
| 1 | tyre | 0 slicks, 1 intermediate, 2 wets, 3 dry gravel, 4 wet gravel, 5 snow | 3 |
| 2 | ride height | 0 to 100 | 70 |
| 3 | suspension stiffness | 0 to 100 | 30 |
| 4 | brake balance | 0 to 100 | 50 |
| 5 | steering sensitivity | 0 to 100 | the sensitivity of the player's controller |

The game sets the car up as the event does, then writes the values given; a value not given stays as the event has
it. A single rally and a whole rally begin with the standard set-up of the last column. A time trial does not set
the car up: it leaves the set-up the player's car last had, which the player changes in its service area (the service
area is not shown for a race a program starts). In a
whole rally the values are in force before the first service, so `ServiceIn::setups` shows them, and `SetSetup`
changes them from there. The arcade sets its cars up itself: a set-up there is refused.

`PlayerSpec::gearbox` is the car choice screen's gearbox for that player: `Gearbox::Manual`, `SemiAutomatic` or
`Automatic`; `None` leaves the one the player chose. It works in every mode, the arcade included. A gearbox given is
the player's choice from then on, as if set on the car choice screen.

What this means for the records: a gearbox is a choice the game's menus offer, so it leaves the race one of the
game's own. A set-up is the menus' in a time trial alone (its service area): a time trial with a set-up still enters
the game's best times, while a single rally with one does not (the menus always give its cars the standard set-up),
and its times are told to the program alone.

### The car choice

`PickCar(CarPicker)` opens the game's own car choice screen (the one of the single rally and the championship: the cars
turning in the carousel, the car's name, the figures on the way to the specification) as a picker for the program.
The program names, in the order it wants them shown:

| Field | What |
| --- | --- |
| `token` | A number the program makes up: it comes back in `car.picked`. |
| `title` | A line shown under the screen's own title, right-aligned (empty: none). Up to 40 characters. |
| `start` | The id of the car the carousel starts on (empty: the first). |
| `offers` | 1 to 64 `CarOffer { car, note, choosable, reason }`, each car once, by the ids every query uses (`game:4`, `mymod:racer`); a mod's cars are as good as the game's. |
| `player` | The player who chooses, 1 to 4 (`CarPicker::new` sets 1): the screen's own title names that player ("player two chooses car"), as for each player of the game's own races of several. A program asks each player of a series in turn. |

For each car, `note` (up to 18 characters) is written under the cars, over the car's name, in the game's caption font: a
price, a status, any words. A car with `choosable: false` is shown with its `reason` (up to 48 characters, or the game's own
"This car cannot be chosen." when it is empty) in the grey font in place of the note, and Enter on it tells the reason and
stays on the screen. Every text may be a `text:<key>` of the mod's texts, in the player's language like any text of a
page. The keys, the pad and the mouse are the screen's own (left and right turn the carousel, Enter chooses, Escape
leaves); the gearing button is the screen's too and changes nothing for the program.

The screen's outcome is the event `car.picked` with `CarPickedIn { token, car }`: the chosen car's id, or `None` when the player
left with Escape. The program answers with any verb (a purchase is a `Nothing` after it has changed its store; an
`OpenPage`, a `ShowMessage`, another `PickCar` are as good). The normal car choice of a single rally, a championship or a
network game is not changed: a screen with no picker open draws no note and Enter takes the car.

```rust
// In a page.event handler: the picker button was pressed.
// A car the player may take, with its price beside it.
let mut cheap = CarOffer::new("game:3");
cheap.note = "9000".into();
// A car the player may not take, with the reason shown in place of the note.
let mut dear = CarOffer::new("game:7");
dear.note = "23000".into();
dear.choosable = false;
dear.reason = "text:dealer_no_money".into();

let mut picker = CarPicker::new(PICKER_TOKEN, vec![cheap, dear]);
picker.title = "text:dealer_title".into();
Action::PickCar(Box::new(picker))
```

and the function given to `handlers.car_picked(car_chosen)` is told the outcome:

```rust
/// The handler of `car.picked`: the picker's token and the car chosen (None for Escape).
fn car_chosen(given: CarPickedIn) -> Result<Action, Failure> {
    if given.token == PICKER_TOKEN && let Some(id) = given.car {
        /* use the car */
    }
    Ok(Action::Nothing)
}
```

[Sample: career test](Sample-career-test) uses it: its "Car dealer" button opens the screen with a note beside each car and
the cars the player may not take refused with a reason.

### Start state, modifiers and opponents

**Start state.** `StartState { damage, tyre_wear }`: `damage` is empty or the 51 gauges in the order of
`rc2k_core::race::snapshot::GAUGES` (the same order the HUD's damage input and the results use), each 0 to 100;
`tyre_wear` is the four tyres' wear (0 to 100), with the overall tyre gauge the mean of them. The two may both name a
tyre, but not differently. A gauge the game does not keep from one race to the next (the heats, the brake fade, the
dampers' wear, the failure flag, the neutral gear) has nothing to set and starts as the race starts it; the results'
damage list can therefore be handed straight back as the next start state. The gauges are the player's record's,
set after the game's own repair, so a start state is what the car begins with whatever the service area did.

**Modifiers.** Each of `power` (the engine's torque), `grip` (driving and sideways grip) and `brakes` (the brakes'
force and the handbrake's) is a multiplier in thousandths, 0 to 65535 (nothing to about 65 times the car's figure), applied to the car's figures every physics
step of that player's car. The game's cars have no mass to change: what a lighter car would do is what more `power` and
stronger `brakes` do.

`durability` is how well that player's car stands wear and hits, 1 to 65535 (0 is refused). A car's state is its
gauges (engine, gearbox, suspension, each tyre's wear and the rest, each 0 whole to 100 gone); driving raises them a
little every physics step and a knock raises some at once. With a durability of `d`, every such rise counts
`1000 / d` times what it would for the car as it is:

| `durability` | A rise of 6 in a gauge becomes | The car |
| --- | --- | --- |
| 2000 | 3 | lasts twice as long |
| 1000 | 6 | as it is |
| 500 | 12 | lasts half as long |
| 1 | the whole gauge (a gauge is held at 100 as always) | loses what the first knock touches |

It changes how fast the gauges rise, not what a gauge at a given height does to the car, and not the gauges of a
start state. It is one car's: a race that is harder or kinder to everyone gives every player the same figure. On a
course a program builds from several stages, where the game already shares the wear out over the stages
([Course builders](Program-course-builders)), the two count together (a third of the wear, at a durability of 500,
is two thirds).

```rust
let mut player = PlayerSpec::new("game:4");
player.modifiers.durability = 500; // wear and hits count twice
```

A race with any modifier away from 1000 is out of the game's records (its times are the program's, in the results).
The modifiers are kept in the race's replay (the [`PLAY` section](Replay-files#the-play-section); a file that has
one has the modded version number, so a program that does not know it refuses it) and a replay plays with them
whether or not the program is there.

### What the modifiers do from low to high

Every figure from 0 to 65535 keeps the game sound: the car's forces, wheel speeds and engine speed stay finite numbers
(no overflow, no crash), a race can be finished (the ones with next to no power are only left unfinished by a car that
cannot start), and a replay of the race plays back as it was driven. How the car drives is the program's to choose,
and at the ends it is wild. What follows was measured on Langton (tarmac), Wales 1 (gravel) and Dyfi (snow) with a slow
car (Skoda Felicia) and a fast one (Subaru Impreza), each modifier alone and together, by the game's computer driver and
by a straight launch with the keys (full throttle, then a turn, then the brake); the figures are what those two cars
did and other cars differ in degree. Speeds are metres a second, three seconds after the launch unless said.

| Modifier | Figure (thousandths) | What the car does |
| --- | --- | --- |
| `power` | 0 and 100 | The car cannot start: the engine never gets the revs the automatic gearbox waits for, so it stays in neutral and rolls at under 1 m/s on tarmac and snow (2 to 3 m/s on gravel). Nothing breaks, and a race is never finished. |
| `power` | 500 | A slow car: 7.7 on Langton (17.3 for the car as it is), 12.7 against 23.6 after five seconds. |
| `power` | 1000 to 2000 | The car as it is, then 20 per cent quicker off the line (20.6 on Langton). |
| `power` | 5000 to 65535 | Quicker off the line only up to what the tyres hold: the Felicia reaches 21 to 23 (17 at 1000) and no more at any higher figure, the driven wheels spinning at 3 to 6 times the ground speed in every gear on all surfaces. The Impreza, which drives four wheels, keeps gaining: 25 at 1000, 41 at 10000, 49 at 65535. Cars at these figures leave the ground over crests (all four wheels off in a fifth to a third of the samples against almost none) and the engine sits at its rev limit. |
| `grip` | 0 to 100 | The car hardly turns (under 0.25 radians a second of turn with the steering held, on tarmac, gravel and snow) and goes straight on at every corner, its top speed on Langton 27 to 32 against 42 for the car as it is. |
| `grip` | 500 | A car on loose ground: it turns (0.66 radians a second on Langton against 0.78) and drives. |
| `grip` | 1000 to 65535 | On gravel the same steering turns tighter as the grip rises (0.6 radians a second at 1000, 1.3 at 10000, 1.9 at 65535). The straight is not changed (top speed 42 on Langton at every figure). On tarmac the turn measured from 2000 up was smaller and uneven (0.05 to 0.3 radians a second against 0.78 at 1000; the cause was not looked into). |
| `brakes` | 0 and 100 | Almost no braking: with the brake held the car slows by 2.3 to 2.4 metres a second every second on snow, against 7.3 for the car as it is. |
| `brakes` | 500 to 65535 | Slows by 7 to 9 metres a second every second on snow at every figure from 500 to 10000, as the car as it is does (7.3): the tyres' grip is the limit, so more brake force does not stop the car sooner. |

Two things follow for a program that offers upgrades: `power` below about a half (500) is a car that cannot start on
many surfaces, and a program that wants a car to feel faster in a corner raises `grip`, not `power` (for a two-wheel-drive
car, power over 2000 only spins the wheels).

**Opponents.** `Opponents { cars, skill }`: the rivals the player's time is ranked against at every split (the
single rally's and the time trial's own place-among-rivals display), 1 to 7, each driving one of the game's 34 cars.
The first rival's finish time lies from the stage's slowest class time (skill 0) to its fastest (skill 100), the
next ones a twelfth of it further each; the table's other rows are given a day's time, so no player ranks behind them.
The table is kept in the replay.

**Records.** A race with a modifier, a start state or opponents is not the game's race of its rally: its time is not
entered in the stage's best times, does not qualify for them and shows no best-times page (lines say so in the log). The program has the time in the results.

## Race events

`race.started` is called as a race is about to load, with `StartedIn { token, stage, stages }` (`rc2k_program::results`): the token
the program gave `StartRace`, 0 for a race the player started in the menus; `stage` and `stages` are 0 for a race that is not a stage of a whole rally and the stage's number from 1 and the rally's stages for one that is. **A program is told only of the races it
started** (the game remembers which mod's program asked for the race): a race of the menus, of a championship, of another mod's program
or a replay is not told to it, so it cannot be fed another mod's results by a token that happens to be the same. A
program that wants every race gives its race events `Races::All` (the other value is `Races::Own`);
it then checks the `token` (0 for the menus' races) to tell the races apart. A program is given the events of all races
or of its own races, not both.
`stage.finished` follows every race (told to the programs above) when it is over, `race.finished` too for a race that is the whole event (a
single stage, a time trial, an arcade level), `rally.finished` when a whole rally of a program's is over or the game's own championship's finish is run. `stage.finished` and `race.finished` take
`ResultsIn { results }`:

| Field | Meaning |
| --- | --- |
| `outcome` | the first car's: `Finished` (crossed the line), `Quit` (the player left), `Retired` (no result: the car stood still too long, or any other end that gave it no time, such as a car still racing when the race was over), `CrashedOut` (no result, a drive train gauge at its top) |
| `token` | the race's token |
| `stage`, `stages` | for a stage of a whole rally the stage's number from 1 and the rally's stages; 0 and 0 for any other race |
| per car: `position` | the place among the cars that finished by time, 1 first, **and among the rivals of the program's field** (a rival with a time below the car's is ahead; a level time is not); 0 for a car that did not finish |
| `total_ms`, `splits` | the time and the times at the splits passed, in milliseconds; 0 for a car that did not finish |
| `retirement` | 0, 1 (stood still) or 2 (broken) |
| `damage`, `tyre_wear` | the 51 gauges (whole numbers) and the four tyres, as the race left them |
| `counts` | `false` for a race that [does not count](#races-that-do-not-count) |

`rally.finished` takes a `RallyFinishedIn`, one of two things. `Rally(RallyResults)`, for a whole rally a program started: `token`, `outcome`, `stages_finished`, `stages`, `position` and `total_ms` (both 0 unless every stage was finished), and the `retirement`, `damage` and `tyre_wear` the last stage driven left, and whether the rally [counts](#races-that-do-not-count) (`counts`). `Championship(ChampionshipResults)`: the end of the game's own championship (token 0, told only to a program that asked for all races) or of a series the program started: `token`, `outcome` and `players`, the row of each player in the final standings (`StandingRow`: the place in its class and the points), as topic `Standings` answers them.

### Races that do not count

A race does not count for a player's car when the computer drove it, or a debug tool moved it, froze it or held the race
back. The game keeps no time, record or arcade score of such a race. A program is told by `counts` (`rc2k_program` 0.1.1):

| Where | `counts` is `false` when | The other fields |
| --- | --- | --- |
| `CarResult`, one for each player's car | that car's race does not count | what the car did: its place, time and splits |
| `RallyResults`, a whole rally or one rally of a series | a stage the first player drove in it does not count, also one driven before the series was kept and gone on with | `outcome` as ever; `total_ms` has ten hours in the place of each such stage and `position` is the place by that total, so use neither |
| `ChampionshipResults`, the end of a series or of the game's championship | there is no such field: a stage that does not count has no time, so its rally ranks the player behind every driver with a time and the standings have the points of that place alone | `RallyResults` tells it at the end of each rally of a series |

A program that pays, ranks or keeps a best time checks it first:

```rust
let car = &input.results.cars[0];
if !car.counts {
    return Ok(Action::Nothing);
}
```

- A program built with 0.1.0 still reads every result; it is not told.
- A program built with 0.1.1 in an older game reads `true`.

### Who is told, and the answer

The cars told are the local players' (the first car is the one `outcome` is for, never the computer's rivals), at most 16 times at splits for each, and cars with equal times share a place. `race.finished` goes by the race's kind: every race that is not a championship's stage is the whole event. A replay and a network race send no event.

The answer may be `Nothing`, `ShowMessage` or `OpenPage` (any other verb is refused: "asks for StartRace, which race.finished may not").
An `OpenPage` is not shown over the race: it is kept, and shown when the player is back on that mod's pages, that is, when
the race was started from one of its pages (`StartRace` from `page.event`). A page asked for in a race the program's pages
did not start is not shown, and a new race forgets one still waiting. Events are not
input to a race or a replay: what a program says here cannot change a race, and a replay never calls one. A program
that returns something the checks refuse is stopped as for any event.

`tools/programs/race_probe` is a small program with six entries on the mods page: one starts a race with a start
state, modifiers and two rivals, one a stage by its number with a set-up and a gearbox, one a stage in a car a
quarter as durable as it is, one a rally made of a list of three stages, one a stage in another stage's look and in
rain, one a course the builder of the sample mod `rebuild_test` makes; each shows the results message.
[Sample: career test](Sample-career-test) uses all of it, with the
store, with pages of its own opened from an entry in the rally modes menu.
