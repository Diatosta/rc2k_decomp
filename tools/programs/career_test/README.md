# career_test: the program

The source of the sample mod [career_test](../../../mods/career_test/README.md): a small career with money, a car,
upgrades, events and repairs. That page says what the player sees and how to try it; this one walks through the
mod's files and the program's code.

Words used below. A **handler** is a function of the program that the game calls when something happens. A
**page** is a screen the program describes as a title and a list of widgets (buttons, rows, facts); the game draws
it. A **token** is a number the program gives to a button or a row; the game gives it back when the player picks
that one. The **store** is a set of values kept under text keys, which belong to the program and which the game
saves with the player's data.

## The files

The mod has two halves: what the game loads, in `mods/career_test/`, and the program's source, here in
`tools/programs/career_test/`. A text of the code that begins with `text:` names a line of the language files of the
first half.

| File | What it is for |
| --- | --- |
| `mods/career_test/mod.toml` | the manifest: the mod's id, its name and description (keys of `lang/`), and its one program |
| `mods/career_test/lang/en.toml` | the English words of every `text:` key the code names: the menu entry (`entry = "Career"`), the pages' titles and labels, the parts and setups, the messages, the results with their figures (`{0}`, `{1}`) |
| `mods/career_test/lang/pt.toml` | the same keys in Portuguese, shown to a player who plays the game in Portuguese |
| `mods/career_test/programs/career_test.wasm` | the built program (made by the build, not kept in git) |
| `mods/career_test/README.md` | what the player sees and how to play it |
| `tools/programs/career_test/Cargo.toml` | the crate: its name and its one dependency, the API crate `rc2k_program` |
| `tools/programs/career_test/src/lib.rs` | `init` and the functions the game calls; the dealer's reasons and the messages of a refused pick |
| `tools/programs/career_test/src/pages.rs` | the pages: one function for each, a list of widgets; each function names the keys it uses |
| `tools/programs/career_test/src/service.rs` | the repair page's state and what its rows do |
| `tools/programs/career_test/src/catalog.rs` | the game's cars and rallies, asked of the game once |
| `tools/programs/career_test/src/career.rs` | the saved career, in the program's store (kept with the player's saved data, not in the mod's folder) |
| `tools/programs/career_test/src/rules.rs` | the arithmetic: prices, prizes, repair costs, with tests |

## How it works

### The manifest

`mod.toml` names the program and nothing else. The menu entry, the pages and the races are all the program's:

```toml
[[programs]]
file = "programs/career_test.wasm"
api = 1
kind = "interface"
```

### `lib.rs`, top to bottom

The file begins with constants. `HOME_PAGE` to `SERVICE_PAGE` are the pages' numbers, which the program chooses:
`Action::OpenPage` names one and `build_page` is asked for it by the same number. The module `tokens` holds the
tokens of the buttons and rows. A list's tokens are the list's first token plus the row's place (the second
upgrade is `UPGRADE + 1`), so the ranges `UPGRADE`, `EVENT_AT`, `PART_AT` and `SETUP_AT` must not meet.
`RACE_TOKEN_BASE` plus the event's number is the token of a race the program starts; `DEALER_TOKEN` is the token
of the dealer's car choice. `LAST_RALLY` is a thread-local that keeps what the last rally came to (a `LastRally`)
for the results page, for as long as the game runs; what must be there the next day is in the store.

**1. `init`: which function the game calls for what.** The game calls `init` once, when it starts the program.
Each line of it names an event and the function for it.

```rust
fn init(_game: InitIn) -> Result<Handlers, Failure> {
    let mut handlers = Handlers::new();
    // "When the rally modes menu opens, call `rally_modes_entries`: I add an entry to it."
    handlers.menu_entries(Place::RallyModes, rally_modes_entries);
    // "When the player picks my entry, call `entry_picked`."
    handlers.menu_pick(entry_picked);
    // "When one of my pages is to be shown, call `build_page` for its widgets."
    handlers.page_build(build_page);
    // "When the player presses a button or picks a row of one of my pages, call `page_changed`."
    handlers.page_event(page_changed);
    // "When the player leaves a car choice screen I opened, call `car_picked`."
    handlers.car_picked(car_picked);
    // "When a stage of a race I started begins, call `race_started`."
    handlers.race_started(Races::Own, race_started);
    // "Between the stages of a rally I started, call `rally_service` in place of the game's
    // service area."
    handlers.rally_service(Races::Own, rally_service);
    // "When a rally I started is over, call `rally_finished`."
    handlers.rally_finished(Races::Own, rally_finished);
    Ok(handlers)
}
```

`Races::Own` is "only the races this program started"; `Races::All` would be every race of the game. The last
line of the file, `rc2k_program::interface_program!(init);`, connects `init` to the game.

**2. `rally_modes_entries`** is called when the rally modes menu opens. It answers one entry, with the key
`career` and the text key `text:entry` (the line `entry = "Career"` of `mods/career_test/lang/en.toml`), added after
the game's own.

**3. `entry_picked`** is called when the player picks that entry. It answers `Action::OpenPage(HOME_PAGE)`.

**4. `build_page`** is called each time the game is about to show a page of the program, with the page's number. It
loads the career from the store (`career::load`). A player with no career gets `pages::no_career` whatever the
number. Otherwise it gets the catalog of cars and rallies (`catalog::get`) and calls the page's function in
`pages.rs`; a number that is none of the six is a `Failure`.

**5. `page_changed`** is called with the token of the button or row the player picked, or the token and the new
value of a number, a choice or a slider. It answers what the game does next. `GO_HOME` and `BACK` need no career.
Without a career the only other token that does anything is `NEW`. With one, a `match` on the token does one thing
in each arm:

| Token | What the arm does | What it answers |
| --- | --- | --- |
| `GO_EVENTS`, `GO_GARAGE`, `GO_ASK` | nothing | `Action::OpenPage` of that page |
| `NEW` | saves a new career | `Action::Nothing` |
| `AGAIN` | erases the career and the kept last rally | `Action::OpenPage(HOME_PAGE)` |
| `DEALER` | makes a `CarPicker`: the cars for sale, each with its price or why it cannot be taken | `Action::PickCar`: the game's car choice screen |
| `UPGRADE + n` | takes the price, raises the level, saves | `Action::Nothing` |
| `EVENT_AT + n` | makes a `StartSpec`: the rally, the car with its upgrades and damage, the rivals | `Action::StartRace` |
| `GO_REPAIR` | opens the garage's service (`service::open_in_garage`) | `Action::OpenPage(SERVICE_PAGE)`, or a message if the game has no service table for the car |
| `REPAIR_ALL`, `PART_AT + n` | pays and counts the repair (`service::repair`) | `Action::RepairParts` in a rally, `Action::Nothing` in the garage |
| `SETUP_AT + n` | pays and counts the setup change (`service::set_setup`) | `Action::SetSetup` |

After `Action::Nothing` the game calls `build_page` again for the same page, so a purchase shows at once.

The `EVENT_AT` arm is the one to read for a race of your own. It answers `Action::ShowMessage` when the player has
no car, no such event or too little money for the fee, and when the calendar's rivals cannot be chosen. Then it
builds the player's car with the upgrades as modifiers, the damage as a start state, and the race:

```rust
let mut player = PlayerSpec::new(car.clone());
player.modifiers.power = rules::modifier(career.ups[0]);
player.modifiers.grip = rules::modifier(career.ups[1]);
player.modifiers.brakes = rules::modifier(career.ups[2]);
if !career.damage.is_empty() {
    let mut start_state = StartState::new();
    start_state.damage = career.damage.clone();
    player.start_state = Some(start_state);
}
```

```rust
let course = CourseRef::Rally(event.rally.clone());
let mut race = StartSpec::new(Mode::SingleRally, course, player);
race.opponents = Some(Opponents::new(rivals, event.terms.skill));
// The times go to the rally's own records (a race in another look or in rain or snow
// stays out of them: the game says it is not the rally as its menus run it).
race.records_key = event.records_key.clone();
// The weather, the same for every stage of the rally. It changes how the stages look
// and sound, not how the car drives. The events page says which it is.
match rules::weather(number) {
    Weather::Own => {}
    Weather::Rain => {
        race.environment.fall = Some(Fall::new(FallKind::Rain, RAIN_AMOUNT));
    }
    Weather::Night => {
        race.environment.look = Some(Look::OfStage(NIGHT_LOOK));
    }
    Weather::Snow => {
        race.environment.look = Some(Look::OfStage(SNOW_LOOK));
        race.environment.fall = Some(Fall::new(FallKind::Snow, SNOW_AMOUNT));
    }
}
// The token says which event this is when the race's events come back.
race.token = RACE_TOKEN_BASE + number as u64 + 1;
Ok(Action::StartRace(Box::new(race)))
```

The weather is the race's `environment`: a **look** (`Look::OfStage(31)`, the light, fog and lamps of the game's stage
31, a dark one: night) and a **fall** (`Fall::new(FallKind::Rain, 150)`, rain the same all along every stage, 0 to
255). The game has no list of weathers: night, dusk and fog are the looks of some stages. `rules::weather` says which
event has which (the second rain, the third night, the fourth snow), and the four constants at the top of `lib.rs`
(`NIGHT_LOOK`, `SNOW_LOOK`, `RAIN_AMOUNT`, `SNOW_AMOUNT`) what each is. The game's stage page before each stage says it
too ("Night. Dry road."), read from the look.

**6. `car_picked`** is called when the player leaves the car choice screen, with the car taken or none and the
token the screen was opened with. It does nothing unless the car is there, the token is `DEALER_TOKEN`, a career
exists and the car is one the dealer sells. If `rules::dealing` says the car can be bought, it takes the price,
makes the car the player's, sets the upgrades to 0, clears the damage and saves.

**7. `event_of`** turns a race token back into the event's number from 0, or none if the token is not one of this
program's.

**8. `race_started`** is called when a stage of a race the program started is on the start line. At the first stage
it takes the event's fee from the career (never below 0), saves, and writes a line to the game's log
(`guest::log`).

**9. `rally_service`** is called between two stages of a rally the program started, with the state of the car's
parts, the repair times and the time the service has. It keeps them (`service::open_in_rally`) and answers
`Action::OpenPage(SERVICE_PAGE)`, so the career's repair page shows in place of the game's service area.

**10. `rally_finished`** is called when the rally is over, driven to its end or left. For a rally of the program
it is given the player's place, total time, the car's 51 damage gauges, whether the rally counts and an
`Outcome`. It keeps the damage and counts the race. If the player finished it pays the prize by the place (`rules::prize`, `rules::paid`) and counts
a win for the first place; if the player retired, quit or crashed out, or the rally does not count
(`RallyResults::counts`: the computer drove or a debug tool moved, froze or held the car), it pays nothing.
It writes the result as
texts with figures for the results page and for the home page's "Last race", saves, keeps a `LastRally`, and
answers `Action::OpenPage(RESULTS_PAGE)`. The game shows the page when the player is back in the menus. Any
other kind of result (the game's championship) is ignored.

### `pages.rs`

One function for each page. Each builds a `Page`: a title and a list of `Widget`s. A text that begins with
`text:` is a key of the mod's `lang/` files; figures after `|`s go into its `{0}`, `{1}`: `text:terms|500|2500` is
shown as "fee 500, win 2500" from `terms = "fee {0}, win {1}"` of `lang/en.toml`. A row that cannot be picked is
greyed with the reason as its value (`row.enabled = false`).

- `no_career`: the text "no career" and the button "New career" (`NEW`).
- `home`: facts for the money, the car with its three levels, the condition and the last race; buttons for events
  and garage; a row "Repair the car" (greyed with a reason when there is no car or nothing is worn); the button
  that starts again.
- `garage`: facts for the money and the car, the dealer button, a list with a row for each upgrade (its value is
  the price, or why the row is greyed) and "Back".
- `events`: a list with a row for each event of the calendar (its weather when it is not the stages' own, before
  the rally's name cut to fit, so that it shows however the name is cut: `rules::weather_key` picks the text; its
  fee and what a win pays; greyed without a car or without the fee) and "Back".
- `ask_start_again`: the question, "Yes" (`AGAIN`) and "No" (`BACK`).
- `results`: the last rally from `LAST_RALLY`: facts for the event, the result, the prize, the repairs and the
  money, and a line that says why a rally that does not count pays nothing; or a text that there is none; and a button back to the home page.
- `service`: the repair page of the service that is open: facts for the money, the time left and (in a rally) the
  penalty and the stage; a `Divider`; "Repair all that fit" and a row for each worn part with its damage, repair
  time and price (greyed with the reason when money or time does not allow it); in a rally the six setups, as a
  `Number` (gear ratio), a `Choice` (tyre) and four `Slider`s; and the button back. With no service open it shows
  a text and the button.
- `car_name`: the name of the owned car cut to fit, or the id if the catalog lacks it, or "-".

### `career.rs`

The career in the store, one key for each part (`money`, `car`, `ups`, `damage`, `last`, `races`, `wins`); the
key `career` says there is a career at all. A value that does not read as it was written ends the handler with
a `Failure` that names the key. A change made in a handler stays only if the handler ends well.

- `Career::new` is a career with the start money and no car.
- `stored_text` and `stored_number` read a key as text or as a number, or none if the key is not there.
- `load` reads the career, checks the money is within bounds, the upgrades are 3 bytes at most level 3 and the
  damage is 51 gauges; none if the player has not begun.
- `save` writes every key (`guest::store_put`; `guest::store_delete` for no car or no damage).
- `erase` deletes every key.

### `catalog.rs`

- `get` asks the game two questions with `guest::query`: every car (`CarRecord`) and every rally (`RallyRecord`).
  The record type names the question. The game's own cars, weakest first, give the dealer's list (eight spread
  over the range, `rules::for_sale`, each with `rules::car_price`) and the rivals' list (all of them). The
  calendar is the first five of the game's rallies that can be driven as a single rally, with
  `rules::terms`. The answer is kept for as long as the program runs.

### `service.rs`

The repair page's state, in a `Service`. In a rally the game tells the parts' damage, repair times and the time
the service has. In the garage the program works on the damage the career carries. The time is counted by the
API's `rc2k_program::service::Account`, which adds up repairs and setup changes as the game's own service area
does and gives the penalty for work past the time. In a rally a repair is the game's to do
(`Action::RepairParts(mask)`, a bit for each part); in the garage the program clears the damage it carries.

- `Service::seconds_left`, `free_seconds` and `penalty`: the seconds of work still allowed (with the overrun in a
  rally), the seconds still free of a penalty, and the penalty the work so far costs.
- `Service::parts_now`: the parts with the seconds each would add now (work already counted is not counted twice).
- `open_service`: a copy of the open service, for the page.
- `open_in_rally`: opens the service from what the game told in `ServiceIn`.
- `open_in_garage`: asks the game for the car's `ServiceTable` and opens the service on the career's damage;
  `false` when the game has no table.
- `repair`: pays for one part or for "repair all", counts the time, and answers as the table above says.
- `set_setup`: a setup changed from what the service began with costs its price and time once; putting it back
  gives both back. It answers `Action::SetSetup`.

### `rules.rs`

Arithmetic with no game in it, all with whole numbers: `car_price`, `for_sale`, `dealing` (with its `Dealing`),
`modifier`, `upgrade_price`, `terms` (a `Terms`), `prize`, `paid`, `rival_slot`, `part_price`, `repair_check`
(with `NotRepaired`), `plan_all`, `repair_total`, `work_limit`, `setup_money`, and the text helpers
`seconds_clock`, `clock` and `fit`. Its tests run on your machine: `cargo test -p career_test --target <your
machine's target>` in `tools/programs` (`rustc -vV` prints the target as `host`).

## Building this sample

`tools/programs/build_mods.sh` builds the program with the other samples and copies it to
`mods/career_test/programs/career_test.wasm`. Its `Cargo.toml` names the API crate by its path, as every sample of
the repository does.

## Make your own

1. In the game's folder run `rc2k --new-mod my_mode --mod-name "My mode" --program`. It makes the mod
   (`mods/my_mode/`) and a Rust project for its program (`mod_sources/my_mode/`).
2. Build with the project's script: `./build.sh` (Linux, macOS, Steam Deck) or `build.cmd` (Windows). Do not use
   `cargo build`: cargo only compiles. The script also copies the program into the mod and has the game check it.
3. Make it a page first, as [widgets_gallery](../widgets_gallery/README.md) says: an entry, a page, a button.
4. Keep a number in the store: read it with `guest::store_get` in `build_page` and show it as a `Widget::Fact`;
   change it with `guest::store_put` when the button's token comes to `page_changed`.
5. Start a race from another button: answer `Action::StartRace` as the `EVENT_AT` arm does here, with a token,
   and add `handlers.rally_finished(Races::Own, rally_finished)` to `init` to hear how it ended.
6. Go through [Testing a mod](../../../wiki/modding/Testing-a-mod.md).

## Wiki

- [Sample: career test](../../../wiki/modding/Sample-career-test.md)
- [Interface programs](../../../wiki/modding/Program-interface.md): the store, pages, races, the service
- [Starting races, pages after them](../../../wiki/modding/Program-race-examples.md)
- [Mod programs](../../../wiki/modding/Mod-programs.md), [The API](../../../wiki/modding/Program-API.md)
- [Mod texts](../../../wiki/modding/Mod-texts.md)
