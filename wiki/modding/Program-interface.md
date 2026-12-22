# Interface programs

*Category: [Modding](Modding)*

An interface program is a WebAssembly module that adds to the game's screens: entries in the Mods list, pieces of
HUD in a race, entries in the rally modes menu, pages of its own, buttons in the debug window, and (in the stage editor) modes. This page is the reference for the
events it handles, the answers it gives, the limits the game holds it to, and two complete examples. The sandbox,
the imports and the block format are on [Program API](Program-API); the first program is on
[Mod programs](Mod-programs). The editor modes have their own page, [Program editor modes](Program-editor-modes).

## What the game calls today

A program of this kind is presentation only. It cannot change a race, and nothing it says is in a replay.

| What | Event | Where it shows today |
| --- | --- | --- |
| A mod's own entries | `menu.entries`, `menu.pick` | The mod's page of the Mods list (place `mods.pages`) and the rally modes menu (place `rally.modes`) |
| A mod's own pages | `page.build`, `page.event` | The page screen, opened by `OpenPage` ([Pages](#pages)) |
| The game's own car choice screen, with the cars and notes the program names | `PickCar`, then `car.picked` | The car choice screen ([The car choice](#the-car-choice)) |
| The game's own question, welcome picture, choice of players, ring of objects, stage choice, stage page, itinerary, results table, driver's result page, banner, players' results, best times, best scores and review menu, with the program's words, picture and offer | `ShowScreen`, then `screen.closed` | The screens themselves ([Showing the game's screens](#showing-the-games-screens)) |
| A piece of HUD | `hud.frame` | Each frame of a race or a replay, for each player's view |
| A section of the debug window | `debug.section` | The Teleport tab, in builds that have the debug window |
| An editor mode | the editor events | The stage editor, in builds that have it |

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
([HUD pieces](#hud-pieces)). The manifest has no key for that, and none for unlock conditions: a key it does not know
(a `hud_inputs`, for one) refuses the mod.

A mod whose programs are all `interface` has the fingerprint of the same mod without them. Its records, replays and
saved games are the game's own, a replay made with it plays without it, and it does not change who can play
together. A `course_builder` program is play data and is hashed.

## Writing one

The crate depends on `rc2k_program` and ends with one macro:

```rust
rc2k_program::interface_program!(init);
```

- `init: fn(InitIn) -> Result<Handlers, Failure>` is called once when the instance is made. `InitIn` is what the game
  says of itself: `api_version`, the newest API version it has, and `content_version`, the version of the content the
  queries answer from. It may ask queries and log. It returns the program's **handlers**: the list that says which
  function of the program the game calls for which event.
- A **handler** is one function of the program for one event. It is given the event's record and returns the event's
  answer: `fn(EntriesIn) -> Result<EntriesOut, Failure>` for `menu.entries`, `fn(PickIn) -> Result<Action, Failure>`
  for `menu.pick`, and so on (the table below). The crate gives each handler its number, reads what the game sends into
  the record and writes the answer as the game reads it, so a program has no handler number, no input block and no
  output block of its own. `Err(Failure)` stops the program (the text goes to the log and the notice), except for a HUD
  frame ([What stops a program](#what-stops-a-program)). `?` turns the errors a handler meets (`Error` of a game
  function, `BlockError`, a text) into a `Failure`.
- The instance lives for the whole session. A `static` or a `thread_local!` keeps state between calls.
  The state is lost when the instance is made again (see [What stops a program](#what-stops-a-program)).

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
| `editor_mode(mode)` | the editor's events | an `EditorMode` ([Editor modes](Program-editor-modes)) |

- `place` is a `Place` of the menu the entries go to (`Place::ModsPages`, `Place::RallyModes`), and `"piece"` is a HUD
  piece's `id` in the manifest.
- `races` is `Races::Own` or `Races::All`. A race event with `Races::Own` is told only of the races the program started;
  with `Races::All` it is told of every race ([Race events](#race-events)). A race event has one handler, for the
  program's own races or for all of them, not one for each: giving it again with the other value puts the new function
  in the old one's place.
- A method called again for the same menu, the same piece or the same event puts the new function in the old one's
  place; a method for another menu or piece adds a handler.
- A program is never told of an event it gave no function for.

The game checks the list: it refuses it (the program does not start) for more than 256 handlers, for a HUD piece the
manifest does not list, and for a piece of the manifest that has no handler. The refusal names what is wrong, for
example `it registered what the game does not take: it ...`. The raw form of a list, with a number for each handler, is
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
  checked the list of `init`, and calls only what is in it from then on. The change holds whatever the handler returns,
  `Err` too. A handler that changes the list twice gives the game the last list.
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
| `menu.entries` | 1 | presentation | `menu_entries(place, f)` | `mods.pages`, `rally.modes` |
| `menu.pick` | 2 | presentation | `menu_pick(f)` | `mods.pages`, `rally.modes` |
| `page.build` | 3 | presentation | `page_build(f)` | when a page of the program is shown, and again after each change on it |
| `page.event` | 4 | presentation | `page_event(f)` | when the player works a widget of a page |
| `hud.frame` | 5 | presentation | `hud_frame("piece", &[inputs], f)` | every frame, for each piece |
| `debug.section` | 6 | presentation | `debug_section(f)` | the Teleport tab |
| `race.started` | 18 | presentation | `race_started(races, f)` | before each race loads (any mode) |
| `stage.finished` | 19 | presentation | `stage_finished(races, f)` | after every race, each stage of a championship or of a program's whole rally included |
| `race.finished` | 20 | presentation | `race_finished(races, f)` | after a race that is the whole event (single stage, time trial, arcade level) |
| `rally.finished` | 21 | presentation | `rally_finished(races, f)` | when a whole rally a program started is over (finished, left or retired from), each rally of a series and the series itself, and, for a program told of all races, when the game's own championship's finish is run |
| `rally.service` | 23 | presentation | `rally_service(races, f)` | at the service between two stages of a whole rally, after the game has worked out the repair times; the program of that rally is asked, and so are programs given the event with `Races::All` (their answer is a notice at most) ([A whole rally](#a-whole-rally)) |
| `car.picked` | 24 | presentation | `car_picked(f)` | when the car choice screen a program opened with `PickCar` is left ([The car choice](#the-car-choice)) |
| `race.refused` | 25 | presentation | `race_refused(f)` | when a `StartRace` the program gave cannot be started: it is told why and answers with one verb ([A refused start](#a-refused-start)) |
| `series.progress` | 26 | presentation | `series_progress(races, f)` | where the game's championship would save a series the program started: before a service, at the end of each rally, and at the review's "save rally" ([A series of rallies](#a-series-of-rallies)) |
| `screen.closed` | 27 | presentation | `screen_closed(f)` | when a game screen a program showed with `ShowScreen` is closed ([Showing the game's screens](#showing-the-games-screens)) |
| `course.build` | 64 | play | `course_builder!` (the other kind of program) | when a race or the editor builds a course |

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
change. The editor's events (32 to 41) are in [Program editor modes](Program-editor-modes#events).

## Places and menu entries

A place is a named list the game fills. The place names are the strings in the first column.

| Place | The list | Shown by the game today |
| --- | --- | --- |
| `mods.pages` | The mod's own page of the Mods list | Yes |
| `rally.modes` | The rally modes menu (single rally, simulations, arcade, time trial) | Yes |
| `load.saved` | The load screen's Mods pages: the saved states a program can go on from | Yes |

The game asks `menu.entries` when a menu opens, not every frame. The rally modes menu (the "start rally" screen the main menu's first item opens) shows an entry of a program as one more
object of its carousel after the game's own, named at the bottom by its label (with its reason when it is locked),
and Enter on it picks it: the program usually answers with `OpenPage`, which shows its first page ([Pages](#pages)).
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
[A series of rallies](#a-series-of-rallies)) lists them at `load.saved` (`Place::SavedGames`), and the main menu's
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

`EntriesOut` has one list, `add`: new `Entry { key, label, order, enabled, visibility, object, saved }`, at most 64 entries a call (at most 512 entries from one mod in one place).

- `key`: lower-case letters, digits and `_ . : / -`, at most 48 bytes. The game's id of the entry is `modid:key`.
- `label`: at most 64 characters, not empty.
- `order`: `Order::Last`, `Order::Before(key)` or `Order::After(key)` (a key of the game's rows or of the same program;
  not the entry's own).
- `visibility`: `Shown`, `Hidden` or `Locked(reason)` (the reason at most 128 characters). The reason may be a `text:<key>` of the mod's texts, in the player's language, as the label may ([Texts of a program](#texts-of-a-program)).
- `enabled: false` shows the entry greyed.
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

The checks are those of a page's carousel items ([Pages](#pages)): the answer is refused and the program stopped with
the reason (`its entry ring_demo:cup shows car 80, and the cars in force are 0 to 33`), and the menu shows no entry of
that program. An entry of `mods.pages`, which is a list, takes no object: one there refuses the answer.

The game's rows come with the call (`EntriesIn::base`: key and label). The final list is the game's rows with every
mod's answer put on, in the mods' order. The game's rows are never hidden or replaced. An answer the game cannot put on the list (an order key that is not
there, the same entry key twice) is refused whole: the program is stopped with a
notice.

A program that adds an entry must have a function for `menu.pick` too. When the player picks an entry of a program that
gave none, the program is stopped with the reason "added a menu entry but registered no menu.pick handler", as a page
with no `page.build` is.

## Verbs

A pick (`menu.pick`, `page.event`) answers with one verb. The closed list:

| Verb | Carried out today |
| --- | --- |
| `Nothing` | Yes: nothing happens. |
| `ShowMessage { text, kind }` | From `menu.pick`: the game's message box, "mod name: text" (`Info` or `Warning`). |
| `OpenPage(n)` | Yes: the page screen shows the program's page `n` ([Pages](#pages)). From a result event it is asked for and shown when the player is back on that program's pages. |
| `ClosePage` | From `page.event`: the page shown is closed. From `menu.pick`: nothing happens (no page is open). |
| `OpenModSettings` | Yes: the mod's own settings page. |
| `SetOwnSetting { name, value }` | Yes. |
| `StartRace(spec)` | In part: a rally by its id, in the single rally or the time trial, with the cars named, a start state, modifiers and opponents (below). |
| `OpenEditor { mode, target }` | Yes, in builds that have the stage editor (below). |
| `SetSetup { setup, value }` | From `page.event`, on a page opened by `rally.service`: one of the car's setups (`setup` 0 to 5: gear ratio 0 to 4, tyre 0 to 5, ride height, suspension stiffness, brake balance, steering sensitivity, each 0 to 100) is set. A setup or value that is none is refused ("sets the setup N to V, which is not a setup's value"). |
| `PickCar(picker)` | From `menu.pick`, `page.event` or `car.picked`: the game's own car choice screen opens with the program's cars ([The car choice](#the-car-choice)); the program is told the outcome with `car.picked`. |
| `SetGameOption { name, value }` | From `page.event` only ([The player's own options, keys and saves](#the-players-own-options-keys-and-saves)): one of the game's options (the `GameOptions` query lists them) is set as the game's options pages set it. |
| `CaptureKey { action }` | From `page.event` only: the game's own key redefining waits for the player's next key and binds it to the driving action. |
| `LoadSlot { slot }` | From `page.event` only: the saved game in the slot is loaded and played on, as the game's load screen does. |
| `SaveSlot { kind, slot, name }` | From `page.event` only: the last race's replay is saved into one of the player's own replay slots, as the replay save screen does (a saved game is saved from the championship's own screens: refused). |
| `PlayReplay { slot }` | From `page.event` only: the replay in the slot is played by the game's replay viewer. |
| `ShowScreen(spec)` | From `menu.pick`, `page.event`, `car.picked`, `race.refused` or `screen.closed`: one of the game's own screens (its question, its welcome picture, its results table, ...) with the program's words or picture ([Showing the game's screens](#showing-the-games-screens)); the program is told how it was closed with `screen.closed`. |
| `RepairParts(mask)` | From `page.event`, on a page opened by `rally.service`: the parts of the car whose bit is set (bit `n` is part `n` of the 14, below) are repaired as the game's service repairs them (damage and wear gone, the state bits of the tyres or the body back). Anywhere else the program is stopped ("asked to repair parts, which only a page of its rally's service may"); a bit past the 14th is refused. |

What the game refuses (the verb is not carried out, a line goes to the log and the program is stopped with a notice):

- `ShowMessage`: a text that is empty or over 512 characters.
- `OpenPage`: more than 16 pages open at once ("has more than 16 pages open"); a page the program does not build (no `page.build` handler, or an answer the checks refuse) stops it as for any event.
- `OpenModSettings`: a mod that has no settings; from `page.event` or from a place other than `mods.pages` ("asked to open its settings from ..., which only the Mods page does").
- `SetOwnSetting`: a name that is not one of the mod's own settings, or a value that is not one of its values. The value
  is a switch's 0 or 1, a slider's value or a choice's place in its list; it is kept like a step on the settings page.
- `StartRace`: a description the game cannot start as described (below).
- `PickCar`: a car id the game does not have, or a starting car that is not one of the cars ("asked for a car choice the game cannot show"); no cars, more than 64, a car twice, a note over 18 characters, a reason over 48, a title over 40 (a `text:` key may be up to 64 characters long, the words it stands for are cut to fit where they are drawn); a program with no `car.picked` handler is stopped when the screen is left ("opened a car choice but registered no car.picked handler").
- `ShowScreen`: a text over its length (a title over 32 characters, a question over 64, a `text:` key over 64), a question with no words or of two lines, a stage page with no heading, a results table with no title or no heading, with an empty points head or (without a points column) with its rows out of order, a driver's result page or players' results with no title or no heading, a banner with no words, players' results with an empty points head or their rows out of order, best times or best scores with no title or no heading, none or more than ten of them or out of order, a review with no title, no leaving item or an empty next item, an item of a review over 32 characters, a car's model as the picture, a picture the game cannot read ("asked for a game screen the game cannot show"); a program with no `screen.closed` handler is stopped when the screen is closed ("showed a game screen but registered no screen.closed handler").
- `OpenEditor`: see below.

Rights: an event with `ActionRights::None` may return `Nothing` only; `stage.finished`,
`race.finished`, `rally.finished`, `rally.service` and `series.progress` (notices) may return `Nothing`, `ShowMessage` or
`OpenPage`;
`menu.pick`, `page.event`, `car.picked`, `race.refused` and `screen.closed` may return any verb (the five verbs of the
player's own options, keys and saves only from `page.event`). A verb outside the rights is refused.

`OpenEditor` opens the stage editor on a mode of the mod's own program and a target. It is allowed only from the pick
of a menu entry. `mode` must be the id of a mode the mod's own program registered (`modid:name`); `target` is 1 to 48
of `a-z 0-9 _ -`. Anything else stops the program ("asked to open the editor on ..., which is not a mode of its
own"). A build without the stage editor shows "this build has no stage editor". A mode without a course builder
(`ModeCourse::OwnStage`) gives the notice "The editor does not open: the mode has no course of its own to open"; the other
modes open after their course is built. See [Program editor modes](Program-editor-modes#opening-a-mode).

A `StartRace` description (`StartSpec`) holds the mode, the course (a whole rally by its id, one stage of a rally by its
id and number, a stage by its number alone, a list of stages, or a course a course builder program builds), 1 to 4
players (car id, set-up values, a gearbox, modifiers, a start state), the conditions (a look, a rain or snow),
opponents, a records key and a token. The game looks
every id up again when the race starts, and starts **only what it can run exactly as described**. A race that starts
is the race the program described; anything else is refused with its reason, never left out:

| Part | What starts | What is refused, and the reason |
| --- | --- | --- |
| Mode | `SingleRally`, `TimeTrial`, `Arcade` (with `CourseRef::ArcadeLevel`, below) | |
| Course | `CourseRef::ArcadeLevel(n)`, with `Mode::Arcade` and with nothing else (the one mode takes the one course): the game's own arcade flow runs from level `n`, counted as the arcade's level choice counts them (1 its first item, 2 to 6 the game's other levels, 7 on the mods' levels; the `ArcadeLevels` query lists them with whether each is open); `CourseRef::Rally(id)`: the **whole rally** of the game (`game:N`) or of a mod, run as the championship runs a rally ([below](#a-whole-rally)); `CourseRef::RallyStage { rally, stage }`: one stage of a rally of the game (`game:N`) or of a mod (`modid:name`), a race of its own; `CourseRef::Stage(StageRef)`: one stage by its number and its way, a race of its own ([below](#a-stage-by-its-number)); `CourseRef::Stages(list)`: a rally the game makes for the race from 1 to 6 stages, run whole ([below](#a-rally-made-of-a-list-of-stages)); `CourseRef::Source { program, stages, args }`: the course a mod's course builder makes of 1 to 64 stages, raced alone ([below](#a-course-a-program-builds)); `CourseRef::Series(series)`: 1 to 6 rallies of the program's stages and services, run one after another as the game's championship ([below](#a-series-of-rallies)) | an id that is not there; "the stage N is not there"; "the stage N (the list's stage K) is not there"; a rally the mode does not list; a whole rally in another mode than the rally mode, with two players or more, or with no opponents; a stage past what the stage choice shows of the rally; for `Source`, a builder that is not there or fails ([below](#a-course-a-program-builds)) |
| Players | 1 to 4 in the single rally, 1 or 2 in the time trial | "N players: the mode has 1 to M" |
| A player's car | a car id, or none (empty): the player's own car, the one chosen in the game (the car screen's `PickCar` lets the player choose) | "the car ... is not there" |
| Set-up | `setup`: any of the car's six set-up values, set after the event's own ([below](#set-up-and-gearbox)); not in the arcade | "the arcade sets every car up itself: it takes no set-up"; a place past 5, a place twice or a value past its most stops the program when the answer is taken ("sets a car up with a tyre of 6: it runs 0 to 5") |
| Gearbox | `gearbox`: `Manual`, `SemiAutomatic` or `Automatic`, or none (the player's own choice) | |
| Modifiers | `power`, `grip`, `brakes`: any figure from 0 to 65535 (thousandths of the car's own figure, 1000 is as it is; [behaviour at each end](#what-the-modifiers-do-from-low-to-high)); `durability`: 1 to 65535 (how well the car stands wear and hits, [below](#start-state-modifiers-and-opponents)) | "player 1: a durability modifier of 0: it may be 1 to 65535 thousandths of the car's own (a thousand is the car as it is); a car cannot stand nothing at all" |
| Start state | the gauges and the tyres' wear the car starts with (below) | "the gauge G at N: a gauge runs 0 to 100", "tyre 1 is 5 in the damage list and 6 in the tyre wear: say it once" |
| Opponents | 1 to 7 of the game's own cars and a skill 0 to 100 (below) | "N opponents, not 1 to 7", "an opponents' skill of N", "the opponent's car ... is a mod's: ..." |
| Conditions | `environment`: a `look` (another stage's, or a look file of the mod's) and a `fall` (rain or snow, 0 to 255), each or none (the stage's own), in every mode ([below](#conditions-a-look-and-a-rain-or-snow)) | "the stage N, whose look the race asks for, is not there"; "the mod M has no look file programs/x.look"; "the look programs/x.look of the mod M is N bytes, not the 8300 of a stage's settings"; a path that is not a `.look` file of the `programs/` folder stops the program when the answer is taken |
| Records key | empty (the course's own records), or the rally's own key written out (`RallyRecord::records_key`); empty alone for a rally the game makes for the race, which has no records | "the records key ... is not the rally's own (...)"; "the records key ...: a rally made of a list of stages has no records, so its key is the empty one" (for `Source`: "a course a program builds for the race has no records") |

### A refused start

A `StartRace` the game cannot start as described (an id that is not there, a mode the rally does not list, a field outside the limits, a stage with no record) is **not misbehaviour**: the reason is written to the log (`asked for a race the game cannot start: ...`), and the program is told in `race.refused` (`RaceRefusedIn { token, reason }`), which it answers with a verb of a pick (a notice, a page). The program goes on running and keeps its menu entries. A program that gave no function for `race.refused` gets the reason as a notice. The one answer not allowed is another `StartRace` (it would be refused without end): the program is stopped for it. The program is stopped, as before, for what only a program that breaks the rules does: a verb outside its rights, a malformed reply, an id of its own page or entry that is not there.

### A whole rally

Any rally in the `Rallies` query runs whole: the game's six (`game:N`) with their own section of the championship, and a mod's rally (`modid:name`, one to six stages) with a section made of its stages (the welcome, a service area after each pair of stages, the end), with its own stages, the stages a mod adds and its own best-times slots, so a mod's play never writes the game's own best times or record holders. There is no welcome picture for it, as the Single rally page shows none. A rally of drives (a course a program builds) is raced one drive at a time. Only an id that is not there is refused.

`CourseRef::Rally(id)` with `Mode::SingleRally`, one player and the opponents runs the rally the way the game's
championship runs one section: the stages in order, the **service** between them where the championship has one (the
championship's own service screen: the player repairs the car within its time), and after each stage the
championship's **results** (the stage times of the player and the rivals, ranked, in the player's class and
overall), the **overall standings** over the rally so far and the review menu, until the last stage's results and the
rally's own final standings (class and overall), where it ends: the championship's season pages (the class and the overall
championship over all six rallies) are not shown for a program's rally. The field is the program's: the `opponents` become the drivers of the rally (their cars, a
time on each stage from the stage's class times and the skill, as the single stage's field), in the player's class,
and the championship's own drivers are the game's again afterwards (the results pages show the field and the player, a few rows, not the championship's two hundred; a car of the game's lowest class races in the first class, as the championship's overall results are of the classes from the first). Nothing of the rally is saved as a championship
(the review has no save item) and its times are not the game's records: a rally of the game's stages enters nothing, a rally of a mod's own stages enters its stage times in the mod's own best times (shown on the best-times page after a stage, kept with the mod's records), never in the game's. Leaving the rally (the review's quit, the
Escape of the results) or a stage with no result (retired, crashed out, left) ends it. The splits of each stage rank the
player against the field as the championship's do: against the very times the stage's results then show (the place on the screen while driving is the place the results give).

The program hears of it with the race events: `race.started` before each stage (`StartedIn.stage` from 1 and
`stages`: an entry fee is paid when `stage` is 1), `stage.finished` after each stage with the player's `position`
among the field on that stage, and `rally.finished` when the rally is over, with `RallyFinishedIn::Rally(RallyResults)`:
`outcome` `Finished` with the player's **final place among the field by the rally's total** (`position`) and the
**total** (`total_ms`), or, for a rally not finished, `Quit`, `Retired` or `CrashedOut` with no place and no total
(`stages_finished` is how many stages were finished, `stages` how many the rally has). `race.finished` is not sent for a whole rally. The `damage` the last event tells is the car's state
after the last stage run, to be handed on as the next start state.

**The service by the program.** A program that gave a function for `rally.service` has the service between the stages in its own
hands: where the championship's service screen would be, the game calls the handler with `ServiceIn` (the rally's `token`,
the stage just run from 1 and the rally's `stages`, `seconds_available`: the seconds of repair the game's service allows, the
figure its own service area calls the time available, the 14 `parts`, each with its `damage` 0 to 100 and the `seconds`
the game's service area would take to repair it, 0 for a part that needs nothing, the six `setups` and the four `flat_seconds`:
what changing the gear ratio, the tyre, the ride height and the stiffness takes, whatever the change). The parts, in order:
engine, body, exhaust, electrics, turbo, lights, cooling, steering, clutch, suspension, differential, brakes, gearbox, tyres.
The handler answers `OpenPage(n)`: the program's page `n` is shown on the page screen (over the page the rally was started
from, which comes back after) and the player works it as any page; `RepairParts(mask)` and `SetSetup` from its `page.event`
act on the car at once. The game keeps the account of the work (`rc2k_program::service::Account`, shared with the program so
both add up the same): each part repaired counts its seconds once, a setup that is not as the service found it counts its
item's time (the gear ratio's is the gearbox's, the tyre's the tyres'; brake balance and steering are free), and
work past the time allowed **plus 900 seconds** is refused (the program is stopped, as for any verb it may not use). Going
over the time allowed is permitted as in the game's service area: the stage after starts with **10 seconds added for each
minute begun over** (`rc2k_program::service::penalty_seconds`; the area's own rule), which shows in that stage's time and so in
the rally's. Anything the work is charged is the program's. The page's last `ClosePage` (or Escape) ends the service
and the rally goes on with the car as it was left. `Nothing` is no service at all. When the rally's own program answers with a message (`ShowMessage`) in place of a page,
the message is shown and there is no service. Programs given the event with `Races::All` are told of every service too;
what they answer is a notice at most (`ShowMessage` or `Nothing`), never a page or a repair. A program with no
`rally.service` function gets the game's own service area as before. [Sample: career test](Sample-career-test) is the example.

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
| `SeriesRally::name` | the rally's name on the game's screens (stage details, stage pages, results): a `text:` key or the words, at most 64 bytes. |
| `SeriesRally::picture` | its welcome picture, shown before its first stage as the game shows a rally's sponsor picture: a PNG of the mod's `programs/` folder, 800 by 600 (another size is stretched). None: no welcome for that rally. |
| `SeriesRally::speech` | the speech played on its welcome screen, as the game's co-driver names its own rallies there: a WAVE sound of the mod's `programs/` folder, PCM, mono, 16 bits, 8000 to 48000 samples a second (the game's own are 22050), at most 8 MiB (`MAX_SPEECH_FILE_BYTES`). It needs `picture` (no picture, no screen to play it on: refused). It may be given in several languages: `lang/pt/programs/forest_speech.wav` is the Portuguese of `programs/forest_speech.wav`, played to a player whose game is in Portuguese ([Speeches in several languages](Mod-texts#speeches-in-several-languages)). None: a silent welcome. |
| `SeriesRally::logo` | its head over its column of the championship tables, drawn 48 by 96 pixels where the game's rally logos stand. None: no head. |
| `SeriesRally::finish_scene` | which of the game's finish scenes (the car driven up a rally's finish ramp) ends the rally when the player wins it, and the series after its last rally when the player leads: `Some(n)` the game's rally `game:n`'s, n 0 to 5; none: the one of the game's rally at the same place (the series' first rally ends at `game:0`'s). The scenes are the game's, with its rallies' banners. |
| `SeriesRally::legs` | `Leg::Stage(StageRef)` and `Leg::Service { minutes }` in order: 1 to 6 stages, a service only before a stage (not two in a row, not after the last stage), 1 to 99 minutes each. |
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
[Showing the game's screens](#showing-the-games-screens)) and then a car choice for each player (`CarPicker::player`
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
kept states on the load screen ([The load screen's Mods pages](#the-load-screens-mods-pages)) so the player finds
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
table among the mod's (1 to 64 bytes of `a-z 0-9 _ - . /`, as a records key; two series of one key share it), and
`title` (a `text:` key or the words, 1 to 64 bytes) is kept in the player's language at the series' end.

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

Refused (`race.refused`, the reason in words): a mode other than the single rally, opponents, no player or more than
four, a records key, a stage that is not there, a car of a class the series does not race, a picture the mod has not or
that is not a PNG of a size the menus take, a speech the mod has not or that is not a WAVE the game plays (PCM, mono,
16 bits, 8000 to 48000 samples a second, with samples), and a `resume` that is not a state the game made. A series
outside the limits above (a speech that is not a `.wav` path of `programs/`, or a speech with no picture) stops the
program when the answer is taken.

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
course builder of the mod roads: the mod roads is not switched on"), a number no stage has, the arcade, a records key
that is not empty, and a builder that fails or is stopped ("The course of Race probe could not be built: ..." with the
builder's reason). A `program` over 64 bytes, no stage or more than 64, more than 16 numbers, and a number's name that
is not 1 to 64 lower-case letters, digits and `_` or is given twice stop the program when the answer is taken.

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
a status, any words. A car with `choosable: false` is shown with its `reason` (up to 48 characters, or the game's own
"This car cannot be chosen." when it is empty) in the grey font in place of the note, and Enter on it tells the reason and
stays on the screen. Every text may be a `text:<key>` of the mod's texts, in the player's language like any text of a
page. The keys, the pad and the mouse are the screen's own (left and right turn the carousel, Enter chooses, Escape
leaves); the gearing button is the screen's too and changes nothing for the program.

The screen's outcome is the event `car.picked` with `CarPickedIn { token, car }`: the chosen car's id, or `None` when the player
left with Escape. The program answers with any verb (a purchase is a `Nothing` after it has changed its store; an
`OpenPage`, a `ShowMessage`, another `PickCar` are as good). The normal car choice of a single rally, a championship or a
network game is as it was: a screen with no picker open draws no note and Enter takes the car.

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
The table is kept in the replay as it always was.

**Records.** A race with a modifier, a start state or opponents is not the game's race of its rally: its time is not
entered in the stage's best times, does not qualify for them and shows no best-times page (lines say so in the log). The program has the time in the results.

The race starts at the rally's first stage, through the menus' own flow, as the command line's `--mode`, `--stage`
and `--car` start one: its records and its replay come out as any race's.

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

`rally.finished` takes a `RallyFinishedIn`, one of two things. `Rally(RallyResults)`, for a whole rally a program started: `token`, `outcome`, `stages_finished`, `stages`, `position` and `total_ms` (both 0 unless every stage was finished), and the `retirement`, `damage` and `tyre_wear` the last stage driven left. `Championship(ChampionshipResults)`, for the game's own championship (told only to a program that asked for all races): `players`, the row of each player in the final standings (`StandingRow`: the place in its class and the points), as topic `Standings` answers them.

The cars told are the local players' (the first car is the one `outcome` is for, never the computer's rivals), at most 16 times at splits for each, and cars with equal times share a place. `race.finished` goes by the race's kind: every race that is not a championship's stage is the whole event. A replay and a network race send no event.

The answer may be `Nothing`, `ShowMessage` or `OpenPage` (any other verb is refused: "which a notice cannot do yet").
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

## The program's own store

An interface program keeps what must outlive the session (a player's progress, a count, a choice) in its own store:
keys and values it writes with `store_put` and reads with `store_get` ([The API](Program-API)). The game keeps the
store in a file of its own, `var/mods/<mod id>/store.rc2m`, one for each mod id; a program never sees a path and
sees no other mod's store. The file names the mod (its name in `mod.toml`) that wrote it. A mod keeps its data when it
is updated, so a store belongs to the id, not to one copy of the mod; but if a mod of another name but the same id
opens a store, the game uses it and tells the player in a notice (naming both mods) once, and writes the new name, so
two mods that clash show it and one of them can take another id. A file written by an older game has no name and
belongs to the first mod that opens it. The file stays when the mod's files are taken out of `mods` by hand; "remove a mod" on the mods page deletes it with the rest of what the game keeps for the mod ([Mods](Mods#what-the-game-keeps-for-a-mod)).

| Rule | Value |
| --- | --- |
| A key | 1 to 64 bytes of `a-z`, `0-9`, `_`, `.`, `-` |
| A value | at most 16 KB |
| Keys in a store | 256 |
| Keys and values in all | 64 KB |
| Writes (`store_put`, `store_delete`) in one call | 64 |

Anything over a limit is answered with an error code (`BadArgument` for a key, `TooBig` for a size, `Quota` for the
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

## Pages

A page is data: a title and widgets, laid out by the game in its own style under the mod's name. No text input.
A program makes its pages when the game asks (`page.build`, given the page's number) and opens one with the verb
`OpenPage(n)` from the pick of its entry, from a change on a page or from a result event.

| Widget | Fields |
| --- | --- |
| `Text` | a paragraph |
| `List` | items `ListItem { label, value, enabled, token }` |
| `Choice` | `token`, `label` (may be empty), `options` (1 to 64), `selected` |
| `Toggle` | `token`, `label`, `on` |
| `Number` | `token`, `label`, `min`, `max`, `step`, `value`, `decimals` (0 to 6) |
| `Slider` | `token`, `label`, `min`, `max`, `step`, `value` (whole numbers, `min` below `max`) |
| `Button` | `token`, `label` |
| `Entry` | `token`, `label`, `text`, `max` (1 to 24 characters; `text` no longer than `max`): a text the player types |
| `Ask` | `token`, `label`, `question`: a row that asks a yes or no question when picked |
| `Picture` | `source`, `rows` (2 to 8): a picture laid over that many rows of the page; `source` is `Own(file)`, a PNG of the mod's own `programs/` folder (`programs/car.png`), or `Slide { car, number }`, picture `number` (1 to 99) of car `car` (0 to 23) of the game's car slideshow, or `Stage { place, country }`, the picture the stage page lays for a stage (`place`: a game stage's course number, 41 to 26 as the stage records give them, or a mod's stage from 1000 on): a stage of the game its route map, a mod's stage its own menu picture or else its base stage's route map, with `country` the game's map of the country under it as the stage page shows it |
| `Carousel` | `token`, `items` (1 to 12: `caption`, `source` as a `Picture`'s, or `Car(number)`, a car of the game's from 0 to 255 whose 3D model turns on the ring as the car choice's cars do, drawn by the game's own car drawing; the cars the mods in force add count, and a number of no car in force refuses the page; a `Car` is no `Picture`'s source), `selected`, `rows` (2 to 8): a choice among pictures. The chosen item's picture is laid over `rows` rows of the page as a `Picture` is, and while the row is the one chosen its caption is on the caption button at the foot of the screen with the arrows (where the page arrows' rows caption goes otherwise); left, right and Enter step to the next or the item before, round the ends, and tell the program (`Index`, the item's place) with the page built again. A carousel mixes pictures and cars in one ring, and counts as a picture (a page holds two pictures and carousels together) and is refused on a layout other than the list's. The ring stands where the car choice's does, and the items stand on it: the chosen one in front, the one before and the next beside it and a little behind, and a key turns the ring to the next or the previous at the menus' own speed (with their click), the one that arrives coming forward as the one that leaves goes back; every item's picture is read when the page is built |
| `Divider` | no fields: ends the page's header (at most one to a page) |
| `Backdrop` | `style` (`Panel` or `Frame`; at most one to a page, no row): puts one of the game's see-through blue backdrops behind the page, tinted into the page's background so the page's pictures lie over it. `Panel`: the whole page but the middle of the bottom bar, as the service area's and results pages have it; `Frame`: the two-column pages' top bar, side bars and bottom bar, and, on a page with the `Columns` layout, the rule between the columns. Either leaves the black title band at the top and the black bar along the bottom of the menus' picture as they are |
| `Layout` | `layout` (`List`, `Results` or `Columns`; at most one to a page, no row): how the rows are laid on the screen. `List` is the default, the mods' own list screen (its first row where the game's settings lists start). `Results` sets the rows as the game's results and standings pages do (the first row, a table's head, where the game's results pages have their heads, a row each 23 pixels, a table running from the left margin to the right, the `Panel` backdrop behind unless the page names one). `Columns` sets the screen's ten rows in two columns as the game's two-column pages do (the first five down the left column, the rest down the right, the first row where the game's saved-games page starts its names, a rule under each row, the `Frame` backdrop behind unless the page names one). A page with a `Picture` has the `List` layout (a picture lies over the list's rows: another layout with one is refused) |
| `Fact` | `label`, `value`: a line that cannot be changed |
| `Heading` | a line of text in the game's heading style, over the rows that follow |
| `Gauge` | `label`, `value`, `max`: a bar, filled to `value` of `max`, that cannot be changed |
| `State` | `token`, `enabled`, `highlight`, `tick`, `help`, `tip`: how the widget, list item or table row with that token is shown (not a row itself) |
| `Table` | `columns` (1 to 6: `head`, `weight` 1 to 8, `right`, `kind`, `colour`), `rows` (`cells` as many as the columns, `highlight`, `token`) |

A `Picture` takes its `rows` rows (blank, never picked) and the game draws the picture over them at the left, as large
as the rows' height and 320 pixels of width allow and in the picture's own proportions (a PNG of 8 bits a channel, with or without an alpha channel: a pixel's alpha lets the page show through, and no colour is clear in its place; the game's own slideshow pictures keep the game's pictures' magenta as clear). A picture never straddles the end of a screen of a long page: when the screen's last rows would cut it, the page puts blank rows before it, so that it starts the next screen (a picture in the header stays in the header). A page holds at most two pictures, a file may be at most 8 MiB and 2048 pixels on a
side; a picture whose file is missing, is not a PNG, or is too large stops the program with the reason (the mod's
page of refusals), and a page with a picture outside `programs/` or a number out of range is refused when it is built. A picture is drawn on
the screen where its first row is: on a page of several screens put it in the header (before the `Divider`) or at a screen's
start, since the rows a screen cuts off from it are blank on the next. The stage editor's panel names a picture in text.

A `State` names a token that a widget, list item or table row has (once; otherwise the page is refused): `enabled: false`
makes the row grey and the moves pass it (any widget), `highlight` draws it in the player's own row's colour (a table row in the own row's font of the game's tables; any other row in its own size, the menu rows'), `tick` draws a
switch as the options checklist's tick or cross instead of "on" and "off", and a non-empty `help` replaces the keys' line
under the rows while the row is the one chosen. A non-empty `tip` is the **tooltip** of the row's control: the stage
editor's panel (a mode's section, [Program editor modes](Program-editor-modes)) shows it, wrapped, when the pointer rests on the button,
switch, number, slider, entry, choice, question or list or table row, in the style and after the delay of the editor's own tooltips;
the game's own screens have no pointer and use `help`. Leave it empty for none. It is a paragraph of at most 240 characters
(no new line, nothing a screen could be fooled by, as any text), is not counted in the page's text bytes, and may be a `text:<key>`
of the mod's texts. A tip over the length refuses the page. Say first what the control is for, then at most a sentence or two
more (what it does with what is picked, what is kept); a button whose label says it all (Apply, Delete, Cancel) needs none.

```rust
Widget::Button { token: BARRIER, label: "Barrier run here".into() },
Widget::State {
    token: BARRIER,
    enabled: true,
    highlight: false,
    tick: false,
    help: String::new(),
    tip: "Makes a run of crash barrier along the road beside the picked face.".into(),
},
``` are the page's own setting marker, drawn on every
choice, switch and number row.

A column's `kind` is `Text`, `Flag`, `Car` or `Figures`: in a `Flag` column each cell is a nationality's number in decimal (0 to 39) and in a
`Car` column a car's number (0 to 255: the game's cars are 0 to 33, then come the cars the mods in force add, in the order the
car list has them), and the game draws the flag or the car's picture the way its own tables do (for a car that a mod added, the small
picture its `[pictures] results` gave, else its model's). A cell that is not a number in range makes the page refused when it is built,
and a page that names a car that is not in force (a number the car list does not reach) is refused when it is shown, with that reason.
A `Figures` cell is the figures of a time or a speed (1 to 12 of the digits and `: . , -`) and, after a space, a unit
(`1:02.31`, `143 km/h`): the cell is drawn in the table's font, the column always ending its cells (and its head) at its right edge so
that the figures of every row line up.
A column's `colour` is `Plain` (the tables' usual text), `Own` (the colour of the player's own row) or `Grey` (the grey of
a row that cannot be used); the texts of a highlighted row are always in the own-row colour, and the head is not
coloured.
A table's columns share the width by their weights; a column with `right` ends its cells at its right edge (times,
points), the others begin them at its left. A row with a nonzero `token` can be picked (the program is told the row's place
in the table); a row with `highlight` is drawn in the colour the game gives the player's own row in its tables. A gauge's
`value` is 0 to `max`, `max` above 0. A table's rows count as list items against the 512 and their cells as text; tokens
of the rows are unique within the table (0 is no token).

A number's `min`, `max`, `step` and `value` are whole counts of the least unit shown: 12.50 with 2 decimals is 1250. A
page has at most 64 widgets, 512 list items in all and 4096 characters of text; labels are at most 64 characters; the
tokens are unique in the page. The same widgets are the stage
editor's panel sections ([Program editor modes](Program-editor-modes#tools-commands-panels-and-overlays)), where they are shown.

### Texts of a program

A program's texts may be keys of the mod's own texts ([Mod texts](Mod-texts)): a text that begins with `text:` is replaced by
the host, in the player's language, before the game uses it. This holds for a page's title and the labels, values,
options, paragraphs and tooltips of its widgets, for a menu entry's label and the reason of a locked entry and for the text of `show_message`; the program learns
nothing of the language and reads no file. A key no language of the mod has makes the reply refused (the program is told
nothing, and counts it as a failed reply). A key is a whole text; a text that holds figures follows its key with the figures
after `|`s, `text:over|30|0:20`, and the text's `{0}`, `{1}` ... are replaced by them in order (`"{0} s (over {1})"` in
English, `"{0} s (acima de {1})"` in Portuguese), so a word order of the player's language is the language file's to give. The
figures are plain, not keys. The texts of a HUD piece's draw list and the texts a `TextWidth` ask names are looked up too (the plate
behind a label is then sized to the words of the player's language): each key is looked up once and kept while the
program stays loaded, so a frame costs nothing more; the words must be what the game's fonts can draw (ASCII and Latin-1, at
most the length of a drawn text), else the list is refused, naming the key. A label and its number are two texts
(a key is a whole text). The debug section's texts are not looked up. The protocol is not changed:
a program built for an earlier game works, its texts being plain. The `rules::fit` of a program that cuts labels must leave a
`text:` key whole.

### The page screen

A page is shown on a list screen in the game's menu style and font (the one the Mods page uses): the page's title at
the top right with the line "mod: <the mod's name>" under it (a page cannot pass for the game's own), then a row for
each line of the widgets, ten rows to a screen, the rows well in from the left edge, on a clean blue backdrop (the `Panel`,
unless the page names another). A page of more than one screen
has the game's **page selector**, the range button with an arrow at each end that the game's results pages have, above
**back** on the right: it shows the screen's name (the text of the heading that starts the screen, when one does) or
"Page 2 of 3", takes
the cursor, and its left and right keys (or the pad's) turn the screens back and on, Enter on it turns them on; a page of one
screen has none. A page the player leaves (back, or a page opened over it) is found again as it was left: the same screen with the highlight on the same row. Left and right on a row they
change nothing on (a line to pick, a button, an entry, an ask) turn the screens back and on as well, round the ends; a page of one
screen does not turn, and a switch, a choice, a number or a slider keeps its own left and right. A table with its heading
(a `Heading` widget right before it) is kept whole: when a screen's end would cut it, it starts the next screen, as a picture
does (a table of more rows than a screen holds is cut where it must be). The **back** button and Escape both go one page back
(the page that opened this one), and leave the pages from the first. The highlight starts on the
first row that can be worked.

| Widget | Row | Keys |
| --- | --- | --- |
| `Text` | its lines, cut to the row's width (a blank line stays a blank row) | none: the moves pass it |
| `Fact` | label on the left, value on the right | none: the moves pass it |
| `List` | a row for each item: label, value | Enter picks the row (`page.event` with the item's token and its place in the list, `PageValue::Index`); a row with `enabled: false` is grey and the moves pass it |
| `Button` | its label | Enter (`PageValue::None`) |
| `Toggle` | label, "on" or "off" | Enter, left or right turn it over (`PageValue::Bool`) |
| `Slider` | label on the left; on the right a bar as the game's own sliders (the volume page's, the service area's setup bars) filled to the value's place between `min` and `max`, and the number beside it | right: up one `step`, left: down one, held at `min` and `max` (`PageValue::Int`); Enter does nothing |
| `Choice` | with a `label`: the label, and the selected option on the right; without: the selected option and "n/m" | Enter and right: the next option, left: the one before, round the ends (`PageValue::Index`) |
| `Entry` | label on the left, the text on the right | Enter starts the typing: the text with a `_` after it, characters typed (up to `max`; the game's own name fields' keys: Backspace takes one off, Delete clears, Escape gives up, a controller's on-screen keyboard as in the name fields); Enter ends it and tells the program the text (`PageValue::Text`) |
| `Ask` | label on the left | Enter puts the question in place of the rows, in the font of the game's own questions, with the answer chosen on the game's arrow button below it (no to begin with, as the game's "leave?" question shows it); the arrow keys turn it between yes and no, Enter answers with the one shown, the first key of the game's yes or no word answers at once, Escape answers no; the answer is told to the program (`PageValue::Bool`) |
| `Heading` | its text in the game's box-text font | none: the moves pass it |
| `Gauge` | label on the left, the bar of the sound page's volumes on the right | none: the moves pass it |
| `Table` | a head row (small font), then a row of cells for each table row (flags and car pictures where the columns say so); a highlighted row in the font of the player's own row in the game's best-times pages | Enter picks a row that has a token (`PageValue::Index`, its place in the table); the others are passed |
| `Number` | label, the number with its decimals ("12.50") | right: up one `step`, left: down one, held at `min` and `max` (a key that changes nothing tells the program nothing); Enter: up, and from the top round to `min` (`PageValue::Int`) |

A page may have a **header**: the widgets before its `Divider` are shown on every screen of a page of more than ten rows
(a service page can keep the time left and the penalty so), and the other widgets are shared among
the screens in the rows the header leaves (ten less the header's). A header too tall to leave three rows for the rest is
shown as any widgets are.

The pad works as the keys (the d-pad moves, the south button is Enter, the east button Escape); the game's menus take no
pointer, so the page does not either.
Escape closes the page shown (from the first page it leaves, as the bottom-left button does at any time: back to
the rally modes menu, or to the options from the Mods page). After
**every** change the program answers with its verb, and the game asks it for the page again (`page.build`), so what the
program says drives what is shown: a program that ignores a change shows the same page. The verbs on a page:

- `Nothing`: the page is built again.
- `OpenPage(n)`: page `n` is put on top of the open ones and shown from its first row. A page that is open already is gone
  back to, closing those opened after it (so a program that opens its home page from a deeper one does not pile pages up);
  16 pages at most.
- `ClosePage`: the page shown is closed and the one under it built again; when it is the first, the pages end and the
  rally modes menu (or the mod's entries on the Mods page) is shown.
- `StartRace`, `ShowMessage`, `SetOwnSetting`, `OpenEditor`: as from a menu entry; after a race the page is built again,
  and the page a result event asked for (`OpenPage` from `race.finished` or `rally.finished`) is shown on top. A race started from a page
  ends back on that page, also when the player chose the main menu on the race's own screens: after the race's own
  result screens (the times, the review menu with the replay offer) the player is on the page, never in the single stage's
  next round (its stage choice is not offered again).
- `OpenModSettings`: refused.

An entry of the mod's page in the Mods list can open pages too (`OpenPage` from its pick); Escape from the first page
goes back to the entries. The sandbox limits hold: a `page.build` or `page.event` call is a menu call (20 million
instructions, 0.5 s, 256 KB), the page has at most 64 widgets, 512 list items and 4096 characters of text, and a program
whose page is refused is stopped with the reason.

### Starting races and the pages after them

[Program examples: starting races and handling what comes after](Program-race-examples) has the calls for each
mode (single rally, time trial, a whole rally, arcade) and for the pages after a race (results, a retired car, the
ranked times, the records).

### The widgets gallery

`mods/widgets_gallery` (program: `tools/programs/widgets_gallery`) is a sample mod whose one
page, picked as "Widgets" in the rally modes menu, shows every widget once, each labelled with what it is, with pages
for the results layout, the two-column layout and a picture carousel, to be looked at beside the game's own pages,
and a page "Game screens" whose buttons show the game's own question and welcome picture screens with the mod's words
and picture ([Showing the game's screens](#showing-the-games-screens)).

## Showing the game's screens

A page is the program's own: the game lays out its widgets. A **game screen** is one of the game's own screens, shown
with the program's words or picture in place of the game's. It looks and works as it does in the game, and a line in
its top right corner, under the title, says whose it is ("mod: Widgets gallery"), as on a page: a mod's screen never
passes for the game's.

The verb is `ShowScreen(ScreenSpec { token, screen })`. `token` is any number of the program's; it comes back when the
screen closes. `screen` is a `GameScreen`:

| Screen | What the program gives | The game's screen it is | Answers |
| --- | --- | --- | --- |
| `GameScreen::Question(Question { title, text })` | the title (up to 32 characters, empty for none) and the question (1 to 64 characters, one line) | the "are you sure?" screen the game asks on before the player leaves a championship: the game's background, the question in the middle, the yes / no selector under it, starting on no | `Yes`, `No`; `Back` for Escape |
| `GameScreen::Picture(PictureScreen { picture, title, speech })` | the picture (a `PictureSource`, as a page's), the title and the speech | the welcome screen of a championship's rally: the picture stretched over the whole screen (800 by 600 menu pixels; the game's title bar is drawn over its top 85 rows), with the speech played as it opens (a WAVE of the mod's `programs/` folder, as `SeriesRally::speech`; none: silent) | `Continue` for Enter; `Back` for Escape |
| `GameScreen::Players(PlayersScreen { title, fewest, most, split_screen })` | the title, the fewest and most players (1 to 4, the fewest first), and whether the split screens are offered (refused when `most` is 1) | the single rally's ring of helmets, with the numbers of players taking turns from `fewest` to `most` only, and with `split_screen` the split screens of two to four within them (for a series on one split screen) | `Count(n)` for Enter on players taking turns, `SplitScreen(n)` on a split screen; `Back` for Escape or the way back |
| `GameScreen::Ring(RingScreen { title, items, start })` | the title, 1 to 64 `RingItem { label, object, locked }` (the label, the item's object as an entry's, `Some(reason)` for one that cannot be taken) and the item in front at first (from 0) | the rally modes menu's ring with the program's items in place of the game's objects, the label of the item in front at the bottom, and the way back | `Index(i)` for Enter on item `i` (a locked one plays the "closed" sound); `Back` for Escape or the way back |
| `GameScreen::ChooseStage(StageChoice { title, rallies, backwards })` | the title, 1 to 64 rallies by their ids (`game:0`, `modid:name`), each once, and whether the stages may be driven backwards | the single rally's stage choice: the map, the length, the surface and the best times of the stage shown, its rally row turning through the program's rallies only; with `backwards` false the set row does not change | `Stage(StageRef { place, backwards })` for Enter, the stage as `CourseRef::Stage` takes it; `Back` for Escape, without the "leave?" question |
| `GameScreen::StageDetails(StagePage { title, stages, heading, start, weather, note, records })` | the title, 1 to 64 stages (`StageRef`), the line over the stage (required: 1 to 48 characters), its start (minutes after midnight, 0 to 1439), the weather's words (up to 64 characters, one line), the description (up to 320 characters, line breaks allowed) and whether the best time and top speed are shown; an empty weather or description, or `None` for the start, leaves the stage's own | the championship's page before a stage: the stage on the map with its start and finish, its time and length, its surface and weather, its description, its best time and top speed. With one stage it is the page with the "continue" button; with more it is the page the service area opens, whose heading button's arrows (Left, Right) turn through the stages | `Continue` for Enter; `Back` for Escape, without the "leave?" question |
| `GameScreen::Results(ResultsTable { title, heading, subheading, points_heading, rows })` | the title (required: 1 to 32 characters), the line over the table (required: 1 to 48 characters), a second line under it (up to 48 characters, empty for none), a points column's head (`Some`, 1 to 16 characters; `None` for none) and 1 to 256 `ResultRow { name, nation, car, time, marked, points }`: the driver's name (1 to 31 characters), the flag's number (0 to 39), the car's id (a car in force: its small picture is drawn), `ResultTime::Time(ms)` (up to just under ten hours), `ResultTime::Retired` or `ResultTime::NotFinished`, whether the row is drawn in the marked colours, and the points (up to 99999, shown only with a points column). Without a points column the rows with a time come first, fastest first, the rows without one after them; with one, the rows are in the program's order | the championship's results of a rally: ten rows to a page, each with its place (1, 2, 3 down the list), flag, name, car, time and gap to the first row ("retired" or "did not finish", in the player's language, for a row without a time), or with a points column the row's points in the gap's place; the page selector under the table turns the pages | `Continue` for Enter on "continue"; `Back` for Escape, without the "leave?" question |
| `GameScreen::PlayerResult(PlayerResult { title, heading, subheading, name, nation, car, time, top_speed })` | the title (required: 1 to 32 characters), the line over the page (required: 1 to 48 characters), a second line under it (up to 48 characters, empty for none), the driver's name (1 to 31 characters), the flag's number (0 to 39), the car's id (a car in force), the time in milliseconds (`Some`, up to just under ten hours; `None` for no time) and the top speed in tenths of a mile an hour (`Some`, up to 500 miles an hour; `None` for none) | the single rally's result after its stage: under the game's labels "driver", "time" and "top speed", the flag, the name and the car's small picture, the time and the top speed in the player's units ("retired", in the player's language, and no top speed for no time) | `Continue` for Enter; `Back` for Escape, without the "leave?" question |
| `GameScreen::Banner(Banner { title, text, second_line })` | the title (up to 32 characters, empty for none), the words (required: 1 to 64 characters) and a second line (up to 64 characters, empty for none) | the arcade's "level lost" screen: the words in the game's large letters in the middle of the results background, the second line under them as on the game's own banner, each cut to the screen's width | `Continue` for Enter; `Back` for Escape |
| `GameScreen::PlayersResults(PlayersTable { title, heading, subheading, points_heading, rows })` | the title and the line over the rows (required, as a results table's), a second line (empty for none), the points column's head (`Some`, 1 to 16 characters; `None` for no points column) and 1 to 4 `PlayersRow { name, nation, car, time, top_speed, points }`: as a result page's driver, and the points (up to 99999, shown only with a points column). The rows with a time come first, fastest first | the results of the players of one stage: a row for each driver with its place ("1st", ...), flag, name, car, time, gap to the first row and top speed; without points the time trial's page, with them the single rally's page of three or four players | `Continue` for Enter; `Back` for Escape, without the "leave?" question |
| `GameScreen::BestTimes(BestTimesTable { title, heading, subheading, rows })` | the title and the line over the list (required, as a results table's), a second line (empty for none) and 1 to 10 `BestTimeRow { name, nation, car, time, marked }`: the driver's name, flag and car as a result page's, the time in milliseconds (required, up to just under ten hours) and whether the row is drawn in the marked colours. The best time comes first | the time trial's best times: a row for each time with its place (1, 2, 3 down the list), name, time, car and flag | `Continue` for Enter; `Back` for Escape, without the "leave?" question |
| `GameScreen::BestScores(BestScoresTable { title, heading, subheading, rows })` | the title and the line over the list (required, as a results table's), a second line (empty for none) and 1 to 10 `BestScoreRow { name, nation, car, score, marked }`: the driver's name, flag and car as a result page's, the score (the program's own figure, up to 9999999) and whether the row is drawn in the marked colours. The highest score comes first | the championship's best scores at its end: a row for each score with its place (1, 2, 3 down the list), name, score, car and flag | `Continue` for Enter; `Back` for Escape, without the "leave?" question |
| `GameScreen::Review(Review { title, next, leave })` | the title (required: 1 to 32 characters), the label of the next item (`Some`, 1 to 32 characters; `None` for no next item) and the label of the leaving item (required: 1 to 32 characters) | the single rally's review menu after its stage, by the turning object of the item in front: the program's next item, the game's "view replay", "save replay" and "options", then the program's leaving item. With no next item the menu starts on "view replay". The replay items act on the last race driven when the program started it ([below](#the-review-menu)) | `Continue` for Enter on the next item, `Leave` on the leaving item, without the "leave?" question; `Back` for Escape, without it too |
| `GameScreen::Itinerary(Itinerary { title, heading, rows, marked })` | the title, the line over the list (up to 48 characters), 1 to 13 rows, `ItineraryRow::Stage { name, metres, start }` or `ItineraryRow::Service { name, start }` (names up to 32 characters; a service's empty name is the game's own, "service area A", "B", ... in turn; lengths 0 to 1 000 000 metres, 0 for none; times in minutes after midnight), and the row in the marked colours (a stage's, from 0; `None` for none) | the championship's itinerary before a rally: the rows over the map of Britain, each stage numbered 1, 2, 3 down the list with its name, its length in the player's units and its start, each service with its name and time | `Continue` for Enter; `Back` for Escape, without the "leave?" question |

Every text may be a `text:<key>` of the mod's texts, in the player's language, and is cut to fit its place. The title
is drawn in capitals, as the game's own titles are. A `Picture`'s source is any `PictureSource` a page takes but
`Car` (a car's model is only a carousel's): a PNG of the mod's `programs/` folder, a slide of the game's slideshow, a
stage's route map. Its transparent parts show the game's menu background under it. The keys, the pad and the mouse
are the screen's own; Escape on the picture leaves it at once (the game's own welcome asks whether to leave the
championship).

The ring's items are checked as the rally modes menu's entries are ([The object of an entry](#the-object-of-an-entry)):
a car not in force, a picture that does not read, a model no mod adds stop the program. A ring turns as the rally
modes menu does, one item at a time, however many items it has. The stage choice's rallies must be there, raced in
the single rally, and rallies of stages: a rally of drives, or of a course a program builds, has no stages to choose
and stops the program. A screen of a choice changes nothing of the game's own choices: the next time the player opens
the game's own players, rally modes or stage choice, they are as they were.

A stage page's stages are those the single rally's stage choice offers: the game's stages, either way round, and the
stages of the mods' rallies of stages. A number no such rally lists ("the stage N is not one the stage choice offers")
stops the program. Each is shown as the game shows it on that choice: its map (a mod stage's own picture when it has
one), its length, surface and temperature, and, with `records`, its best time and top speed from the game's tables
(a stage driven the other way has that way's records, as the stage choice shows them). What the program gives replaces only its own line: the heading
over the stage (required, given to `StagePage::new`: the page never shows the name the game gives the stage's rally, and an empty heading stops the program with "shows a stage page with no heading, ..."; a `text:` key whose words are empty leaves the line blank), the start (the finish moves with it), the weather's words and the
description (wrapped into its box, as a mod stage's `description`). The stage's heading ("stage 2/6: ...") is the
stage's own. The game's speech for its stages is not played. The itinerary's rows are the program's alone: nothing of
them is read from a rally. On the stage choice, the stage page, the itinerary, the results table, the driver's result page, the players' results, the best times and the best scores the line "mod: ..." is at the top
left, where these screens have room.

A results table's words and rows are the program's alone: the game ranks nothing and reads no record for it. Its
title and the line over the table are required, as the game's own results always have them: a program's table never
shows the game's title or the name of one of its rallies ("shows a results table with no title, ..." or "... with
no heading, ..." stops the program). The column heads ("pos.", "driver", "time") are the game's. The rows are
numbered down the list; a row's gap is its time less the first row's, so the rows with a time must come first and
in order, each no faster than the one before ("... a time faster than the row before it ..." or "... a time after a
row without one ..." stops the program). The page opens on the ten rows that hold the first marked row, as the
game's results open on the player's page; Down moves to the page selector, whose Left and Right turn the pages, as on
the game's own results. A car not in force stops the program ("the car game:99 of its results is not in force").

With `points_heading` the table is the program's standings: the column of the gaps holds each row's `points` under
the program's own head ("Points", "Score", ... in its words), and no gap is shown. The game ranks nothing and works
out no points: the rows are numbered 1, 2, 3 down the list in the order the program gives them (by its points, say),
whatever their times, and a row's time is still shown. An empty head stops the program ("gives the points column of
its results table an empty head ...").

A driver's result page is the program's alone too: its title and the line over the page are required, as a results
table's ("shows a driver's result page with no title, ..." or "... with no heading, ..." stops the program); the
labels ("driver", "time", "top speed") are the game's. The top speed is given in tenths of a mile an hour, the game's
own figure for it, and shown in the player's units. A banner's words are required; its second line and its title may
be empty, as the game's own banner has no title.

The players' results take one to four rows, as the game's take its players. Their points are the program's: the game
works out none, and shows them under the program's own head ("Score", "Points", ... in the program's words), so a
mod's series gives its own points per row. Without a head the page is the time trial's, with no points column.

Best times are the program's list alone: the game keeps none of them and reads none of its own tables for it. Their
title and the line over the list are required ("shows best times with no title, ..." or "... with no heading, ..."
stops the program), and the times come in order, the best first ("gives best time 2 a time faster than the one before
it ..." stops the program).

Best scores are the same: the program's list and its own scores (the game works out none, keeps none and reads none of
its tables of best scores for them), the title and the line over the list required ("shows best scores with no title,
..." or "... with no heading, ..."), the highest score first ("gives best score 2 a score higher than the one before it
..." stops the program).

```rust
// The program's own best scores, the player's new one marked.
let mut mine = BestScoreRow::new("text:you", 0, "game:2", 112);
mine.marked = true;
let mut table = BestScoresTable::new(
    "text:best_scores_title",
    "text:cup",
    vec![BestScoreRow::new("Ada Lindqvist", 12, "game:0", 120), mine],
);
table.subheading = "text:all_classes".into();
Action::ShowScreen(Box::new(ScreenSpec::new(BEST_SCORES_TOKEN, GameScreen::BestScores(table))))
```

### The review menu

The review is the menu the single rally shows after a stage, offered for the program's own flow: its next item and
its leaving item are the program's ("Next stage", "Back to the cup", ... in its words: a program brings its own
labels, as it brings its titles), and the items between them are the game's, working as on the game's own review.
"View replay" and "save replay" act on the replay of the last race driven, when that race is one the program
started (`StartRace`): the player watches or saves it and is back on the review after. When the last race driven is
not the program's (it started none; the player has driven another race since, or watched a saved replay, which takes
the last race's place), the two items do what the game's own "view replay" does with no replay: a short pause and
the "closed" sound. "Options" opens the game's options. The program decides what each answer leads to: `Continue` to its next
race, `Leave` to wherever its flow goes on (the main menu, its page), `Back` (Escape) where it likes; the game asks
no "leave?" question on the program's review, so a program that wants one shows its own `Question`.

A review is the program's to show after its race: the race events may not answer with `ShowScreen`, so it comes from
the page the player is back on after the race, or from the answer to another screen (the program's results, say).

```rust
// After the program's stage: its review, with the next stage when the rally has one.
let mut review = Review::new("text:cup_review", "text:back_to_cup");
if stage < STAGES {
    review.next = Some("text:next_stage".into());
}
Action::ShowScreen(Box::new(ScreenSpec::new(REVIEW_TOKEN, GameScreen::Review(review))))
```

```rust
// The page before the program's next stage, in its own words; the best times left out.
let mut page = StagePage::new(vec![StageRef::new(62, false)], "text:cup_rally");
page.start = Some(7 * 60 + 45); // 7:45
page.weather = "text:cup_weather".into();
page.records = false;
Action::ShowScreen(Box::new(ScreenSpec::new(NEXT_STAGE_TOKEN, GameScreen::StageDetails(page))))
```

```rust
// The results of the program's own rally: two drivers, the player marked, and a car that retired.
let mut me = ResultRow::new("text:you", 0, "game:2", ResultTime::Time(3_995_010)); // 1:06:35.01
me.marked = true;
let mut table = ResultsTable::new(
    "text:results_title",
    "text:cup_rally",
    vec![
        ResultRow::new("Ada Lindqvist", 12, "game:0", ResultTime::Time(3_812_440)),
        me,
        ResultRow::new("Nils Berg", 12, "game:1", ResultTime::Retired),
    ],
);
table.subheading = "text:after_stage_three".into();
Action::ShowScreen(Box::new(ScreenSpec::new(RESULTS_TOKEN, GameScreen::Results(table))))
```

```rust
// The program's standings: the same rows ranked by its own points, under its own head.
let mut ada = ResultRow::new("Ada Lindqvist", 12, "game:0", ResultTime::Time(3_812_440));
ada.points = 18;
let mut me = ResultRow::new("text:you", 0, "game:2", ResultTime::Time(3_995_010));
me.points = 25;
me.marked = true;
let mut table = ResultsTable::new("text:standings_title", "text:cup_rally", vec![me, ada]);
table.points_heading = Some("text:points".into());
Action::ShowScreen(Box::new(ScreenSpec::new(STANDINGS_TOKEN, GameScreen::Results(table))))
```

```rust
// The player's result after the program's stage: 3:12.45 and a top speed of 98.7 miles an hour.
let mut result = PlayerResult::new("text:your_result", "text:cup_rally", "text:you", 0, "game:2");
result.subheading = "text:stage_one".into();
result.time = Some(192_450);
result.top_speed = Some(987);
Action::ShowScreen(Box::new(ScreenSpec::new(RESULT_TOKEN, GameScreen::PlayerResult(result))))
```

```rust
// The program's own best times of its stage: the player's 3:09.31 marked, first of two.
let mut mine = BestTimeRow::new("text:you", 0, "game:2", 189_310);
mine.marked = true;
let rows = vec![mine, BestTimeRow::new("Ada Lindqvist", 12, "game:0", 192_450)];
let table = BestTimesTable::new("text:best_times", "text:cup_rally", rows);
Action::ShowScreen(Box::new(ScreenSpec::new(BEST_TOKEN, GameScreen::BestTimes(table))))
```

```rust
// The program's rally as the game's itinerary lists it: a service, then two stages, the first marked.
let mut itinerary = Itinerary::new(vec![
    ItineraryRow::Service { name: String::new(), start: 8 * 60 + 30 }, // "service area A"
    ItineraryRow::Stage { name: "Quarry run".into(), metres: 8_400, start: 9 * 60 },
    ItineraryRow::Stage { name: "Forest loop".into(), metres: 12_750, start: 9 * 60 + 40 },
]);
itinerary.heading = "text:cup_rally".into();
itinerary.marked = Some(1);
Action::ShowScreen(Box::new(ScreenSpec::new(ITINERARY_TOKEN, GameScreen::Itinerary(itinerary))))
```

When the screen is closed the game calls `screen.closed` with `ScreenClosedIn { token, answer }`, and runs the verb
the program answers, as for a pick: `Nothing` takes the player back where the verb came from (the menu, or the page,
built again), and another `ShowScreen` shows the next screen of the program's own flow.

```rust
// In a page.event handler: the button "Reset" was pressed.
let mut question = Question::new("text:reset_question");
question.title = "text:reset_title".into();
Action::ShowScreen(Box::new(ScreenSpec::new(RESET_TOKEN, GameScreen::Question(question))))
```

and the function given to `handlers.screen_closed(screen_closed)` is told the answer:

```rust
fn screen_closed(closed: ScreenClosedIn) -> Result<Action, Failure> {
    if closed.token == RESET_TOKEN && closed.answer == ScreenAnswer::Yes {
        /* reset */
    }
    Ok(Action::Nothing)
}
```

What the game does not do:

- **Not now**: while a network game is set up, or a race is being driven, no screen is shown. The player reads why
  ("a game screen is not shown while a network game is set up"), the program is not called back, and it goes on.
- **Not after a race**: the race events (`stage.finished`, `race.finished`, `rally.finished`, `rally.service`,
  `series.progress`) answer notices only; `ShowScreen` from them is refused and stops the program.
- **Nothing kept**: a screen changes nothing of the game's. It is not in a replay, and the game's records and saved
  games are never written from it (a mod keeps its own state in its [store](#the-programs-own-store)).

The list of screens grows with the game (the results tables, the reviews, ...); a `match` over `GameScreen` or
`ScreenAnswer` needs a `_ =>` arm. [Sample mods: widgets gallery](Sample-mods) shows every screen from its page
"Game screens".

## Queries

A program may ask the game for read-only snapshots with `rc2k_program::guest::query::<Record>(&args, room)` during
`init` and during any call. The record type names the topic (`guest::query::<CarRecord>(..)` asks `Topic::Cars`; the
table is at `rc2k_program::query::Answer`), `args` is `QueryArgs::none()`, `QueryArgs::ids(&[..])` or
`QueryArgs::numbers(&[..])`, and `room` is the most bytes the answer may be. The answer is the topic's records, in the
game's order. On the wire it is a block of records; each record starts with its own version, and a newer version only
appends fields. The topics:

| Code | Topic | Answers | Arguments |
| --- | --- | --- | --- |
| 1 | `Rallies` | yes | ids (none: all) |
| 2 | `Stages` | yes | ids |
| 3 | `Cars` | yes | ids |
| 4 | `Modes` | yes | mode numbers (1 single rally, 2 time trial, 3 arcade) |
| 5 | `Settings` | yes: the mod's own settings (`guest::settings()` asks for all of them, to read by id: [reading a setting](Mod-settings#reading-a-setting-from-a-program)) | names |
| 7 | `TextWidth` | in presentation calls (not the course builder's); refused (-8) until the game has its fonts | the texts as ids, and the font as the one number |
| 8 | `ServiceTable` | in presentation calls; a car of the game only | the car's id (`game:N`): its service table (`rc2k_program::service::ServiceTable`): for each of the 14 parts the seconds of repair at the least damage and at the most, and the four flat times (gear ratio, tyre, ride height, stiffness) |
| 9 | `Mods` | in presentation calls | none: every mod installed, in the Mods page's order (`ModRecord`: id, name, version, author, the switch, whether its files are in use) |
| 10 | `Records` | in presentation calls; a table the game has not read is refused (-8); a stage no rally of stages in force lists is refused (-3) | two numbers: the table (0 the best scores, group 0 to 4; 1 the arcade levels' scores, level 0 to 6) and its group; or four numbers for a stage's best times ([below](#a-stages-best-times)): 2, the stage's number, 1 for backwards (0 forwards), the list (0 a rally's times, 1 the time trial's). The table's first ten rows (`RecordRow`: name, figure (a score, or a time in hundredths), nationality 0 to 39, car id, whether it is the player's own new entry) |
| 11 | `Standings` | in presentation calls; refused (-8) while the game holds no championship history | none, or one number, the class (0 to 3) to keep: a row for each driver (`StandingRow`: place, name, nationality, car id, class, player's, the six rounds' overall points and their total, the six rounds' stage points and their total) |
| 12 | `Ranking` | in presentation calls; refused (-8) while the game holds no ranked times | none, or the class to keep: the ranked times of the race or rally the game shows now (`RankingRow`: place, name, nationality, car id, class, player's, the stage time and the time over the rally, in hundredths of a second; a driver with no result, retired or left, has `NO_TIME`, 3 600 000, in both) |
| 13 | `ArcadeLevels` | in presentation calls | none: the arcade's levels in the level choice's order (`ArcadeLevelRecord`: the level as `CourseRef::ArcadeLevel` names it, its name, how many stages it has, whether it is open now, the records key a race of it names) |
| 14 | `GameOptions` | in presentation calls | none: every option of the game's options pages a program may set, with its value now (`GameOptionRecord`: name, group (0 gameplay, 1 sound, 2 visual), kind (0 a switch, 1 a level), the least and most values, the value) |
| 15 | `Bindings` | in presentation calls | none: the driving keys of the first player (`BindingRecord`: the action's id, the key's name as the game's keys page shows it) |
| 16 | `Slots` | in presentation calls | one number, the list (0 saved games, 1 replays): the slots that hold something and the player's own empty ones (`SlotRecord`: slot, name, date as `YYYY-MM-DD hh:mm`, whether it holds a file, whether the player saves into it) |

Rallies, stages, cars and modes are the game's own with the mods' after them, in the order the menus show them. A
game row is `game:N` (its place in the game's table, from 0); a mod's is `modid:name`. Lengths are metres, power
bhp, mass kilograms; a car's class is `class0` to `class3`. A car's `secret` marks one of the game's secret cars, which its own car choices leave out until a cheat or an arcade win opens them; a program offering cars the way the game does leaves them out too (`cars.retain(|car| !car.secret)`). A topic the game has no data for is refused with -8,
never answered empty. A course builder has no queries: each answers `NotAllowed` (-4). Topic 6 and topics 17 and up do not exist. The tables of topics 9 to 16 are copied by the game before it calls a program (never for a HUD frame), so every query of a call sees the same tables; names are the Latin-1 letters of the game's fonts, a car is `game:N` (a mod's car by its own id), and a driver's nationality is the number a `Flag` cell takes.

`TextWidth` tells how wide texts are when the game draws them, so a program can size what lies behind a text (a
panel, a button) to the text: the fonts are not monospaced (an "I" is narrower than a "W"), and a label in another
language is not as long as the English one. The ids are not names here but the texts themselves (up to 8 of up to 64
characters, of the characters a draw list may draw: ASCII and the Latin-1 letters and signs, such as `é ç ã ü ñ ß`; any
other character is refused), the number is the font (`DrawCmd::Text`'s `font`, 0 or 1). The answer has one record per text, in the
order asked, each a share of the line's height in thousandths (`TextWidthRecord`): a text drawn `size` units high is
`thousandths / 1000 * size` units wide (`TextWidthRecord::units(size)`); the width is the one the drawing gives, kerning
and spacing included, so it also holds at any screen size and split. In a program, `guest::text_widths(font, &texts)`
asks and reads the answer. Ask once for every text the layout needs (a call may make 8 queries), and for the widest value
a text can have ("BODY 100") rather than the one it has now, so the layout does not move as the figures change.

### A stage's best times

`Records` also tells a stage's best times: the game's record rows for the stage, the ones its information menu's best
times page shows, for the game's own stages and the stages of the mods' rallies of stages in force (a mod's stage keeps
its times for each combination of its mod's settings: the ones in force now are told). A stage is named as a race
names it, by its number (`StageRecord::place`) and its way (`StageRef`), and has two lists, as on that page: the
times of the stage driven in a rally (single rally, championship: the page's "normal") and the time trial's. Driven
the other way a stage has that way's times. `QueryArgs::stage_times(stage, time_trial)` makes the four numbers (table
`RECORDS_STAGE_TIMES`, 2). The rows are the best first, at most ten, each time in hundredths of a second (`figure`);
a stage nobody has driven has the made-up times the game's pages show. Any stage the stage choice offers may be asked
for: they are the player's to see on the game's own pages, and asking changes nothing.

A program shows them on the game's best times page (`GameScreen::BestTimes`, whose times are milliseconds), or on a
page of its own:

```rust
// The time trial's best times of the game's stage 41, forwards, on the game's best times page.
let stage = StageRef::new(41, false);
let times = guest::query::<RecordRow>(&QueryArgs::stage_times(stage, true), 4 * 1024)?;
let rows = times
    .into_iter()
    .filter(|row| !row.car.is_empty()) // a car not in force: the page draws each row's car
    .map(|row| {
        let mut time = BestTimeRow::new(row.name, row.nation as u8, row.car, row.figure * 10);
        time.marked = row.own;
        time
    })
    .collect();
let table = BestTimesTable::new("text:best_times", "text:stage_41", rows);
Action::ShowScreen(Box::new(ScreenSpec::new(TIMES_TOKEN, GameScreen::BestTimes(table))))
```

A refused query gives the program a negative code and a line in the log; it never traps the program.

| Code | Meaning |
| --- | --- |
| -3 | An id that does not exist |
| -4 | Not allowed (a program that has no queries, such as a course builder) |
| -5 | An answer too big for the room given or the limits |
| -6 | Over the quota of the call |
| -7 | Arguments that are not valid |
| -8 | The game does not keep this now |

## Drawing

`hud.frame` answers with a draw list: commands in HUD units, one record each, drawn in order (a later command is
drawn over an earlier one). The whole list is checked before anything is drawn.

| Command | Does |
| --- | --- |
| `Anchor` | The origin of what follows: `HAnchor` left, centre, right; `VAnchor` top, middle, bottom of the view. |
| `Blend` | `Alpha` or `Add` (added to what is behind) for what follows. |
| `Rect` | A filled rectangle: corner, size, colour `[r, g, b, a]`. |
| `Line` | A line with a width. |
| `Poly` | A filled convex polygon, 3 to 16 points. A polygon that is not convex is refused. |
| `Arc` | A ring segment: centre, two radii, two angles (radians, 0 along +x, growing downwards). |
| `Text` | A line of text: font (`Font::Game(n)` or `Font::File(path)`), text, point, height, alignment, colour. |
| `Picture` | A picture, or a part of one, stretched over a rectangle and turned ([Pictures](#pictures)). |
| `Clip`, `EndClip` | Cut what is between them to a rectangle. Clips nest 4 deep. |
| `ClipCircle`, `EndClip` | Cut what is between them to a circle: a centre and a radius in units. A shape, a line, a picture or a text in a font file of the mod that crosses the circle is cut at it ([Round clips](#round-clips)). Counts towards the same depth of 4. |
| `Meta` | How long the list is good for and the rate; at most one. |

Limits of a list:

- Coordinates and sizes are finite numbers within 65536 either way (the widest screen the game runs on, 16384 x 240 pixels, is 40960 units wide).
- At most 256 commands and 512 vertices a view (a rectangle, a line or a picture costs 4, a text 4 a letter, a polygon
  its points, a ring segment two for each of its steps plus two; a full turn is 48 steps).
- The output is at most 16 KB.
- A list ends with every clip closed.

### Texts and shapes

- `Text` has a height of 6 to 200 units and at most 64 characters, in one of two kinds of font.
  - **`Font::Game(n)`**: one of the game's own fonts. `n` is 0, the race's notice letters in their own colours, or 1,
    the same letters in a brighter palette; another number refuses the drawing. The fonts have capitals, digits and
    punctuation: a letter is drawn as a capital, an accented one as its capital too (`é` as `É`; `ß` and `ÿ` as
    themselves). The characters that can be drawn are those of ASCII (printable, and the space) and of Latin-1 (`¡`
    to `ÿ`, with the no-break space drawn as a space), which covers Portuguese, Spanish, French, German, Italian and
    the other western European languages; text in UTF-8 as usual, each accented letter as one character (`é`, not `e`
    and a combining accent). A text with any other character (a letter outside Latin-1 such as `ž` or `ő`, a Cyrillic
    or Greek letter, the euro sign, a combining mark, a control character) is refused with the character's code,
    never drawn with a stand-in glyph; the same holds for a `TextWidth` text. The letters take the colour and its
    alpha; the outline stays dark. These texts are cut to the view's part and its clips and are drawn after the rest
    of the piece, over its shapes and pictures and over the shapes of every piece, under the game's own notices.
  - **`Font::File(path)`**: a TrueType or OpenType font of the mod (`.ttf`, `.otf`) in the mod's `programs/` folder,
    for example `programs/digits.ttf`. The game reads and checks the file the first time a drawing names it, and
    draws the text with it in the order of the list, like a shape, in the colour given. Any character the font has is
    drawn; one it has none for shows the font's own "missing" box. A font file is at most 2 MB, and a mod's drawings
    and text pictures name at most 4 font files while the program runs. A file that is not there or is not a font the
    game can read refuses the drawing, and the reason is in `rc2k.log`.
- Shapes are drawn as flat colour with alpha, in order, cut to the player's part of the view.
- A text that starts with `text:` is a key of the mod's `lang/` files and is shown in the player's language
  ([Texts of a program](#texts-of-a-program)).

### Measuring a text

A `Text` command puts a **line**: a box as high as the command's `size` and as wide as the letters' advance widths
together. `align` places that box: `at` is its left end, its middle or its right end, and always its top edge. The
letters cover less than the line (a font leaves room above and below its digits, and beside them), so a letter
centred by its line may not look centred.

`guest::text_box(font_file, text)` measures a line in a font file of the mod and answers a `TextBox`:

| Field | Is |
| --- | --- |
| `width` | The line's width: what `TextAlign::Centre` and `TextAlign::Right` align by, and the width of a `text_pixels` picture. |
| `left`, `top`, `right`, `bottom` | The **ink box**: the smallest box round what the letters cover, measured from the line's left end and top edge (x to the right, y downwards). `left` is negative when the first letter reaches left of the line's start. |

The numbers are in line heights (1.0 is the height of the line), so one measure holds for every size.
`TextBox::at_size(size)` multiplies them: by a `Text` command's `size` for units, by a `text_pixels` `height` for pixels
of that picture. A text of spaces has an empty ink box at the line's start. The text is 1 to 64 characters with no
control character, and the font file is checked as a `Text` command's is.

A letter centred in a window by its ink:

```rust
use rc2k_program::draw::{DrawCmd, Font, Point, RectF, TextAlign};
use rc2k_program::guest;

// The window to centre in, in units, and the height of the line.
let window = RectF { x: 17.0, y: 541.0, w: 30.0, h: 44.0 };
let size = 36.0;
// The letter's box at that size, in units from the line's left end and top edge.
let ink = guest::text_box("programs/digits.ttf", "3")?.at_size(size);
let text = DrawCmd::Text {
    font: Font::File("programs/digits.ttf".into()),
    text: "3".into(),
    // The line's left end and top edge, placed so that the ink's middle is the window's middle.
    at: Point {
        x: window.x + window.w / 2.0 - (ink.left + ink.right) / 2.0,
        y: window.y + window.h / 2.0 - (ink.top + ink.bottom) / 2.0,
    },
    size,
    align: TextAlign::Left,
    color: [255, 70, 50, 255],
};
```

What a letter draws outside its line's box (left of the line's start, right of its end, above or below it) is not
drawn, in a `Text` command and in a `text_pixels` picture alike: a font whose letters overhang needs a space before or
after the text. The texts of the game's own fonts are measured by `guest::text_widths(font, &texts)` (the width only).

### Round clips

`ClipCircle { centre, radius }` cuts everything up to its `EndClip` to a circle, for a round map or a round gauge whose
contents move under its rim:

```rust
use rc2k_program::draw::{Anchor, DrawCmd, HAnchor, Point, VAnchor};

// The middle of a round map, in units from the bottom right corner of the view.
let centre = Point { x: -95.0, y: -96.0 };
let drawing = vec![
    DrawCmd::Anchor(Anchor { h: HAnchor::Right, v: VAnchor::Bottom }),
    // From here on, only what is within 61 units of the centre is drawn.
    DrawCmd::ClipCircle { centre, radius: 61.0 },
    // A road that runs off the map: it is cut where it meets the circle.
    DrawCmd::Line {
        from: centre,
        to: Point { x: -95.0, y: -300.0 },
        width: 3.0,
        color: [235, 235, 235, 255],
    },
    DrawCmd::EndClip,
    // After the clip: a ring over the map's edge, drawn whole.
];
```

- It nests with `Clip` and with itself, 4 deep together; what is inside two clips shows only where both allow.
- A radius of 0 hides everything inside the clip. The player's scale and shift for the piece move the circle with the
  rest of the drawing.
- The cut edge is as sharp as a shape's own edge: draw a ring over it (an `Arc`, or a picture) for a clean rim.
- A text in one of the game's own fonts (`Font::Game`) inside a round clip refuses the drawing: those texts are drawn
  last, by the game's own text code, which cuts to rectangles only. Put such a text after the `EndClip`, or write it
  in a font file of the mod, which is cut like a picture.
- It costs no vertices.

## HUD pieces

A mod lists its pieces in `mod.toml` and gives one `hud_frame` function for each, naming the parts of the race the
function draws from. A piece without a handler, or a handler for a piece the manifest does not list, stops the program
at its start.

| Key of `[[hud_pieces]]` | Meaning |
| --- | --- |
| `id` | The piece's id: 1 to 32 lower-case letters, digits and `_ . : / -`. The same rule holds for the id the program gives `hud_frame`. |
| `name` | The name on the HUD page. |
| `per_player` | `true`: called for each view the piece is on for; `false` (the default): once, over the whole screen. |
| `default_on` | Whether the piece is on until the player says otherwise (default `true`). |
| `replaces` | The piece of the game's HUD this one is drawn instead of: one of the fifteen below. |
| `races` | `"all"` (the default): every race and replay. `"own"`: only races on a course the mod's own program built, or a program of a mod that depends on it. |
| `options` | The rows on the HUD page, from `players`, `scale`, `x`, `y`. All four when left out. |

A piece with `replaces` has the `players` row alone when `options` is left out. A mod has at most 12 pieces, and their
rows together at most 12 (the HUD page has 12 rows: a piece with all four takes four, a piece that replaces one of the
game's takes one), and no two pieces of one mod replace the same piece of the game. The manifest's keys are
on [mod.toml](Mod-manifest#hud_pieces).

The program gives the piece's function and the inputs it draws from in one call:

```rust
handlers.hud_frame("speed", &[HudInput::Speed], draw_speed);
```

Read it as: "to draw the piece `speed`, call `draw_speed`, and tell it the speed of each car". `&[]` is a piece that
draws from the view alone. A manifest has no key for the inputs.

### What a frame is told

Each frame of a race or a replay, after the game's own HUD and before the cars' notice strips, the game calls each
piece, on the game's thread. The function is given a `HudFrameIn`, which holds:

| Part | Holds |
| --- | --- |
| `view` (`HudView`) | Player (0 to 3), view size in units, the player's part, safe inset, aspect, frame number. |
| | Milliseconds since the piece was last called, race or replay (`ViewMode`: race or replay), camera, weather. |
| | `metric`: whether the speed is in kilometres an hour (`true`) or miles an hour, the player's own choice. |
| `viewed` | The slot of the car the view follows. |
| `screen` (`HudScreen`) | Where the whole screen lies, in the view's units: `left`, `top`, `width`, `height`. |
| `bar` (`HudBar`) | Where the game's progress bar's parts lie: `left` and `right`, from the view's left edge. |
| `cars` (`CarState`) | One record for each car of the race (up to 8), with the parts asked for. |
| | Always: `slot`, `driver` and `marker_color` (below). |
| `course` | With the `Course` input: the timed places and each car's way along them. |
| `map` | With the `Map` input: the route and the cars on the map. `None` when the stage has no map. |
| `settings` | Always: the mod's own settings with the player's values, read by id (`frame.settings.switch("id")`; [reading a setting](Mod-settings#reading-a-setting-from-a-program)). Reading one never counts as changing play. |

Each car, in `cars` and on the map, says who drives it and how the game's own HUD marks it:

| Field | Holds |
| --- | --- |
| `driver` (`Driver`) | `Player(n)`: a player at this computer, `n` from 0 (in a split screen the player whose view follows the car; in a replay the player who drove it). `Network`: a player at another computer of a network race. `Computer`: an opponent or another car the game drives. `driver.is_human()` is `true` for the first two. |
| `marker_color` | The colour, red, green, blue and alpha, the game's own map and progress bar mark the car in. A split screen's players: white, red, orange, yellow, by the player's number. A network race: white for this computer's player, the others by their car's number from red, orange, yellow, green, blue, cyan, violet. A race driven alone: white. `None` for the computer's cars, which the game's HUD does not mark. |

`screen.left` and `screen.top` are zero or less, measured from the view's left and top edge (whatever the `Anchor`: with
a centre anchor, take half the view's width off); `width` and `height` reach at least over the view.

The game copies the race into the program's memory for every call, so a piece asks for the parts it draws from and gets
those alone. The view, `viewed`, `screen`, `bar`, `settings` and each car's `slot`, `driver` and `marker_color` are
always given. A field whose input was not
asked for is 0, empty or `None`. Ask for what the piece draws and no more.

| Input | Fills in | Changes |
| --- | --- | --- |
| `Speed` | `CarState`: `speed` (the figure the game's own HUD shows, whole miles or kilometres an hour by `view.metric`), `rpm` (revolutions a minute), `gear` (-1 reverse, 0 neutral, 1 to 7), `steering` (-1 left to 1 right), `throttle` and `brake` (0 to 1) | every frame while the car moves |
| `Engine` | `CarState::engine`: `rpm` (revolutions a minute, never below `idle_rpm`), `gear`, `idle_rpm`, `red_line_rpm` (where the game's gearbox changes up), `max_rpm` (1000 and up), `gears` (3 to 7), `car` (the car's number, 0 to 255, counting the cars the mods add) | the revs every frame; the rest when the view shows another car |
| `Times` | `stage_ms` (milliseconds, 0 before the start), `penalty_ms` (always 0: the game adds penalties to the stage time), `splits` (the stage time at each timed place passed, milliseconds, at most 64), `ahead` and `behind` (the rival at the last timed place: `number`, its place in the field, and `gap_ms`, the time between it and the car in milliseconds, positive when the rival was there first; `None` when there is none) | the clock every frame of the stage; the rest at a timed place |
| `Position` | `position` (1 for the first, 0 when the race has no places), `lap` (always 0, a stage has no laps), `checkpoint` (from 0 at the start line) | when the car passes a checkpoint or a rival |
| `Damage` | `damage`: the 51 gauges as whole numbers, 0 (whole) towards 100 (gone); `rc2k_program::hud::gauge` names the places | when a part wears or is hit |
| `Course` | `course` (`CourseIn`: the places and each car's `along` and `figures`), and each car's `checkpoint` | when a car passes a checkpoint |
| `Map` | `map` (`RaceMap`): `pixels_per_metre` (0.096 on the game's maps), `width` and `height` (map pixels, 2048 on the game's), `window` (the part of the map the game's picture `Map` holds now, 128 by 128 map pixels round the viewed car, north up), `route` (the middle of the road in map pixels, at most 512 points, thinned evenly when longer) and `cars` (each with `slot`, `x` and `y` in map pixels from the map's top left corner, `heading` in radians, 0 up the map, growing clockwise, and `driver` and `marker_color` as above) | the cars every frame; the route never during a race |
| `PaceNotes` | `notes`: the signs of the notes the co-driver has called, the nearest first, at most 4, each 0 to 15 (the number of the game's picture `PaceNote`) | when the co-driver calls a note or one is passed |
| `StartLights` | `start_lights`: the lights lit in the countdown, 0 to 5; `None` before the countdown, after the start and after a false start | during the countdown |
| `Messages` | `message`: the message the game shows the car's driver now, in the game's language, at most 128 characters; `None` when there is none (in a replay also while the viewer's HUD of the player's view has its message display off). Not the pause notice and the question to retire, which have inputs of their own | when the game shows or takes away a message |
| `Pause` | `pause`: the words of the notice a paused race shows, in the game's language; `None` when the race is not paused | when the race is paused or goes on |
| `QuitQuestion` | `quit_question`: the words of the question whether to retire ("Retire? (y/n)"), in the game's language; `None` when it is not asked | when the question is asked or answered |
| `TyreChange` | `tyre_change` (`TyreChange`): `wheel` (the first wheel the change is for, 0 front left, 1 front right, 2 rear left, 3 rear right; `None` once the wheels are on and the time is shown), `progress` (0 to 1, how far the wheel has turned, 0 with its mark straight up), `stage` (`Waiting`, `Turning`, `Done`) and `time_ms` (the time of the change once it is `Done`; 0 before); `None` when the car is under no change | every frame of a change |

A `CoursePlace` role is start (1), split (2) or finish (3). A car's `figures` are the figure it made at each place it
crossed after the first (the place in the field, as the game's split colours are made). None of it depends on a mod: a
course a program built, a stage of the game and a course of sections give the same. A list that is `UntilChange` of
`Course` is called again when a car passes a checkpoint.

An engine's `car`, `idle_rpm`, `red_line_rpm`, `max_rpm` and `gears` stay the same while the view shows that car. A piece
that prepares something for the car (a dial with its scale) does it again when `car` or `max_rpm` changes: when a race
starts, and when a replay's view goes to another car.

### Where things are

The program never learns the real resolution. Each view (the whole screen, or a player's part of a split screen) is
600 units high; its width follows the part's shape inside the HUD box the player chose (800 at 4:3, about 1067 at
16:9) and inside the area a phone's notch leaves free. `Anchor` says whether coordinates are measured from the left,
centre or right and the top, middle or bottom of the view, so a piece keeps to its corner at any width. Nothing is
drawn outside the player's part. The view may be narrower than the screen (a centred 4:3 box on a 32:9 window):
`screen` says where the screen lies. A record whose numbers are not finite, or that leave part of the view outside the
screen, is refused.

### How often

A list says how long it is good for with `Meta`:

| `Valid` | The game calls again |
| --- | --- |
| `Static` | never, until the view's size, the player's choices or the mods change |
| `UntilChange(HudInputs::of(&[..]))` | when one of the inputs named changes, for any car (the table above says when each does) |
| `Frames(n)` | after `n` frames (1 to 3600) |
| `Every` | every frame |

`UntilChange` names inputs the piece asked for in `hud_frame` and no others: an input it was not told of never changes
for it. A drawing that waits for one it did not ask for, or for none (`HudInputs::NONE`), is refused ("which its piece
did not ask for"), and the frame is skipped ([What stops a program](#what-stops-a-program)).
`rate_divisor` (1 to 8) asks to be called every that many frames. The game keeps the average time of a mod's HUD calls
over 60 frames, in processor time of the game's thread (the time the game waited for the system is not counted). Past 1.5 ms it halves the rate the mod is called at (down to every 8th frame) and shows a notice once.
A call that ran on into its piece's reserve, and a call that was stopped (the program is made again), are left out of
the average.

### The soft cap and the player's choices

The player's choices are on the mod's page in the Mods list (Enter on a mod with pieces, then the row "HUD pieces"): who sees
the piece (off, all players, or one player), its size (50 to 200 percent) and how far it is moved across and down (up
to 400 units either way). They are kept in the mod's own `var/mods/<mod id>/hud.toml`, a table for each piece the
player changed; nothing of them is in a replay. This is `var/mods/night/hud.toml` with the piece `damage` drawn for the
second player only, larger and moved:

<!-- example: hud_choices -->
```toml
format = 1

[piece.damage]
players = "2"     # "off", "all", or "1" to "4": the one player it is drawn for
scale = 150       # percent, 50 to 200
x = -20           # across and down, in HUD units, up to 400 either way
y = 30
```

A file that is not choices (a value outside its range, a key the game does not know, another `format`) is kept beside
it as `hud.toml.bad` and every piece of that mod has its defaults; a mod whose pieces all have their defaults has no
file.

### Replays

The HUD is presentation only: it is not in a replay. A replay is watched with the HUD of the mods the list has on,
whether or not it was made with them. A video made of a replay (`--render-replay`, the viewer's "render to video")
shows the same pieces as the viewer; `--no-mod-hud` leaves them out.

### Replacing a piece of the game's HUD

`replaces = "<id>"` makes the piece be drawn instead of one of the game's own. The game has fifteen that a mod may
replace.

| `replaces` | Place (x, y) | Size | Kept to | Shows | Input that carries it |
| --- | --- | --- | --- | --- | --- |
| `progress_bar` | 0, 0 | the view's width by 32 | top, full width | the stage as a bar, the cars' markers | `Course`; `bar` |
| `splits` | 20, 1 and 700, 1 | 96 by 30 each | top left, top right | the rival behind (left cap) and ahead (right cap), with the gap | `Times` |
| `driver_panel` | 14, 51 | 150 by 42 | top left | the car's picture and its place | `Position`, `Engine` (`car`) |
| `stage_clock` | 15, 88 | 170 by 34 | top left | the stopwatch and the stage time | `Times` |
| `pace_notes` | 272, 54 | 256 by 58 | top centre | up to four signs of the co-driver's notes | `PaceNotes` |
| `start_lights` | 336, 200 | 128 by 64 | centre | the lights of the countdown | `StartLights` |
| `messages` | 220, 132 | 360 by 25 | centre | the message for the driver | `Messages` |
| `rev_counter` | 33, 440 | 128 by 128 | bottom left | the dial and its needle | `Engine` |
| `gear` | 9, 533 | 46 by 60 | bottom left | the gear in its frame | `Engine` |
| `speed` | 67, 575 | 60 by 15 | bottom left | the speed in figures | `Speed` |
| `minimap` | 642, 440 | 126 by 128 | bottom right | the map round the car, turning with it, and the other players' cars | `Map` |
| `pause` | 220, 132 | 360 by 25 | centre | the notice of a paused race, while it lasts | `Pause` |
| `quit_question` | 220, 132 | 360 by 25 | centre | the question whether to retire, while it is asked | `QuitQuestion` |
| `tyre_change` | 0, 0 | the whole view | the whole view | the screen of a roadside tyre change: the wheel turning, what is written round it, the time | `TyreChange` |
| `overview_map` | the free quarter | the quarter | the quarter no player has | the whole course's map, with a marker for each player | `Map` |

The places are those of the game's piece with one player on the screen, in the units a drawing is made in (a view 600
units high and 800 wide at 4:3), measured from the view's top left corner. The game keeps the pieces of the left to the
view's left edge, those of the right to its right edge and the bar to its top, so in a wider view (`view.width` is more
than 800) add `view.width - 800` to the `x` of the pieces kept to the right, and half of it to those kept to the centre;
an `Anchor` at that edge does it without arithmetic. With the progress bar switched off ("flat"), the pieces at the top
sit 32 units higher. `splits` is two pieces in one: the clock on each end cap of the bar. The game has no damage diagram
of its own: damage is shown as messages. The rear mirror is a view of the scene, not a piece of the HUD, and cannot be
replaced.

With two players the game draws each piece once for each player, smaller and in that player's half; with three or four,
in that player's part. A piece of the mod that replaces one should be `per_player = true`, so that it is drawn for each
player in the player's own view, whose units are again 600 high.

The rules:

- **Where it is drawn.** Where the piece is on for the player, its program has not stopped and the mods' HUD is shown,
  the game does not draw its own piece (the bar: the strip, its parts and the markers on it) and the mod's piece is
  drawn in its place. With `races = "all"` that is every race and replay; with `races = "own"` only a race on a course
  a program builds, of the mod itself or of a mod that `depends` on it, never on the game's own stages.
- **The player's own switch.** The game's HUD options (the player's choice of the progress bar, the rev counter, the car
  info, the driver info, the map, the messages, the pace notes) go on working: a piece the player has switched off there
  is not drawn, and neither is the piece that stands in for it. One switch covers more than one piece: the progress bar's
  covers `progress_bar` and `splits`, the car info's `gear` and `speed`, the driver info's `stage_clock` and
  `driver_panel`. The start lights have no switch.
- **Two mods.** Only one mod can replace a piece of the game's in every race: of two mods in force that replace the same
  piece with `races = "all"`, the later is refused on the Mods page ([Why a mod is refused](Mod-refusals)). A piece with
  `races = "own"` takes the place on its own course: there it is drawn, and another mod's piece for the same game piece
  is not.
- **The bar.** A piece that replaces `progress_bar` should read `bar` to draw between the same two places as the game's
  bar; the game's bar keeps its end caps at their size and stretches its middle.
- An id that is none of the fifteen is refused with the list.
- **Pieces of a moment.** The last four are drawn for a moment only, and the game calls the program for them only while
  it lasts, so a piece need not look for it: `pause` while the race is paused, `quit_question` while the question is
  asked, `tyre_change` while a change is under way, `overview_map` in a race of three players. A piece that replaces one
  of them has no switch of the player's in the game's HUD options.
- **Notices.** The pause notice and the question to retire are two of the game's notices (the strips `messages`
  replaces): each notice is drawn by one piece. A mod that replaces `messages` and not `pause` or `quit_question` leaves
  the game to draw those two, and `message` never holds their words (`pause` and `quit_question` do). The question's
  keys, and the pictures of the controller's buttons the game draws beside it, are the game's: a piece that replaces
  `quit_question` draws the question and the game's own hint and buttons are not drawn (the keys answer as ever).
- **The tyre change.** The game's screen is a whole-screen drawing (the dark backdrop, the title, the turning wheel and
  the prompt); the piece replaces all of it, so it draws a backdrop of its own. The change itself, its timing and its
  result are the game's and a replay shows no different. The change follows a lost wheel once the car has stood still
  for a while, in a race driven alone: the first car's view.
- **The overview map.** In a race of three players the screen's fourth quarter is free, and the game shows the whole
  course there. The piece is drawn once for the race (`per_player = false`; a manifest that says `true` is refused), and
  its view is that quarter: `view.width` and `view.height` are the quarter's, 600 units high as ever, measured from its
  top left corner. It is told `Map`: `map.route` in map pixels from the map's top left corner (the whole course, at most
  512 points) and every car's place, so a piece fits the route's box into the quarter and moves the markers each frame.

#### Example: the pieces of a moment and the overview map

`mod.toml` of a mod that replaces the pause notice, the question to retire, the tyre change and the overview map (the
sample [dash_hud](Sample-mods) has them all, drawn):

<!-- example: manifest -->
```toml
id = "moments"
name = "Moments"
version = "1.0.0"
author = "Your name"
description = "Its own pause notice, question to retire, tyre change and overview map."
game = ">= 0.1"

[[programs]]
file = "programs/moments.wasm"
api = 1
kind = "interface"

[[hud_pieces]]
id = "pause"
name = "Pause notice"
per_player = true
replaces = "pause"

[[hud_pieces]]
id = "quit_question"
name = "Question to retire"
per_player = true
replaces = "quit_question"

[[hud_pieces]]
id = "tyre_change"
name = "Tyre change"
per_player = true
replaces = "tyre_change"

[[hud_pieces]]
id = "overview_map"
name = "Overview map"
per_player = false
replaces = "overview_map"
```

The program asks for the input that carries each, and the handler is called only while its moment lasts:

```rust
handlers.hud_frame("pause", &[HudInput::Pause], draw_pause);
handlers.hud_frame("tyre_change", &[HudInput::TyreChange], draw_tyre_change);
handlers.hud_frame("overview_map", &[HudInput::Map], draw_overview);

fn draw_pause(frame: HudFrameIn) -> Result<Vec<DrawCmd>, Failure> {
    // The game's words in the player's language; `None` for a car that shows no pause.
    let Some(words) = frame.viewed_car().and_then(|car| car.pause.clone()) else {
        return Ok(Vec::new());
    };
    Ok(vec![
        DrawCmd::Anchor(Anchor { h: HAnchor::Centre, v: VAnchor::Top }),
        DrawCmd::Rect {
            rect: RectF { x: -180.0, y: 124.0, w: 360.0, h: 50.0 },
            color: [12, 18, 56, 235],
        },
        DrawCmd::Text {
            font: Font::Game(1),
            text: words,
            at: Point { x: 0.0, y: 136.0 },
            size: 26.0,
            align: TextAlign::Centre,
            color: [255, 255, 255, 255],
        },
    ])
}

fn draw_tyre_change(frame: HudFrameIn) -> Result<Vec<DrawCmd>, Failure> {
    let Some(change) = frame.viewed_car().and_then(|car| car.tyre_change) else {
        return Ok(Vec::new());
    };
    // `progress` is 0 with the wheel's mark straight up and 1 after a whole turn clockwise.
    let angle = change.progress * core::f32::consts::TAU - core::f32::consts::FRAC_PI_2;
    let (sin, cos) = angle.sin_cos();
    Ok(vec![
        DrawCmd::Anchor(Anchor { h: HAnchor::Centre, v: VAnchor::Middle }),
        DrawCmd::Line {
            from: Point { x: 0.0, y: 0.0 },
            to: Point { x: 100.0 * cos, y: 100.0 * sin },
            width: 8.0,
            color: [255, 140, 30, 255],
        },
    ])
}

fn draw_overview(frame: HudFrameIn) -> Result<Vec<DrawCmd>, Failure> {
    // `frame.view` is the free quarter: draw the route from its top left corner, fitted to the quarter.
    let Some(map) = &frame.map else {
        return Ok(Vec::new());
    };
    let (width, height) = (frame.view.width, frame.view.height);
    let scale = width.min(height) * 0.9 / map.width.max(map.height);
    let place = |x: f32, y: f32| Point { x: x * scale, y: y * scale };
    let mut drawing = vec![DrawCmd::Anchor(Anchor { h: HAnchor::Left, v: VAnchor::Top })];
    // Every sixth point of the route: at most 86 lines of 4 vertices.
    let points: Vec<Point> = map.route.iter().step_by(6).map(|p| place(p.x, p.y)).collect();
    for pair in points.windows(2) {
        drawing.push(DrawCmd::Line {
            from: pair[0],
            to: pair[1],
            width: 3.0,
            color: [200, 205, 220, 255],
        });
    }
    Ok(drawing)
}
```

Each list must stay in the vertex budget (512 vertices, a line 4), so the overview thins a route of up to 512 points. The
question to retire is drawn in the same way from `car.quit_question`.

A piece that replaces one of the game's pictures a piece uses (the dial, the gear frame, the digits) can draw the game's
own picture ([Pictures](#pictures)), so that only what changes is the mod's.

## Pictures

A piece draws a picture with `DrawCmd::Picture`:

| Field | Meaning |
| --- | --- |
| `picture` | Which picture: a `PictureRef`, below. |
| `rect` | Where it goes before it is turned, in units from the anchor: the picture is stretched to fill the rectangle. |
| `part` | The part of the picture to show, in the picture's own pixels from its top left corner (a `RectF`), or `None` for the whole picture. For a sheet of several small pictures in one file. A part that is not inside the picture refuses the drawing. |
| `turn` | How far it is turned about `pivot`, in radians, clockwise on the screen; 0 for a picture that is not turned. |
| `pivot` | The point it is turned about, in units from the anchor (not from the picture's corner). It may lie outside `rect`. Not used when `turn` is 0. |
| `color` | The colour the picture's pixels are multiplied by: `[255, 255, 255, 255]` draws it as it is, a lower alpha makes it see-through, a colour tints it (a white picture takes the colour whole). |

A picture costs 4 vertices. A needle on a dial is a picture of a needle lying to the right of its pivot, turned about the
dial's centre:

```rust
DrawCmd::Picture {
    picture: PictureRef::File("programs/needle.png".into()),
    // 60 units long and 8 thick, from the centre to the right, as it lies before it is turned.
    rect: RectF { x: 100.0, y: 496.0, w: 60.0, h: 8.0 },
    part: None,
    // Half a turn about the dial's centre: it now points left.
    turn: core::f32::consts::PI,
    pivot: Point { x: 100.0, y: 500.0 },
    color: [255, 255, 255, 255],
}
```

### The three kinds of picture

| `PictureRef` | Is |
| --- | --- |
| `File(path)` | A PNG in the mod's `programs/` folder, by its path in the mod (`programs/dial.png`; lower-case letters, digits and `_ - .`, with `/` between folders). The game reads it the first time a drawing names it and keeps it: a file is read once, not once a frame. A file that is not there or is no picture refuses the drawing, with the reason in `rc2k.log`. |
| `Game(picture)` | One of the game's own HUD pictures, below. |
| `Made(id)` | A picture the program made: pixels it handed the game, for a picture that depends on the race (a dial with the scale of the car in use). A drawing that names an id the program does not hold (never made, or dropped) is refused. |

The game's own pictures (`GamePicture`). The sizes are the pictures' own, in pixels of the game's HUD sheets; a `Picture`
whose `rect` has the same numbers as units draws the picture at the size the game draws it with one player on the screen.

| `GamePicture` | Pixels (w by h) | Is |
| --- | --- | --- |
| `RevDial` | 128 by 128 | the face of the rev counter |
| `RevDialLow` | 128 by 128 | the face the game gives a car whose engine tops at 7000 revs a minute or less |
| `MapFrame` | 126 by 128 | the ring round the map |
| `MapMarker` | 14 by 14 | the round marker of another car on the map (white: tint it with `color`) |
| `Map` | 128 by 128 | the map round the viewed car, north up (`map.window` says which part of the map it is; ask for the `Map` input; only in a piece that is `per_player` or drawn for one player; nothing is drawn when the view has no map) |
| `GearFrame` | 46 by 60 | the frame the gear sits in |
| `Gear(n)` | 30 by 44 | the red digit or letter of a gear: -1 is `R`, 0 is `N`, 1 to 7 the digits |
| `Stopwatch` | 24 by 34 | the stopwatch beside the stage time |
| `Digit(n)` | 19 by 15 | a digit 0 to 9 of the stage time and the speed |
| `DigitColon`, `DigitPoint` | 8 by 15 | the `:` and the `.` of the stage time |
| `PaceNote(n)` | 32 to 56 by 58 | the sign of a pace note, 0 to 15 as `notes` gives it (8 to 15 are the mirror images of 0 to 7: the same bend the other way) |

A number outside the ones given (a gear past 7, a digit past 9, a note past 15) refuses the drawing. The game's needle is
not a picture: the game draws it as a white shape. A piece that wants one draws a `Poly` or a turned picture of its own.

### Pictures a program makes

A made picture is `Pixels`: a width, a height and four bytes for each pixel (red, green, blue, alpha; rows from the top,
colours not multiplied by their alpha), so `rgba` is `width * height * 4` bytes long and the pixel at (x, y) begins at
`(y * width + x) * 4`. A program builds one from nothing (`Pixels::new`, all clear) or starts from a PNG of the mod, paints
on it and hands it over:

| Function | Does |
| --- | --- |
| `guest::read_picture("programs/dial.png")` | The PNG as `Pixels`. The game decodes it, with the checks it makes on every picture it reads; the work costs the handler none of its instructions, but the pixels are copied into the program's memory, so read a picture once and keep it. |
| `Pixels::new(w, h)`, `pixel`, `set_pixel`, `blend_pixel`, `draw` | Paint on the pixels in the program: `blend_pixel` puts a colour over a pixel as paint goes over paper, `draw(&other, x, y, tint)` paints another picture over this one with its top left corner at (x, y), its colour and alpha first multiplied by `tint`. Outside the picture nothing happens. |
| `guest::text_pixels("programs/digits.ttf", "8", 26)` | One line of text in a font file of the mod as `Pixels`: `height` pixels high (4 to 256), as wide as the line, white with the letters' cover as alpha, so `Pixels::draw` paints it in any colour. At most 64 characters, no control character. A text that is only drawn needs no pixels: a `Text` command names the font file itself. |
| `guest::text_box("programs/digits.ttf", "8")` | Where the letters are in that line ([Measuring a text](#measuring-a-text)): `.at_size(26.0)` gives the ink box in the pixels of the 26 pixel picture, to place the picture by what is seen of it. |
| `guest::make_picture(&pixels)` | Hands the game a copy of the pixels and gives the picture's `PictureId`. Draw it with `PictureRef::Made(id)`. |
| `guest::replace_picture(id, &pixels)` | New pixels for the picture; the id stays, so the drawings that name it show the new picture, and the size may change. Handing the same pixels again costs only the copy: the game sees they did not change. |
| `guest::drop_picture(id)` | Lets go of the picture. Its room is free at once, and a drawing that still names it is refused. |

```rust
// The mod's own dial, as pixels, with a red dot in its middle.
let mut dial = guest::read_picture("programs/dial.png")?;
dial.set_pixel(dial.width as i32 / 2, dial.height as i32 / 2, [255, 0, 0, 255]);
// The game keeps a copy and gives the id.
let id = guest::make_picture(&dial)?;
// A drawing names it like any other picture.
let picture = PictureRef::Made(id);
```

A program may make, replace and drop pictures in any handler, a HUD handler during a race too. An id
means nothing after its picture is dropped or when the program is started anew (its `init` runs again: it makes its
pictures again). The bounds below are on what is held at once, so a program may make and drop as many as it likes over
time.

**The time painting takes.** The instructions a program spends painting count as the handler's own. A HUD call has
`HUD_FUEL_PER_CALL` instructions and, on top, what its piece's reserve holds (`HUD_FUEL_RESERVE` when full): a call that
runs longer takes the rest from the reserve, and a call that runs shorter puts back what it left (never above the full
reserve). So a piece may do a larger job once in a while (painting a dial when the car changes) while its calls average
no more than the allowance. A call that needs more than the allowance and the reserve together runs the reserve dry
([HUD pieces at the limit](#hud-pieces-at-the-limit)).

**What reaches the screen.** The game brings at most 1 MB of new pixels of a mod's made pictures to the screen's memory
in one frame. A picture past that waits for the next frame (one picture always goes, however large): until then a
replaced picture shows as it was and a new one is not drawn.

**The errors** of the functions are `Error::BadPath` (not a `.png` path of the `programs/` folder, or not a `.ttf` or
`.otf` one for a font), `NotFound` (no such file in the mod), `TooBig`, `BadArgument` (a file the game cannot decode, a
height or a text outside the limits, pixels that are not valid), `QuotaUsed` (too many pictures held or font files
used), `NotKept` (an id the program does not hold) and `NotAllowed` (called by a course builder). The
game's log (`rc2k.log`) says in words why: `the game refused a picture: ...` ([the messages](Mod-refusals#pictures-and-fonts-of-a-hud-program)).

A file of a mod is only data to the game. It is read with the checks of every picture the game reads.

### The limits of pictures

| Limit | Value |
| --- | --- |
| A picture's side, read or made | 1 to 1024 pixels |
| A PNG file | 4 MB (4 194 304 bytes) |
| Different PNG files the drawings of a mod name | 16 |
| Made pictures held at once | 32 |
| Bytes of pixels of the made pictures held at once | 16 MB (16 777 216 bytes) |
| New pixels brought to the screen's memory in a frame | 1 MB (1 048 576 bytes) |
| A font file | 2 MB (2 097 152 bytes) |
| Different font files the drawings and text pictures of a mod name | 4 |
| A `text_pixels` line | 4 to 256 pixels high, 1 to 64 characters |
| The game's fonts, `Font::Game(n)` | 0 and 1 |
| Reserve of instructions of a HUD piece | 8 000 000; 2 000 000 at least after a restart ([at the limit](#hud-pieces-at-the-limit)) |
| Route points, pace notes, message characters a HUD call is told of | 512, 4, 128 |

The sample `dash_hud` (the mod in `mods/dash_hud`, and the program's source in `tools/programs/dash_hud` with a README
that walks through it) is the piece to read for all of this: three pieces that replace the game's rev counter, gear
and map, with a PNG, a font of the mod, a dial the program paints for the car in use, a letter centred by its
measure, a map cut to a circle and the game's own pictures.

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

## Calls, allowances and what stops a program

| Call | Instructions | Processor time | Output |
| --- | --- | --- | --- |
| Start-up (`rc2k_init`) | 200 million | 5 s | 256 KB |
| A menu, page or debug call, a race's news | 20 million | 0.5 s | 256 KB |
| A HUD frame | 400 000, and the piece's reserve of 8 million ([HUD pieces at the limit](#hud-pieces-at-the-limit)) | 0.1 s | 16 KB |

The time of a call is the processor time of the game's thread while it runs the call: the call itself, and the game's
work for it (the files it reads, the texts it measures). The time the system gives other programs while the game waits
is not counted, so a busy machine slows a call down by the clock but never stops it; a call that runs on (a loop that
does not end) is stopped once it has run its time. In the browser, which gives no thread's processor time, the time is
the clock's (the program log says so at the first call).

The instance may grow to 64 MB. A program reads these numbers, and the store's, from `rc2k_program::limits`
(`INIT_FUEL`, `INTERFACE_FUEL_PER_CALL`, `HUD_FUEL_PER_CALL`, `INTERFACE_MEMORY_BYTES`, `MAX_STORE_VALUE_BYTES`, ...). Queries: 8 and 256 KB a call; 64 and 4 MB at start-up.

**How instructions are counted.** The game counts one for each WebAssembly instruction, but the interpreter (the
handheld's, the phones', the browser's, 32-bit Windows') counts them a stretch at a time: on entering a function it
charges the whole of the function's straight-line code, and each time round a loop the whole of the loop's body, the
branches not taken with them. The compiled engine of the 64-bit desktops counts what runs, and each byte a bulk
instruction touches, in units of its own turned into the interpreter's ([Program API](Program-API#limits)). So in a
HUD handler that is drawn every frame:

- Keep a loop's body small: put the work done for one item (a place, a rectangle) in a function of its own
  (`#[inline(never)]`), so a big `match` or a rarely taken branch is not paid for each time round.
- Allocate seldom. One allocation costs about 1 500 instructions and a block or a `Vec` that grows a little at a time
  pays it again and again: give it its room at once (`Vec::with_capacity`, `BlockWriter::reserve`).
- Work out once what does not change from call to call (a thread-local kept between calls) and keep it, written, where
  that is most of the drawing.
- Keep work done once in a while (a picture painted for the car in use) under what a program made again has in its
  reserve (`HUD_FUEL_RESERVE_AFTER_RESTART`): a piece whose first call needs more fails again after every restart and
  is switched off. Look only at the pixels a shape may touch (the run of a row it crosses, not the square round it).
  The sample `dash_hud` paints its dial in about 1.4 million instructions, and its test `src/programs/dash_hud_cost.rs`
  shows how to count a piece's calls on either of the game's engines (`RC2K_PROGRAM_ENGINE`).

### What stops a program

- A call of a menu, a page, a race's news or the debug window that fails in any way (a trap, memory that runs out, a
  handler that returns `Err(Failure)`, a call over its allowance, a reply the checks refuse), or a start-up that fails,
  stops the program at once.
- The game's calls of a *piece* (a HUD piece, a handler of an editor mode: what it calls again and again on its own)
  count against that piece alone. A piece that fails too often, or traps, is switched off until the mods are read
  again; its program and the rest of it (menus, pages, other pieces, editor modes) go on. For a HUD piece see
  [HUD pieces at the limit](#hud-pieces-at-the-limit); for an editor handler, [Program editor
  modes](Program-editor-modes).
- A call that is abandoned in the middle of a function (it ran out of instructions or of time) leaves the program's
  memory half changed, so the instance is thrown away: a fresh instance of the same program is made for the next call
  and what the program held in memory is lost (its `init` runs again). The player is told once per program per run
  (a notice that names the mod and the program: the call took too long and was stopped, the program was restarted and
  lost what it held in memory) and the log says it every time. The restart does not clear the count: the pieces'
  failures, their reserves and the pieces switched off go on across instances. A piece's trap throws the instance away
  in the same way (its memory cannot be trusted), without that notice: the piece's own says it was switched off.
- A stopped program is off for the mod until the mods are read again (the rescan on the Mods page, or a change of the
  mods in force). The player sees a notice that names the mod and the reason, over the race for a few seconds; the log
  and the debug window's mods table keep it.
- Reading the mods again keeps an instance whose module and world (the mods and values in force) are the same, and
  makes the others again at their next call; a stopped program too.
- `--mod-dev` watches the program files of mods in folders. A file that changes is read, its instance dropped (its
  memory is lost) and made again from the new file at the next call, in a menu or in a race. A build that does not
  load shows a notice, and the mod's programs stay off until the file changes again.

### HUD pieces at the limit

Each HUD piece has its own reserve of instructions, and its own count of failures:

| Rule | Number | In `rc2k_program::limits` |
| --- | --- | --- |
| A call's own allowance | 400 000 instructions | `HUD_FUEL_PER_CALL` |
| The reserve, full when the program starts | 8 000 000 | `HUD_FUEL_RESERVE` |
| The reserve after the program is made again, at least | 2 000 000 | `HUD_FUEL_RESERVE_AFTER_RESTART` |
| Times the reserve may run dry before it has filled again | under 2 | `HUD_RESERVE_RUNS_DRY_TO_STOP` |
| Failed calls that switch the piece off | 3 of its last 120 | `HUD_FAILURES_TO_STOP`, `HUD_FAILURE_WINDOW_CALLS` |

- **The reserve fills again.** A call that runs under the allowance puts back what it left, up to the full reserve. So
  a piece whose calls average under the allowance never runs out, whatever its larger jobs once in a while.
- **A call that needs more than the allowance and the reserve together** is stopped there: the frame is not drawn, the
  reserve is dry, and the program is made again for its next call (it loses what it held in memory). Each piece's
  reserve then holds at least 2 000 000, room for the once-only work the fresh instance does again (measuring its texts,
  painting its pictures). A reserve that fills up again forgets that it ran dry.
- **The piece is switched off** when its reserve runs dry a second time before it has filled again (its calls cost more
  than the allowance on average, or one of them needs more than any reserve, every time), when 3 of its last 120 calls
  failed (ran out of instructions or of time, its handler returned `Err`, its drawing was refused), or at once when
  its handler traps or panics or the program runs out of memory. The program goes on: its menus, pages, other pieces
  and editor modes. The game's own piece that it replaced comes back. The piece stays off until the mods are read
  again.
- **The player** reads a notice when a piece is switched off: "The mod *name*'s HUD piece \`*piece*\` was switched
  off: *reason*. It stays off until the mods are read again; the rest of the mod goes on." The Mods page and the debug
  window's mods table show "interface; HUD piece \`*piece*\` off: *reason*".
- **The mod's author** reads a warning in the log (`rc2k.log`, the debug window's console) while a piece is steadily
  over the allowance, before its reserve runs dry: when 45 of the piece's last 60 calls ran over it, and then once every
  3600 calls of the piece (about a minute) while it stays so, 8 times at the most in a run of the program:

  ```
  mods: connected: its HUD piece `route` is steadily over a call's allowance of 400000 instructions: 60 of its last
  60 calls ran over it, 405580 on average (101%), the last 405580; its reserve holds 7665200 of 8000000 and runs dry
  in about 1373 calls at this rate; a piece whose reserve runs dry 2 times before it fills again is switched off
  ```

  The program's first 8 long calls are in the log too: "*mod*: a hud.frame call of the piece \`*piece*\` ran *n*
  instructions, past a call's own 400000: the rest came from the piece's reserve, which now holds *left*". A piece that is warned is one to make cheaper: see [How instructions are
  counted](#calls-allowances-and-what-stops-a-program) above.

### What a call costs

The game's own side of a HUD call: the call itself, the checks of the list and its shapes, with a program that draws
nothing itself (measured with a stub on a laptop with an Intel i5-1335U).

| List | Call and checks | Shapes |
| --- | --- | --- |
| 1 rectangle | 0.5 us | 0.1 us |
| 40 rectangles | 1.4 us | 3.6 us |
| 120 rectangles (480 vertices) | 3.4 us | 10.8 us |
| 40 rectangles, the program spending 20 000 loop turns | 45 us | 3.6 us |
| the same, 40 000 turns (near the instruction allowance) | 89 us | 3.5 us |

A piece that uses its whole allowance costs about 0.1 ms a call; four views of the heaviest piece stay under the soft
cap of 1.5 ms.

## Limits

| Limit | Value |
| --- | --- |
| Registrations | 256 |
| Entries added in one call | 64 |
| Entries of one mod in one place | 512 |
| Entry key, id | 48 bytes, 80 bytes |
| Label | 64 characters |
| Lock reason | 128 characters |
| Tooltip (`State::tip`) | 240 characters (`MAX_TIP_CHARS`) |
| Message text | 512 characters |
| Setting or HUD piece name | 32 bytes |
| HUD pieces of a mod | 3 |
| Page widgets, list items, text bytes | 64, 512, 4096 |
| Pages open at once | 16 |
| Entries of all mods in the rally modes menu | 250 (the ring's 256 places less the game's) |
| Entries of all mods on the load screen's Mods pages | 100 (`MAX_SAVED_GAME_ENTRIES`) |
| Different models on the rally modes menu | 3 (entries that name the same model share it) |
| Items of a program's ring, rallies of its stage choice | 64, 64 |
| Options of a choice | 64 |
| Query arguments, argument bytes | 8 of each kind, 1024 |
| Queries a call, bytes a call | 8, 256 KB |
| Queries at start-up, bytes | 64, 4 MB |
| Output of a handler, of a HUD call | 256 KB, 16 KB |
| Draw commands, vertices a view | 256, 512 |
| Polygon points, clip depth | 3 to 16, 4 |
| Drawn text | 64 characters, 6 to 200 units high |
| Pictures, fonts, the reserve | [The limits of pictures](#the-limits-of-pictures) |
| Coordinate | within 65536 either way |
| `Frames`, rate divisor | 1 to 3600, 1 to 8 |
| Cars a HUD call is told of | 8 |
| Timed places told, damage gauges, splits | 256, 51, 64 |
| Debug buttons, marks | 128, 128 |
| Debug title, label | 32 characters, 40 characters |
| Race players, opponents, stages in a list | 4, 7, 32 |
| Records key | 64 bytes |
| Game screen title, question | 32 characters, 64 characters |
| Rows of a program's results table, a driver's name | 256 (`MAX_RESULTS_ROWS`), 31 characters (`MAX_RESULT_NAME_CHARS`) |
| A result page's top speed, a banner's words | 5000 tenths of a mile an hour (`MAX_TOP_SPEED`), 64 characters (`MAX_BANNER_CHARS`) |
| A row's points (players' results, results table), a column's head | 99999 (`MAX_RESULT_POINTS`), 16 characters (`MAX_COLUMN_HEADING_CHARS`) |
| Rows of a program's best times | 10 (`MAX_BEST_TIMES`) |
| Rows of a program's best scores, a score | 10 (`MAX_BEST_SCORE_ROWS`), 9999999 (`MAX_BEST_SCORE`) |
| A review's next and leaving items | 32 characters (`MAX_REVIEW_ITEM_CHARS`) |
| Memory of the instance | 64 MB |

The sandbox's own limits (memory, tables, instructions, reads) are on [Program API](Program-API).


## Example 1: a speed readout

A HUD piece that shows the speedometer's number at the bottom right of each player's view. The crate sits next to a
clone of the game's repository (the path in `Cargo.toml` is to its `rc2k_program` folder):

```text
speed_hud/
  Cargo.toml
  rust-toolchain.toml
  src/lib.rs
  mod/mod.toml        the mod's folder: the built module goes to mod/programs/speed_hud.wasm
rc2k_decomp/          the clone of the game's repository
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
rc2k_program = { path = "../rc2k_decomp/rc2k_program" }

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
folder is laid out as in the first example (`hello_menu/`, with `rc2k_decomp/` beside it).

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
rc2k_program = { path = "../rc2k_decomp/rc2k_program" }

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

- `menu_entries` is given for `Place::ModsPages` (`mods.pages`), the one place the game shows; `menu_pick` takes any pick of the
  program's entries.
- The entry's `key` comes back in `PickIn.pick.key`; the answer is one verb. A key the program does not know answers
  `Nothing`.

## The player's own options, keys and saves

Five verbs let a page change what the player owns. A program never sees a key pressed, a file's path or a file's
contents: it asks, and the game's own code does the work, as it does when the player works the game's own screens.
Each is allowed from `page.event` only (an event of a page's widget, so the player has just worked something): from
`menu.pick`, `car.picked`, a result event or a service it is refused ("asks for SetGameOption, which menu.pick may
not") and the program is stopped. A verb asking for what the game has not (an option, an action, a slot or a name that
is none) is refused with its reason and the program is stopped with a notice, as for any verb the game cannot carry
out. A verb the game's state does not allow just now (no race's replay to save, a file that could not be written, no
game in progress) is not done and the player is told in the game's notice, in the mod's name; the program goes on. The
verbs never leave their work half done.

- **`SetGameOption { name, value }`** sets one of the options the `GameOptions` query lists. A switch is 0 or 1, a level
  is 0 to its most (a volume 0 to 64, the audio quality 0 to 3). The change goes through the code of the game's options
  pages (a volume is sent to the audio thread and heard, the race's settings are copied, `var\ral.cfg` is written),
  and is kept with the player's other options at once. It is the player's own choice: it is not in a replay and a
  program that is off does not undo it. Refused: a name the game has not, a value outside the option's values.
  The options are the advanced page's gameplay switches (`nonlinear_steering`, `auto_neutral`, `sensible_saving`,
  `savegame_keys`, `auto_save_replays`, `auto_save_progress`), the sound pages' volumes (`general_volume`,
  `menu_music_volume`, `race_music_volume`, `race_effects_volume`, `menu_voices_volume`, `codriver_voice_volume`,
  `engine_volume`, `menu_effects_volume`, `film_volume`), switches (`race_music`, `sound_in_background`, `dolby`,
  `channels`) and choice (`audio_quality`), and the visual preferences (`mipmapping`, `buffering`, `lens_flare`,
  `reflections`, `car_shadows`, `headlights`, `rain_and_snow`, `smooth_frames`).
- **`CaptureKey { action }`** starts the game's own key redefining for the action (`left`, `right`, `accelerate`,
  `brake`, `gear_up`, `gear_down`, `handbrake`, `lights`, `camera`, `pause`, `reset`; the `Bindings` query lists them
  with their keys). The row of the widget that asked shows "press a key" while the game waits; the player's next
  key is taken (a key another action has swaps with it, a key the game keeps for itself is not taken and the
  wait goes on, Escape gives it up), the keys are kept, and the page is built again. Refused: an action the game has
  not, a capture asked while another goes on.
- **`LoadSlot { slot }`** loads the saved game in the slot (the `Slots` query's number) and plays on from where it
  stands, as the load screen does, and the page is back when it ends. Refused: a slot that holds no saved game.
- **`PlayReplay { slot }`** plays the replay in the slot with the game's replay viewer. Refused: a slot that holds no
  replay, a file the viewer cannot open.
- **`SaveSlot { kind, slot, name }`** saves into one of the player's own slots (0 to 99) under a name of 1 to 31 plain
  characters of the game's fonts' letters. A replay (`kind` 1) is the last race's, as the replay save screen saves it
  (the player is told when the game holds none). A saved game (`kind` 0) is saved from a championship's own screens,
  which a page is not part of: the player is told no game is in progress.
