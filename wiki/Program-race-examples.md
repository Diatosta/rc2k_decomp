# Program examples: starting races and handling what comes after

Small pieces of an [interface program](Program-interface), each for one thing: how a program starts a race in each
mode, and what it does with the pages after one (the results, a retired car, the records). They are excerpts, not
whole crates: the crate, its manifest and its handlers are as in [Example 1](Program-interface#example-1-a-speed-readout)
and [Example 2](Program-interface#example-2-a-menu-entry), and the names below (`Action`, `StartSpec`, `Mode`,
`CourseRef`) are those of `rc2k_program`.

## Asking the game what it has

A race is started by the id of a rally the game lists, so a program asks first. The rallies of the game and of the mods
come in one list, with the modes each can be raced in:

```rust
/// The records the game answers to a query (the same call for every `Topic`).
fn records<T>(
    topic: Topic,
    args: &QueryArgs,
    read: impl Fn(&mut Fields<'_>) -> Option<T>,
) -> Result<Vec<T>, Failure> {
    let bytes = query(topic.code(), u32::from(topic.latest_version()), args, 1 << 18)
        .map_err(|e| Failure(format!("the query {topic:?} was refused: {e:?}")))?;
    let block = Block::parse(&bytes).map_err(|e| Failure(format!("the answer does not read: {e:?}")))?;
    block
        .all(topic.answer_tag())
        .map(|data| {
            let mut rec = Rec::open(data).ok_or_else(|| Failure("a record has no version".into()))?;
            read(&mut rec.fields).ok_or_else(|| Failure("a record does not read".into()))
        })
        .collect()
}

/// The rallies a race of `mode` can use.
fn rallies(mode: Mode) -> Result<Vec<RallyRecord>, Failure> {
    let mut all = records(Topic::Rallies, &QueryArgs::default(), RallyRecord::read)?;
    all.retain(|rally| rally.playable_in & mode.bit() != 0);
    Ok(all)
}
```

## The description every start shares

A start is one verb, `Action::StartRace`, carrying a `StartSpec`. What differs between the modes is the `mode`, the
`course` and whether there are `opponents`:

```rust
const RACE: u64 = 77; // echoed back in every event of this race

fn start(
    mode: Mode,
    course: CourseRef,
    opponents: Option<Opponents>,
    rally: &RallyRecord,
    car: String,
) -> Result<Vec<u8>, Failure> {
    Action::StartRace(Box::new(StartSpec {
        mode,
        course,
        players: vec![PlayerSpec {
            car, // a car id of the `Cars` query; `Action::PickCar` lets the player choose one
            setup: Vec::new(),
            modifiers: Modifiers::NEUTRAL,
            start_state: None,
        }],
        environment: Environment::default(),
        opponents,
        rules: Rules::default(),
        records_key: rally.records_key.clone(), // the rally's own key: the times are kept under it
        token: RACE,
    }))
    .block()
    .map_err(|e| Failure(format!("the action does not fit a block: {e:?}")))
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

**A whole rally** (the championship's flow on one rally): all its stages in order, with the field you give, the
service area between the stages where the championship has one, and after each stage the stage's results of the
player and the field and the standings over the rally so far. It needs the opponents, and one player:

```rust
let field = Opponents {
    cars: cars.iter().filter(|c| c.id.starts_with("game:")).take(5).map(|c| c.id.clone()).collect(),
    skill: 50, // 0 to 100: where the first rival's time lies between the slowest and the fastest class's
};
start(
    Mode::SingleRally, // the one mode that runs a whole rally
    CourseRef::Rally(rally.id.clone()),
    Some(field),
    &rally,
    car,
)
```

**Arcade**: a level of the arcade, numbered as the level choice counts them (the `ArcadeLevels` query lists them with
whether each is open). The arcade's own flow runs from there; the mode takes no other course.

```rust
Action::StartRace(Box::new(StartSpec {
    mode: Mode::Arcade,
    course: CourseRef::ArcadeLevel(level.level),
    records_key: level.records_key.clone(),
    // ... the other parts as above, with no opponents
}))
```

A start the game cannot run exactly as described is refused with its reason, and the program is told in
`race.refused` ([A refused start](Program-interface#a-refused-start)); it is not stopped.

## After the race: the results

A program that registers `stage.finished` (and `race.finished`, `rally.finished`) is told how a race it started ended.
The handler answers with `Nothing`, a `ShowMessage` or an `OpenPage` to show when the player is back on its pages:

```rust
fn finished(input: &[u8]) -> Result<Vec<u8>, Failure> {
    let ResultsIn { results } = ResultsIn::parse(input).ok_or("the results do not read")?;
    if results.token != RACE {
        return Action::Nothing.block().map_err(|e| Failure(format!("{e:?}")));
    }
    let Some(car) = results.cars.first() else {
        return Action::Nothing.block().map_err(|e| Failure(format!("{e:?}")));
    };
    // A retired car has no time and no place: `outcome` says why, `position` and `total_ms` are 0.
    let text = match results.outcome {
        Outcome::Finished => format!("Place {} in {}", car.position, clock(car.total_ms / 10)),
        Outcome::Retired | Outcome::CrashedOut => "Retired".to_owned(),
        Outcome::Quit => "You left the stage".to_owned(),
    };
    RESULT.with_borrow_mut(|last| *last = Some(text)); // the program's own page shows it
    Action::OpenPage(RESULTS_PAGE).block().map_err(|e| Failure(format!("{e:?}")))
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

let ranked = records(Topic::Ranking, &QueryArgs::default(), RankingRow::read)?;
let rows: Vec<TableRow> = ranked
    .iter()
    .map(|r| TableRow {
        cells: vec![r.position.to_string(), r.name.clone(), time_text(r.time), time_text(r.rally_time)],
        highlight: r.own, // the player's own row
        token: 0,
    })
    .collect();
```

The table is held while the game shows the results, so ask for it in the handler of the page that shows it (a table the
game does not hold is refused as not kept: ask again on the next stage).

## After the race: the records

The times of a race are kept under its `records_key`. A stage raced alone (the single rally's or the time trial's) keeps
its time in the game's own best times, as a race of the menus does, unless the program changed the race (its cars'
modifiers, a start state): a changed race is not a time for the game's records. A whole rally of the game's own stages
enters nothing in them; a whole rally of a mod's own stages enters its stage times in the mod's own best times, which
the game's best-times page shows after a stage. The program reads the game's tables with the `Records` query (a table
of the best scores, ten rows for a group) and shows them in a `Table` widget; the game's flow comes back to the program's
page after a race (`Action::OpenPage` from the results handler above).
