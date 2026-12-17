# career_test

A mod with one program: a small career. The player has money, buys a car and upgrades for it, enters events
(whole rallies of the game) for a fee and is paid a prize by the place; the damage of one rally is there in the
next until it is repaired. It is a sample to read, not a finished game mode.

## What the player sees

An entry **Career** in the rally modes menu. It opens the career's pages, which are the program's own: home,
garage, events, a question before the career is deleted, the repair page and the results page. The player starts
with 20000, buys a car at the dealer (the game's own car choice screen, with prices), upgrades its power, grip
and brakes, and enters a rally. Between its stages the career's repair page takes the place of the game's
service area. [Sample: career test](../../wiki/Sample-career-test.md) walks through a whole career.

## The files

```
mods/career_test/                   the mod: what the game loads
  mod.toml                          the manifest: the mod's name and its one program
  lang/en.toml, lang/pt.toml        every text of the pages, by key
  programs/career_test.wasm         the program (built; not kept in git)
tools/programs/career_test/         the program's source
  Cargo.toml                        the crate: its name and its one dependency, the API crate rc2k_program
  src/lib.rs                        `init` and the eight functions the game calls
  src/pages.rs                      the pages: one function for each, a list of widgets
  src/service.rs                    the repair page's state and what its rows do
  src/catalog.rs                    the game's cars and rallies, asked of the game once
  src/career.rs                     the saved career, in the program's store
  src/rules.rs                      the arithmetic: prices, prizes, repair costs, with tests
```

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

**1. `init`: which function the game calls for what.** The game calls `init` once, when it starts the program.
Each line of it names an event and the function for it; the eight functions follow in the file in this order.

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

`Races::Own` is "only the races this program started"; `Races::All` would be every race of the game.

**2. `rally_modes_entries` and `entry_picked`: the way in.** The first adds the entry "Career" to the rally
modes menu, the second answers its pick with `Action::OpenPage(HOME_PAGE)`.

**3. `build_page`: a page.** The game calls it each time it is about to show a page of the program, with the
page's number. It loads the career from the store (`career::load`), gets the catalog of cars and rallies
(`catalog::get`) and calls the page's function in `pages.rs`. A player with no career yet gets the page with
the one button "New career".

**4. `page_changed`: a button or a row.** The game calls it with the token of what the player picked. It is
one `match` on the token, and each arm does one thing:

| Token | What the arm does | What it answers |
| --- | --- | --- |
| `GO_EVENTS`, `GO_GARAGE`, `GO_ASK`, `GO_HOME` | nothing | `Action::OpenPage` of that page |
| `BACK` | nothing | `Action::ClosePage`: back to the page before |
| `NEW`, `AGAIN` | saves a new career; erases the career | `Action::Nothing`; the home page |
| `DEALER` | makes a `CarPicker`: the cars for sale, each with its price or why it cannot be taken | `Action::PickCar`: the game's car choice screen |
| `UPGRADE + n` | takes the price, raises the level, saves | `Action::Nothing` |
| `EVENT_AT + n` | makes a `StartSpec`: the rally, the car with its upgrades and damage, the rivals | `Action::StartRace` |
| `GO_REPAIR` | opens the garage's service (`service.rs`) | `Action::OpenPage(SERVICE_PAGE)` |
| `REPAIR_ALL`, `PART_AT + n`, `SETUP_AT + n` | pays and counts the work (`service.rs`) | `Action::RepairParts`, `Action::SetSetup` in a rally |

After `Action::Nothing` the game calls `build_page` again for the same page, so a purchase shows at once.

The arm that starts a rally is the one to read for a race of your own:

```rust
let mut player = PlayerSpec::new(car.clone());
player.modifiers.power = rules::modifier(career.ups[0]);   // thousandths of the car's own power
...
let mut start_state = StartState::new();
start_state.damage = career.damage.clone();                // the damage the career carries
player.start_state = Some(start_state);
...
let course = CourseRef::Rally(event.rally.clone());        // the whole rally, by its id
let mut race = StartSpec::new(Mode::SingleRally, course, player);
race.opponents = Some(Opponents::new(rivals, event.terms.skill));
race.records_key = event.records_key.clone();
race.token = RACE_TOKEN_BASE + number as u64 + 1;          // comes back in the race's events
Ok(Action::StartRace(Box::new(race)))
```

**5. `car_picked`: the dealer's answer.** The game calls it when the player leaves the car choice screen, with
the car taken or none. The car is bought if the money allows.

**6. `race_started`, `rally_service`, `rally_finished`: the rally's news.** Each is told the race's token, and
`event_of` turns it back into the event's number. `race_started` takes the fee at the first stage.
`rally_service` is called between stages with the state of the car's parts and the time the service has: it
keeps them (`service::open_in_rally`) and answers `Action::OpenPage(SERVICE_PAGE)`, so the career's repair page
shows in place of the game's service area. `rally_finished` is told the place, the time and the car's damage
gauges, or that the rally was left: it keeps the damage, pays the prize, saves, and answers
`Action::OpenPage(RESULTS_PAGE)`.

### The other files

- **`pages.rs`** has one function for each page. Each builds a `Page`: a title and a list of `Widget`s (`Fact`,
  `Button`, `List`, and on the repair page `Number`, `Choice` and `Slider` for the setups). A row that cannot be
  picked is greyed with the reason as its value (`row.enabled = false`). A text with figures is a key followed
  by the figures after `|`s: `text:terms|500|2500` is shown as "fee 500, win 2500" from
  `terms = "fee {0}, win {1}"` of `lang/en.toml`.
- **`career.rs`** keeps the career in the program's store: `guest::store_put(key, bytes)`,
  `guest::store_get(key, room)` and `guest::store_delete(key)`. The store is the mod's own, and the game saves
  it with the player's data. A change made in a handler stays only if the handler ends well.
- **`catalog.rs`** asks the game two questions with `guest::query`: every car (`CarRecord`) and every rally
  (`RallyRecord`). The record type names the question. The answer is kept for as long as the program runs.
- **`service.rs`** holds the service the repair page is open for. The time is counted by the API's
  `rc2k_program::service::Account`, which adds up repairs and setup changes as the game's own service area
  does and gives the penalty for work past the time. In a rally a repair is the game's to do
  (`Action::RepairParts(mask)`, a bit for each part); in the garage the program clears the damage it carries.
- **`rules.rs`** is arithmetic with no game in it: the start money, a car's price, the prize by place, the
  repair price of each part. Its tests run on your machine: `cargo test -p career_test --target <your machine's
  target>` in `tools/programs` (`rustc -vV` prints the target as `host`).

## Building this sample

The sample is part of the game's repository: its `Cargo.toml` names the API crate by its path, and
`tools/programs/build_mods.sh` builds it with the other samples and copies it to
`mods/career_test/programs/career_test.wasm`. Then copy `mods/career_test` into the game's `mods` folder (a
built game has it already), switch it on at options, mods, and open the rally modes.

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
6. Go through [Testing a mod](../../wiki/Testing-a-mod.md).

## Wiki

- [Sample: career test](../../wiki/Sample-career-test.md)
- [Interface programs](../../wiki/Program-interface.md): the store, pages, races, the service
- [Starting races, pages after them](../../wiki/Program-race-examples.md)
- [Mod programs](../../wiki/Mod-programs.md), [The API](../../wiki/Program-API.md)
- [Mod texts](../../wiki/Mod-texts.md)
