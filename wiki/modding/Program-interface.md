# Interface programs

*Category: [Modding](Modding)*

An interface program is a WebAssembly module that adds to the game's screens: entries in the Mods list, pieces of
HUD in a race, entries in the rally modes menu, pages of its own, buttons in the debug window. This page and the four listed below are the reference for the
events it handles, the answers it gives and the limits the game holds it to, with two complete examples. The sandbox,
the imports and the block format are on [Program API](Program-API); the first program is on
[Mod programs](Mod-programs). What is left of the editor modes (the game has no editor any more) is on [Program editor modes](Program-editor-modes).

| Page | What it holds |
| --- | --- |
| This page | What the game calls, the manifest, writing a program, events, menu entries, the program's store, the debug window's section, two whole examples |
| [Starting races](Program-races) | The verbs: a race, a whole rally, a series of rallies, a built course, conditions, set-up, the car choice, rivals and modifiers; the race's events |
| [Pages and the game's screens](Program-pages) | Pages made of widgets, the page screen, the game's own screens with the program's content, queries |
| [Drawing and HUD pieces](Program-hud) | The draw commands, HUD pieces, replacing a piece of the game's HUD, pictures |
| [Limits](Program-limits) | What a call may cost, what stops a program, every limit |

## What the game calls today

A program shows its own things and starts races. What it starts (the stages, the cars, the conditions, the modifiers,
the rivals: [Starting races](Program-races)) is what the race is, and the race's replay keeps it. Once a race runs, a
program only draws over it and is told how it went: nothing it draws or says is in a replay, and nothing it answers
changes the race.

| What | Event | Where it shows today |
| --- | --- | --- |
| A mod's own entries | `menu.entries`, `menu.pick` | The mod's page of the Mods list (place `mods.pages`), the rally modes menu (place `rally.modes`) and the load screen's Mods pages (place `load.saved`) |
| A mod's own pages | `page.build`, `page.event` | The page screen, opened by `OpenPage` ([Pages](Program-pages#pages)) |
| The game's own car choice screen, with the cars and notes the program names | `PickCar`, then `car.picked` | The car choice screen ([The car choice](Program-races#the-car-choice)) |
| The game's own question, welcome picture, choice of players, ring of objects, stage choice, stage page, itinerary, results table, driver's result page, banner, players' results, best times, best scores and review menu, with the program's words, picture and offer | `ShowScreen`, then `screen.closed` | The screens themselves ([Showing the game's screens](Program-pages#showing-the-games-screens)) |
| A piece of HUD | `hud.frame` | Each frame of a race or a replay, for each player's view |
| A section of the debug window | `debug.section` | The Teleport tab, in builds that have the debug window |
| An editor mode | none: the game has no editor, a mode is registered and never opened | A race reads the mode's documents ([Editor modes](Program-editor-modes)) |

Every event of the list below is called by the game. What the game never called is not in the API (the events
`profile.loaded`, `profile.closing` and `progress.changed`, the places `main.modes`, `single.rallies`,
`time_trial.rallies`, `arcade.rallies` and `options.pages`, the `Sprite` draw command and the
list of pictures, the `Paused` view mode, `editor.doc_write`, and a car's `penalty_ms` and `points` in the results): their
codes are kept free and never come back.

## The manifest

An interface program is a `[[programs]]` entry with `kind = "interface"` and `api = 1`. A mod has at most one. A
course builder of the same mod is a second entry (`kind` left out: `course_builder`). The mod folder, the manifest and
the fingerprint are on [Mod manifest](Mod-manifest) and [Mod folder](Mod-folder).

| Key | Meaning |
| --- | --- |
| `file` | The module, a file of the mod ending in `.wasm`. |
| `api` | `1`, the one version of the API there is. A higher number is refused. |
| `kind` | `"interface"` or `"course_builder"` (the default). |

What a HUD piece is told of the race is not in the manifest: the program says it where it gives the piece's function
([HUD pieces](Program-hud#hud-pieces)). The manifest has no key for that, and none for unlock conditions: a key it does not know
(a `hud_inputs`, for one) refuses the mod.

A mod whose programs are all `interface` has the fingerprint of the same mod without them. Its records, replays and
saved games are the game's own, a replay made with it plays without it, and it does not change who can play
together. A `course_builder` program is play data and is hashed.

## Writing one

The crate depends on `rc2k_program` and ends with one macro:

```rust
rc2k_program::interface_program!(init);
```

- `init: fn(InitIn) -> Result<Handlers, Failure>` is called once when the instance is made: the first time the game needs the program
  after the mods are read (its menu is opened, a race with its HUD piece is drawn), not when the game starts, and
  again whenever the game starts the program anew. An `init` that fails stops the program (`it did not start: it ...`;
  the notice: `The mod <name>'s program stopped: <reason>. It stays off until the mods are read again.`). `InitIn` is what the game
  says of itself: `api_version`, the newest API version it has, and `content_version`, the version of the content the
  queries answer from. It may ask queries and log. It returns the program's **handlers**: the list that says which
  function of the program the game calls for which event.
- A **handler** is one function of the program for one event. It is given the event's record and returns the event's
  answer: `fn(EntriesIn) -> Result<EntriesOut, Failure>` for `menu.entries`, `fn(PickIn) -> Result<Action, Failure>`
  for `menu.pick`, and so on (the table below). The crate gives each handler its number, reads what the game sends into
  the record and writes the answer as the game reads it, so a program has no handler number, no input block and no
  output block of its own. `Err(Failure)` stops the program (the text goes to the log and the notice), except for a HUD
  frame ([What stops a program](Program-limits#what-stops-a-program)). `?` turns the errors a handler meets (`Error` of a game
  function, `BlockError`, a text) into a `Failure`.
- The instance lives for the whole session. A `static` or a `thread_local!` keeps state between calls.
  The state is lost when the instance is made again (see [What stops a program](Program-limits#what-stops-a-program)).

`Handlers::new()` is an empty list; a program that returns it from `init` is never called. Each method of `Handlers`
gives the function for one event. This is a whole program: one entry in the rally modes menu and the message its pick
shows.

```rust
use rc2k_program::action::{Action, MessageKind};
use rc2k_program::guest::Failure;
use rc2k_program::handlers::Handlers;
use rc2k_program::menu::{EntriesIn, EntriesOut, Entry, PickIn, Place};
use rc2k_program::registration::InitIn;

/// Called once, when the game starts the program.
fn init(_game: InitIn) -> Result<Handlers, Failure> {
    let mut handlers = Handlers::new();
    // "Call `rally_modes_entries` each time the rally modes menu opens: I add entries to it."
    handlers.menu_entries(Place::RallyModes, rally_modes_entries);
    // "Call `entry_picked` when the player picks one of my entries."
    handlers.menu_pick(entry_picked);
    Ok(handlers)
}

/// The handler of `menu.entries` for the rally modes menu: one entry, "Hello".
fn rally_modes_entries(_menu: EntriesIn) -> Result<EntriesOut, Failure> {
    let mut answer = EntriesOut::new();
    answer.add.push(Entry::new("hello", "Hello"));
    Ok(answer)
}

/// The handler of `menu.pick`: a message with the key of the entry picked.
fn entry_picked(picked: PickIn) -> Result<Action, Failure> {
    Ok(Action::ShowMessage {
        text: format!("You picked {}", picked.pick.key),
        kind: MessageKind::Info,
    })
}

// Connects `init` to the game.
rc2k_program::interface_program!(init);
```

The registration and the function are connected by the name of the function, in the place the program says it: the
game never sees a number. The methods:

| Method | Event | The function |
| --- | --- | --- |
| `menu_entries(place, f)` | `menu.entries` | `fn(EntriesIn) -> Result<EntriesOut, Failure>` |
| `menu_pick(f)` | `menu.pick` | `fn(PickIn) -> Result<Action, Failure>` |
| `page_build(f)` | `page.build` | `fn(PageBuildIn) -> Result<Page, Failure>` |
| `page_event(f)` | `page.event` | `fn(PageEventIn) -> Result<Action, Failure>` |
| `hud_frame("piece", &[inputs], f)` | `hud.frame` | `fn(HudFrameIn) -> Result<Vec<DrawCmd>, Failure>` |
| `debug_section(f)` | `debug.section` | `fn(CourseIn) -> Result<DebugSection, Failure>` |
| `race_started(races, f)` | `race.started` | `fn(StartedIn) -> Result<(), Failure>` |
| `stage_finished(races, f)`, `race_finished(races, f)` | the same names | `fn(ResultsIn) -> Result<Action, Failure>` |
| `rally_finished(races, f)` | `rally.finished` | `fn(RallyFinishedIn) -> Result<Action, Failure>` |
| `rally_service(races, f)` | `rally.service` | `fn(ServiceIn) -> Result<Action, Failure>` |
| `car_picked(f)` | `car.picked` | `fn(CarPickedIn) -> Result<Action, Failure>` |
| `race_refused(f)` | `race.refused` | `fn(RaceRefusedIn) -> Result<Action, Failure>` |
| `series_progress(races, f)` | `series.progress` | `fn(SeriesProgressIn) -> Result<Action, Failure>` |
| `screen_closed(f)` | `screen.closed` | `fn(ScreenClosedIn) -> Result<Action, Failure>` |
| `editor_mode(mode)` | none (never called) | an `EditorMode` ([Editor modes](Program-editor-modes)) |

- `place` is a `Place` of the menu the entries go to (`Place::ModsPages`, `Place::RallyModes`, `Place::SavedGames`), and `"piece"` is a HUD
  piece's `id` in the manifest.
- `races` is `Races::Own` or `Races::All`. A race event with `Races::Own` is told only of the races the program started;
  with `Races::All` it is told of every race ([Race events](Program-races#race-events)). A race event has one handler, for the
  program's own races or for all of them, not one for each: giving it again with the other value puts the new function
  in the old one's place. `series_progress` hears of the program's own series alone, with either value.
- A method called again for the same menu, the same piece or the same event puts the new function in the old one's
  place; a method for another menu or piece adds a handler.
- A program is never told of an event it gave no function for.

The game checks the list: it refuses it (the program does not start) for more than 256 handlers, for a HUD piece the
manifest does not list, and for a piece of the manifest that has no handler. The refusal names what is wrong:
`it registered what the game does not take: it ...` for a list the game cannot take,
`` it registered a HUD handler for the piece `x`, which the mod's manifest does not list `` and
`` the mod's manifest lists the HUD piece `x`, which the program has no handler for ``. A list the game cannot read
at all ends with `(was the program built with an older rc2k_program than this game's? Build it again)`. The raw form of a list, with a number for each handler, is
what the crate writes for the program; it is on [Program API](Program-API#what-a-module-gives-the-exports).

The answer of a handler is checked as a file from the internet would be: every text is plain (control characters,
direction overrides, invisible separators and private-use characters are refused, not cleaned), and every list and
number is held to its limit (below).

## Changing the handlers while the program runs

The handlers `init` returns are where the program starts, not where it must stay. Any handler may add one, take one
away or put another function in one's place with `guest::change_handlers`, which is given a function that changes the
list:

```rust
use rc2k_program::action::Action;
use rc2k_program::event::Event;
use rc2k_program::guest::{self, Failure};
use rc2k_program::handlers::Races;
use rc2k_program::menu::PickIn;
use rc2k_program::registration::Param;
use rc2k_program::results::ResultsIn;

/// The handler of `menu.pick`: the entry "watch" switches the race watching on, any other
/// entry switches it off.
fn entry_picked(picked: PickIn) -> Result<Action, Failure> {
    if picked.pick.key == "watch" {
        // From now on `race_finished` is called at the end of every race.
        guest::change_handlers(|handlers| handlers.race_finished(Races::All, race_finished));
    } else {
        // From now on no function is called at the end of a race.
        guest::change_handlers(|handlers| {
            handlers.remove(Event::RaceFinished, &Param::AllRaces);
        });
    }
    Ok(Action::Nothing)
}

/// The handler of `race.finished`.
fn race_finished(_race: ResultsIn) -> Result<Action, Failure> {
    Ok(Action::Nothing)
}
```

- **Adding and replacing** use the same methods as `init`. **Taking away** is `handlers.remove(event, &param)`: the
  param is the place of `menu.entries` (`Param::Place(place)`), the piece of `hud.frame` (`Param::Piece("id".into())`)
  or `Param::None` for the other events; for a race event either `Param::None` or `Param::AllRaces` takes away the one
  handler it has. It answers whether there was one.
- **When it takes hold.** When the handler that made the change returns, the game is told the new list (through the
  game function `set_handlers`, [Program API](Program-API#what-the-game-gives-the-imports)), checks it exactly as it
  checked the list of `init`, and calls only what is in it from then on. The change holds unless the handler's
  failure stops the program (a HUD piece's failed frame is forgiven a few times, and then the change holds). A handler that changes the list twice gives the game the last list.
- **A refused list** stops the program with the same plain message a refused `init` has: `it registered what the game
  does not take: it ...`, with the reason.
- **Two things stay as `init` gave them.** Every HUD piece of the manifest must always have a handler: another function
  may take a piece over (`hud_frame` again for the same piece), but a piece may not be left with none. And editor modes
  are added in `init` only: a handler that adds one stops the program.
- A course builder has no list to change: it is one function.

The program's memory stays between calls, so a handler can decide from a `static` what to add or take away; what the
program changed is lost when the instance is made again, and `init` runs again with its first list.

## Events

Class `presentation` runs on the one instance of the session, may keep state and can only return presentation.
Class `play` runs on a fresh instance each time and is the one thing a replay depends on. A tag of the other class
in an output is refused.

| Event | Code | Class | Given a function by | Called today |
| --- | --- | --- | --- | --- |
| `menu.entries` | 1 | presentation | `menu_entries(place, f)` | `mods.pages`, `rally.modes`, `load.saved` |
| `menu.pick` | 2 | presentation | `menu_pick(f)` | `mods.pages`, `rally.modes`, `load.saved` |
| `page.build` | 3 | presentation | `page_build(f)` | when a page of the program is shown, and again after each change on it |
| `page.event` | 4 | presentation | `page_event(f)` | when the player works a widget of a page |
| `hud.frame` | 5 | presentation | `hud_frame("piece", &[inputs], f)` | every frame, for each piece |
| `debug.section` | 6 | presentation | `debug_section(f)` | the Teleport tab |
| `race.started` | 18 | presentation | `race_started(races, f)` | before each race loads (any mode) |
| `stage.finished` | 19 | presentation | `stage_finished(races, f)` | after every race, each stage of a championship or of a program's whole rally included |
| `race.finished` | 20 | presentation | `race_finished(races, f)` | after a race that is the whole event (single stage, time trial, arcade level) |
| `rally.finished` | 21 | presentation | `rally_finished(races, f)` | when a whole rally a program started is over (finished, left or retired from), each rally of a series and the series itself, and, for a program told of all races, when the game's own championship's finish is run |
| `rally.service` | 23 | presentation | `rally_service(races, f)` | at the service between two stages of a whole rally, after the game has worked out the repair times; the program of that rally is asked, and so are programs given the event with `Races::All` (their answer is a notice at most) ([A whole rally](Program-races#a-whole-rally)) |
| `car.picked` | 24 | presentation | `car_picked(f)` | when the car choice screen a program opened with `PickCar` is left ([The car choice](Program-races#the-car-choice)) |
| `race.refused` | 25 | presentation | `race_refused(f)` | when a `StartRace` the program gave cannot be started: it is told why and answers with one verb ([A refused start](Program-races#a-refused-start)) |
| `series.progress` | 26 | presentation | `series_progress(races, f)` | where the game's championship would save a series the program started: before a service, at the end of each rally, and at the review's "save rally" ([A series of rallies](Program-races#a-series-of-rallies)) |
| `screen.closed` | 27 | presentation | `screen_closed(f)` | when a game screen a program showed with `ShowScreen` is closed ([Showing the game's screens](Program-pages#showing-the-games-screens)) |
| `course.build` | 64 | play | `course_builder!` (the other kind of program) | when a race builds a course |

What each is given and what it answers:

| Event | Given | Answers |
| --- | --- | --- |
| `menu.entries` | `EntriesIn`: the place, its own rows, the documents of the mod's drives | `EntriesOut` |
| `menu.pick` | `PickIn`: `Pick { place, key, page }` | one verb, required |
| `page.build` | `PageBuildIn { page }`: the page's number | a `Page` |
| `page.event` | `PageEventIn`: page, widget token, new `PageValue` | one verb, required |
| `hud.frame` | `HudFrameIn` | a draw list |
| `debug.section` | `CourseIn` (the timed places, no cars) | a `DebugSection` |
| `stage.finished`, `race.finished` | `ResultsIn`: the race's `RaceResults` (below) | an optional verb (notices) |
| `rally.finished` | `RallyFinishedIn`: `Rally(RallyResults)` or `Championship(ChampionshipResults { token, outcome, players })` (below) | an optional verb (notices) |
| `race.started` | `StartedIn { token, stage, stages }` | nothing |
| `rally.service` | `ServiceIn { token, stage, stages, seconds_available, parts, setups, flat_seconds }`: the 14 parts' `ServicePart { damage, seconds }`, the car's six setups and the four flat times | `OpenPage(n)` for the service page, or `Nothing` for no service (a program given the event with `Races::All` answers a notice at most) |
| `car.picked` | `CarPickedIn { token, car }`: the picker's token and the id of the car chosen, `None` when the player left with Escape | one verb, required (`Nothing` is a verb) |
| `race.refused` | `RaceRefusedIn { token, reason }`: the refused start's token and why, as text | one verb, required (not `StartRace`) |
| `series.progress` | `SeriesProgressIn { token, rally, rallies, stages_done, asked, players, split_screen, state, kept }` | an optional verb (notices) |
| `screen.closed` | `ScreenClosedIn { token, answer }`: the screen's token and the player's `ScreenAnswer` (`Yes`, `No`, `Continue`, `Count(n)`, `Index(i)`, `Stage(StageRef)`, or `Back` for Escape) | one verb, required (`Nothing` is a verb) |
| `course.build` | the build's input | a course |

`course.build` belongs to the other kind of program, the course builder
([Program course builders](Program-course-builders)); an interface program cannot give a function for it. The event codes never
change. The codes 32 to 42 were the events of the stage editor the game used to have; the game never sends them now.

## Places and menu entries

A place is a named list the game fills. The place names are the strings in the first column.

| Place | The list | Shown by the game today |
| --- | --- | --- |
| `mods.pages` | The mod's own page of the Mods list | Yes |
| `rally.modes` | The rally modes menu (single rally, simulations, arcade, time trial) | Yes |
| `load.saved` | The load screen's Mods pages: the saved states a program can go on from | Yes |

The game asks `menu.entries` when a menu opens, not every frame. The rally modes menu (the "start rally" screen the main menu's first item opens) shows an entry of a program as one more
object of its carousel after the game's own, named at the bottom by its label (with its reason when it is locked),
and Enter on it picks it: the program usually answers with `OpenPage`, which shows its first page ([Pages](Program-pages#pages)).
The ring takes **any number of entries**: every mod's together, each program up to 64 an answer (the game's own rows
stay as they are: a program only adds). Left and Right turn the ring one object at a time, through the game's five
modes, every entry and the way back, as they turn through the game's own objects; the label of the entry in front is
at the bottom. The ring has 256 places, so the mods together may have 250 entries; a program whose entries would make
more is refused whole, with the reason, and the mods before it keep theirs. The entries are asked when the menu opens.

A mod whose program adds entries at `mods.pages`
has a row "menu entries" on its page of the Mods list (after its settings and its HUD row), with the number of entries
as its value. Enter opens the entries, ten to a page; the button under the rows goes on to the next page and Escape goes
back. A locked entry shows its reason in the value column and cannot be picked. A mod with entries, settings or HUD
pieces opens its own page; a mod with none of them is switched on and off by Enter.

### The load screen's Mods pages

A program that keeps states to go on from (a series' state of `series.progress`, see
[A series of rallies](Program-races#a-series-of-rallies)) lists them at `load.saved` (`Place::SavedGames`), and the main menu's
load screen shows them as it shows its saved games: a page **Mods** follows the game's **Auto** page (the page button
turns to it, and on round to the first page), ten rows to a page, the entries of every mod in force in the Mods
page's order (more than ten: "Mods 1/2", "Mods 2/2"; at most 100 entries in all, a program whose entries would make
more is refused whole). With no entry there is no such page and the screen is the game's. The game asks when the load
screen opens and again after a pick. A mod switched off has no entries there.

A row shows the entry's `label` as a saved game's name (cut with "..." to the width a typed name may have), and the
panel under the list shows its `saved`, a `SavedGame`, as the game's panel shows a saved game:

| `SavedGame` field | What the panel shows |
| --- | --- |
| `title` | the yellow title line (the game's reads "Championship - Rally of Wales 2/6"): 1 to 64 characters, `text:` allowed; then " - " and `kept` |
| `players` | up to four `SeriesPlayer`, a row each (the rows past them "n/d" and "-"): the flag of `nation` (0 to 39, the game's nationalities), `name` (1 to 31 characters), the car of `car` (an id; empty, or a car not in force: "-"), and four places, under "rally" `rally_class_place` and `rally_overall_place`, under "championship" `class_place` and `overall_place` (0: "-"). The players of `SeriesProgressIn` are these: keep them with the state. |
| `kept` | a `Stamp` (`year`, `month`, `day`, `hour`, `minute`), shown as `2026-12-19 21:04` at the end of the title line; `SeriesProgressIn::kept` is when the state was made. `Stamp::text` and `Stamp::parse` keep it in a store as that text. None: no date. |

An entry without `saved` shows the empty slot's panel; a `Locked(reason)` entry shows its reason as the title line
and cannot be picked; `object` is refused here, and `saved` anywhere else. Enter on a row is a `menu.pick` as for any
place (`Pick::page` the Mods page's number from 0): answer it with `StartRace` of the series with its
`Series::resume` (the same answer as a "continue" entry elsewhere). When the race has run, the load screen is left,
as after loading a saved game of the game's; a race the game refuses is told to the program (`race.refused`, or a
notice with the reason when it has no handler), a series that cannot go on from its state says why in a notice, and
in both cases the entry stays. The load screen cannot delete a saved game, so it deletes no entry either: a program
lets one go from its own page (the championship sample's "Forget"). Enter on a row with no entry is an empty slot's
(its sound, and the screen is left).

```rust
fn saved_games(_menu: EntriesIn) -> Result<EntriesOut, Failure> {
    let mut entries = EntriesOut::new();
    // One kept state, with what the last `series.progress` said of it (kept in the store).
    if let Some(kept) = read_kept()? {
        let mut entry = Entry::new("continue.0", format!("{} ({}/{})", kept.names, kept.rally, kept.rallies));
        let mut panel = SavedGame::new(format!("text:saved_title|{}|{}", kept.rally, kept.rallies));
        panel.players = kept.players; // the `SeriesPlayer`s of the progress
        panel.kept = Some(kept.stamp); // its `kept`
        entry.saved = Some(panel);
        entries.add.push(entry);
    }
    Ok(entries)
}
// In `init`: handlers.menu_entries(Place::SavedGames, saved_games);
```

### Entries

`EntriesOut` has one list, `add`: new `Entry { key, label, order, enabled, visibility, object, saved }`, at most 64 entries a call. A program is asked once for a place, so that is also the most one mod has there.

- `key`: lower-case letters, digits and `_ . : / -`, at most 48 bytes. The game's id of the entry is `modid:key`.
- `label`: at most 64 characters, not empty.
- `order`: `Order::Last`, `Order::Before(key)` or `Order::After(key)` (not the entry's own). The key is one of the game's rows, an entry of
  the same program given earlier in the same answer, or `modid:key`, an entry of a mod earlier in the mods' order.
- `visibility`: `Shown`, `Hidden` (the entry is left out and takes no room) or `Locked(reason)` (the reason at most 128 characters). The reason may be a `text:<key>` of the mod's texts, in the player's language, as the label may ([Texts of a program](Program-pages#texts-of-a-program)).
- `enabled: false` lists the entry, and the player cannot pick it: the mod's page of the Mods list shows "off"
  beside it, and on the rally modes' ring Enter plays the menu's closed sound.
- `object`: the object that turns for the entry on the rally modes menu's ring, a `MenuObject`; `None` (what
  `Entry::new` sets) is the object the game gives every program's entry, the one of its own time trial entry.
- `saved`: what the load screen's panel shows of the entry, a `SavedGame` ([above](#the-load-screens-mods-pages));
  only at `load.saved`.

### The object of an entry

An entry of the rally modes menu may choose what stands for it on the ring:

```rust
// A car of the game, standing and turning as on the car choice.
let mut cup = Entry::new("cup", "The cup");
cup.object = Some(MenuObject::Car(3));

// A picture of the mod's own: a PNG file of its programs/ folder.
let mut league = Entry::new("league", "The league");
league.object = Some(MenuObject::Picture("programs/league.png".into()));

// A 3D model the mod adds (a `[[model]]` of its assets.toml), turning on the ring.
let mut tower = Entry::new("tower", "The tower");
tower.object = Some(MenuObject::Model("tower".into()));

// One of the game's own menu objects, by its number.
let mut levels = Entry::new("levels", "Levels");
levels.object = Some(MenuObject::Game(2));
```

| Object | What is shown | Refused when |
| --- | --- | --- |
| `MenuObject::Game(n)` | The game's menu object `n` (0 to 39), turning as on the game's own menus. 0 to 5 are the numbers 1 to 6 of the arcade's levels; 18 is the time trial's. | `n` is 40 or more; the objects of the menu's entries together need more pictures than the menu holds (8, of which the game's own objects take 5). |
| `MenuObject::Car(n)` | Car `n` (the cars the mods in force add count) as its 3D model, at the size and tilt of the car choice. | The car is not one of the cars in force. |
| `MenuObject::Picture(file)` | The picture, flat and facing the player, fitted into a square the size of an object. It does not turn. | The file is not a `.png` of the mod's `programs/` folder, is not there, does not read as a picture, or is more than 2048 pixels a side or 8 MB. |
| `MenuObject::Model(id)` | A model the mod adds (see [Object files](Object-files) and `assets.toml`), turning as the game's objects do: `modid/name`, or just `name` for the program's own mod's. Its object file (`.ro3`, by default `models/<name>.ro3`) is read as a stage's added model is. It turns about its origin (0, 0, 0), so centre it there; whatever its size, its farthest point is scaled to 95 pixels (of 800 by 600) from its middle. The menu holds 3 different models at once (two entries naming the same one share it); a model lists up to 8 pictures, and each face is a plain colour or names one of those by its place in the list, as a car's model does. | No mod in force adds the model; its file is not there, is not an object file, has no faces, or has every point at the origin; it lists more than 8 pictures; a face names a picture of the game's or a place past the model's list; the entries name a fourth different model; the models of the entries need more of the objects' memory (points, faces) than the menu has left. |

The checks are those of a page's carousel items ([Pages](Program-pages#pages)): the answer is refused and the program stopped with
the reason (`its entry ring_demo:cup shows car 80, and the cars in force are 0 to 33`), and the menu shows no entry of
that program. An entry of `mods.pages`, which is a list, takes no object: one there refuses the answer.

At `rally.modes` the game's five rows come with the call (`EntriesIn::base`: `rally.simple`, `rally.simulation`,
`rally.simulation_next`, `rally.arcade`, `rally.time_trial`, each with its label); at `mods.pages` and `load.saved`
the list is empty. The final list is the game's rows with every
mod's answer put on, in the mods' order. The game's rows are never hidden or replaced. An answer the game cannot put on the list (an order key that is not
there, the same entry key twice) is refused whole: the program is stopped with a
notice.

A program that adds an entry must have a function for `menu.pick` too. When the player picks an entry of a program that
gave none, the program is stopped with the reason "added a menu entry but registered no menu.pick handler", as a page
with no `page.build` is.

## The program's own store

An interface program keeps what must outlive the session (a player's progress, a count, a choice) in its own store:
keys and values it writes with `store_put` and reads with `store_get` ([The API](Program-API)). The game keeps the
store in a file of its own, `var/mods/<mod id>/store.rc2m`, one for each mod id; a program never sees a path and
sees no other mod's store. The file names the mod (its name in `mod.toml`) that wrote it. A mod keeps its data when it
is updated, so a store belongs to the id, not to one copy of the mod; but if a mod of another name but the same id
opens a store, the game uses it and tells the player in a notice (naming both mods) once, and writes the new name, so
two mods that clash show it and one of them can take another id. The file stays when the mod's files are taken out of `mods` by hand; "remove a mod" on the mods page deletes it with the rest of what the game keeps for the mod ([Mods](Mods#what-the-game-keeps-for-a-mod)).

| Rule | Value |
| --- | --- |
| A key | 1 to 64 bytes of `a-z`, `0-9`, `_`, `.`, `-` |
| A value | at most 16 KB |
| Keys in a store | 256 |
| Keys and values in all | 64 KB |
| Writes (`store_put`, `store_delete`) in one call | 64 |

Anything over a limit is answered with an error code (`BadArgument` for a key, `TooBig` for a size or for one key too many, `QuotaUsed` for the
writes) and changes nothing. The store is read from its file when the program's instance is made, so `rc2k_init` can
read it, and it is written, whole or not at all, after a call that wrote ends well: the first write at once, then at most once in five seconds (a handler that writes every frame costs the disk a write each few seconds, not each frame), and what is still waiting is written when the mods are read again, when the program stops and when the game ends. A write that fails is tried again later (after five seconds, then twice as long each time up to five minutes) and told to the player once for the whole run of failures.

- **A call is all or nothing.** The writes of a call stay only if the call ends well and its reply is accepted. A
  trap, running out of instructions or time, or a reply the game refuses undoes them, and the file is not touched.
- **A damaged file is refused, never made empty.** The file carries a hash of its content. One that does not read
  back as written (cut, changed, another format) stops the program with a notice that names the file and the reason,
  and the file is left as it is; take it away to start the mod's data afresh. A mod that is not installed leaves its
  file alone, and it is found again with the mod.
- **Not in a replay.** The store belongs to presentation programs: a play handler (a course builder) has none (its
  calls answer `NotAllowed`), and a replay never reads it. What a program wants a race to have it says in the
  race's description (`StartRace`), which the replay keeps.
- **A mod the host of a network game sent has a store apart.** Such a mod stands in the place of the player's mod of
  the same id while the session lasts ([Mods in play](Mods-in-play)). Its program starts on an empty store that is
  never a file: it lasts as long as the program's instance, and the player's own store under that id is neither read
  nor written.
- The store is the player's own file and the player can edit it: it is a save, not a protection. There is one store a
  mod for the whole install (the game has no player profiles); a numbered instance (`--instance`) has its own `var`
  and so its own store.

## The debug window's section

In a build with the debug window, a program may give a function for `debug.section` (`handlers.debug_section(f)`). The Teleport tab asks for it,
once for each race and when the mods change, for every mod in force whose program reaches the race's course (its own
course, or the course of a mod that depends on it), telling it the timed places (`CourseIn`, without cars). The answer
(a `DebugSection`) is:

- a title of at most 32 characters;
- at most 128 buttons, each a label (at most 40 characters of plain text) and a checkpoint: the button puts the first
  player's car on that checkpoint, as the tab's own do;
- at most 128 marks, each a label, a checkpoint and a colour: a dot on the tab's plan, listed under the section.

A button or mark at a checkpoint the race does not have is left out, with a line in the log. A car put on a checkpoint
makes the race a teleported one (at the car's last step before the replay's next second): it does not count; its
replay keeps the jump.

## Example 1: a speed readout

A HUD piece that shows the speedometer's number at the bottom right of each player's view. The program's project:

```text
speed_hud/
  Cargo.toml
  rust-toolchain.toml
  src/lib.rs
  mod/mod.toml        the mod's folder: the built module goes to mod/programs/speed_hud.wasm
```

`Cargo.toml`:

<!-- example: toml -->
```toml
[package]
name = "speed_hud"
version = "0.1.0"
edition = "2024"
publish = false

[lib]
crate-type = ["cdylib"]

[dependencies]
rc2k_program = "0.1.0"

[profile.release]
opt-level = "s"
lto = true
panic = "abort"

# The crate is its own workspace, not a member of the game's.
[workspace]
```

`rust-toolchain.toml` pins the compiler the game's programs are built with and adds the WebAssembly target:

<!-- example: toml -->
```toml
[toolchain]
channel = "1.100.0"
targets = ["wasm32-unknown-unknown"]
```

`src/lib.rs`:

```rust
//! A speed readout: the number the game's own speedometer shows, at the bottom right of each
//! player's view, on a dim plate with a small label.
#![deny(unsafe_code)]

use rc2k_program::draw::{
    Anchor, DrawCmd, Font, HAnchor, Point, RectF, Rgba, TextAlign, VAnchor, Valid,
};
use rc2k_program::guest::Failure;
use rc2k_program::handlers::Handlers;
use rc2k_program::hud::{HudFrameIn, HudInput, HudInputs};
use rc2k_program::registration::InitIn;

/// The piece's id: the one `[[hud_pieces]]` entry of the manifest.
const PIECE: &str = "speed";
/// The game's second font: the race's notice letters in their brighter palette.
const FONT: u8 = 1;
const PLATE: Rgba = [0, 0, 0, 120];
const WHITE: Rgba = [235, 235, 235, 255];

/// Called once, when the game starts the program.
fn init(_game: InitIn) -> Result<Handlers, Failure> {
    let mut handlers = Handlers::new();
    // "Call `draw_speed` to draw the HUD piece the manifest names `speed`, and tell it each
    // car's speed."
    handlers.hud_frame(PIECE, &[HudInput::Speed], draw_speed);
    Ok(handlers)
}

/// The handler of `hud.frame` for the piece: one list for the car the view follows. Coordinates
/// are in HUD units from the view's bottom right corner, so negative numbers lie inside the view.
fn draw_speed(frame: HudFrameIn) -> Result<Vec<DrawCmd>, Failure> {
    let mut list = vec![
        // The list stays good until the speed digits change: the game calls again only then.
        DrawCmd::Meta {
            valid: Valid::UntilChange(HudInputs::of(&[HudInput::Speed])),
            rate_divisor: 1,
        },
        DrawCmd::Anchor(Anchor {
            h: HAnchor::Right,
            v: VAnchor::Bottom,
        }),
    ];
    if let Some(car) = frame.cars.iter().find(|car| car.slot == frame.viewed) {
        list.push(DrawCmd::Rect {
            rect: RectF {
                x: -170.0,
                y: -60.0,
                w: 160.0,
                h: 50.0,
            },
            color: PLATE,
        });
        list.push(DrawCmd::Text {
            font: Font::Game(FONT),
            text: "SPEED".into(),
            at: Point { x: -162.0, y: -38.0 },
            size: 14.0,
            align: TextAlign::Left,
            color: WHITE,
        });
        list.push(DrawCmd::Text {
            font: Font::Game(FONT),
            text: format!("{}", car.speed.max(0.0) as u32),
            at: Point { x: -18.0, y: -54.0 },
            size: 40.0,
            align: TextAlign::Right,
            color: WHITE,
        });
    }
    Ok(list)
}

// Connects `init` to the game.
rc2k_program::interface_program!(init);
```

`mod/mod.toml`:

<!-- example: manifest -->
```toml
id = "speed_hud"
name = "Speed readout"
version = "1.0.0"
author = "Your name"
description = "The speedometer's number in large digits at the bottom right of each player's view."
game = ">= 0.1"

[[programs]]
file = "programs/speed_hud.wasm"
api = 1
kind = "interface"

[[hud_pieces]]
id = "speed"
name = "Speed readout"
per_player = true
default_on = true
```

Build and place it:

```text
cargo build --release --target wasm32-unknown-unknown
mkdir -p mod/programs
cp target/wasm32-unknown-unknown/release/speed_hud.wasm mod/programs/
```

Then put the `mod` folder in the game's `mods` folder (renamed `speed_hud`, as the id) or zip it
([Packaging a mod](Packaging-a-mod), [Testing a mod](Testing-a-mod)). The piece is on for every player; the player
changes it on the mod's page of the Mods list, row "HUD pieces".

What the code does:

- `init` gives the function `draw_speed` for the piece `speed`, the id of the manifest's `[[hud_pieces]]`: the registration and the function are connected by the name `PIECE`.
- For a piece that replaces one of the game's, with pictures, a made picture and a font of the mod, read the sample `dash_hud` (`mods/dash_hud`, `tools/programs/dash_hud`).
- `&[HudInput::Speed]` makes `car.speed` carry the digits of the game's speedometer; without it the field is 0.
- `Valid::UntilChange(HudInputs::of(&[HudInput::Speed]))` asks the game to call again only when the digits change.
- Coordinates are from the bottom right corner (`Anchor`), so the piece keeps to its corner at any aspect.

## Example 2: a menu entry

A program that adds one entry to the mod's page of the Mods list and answers its pick with the game's message box. The
folder is laid out as in the first example (`hello_menu/`).

`Cargo.toml`:

<!-- example: toml -->
```toml
[package]
name = "hello_menu"
version = "0.1.0"
edition = "2024"
publish = false

[lib]
crate-type = ["cdylib"]

[dependencies]
rc2k_program = "0.1.0"

[profile.release]
opt-level = "s"
lto = true
panic = "abort"

# The crate is its own workspace, not a member of the game's.
[workspace]
```

`rust-toolchain.toml` is the same as in the first example.

`src/lib.rs`:

```rust
//! A menu-entry program: one entry on the mod's own page of the Mods list, which answers its pick
//! with the game's message box.
#![deny(unsafe_code)]

use rc2k_program::action::{Action, MessageKind};
use rc2k_program::guest::Failure;
use rc2k_program::handlers::Handlers;
use rc2k_program::menu::{EntriesIn, EntriesOut, Entry, PickIn, Place};
use rc2k_program::registration::InitIn;

/// The entry's key: lower-case letters, digits and `_ . : / -`, at most 48 bytes.
const HELLO: &str = "hello";

/// Called once, when the game starts the program.
fn init(_game: InitIn) -> Result<Handlers, Failure> {
    let mut handlers = Handlers::new();
    // "When the mod's page opens, call `mods_page_entries` for the entries I add to it..."
    handlers.menu_entries(Place::ModsPages, mods_page_entries);
    // "...and call `entry_picked` when the player picks one of them."
    handlers.menu_pick(entry_picked);
    Ok(handlers)
}

/// The handler of `menu.entries`: the game asks for the entries when the mod's page opens.
fn mods_page_entries(_menu: EntriesIn) -> Result<EntriesOut, Failure> {
    // One entry, last in its place, shown and pickable.
    let mut entries = EntriesOut::new();
    entries.add.push(Entry::new(HELLO, "Say hello"));
    Ok(entries)
}

/// The handler of `menu.pick`: the player picked an entry the program added. It answers with
/// one verb.
fn entry_picked(picked: PickIn) -> Result<Action, Failure> {
    let action = match picked.pick.key.as_str() {
        HELLO => Action::ShowMessage {
            text: "Hello from the menu entry.".into(),
            kind: MessageKind::Info,
        },
        _ => Action::Nothing,
    };
    Ok(action)
}

// Connects `init` to the game.
rc2k_program::interface_program!(init);
```

`mod/mod.toml`:

<!-- example: manifest -->
```toml
id = "hello_menu"
name = "Hello menu"
version = "1.0.0"
author = "Your name"
description = "One entry on the mod's page of the Mods list that shows a message."
game = ">= 0.1"

[[programs]]
file = "programs/hello_menu.wasm"
api = 1
kind = "interface"
```

Build it as the first example, with the file `mod/programs/hello_menu.wasm`. In the game: on the Mods page, Enter
on "Hello menu" opens its page; the row "menu entries" opens the list; Enter on "Say hello" shows the message "Hello
menu: Hello from the menu entry.".

What the code does:

- `menu_entries` is given for `Place::ModsPages` (`mods.pages`), the mod's own page of the Mods list; `menu_pick` takes any pick of the
  program's entries.
- The entry's `key` comes back in `PickIn.pick.key`; the answer is one verb. A key the program does not know answers
  `Nothing`.

## The player's own options, keys and saves

Five verbs let a page change what the player owns. A program never sees a key pressed, a file's path or a file's
contents: it asks, and the game's own code does the work, as it does when the player works the game's own screens.
The verbs never leave their work half done. What comes of one:

| The verb | What happens |
| --- | --- |
| comes from another event than `page.event` (a page's widget, so the player has just worked something): from `menu.pick`, `car.picked`, a result event or a service | refused ("asks for SetGameOption, which menu.pick may not"); the program is stopped |
| asks for what the game has not (an option, an action, a slot or a name that is none) | refused with its reason (`asked to do what the game cannot: it ...`); the program is stopped with a notice |
| asks for what the game's state does not allow just now (no race's replay to save, a file that could not be written or opened, no game in progress) | not done; the player is told in the game's notice, in the mod's name; the program goes on |

- **`SetGameOption { name, value }`** sets one of the options the `GameOptions` query lists. A switch is 0 or 1, a level
  is 0 to its most (a volume 0 to 64, the audio quality 0 to 3). The change goes through the code of the game's options
  pages (a volume is sent to the audio thread and heard, the race's settings are copied, `var\ral.cfg` is written),
  and is kept with the player's other options at once. It is the player's own choice: it is not in a replay and a
  program that is off does not undo it. Refused: a name the game has not, a value outside the option's values.

  | Group | Names | Values |
  | --- | --- | --- |
  | The advanced page's gameplay switches | `nonlinear_steering`, `auto_neutral`, `sensible_saving`, `savegame_keys`, `auto_save_replays`, `auto_save_progress` | 0 or 1 |
  | The sound pages' volumes | `general_volume`, `menu_music_volume`, `race_music_volume`, `race_effects_volume`, `menu_voices_volume`, `codriver_voice_volume`, `engine_volume`, `menu_effects_volume`, `film_volume` | 0 to 64 |
  | The sound pages' switches | `race_music`, `sound_in_background`, `dolby`, `channels` | 0 or 1 |
  | The sound pages' choice | `audio_quality` | 0 to 3 |
  | The visual preferences | `mipmapping`, `buffering`, `lens_flare`, `reflections`, `car_shadows`, `headlights`, `rain_and_snow`, `smooth_frames` | 0 or 1 |

- **`CaptureKey { action }`** starts the game's own key redefining for the action (`left`, `right`, `accelerate`,
  `brake`, `gear_up`, `gear_down`, `handbrake`, `lights`, `camera`, `pause`, `reset`; the `Bindings` query lists them
  with their keys). The row of the widget that asked shows "press a key" while the game waits; the player's next
  key is taken (a key another action has swaps with it, a key the game keeps for itself is not taken and the
  wait goes on, Escape gives it up), the keys are kept, and the page is built again. Refused: an action the game has
  not, a capture asked while another goes on.
- **`LoadSlot { slot }`** loads the saved game in the slot (the `Slots` query's number) and plays on from where it
  stands, as the load screen does, and the page is back when it ends. Refused: a slot that holds no saved game.
- **`PlayReplay { slot }`** plays the replay in the slot with the game's replay viewer. Refused: a slot that holds no
  replay. A file the viewer cannot open is told to the player, and the program goes on.
- **`SaveSlot { kind, slot, name }`** saves into one of the player's own slots (0 to 99) under a name of 1 to 31 plain
  characters of the game's fonts' letters. A replay (`SlotKind::Replay`) is the last race's, as the replay save screen saves it
  (the player is told when the game holds none). A saved game (`SlotKind::SavedGame`) is saved from a championship's own screens,
  which a page is not part of: the player is told no game is in progress.
