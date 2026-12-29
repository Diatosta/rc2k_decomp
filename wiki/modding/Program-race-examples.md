# Program examples: starting races and handling what comes after

Small pieces of an [interface program](Program-interface), each for one thing: how a program starts a race in each
mode, and what it does with the pages after one (the results, a retired car, the records). They are excerpts, not
whole crates: the crate, its manifest and its `init` are as in [Example 1](Program-interface#example-1-a-speed-readout)
and [Example 2](Program-interface#example-2-a-menu-entry), and the names below (`Action`, `StartSpec`, `Mode`,
`CourseRef`) are those of `rc2k_program`.

## Asking the game what it has

A race is started by the id of a rally the game lists, so a program asks first. The rallies of the game and of the mods
come in one list, with the modes each can be raced in:

```rust
/// The most bytes this program takes as the answer to one query.
const ROOM: usize = 1 << 18;

/// The rallies a race of `mode` can use.
fn rallies(mode: Mode) -> Result<Vec<RallyRecord>, Failure> {
    // `RallyRecord` is the record of `Topic::Rallies`; no argument asks for every rally.
    let mut all = query::<RallyRecord>(&QueryArgs::none(), ROOM)
        .map_err(|e| Failure(format!("the query for the rallies was refused: {e}")))?;
    all.retain(|rally| rally.playable_in & mode.bit() != 0);
    Ok(all)
}
```

## The description every start shares

A start is one verb, `Action::StartRace`, carrying a `StartSpec`. A handler of `menu.pick`, `page.event`, `car.picked` or
`screen.closed` returns it,
and the crate writes it for the game. What differs between the modes is the `mode`, the `course` and whether there are
`opponents`:

```rust
const RACE: u64 = 77; // echoed back in every event of this race

fn start(
    mode: Mode,
    course: CourseRef,
    opponents: Option<Opponents>,
    rally: &RallyRecord,
    car: String,
) -> Action {
    // The player's car as the game has it: a car id of the `Cars` query (`Action::PickCar` lets
    // the player choose one).
    let player = PlayerSpec::new(car);
    let mut race = StartSpec::new(mode, course, player);
    race.opponents = opponents;
    // The rally's own key: the times are kept under it.
    race.records_key = rally.records_key.clone();
    // Told back in the race's events.
    race.token = RACE;
    Action::StartRace(Box::new(race))
}
```

## One call for each mode

**Single rally**: one stage of a rally, the player alone. The game runs its own single rally flow: the stage, the
player's own result, the review menu. There is no service area and no other driver's time, as in the game's menus.

```rust
start(
    Mode::SingleRally,
    CourseRef::RallyStage { rally: rally.id.clone(), stage: 3 }, // stages count from 1
    None,
    &rally,
    car,
)
```

**Time trial**: the same course, the time trial's own flow (its best times, its second player).

```rust
start(
    Mode::TimeTrial,
    CourseRef::RallyStage { rally: rally.id.clone(), stage: 3 },
    None,
    &rally,
    car,
)
```

**A stage by its number, with a set-up and a gearbox**: the same single-stage race without naming a rally. The
stage's number is `StageRecord::place` of the `Stages` query; the game finds the rally the stage is in
([A stage by its number](Program-races#a-stage-by-its-number)). The car is set up and given a gearbox for the
race ([Set-up and gearbox](Program-races#set-up-and-gearbox)):

```rust
// The game's car 4, on wet gravel tyres (place 1 is the tyre, 4 is wet gravel), with its brakes
// balanced to the front (place 4 is the brake balance, 0 to 100) and an automatic gearbox.
let mut player = PlayerSpec::new("game:4");
player.setup = vec![(1, 4), (4, 65)];
player.gearbox = Some(Gearbox::Automatic);
// The stage whose number is 41, driven backwards, as a time trial.
let course = CourseRef::Stage(StageRef::new(41, true));
let mut race = StartSpec::new(Mode::TimeTrial, course, player);
race.token = RACE;
Action::StartRace(Box::new(race))
```

The sample `tools/programs/race_probe` starts this race from its entry "Probe stage".

**A stage in another look, in the rain**: the race's conditions
([Conditions](Program-races#conditions-a-look-and-a-rain-or-snow)). The look is another stage's (or a look
file of the mod's); the rain falls the same all along the stage (drawn and heard; the road grips as ever):

```rust
let player = PlayerSpec::new("game:4");
let course = CourseRef::Stage(StageRef::new(41, false));
let mut race = StartSpec::new(Mode::SingleRally, course, player);
// Stage 41 drawn in the look of stage 65: dusk, fog, the cars' lights on.
race.environment.look = Some(Look::OfStage(65));
// Heavy rain: 220 of 255.
race.environment.fall = Some(Fall::new(FallKind::Rain, 220));
Action::StartRace(Box::new(race))
```

The sample's entry "Probe dusk rain" is this race. `career_test` gives whole rallies rain, night and snow this way
([Sample: career test](Sample-career-test)), and a mod's rally file gives a stage the same without a program
([Rallies and cars](Mod-rallies-and-cars#a-stage-in-another-look-in-rain-or-in-snow)).

**A whole rally** (the championship's flow on one rally): all its stages in order, with the field you give, the
service area between the stages where the championship has one, and after each stage the stage's results of the
player and the field and the standings over the rally so far. It needs the opponents, and one player:

```rust
// Five of the game's own cars as rivals.
let rivals: Vec<String> =
    cars.iter().filter(|c| c.id.starts_with("game:")).take(5).map(|c| c.id.clone()).collect();
// The skill is 0 to 100: where the first rival's time lies between the slowest and the fastest class's.
let field = Opponents::new(rivals, 50);
start(
    Mode::SingleRally, // the one mode that runs a whole rally
    CourseRef::Rally(rally.id.clone()),
    Some(field),
    &rally,
    car,
)
```

**A rally made of a list of stages**: the same whole rally on stages the program lists, without a rally file. The
game makes the rally for this race alone ([A rally made of a list of stages](Program-races#a-rally-made-of-a-list-of-stages)):
1 to 6 stages, each by its number and its way, in the order they are raced. It has no records, so the records key
stays empty and the times are the program's to keep:

```rust
// The game's stage 41 from its start to its finish, the same stage back again, then stage 62.
let course = CourseRef::Stages(vec![
    StageRef::new(41, false),
    StageRef::new(41, true),
    StageRef::new(62, false),
]);
let mut race = StartSpec::new(Mode::SingleRally, course, PlayerSpec::new("game:4"));
// A whole rally needs its field: the game's cars 3 and 7, at 60 % of the game's best driving.
race.opponents = Some(Opponents::new(vec!["game:3".into(), "game:7".into()], 60));
race.token = RACE;
Action::StartRace(Box::new(race))
```

The sample `tools/programs/race_probe` starts this rally from its entry "Probe rally".

**A course a builder makes**: a stage raced alone, on the course a mod's course builder makes of the stages the
program lists ([A course a program builds](Program-races#a-course-a-program-builds)). The builder is named as a
rally file names it, `"<mod>:course_builder"` (or `"course_builder"` for the program's own mod's), and is given the
stages and the named numbers. The course is built when the game takes the answer, before the race starts, and a
builder that fails refuses the race with its reason in `race.refused`. It has no records either:

```rust
// The course the builder of the sample mod rebuild_test makes of the game's stage 34 (it builds the
// first stage it is given), raced in the single rally mode. The mod rebuild_test must be switched on.
let course = CourseRef::Source {
    program: "rebuild_test:course_builder".into(),
    stages: vec![StageRef::new(34, false), StageRef::new(71, false)],
    args: vec![],
};
let mut race = StartSpec::new(Mode::SingleRally, course, PlayerSpec::new("game:4"));
race.token = RACE;
Action::StartRace(Box::new(race))
```

The sample `tools/programs/race_probe` starts this course from its entry "Probe built course".

**Arcade**: a level of the arcade, numbered as the level choice counts them (the `ArcadeLevels` query lists them with
whether each is open). The arcade's own flow runs from there; the mode takes no other course.

```rust
// The player as above, and no opponents: the arcade's levels have their own field.
let mut race = StartSpec::new(Mode::Arcade, CourseRef::ArcadeLevel(level.level), player);
race.records_key = level.records_key.clone();
Action::StartRace(Box::new(race))
```

A start the game cannot run exactly as described is refused with its reason, and the program is told in
`race.refused` ([A refused start](Program-races#a-refused-start)); it is not stopped.

## After the race: the results

A program that gives a function for `stage_finished` (and `race_finished`) is told how a race it
started ended (`rally_finished` is given a `RallyFinishedIn`: the `RallyResults` of a whole rally, or the game's
championship's `ChampionshipResults`). The function is given the `ResultsIn` and answers with `Nothing`, a `ShowMessage` or an `OpenPage` to
show when the player is back on its pages:

```rust
// In init: handlers.stage_finished(Races::Own, finished);
fn finished(input: ResultsIn) -> Result<Action, Failure> {
    let results = input.results;
    if results.token != RACE {
        return Ok(Action::Nothing);
    }
    let Some(car) = results.cars.first() else {
        return Ok(Action::Nothing);
    };
    // A retired car has no time and no place: `outcome` says why, `position` and `total_ms` are 0.
    let text = match results.outcome {
        Outcome::Finished => format!("Place {} in {}", car.position, clock(car.total_ms / 10)),
        Outcome::Retired | Outcome::CrashedOut => "Retired".to_owned(),
        // `Outcome` may gain values: a program's `match` needs this arm.
        _ => "You left the stage".to_owned(),
    };
    RESULT.with_borrow_mut(|last| *last = Some(text)); // the program's own page shows it
    Ok(Action::OpenPage(RESULTS_PAGE))
}
```

`clock` is the program's own: `format!("{}:{:02}.{:02}", h / 6000, h / 100 % 60, h % 100)` for hundredths `h`.

## After the race: the ranked times of the field

In a whole rally the game holds the ranked times of the stage just run (the `Ranking` query, one `RankingRow` for each
driver). A driver with no result, retired or left, has the time `NO_TIME` (3 600 000 hundredths) in both its times;
a page shows that as a word and not as a clock of 600 minutes:

```rust
fn time_text(hundredths: u32) -> String {
    if hundredths >= NO_TIME { "retired".to_owned() } else { clock(hundredths) }
}

// `RankingRow` is the record of `Topic::Ranking`; no argument asks for every class.
let ranked = query::<RankingRow>(&QueryArgs::none(), ROOM)?;
let mut rows: Vec<TableRow> = Vec::new();
for r in &ranked {
    let mut row = TableRow::new(vec![
        r.position.to_string(),
        r.name.clone(),
        time_text(r.time_hundredths),
        time_text(r.rally_time_hundredths),
    ]);
    // The player's own row.
    row.highlight = r.own;
    rows.push(row);
}
```

The table is held while the game shows the results, so ask for it in the handler of the page that shows it (a table the
game does not hold is refused as not kept: ask again on the next stage).

## After the race: the records

The times of a race are kept under its `records_key`.

| The race | Where its times go |
| --- | --- |
| A stage raced alone (the single rally's or the time trial's) | The game's own best times, as a race of the menus. Not when the program changed the race: opponents, a modifier (the durability among them), a start state, a look or a rain or snow of its own, or, in the single rally, a set-up |
| A whole rally of the game's own stages | Nowhere in the game's best times |
| A whole rally of a mod's own stages | The mod's own best times, which the game's best-times page shows after a stage |
| A rally the game makes for the race (`CourseRef::Stages`, a stage by its number that no rally lists) and a course a builder makes (`CourseRef::Source`) | No records at all: the times are in the results the program is given, and nowhere else |

The program reads the game's tables with the `Records` query (a table of the best scores, ten rows for a group) and
shows them in a `Table` widget. The `Ranking` query answers only in the results: elsewhere it fails with
`Error::NotKept`. The page a results handler asks for (`Action::OpenPage`, above) is shown when the player is back on the program's
pages: at once after a race started from one of them.

## A championship of your own

A championship of rallies of your own, run on the game's championship screens, is one `StartRace` with
`CourseRef::Series` ([A series of rallies](Program-races#a-series-of-rallies)). The sample mod
`championship_sample` ([Sample mods](Sample-mods)) is one to copy. Its steps:

1. **Describe the championship in a file of the mod.** The game does not read it: the program does, so its form is
   yours. A file like the sample's `programs/championship.toml` (the sample's own has speeches and best scores too):

<!-- example: part -->
```toml
welcome = "programs/welcome.png"
player_class = "class3"   # the A5 cars
classes = [0, 1, 2, 3]    # the game's drivers of every class race
points = [20, 19, 18, 17, 16, 15, 14, 13, 12, 11, 10, 9, 8, 7, 6, 5, 4, 3, 2, 1]

[[rally]]
name = "text:rally_moor"
picture = "programs/moor_welcome.png"
logo = "programs/moor_logo.png"
legs = [
    { service = 30 },
    { stage = "game:0" },
    { stage = "sample_track:flat" },
    { service = 15 },
    { stage = "game:1", backwards = true },
]
```

2. **Read it and turn the stage ids into numbers.** `guest::read_file("programs/championship.toml")`, then one
   query of `StageRecord` with the ids (`QueryArgs::ids(&["game:0", "sample_track:flat", ...])`): the game answers a
   record for each id in the order asked, and `place` is what `StageRef::new` takes.
3. **Let the player choose a car.** `Action::PickCar` with the cars of the class (`CarRecord::class` of a query of
   the cars, those with `secret` left out); `car.picked` is told the car.
4. **Start the series.** `CourseRef::Series(Box::new(series))` in `Mode::SingleRally` with that car, no opponents,
   and a token of your own.
5. **Keep the progress.** Give `series_progress` a function: it is called where the game would save, with the state
   to keep in the store. Offer a menu entry for each kept state that starts the same series with
   `Series::resume = Some(state)`.
6. **Hear the end.** `rally.finished` with `RallyFinishedIn::Championship`: `Outcome::Finished`, or `Outcome::Quit`
   when the player left (keep the state to go on), and the player's final standing.
